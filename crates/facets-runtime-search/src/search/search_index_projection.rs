use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use facets_store::{
    DocumentPlaintextRow, PreparedDocumentSearchRow, StaleDocumentSearchTarget, StoreError,
    StoredOpaqueUpdate,
};

use crate::unix_ms_to_iso;
use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::diagnostics::{RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage};

const DOCUMENT_SEARCH_REINDEX_QUIET: Duration = Duration::from_millis(1_500);
const DOCUMENT_SEARCH_REINDEX_MAX_DELAY: Duration = Duration::from_secs(20);
const DOCUMENT_SEARCH_HISTORY_PAGE_ROWS: usize = 4;
const DOCUMENT_SEARCH_PROJECTION_VERSION: u64 = 1;
const DOCUMENT_SEARCH_CONTENT_ROLE: &str = "canonical-fts5-content-source";
const DOCUMENT_SEARCH_EXTRACTION_POLICY: &str = "title-and-paragraph-body-v1-no-comments";

#[derive(Default)]
pub struct DocumentSearchReindexSchedule {
    pending: Mutex<Option<PendingDocumentSearchReindex>>,
    wake: Condvar,
}

#[derive(Clone, Copy)]
struct PendingDocumentSearchReindex {
    first_marked: Instant,
    last_marked: Instant,
}

impl DocumentSearchReindexSchedule {
    fn mark(&self) {
        let now = facets_clock_entropy::monotonic_now();
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        let first_marked = pending.map_or(now, |pending| pending.first_marked);
        *pending = Some(PendingDocumentSearchReindex {
            first_marked,
            last_marked: now,
        });
        drop(pending);
        self.wake.notify_all();
    }

    fn wait_until_due(&self, timeout: Duration) -> bool {
        let deadline = facets_clock_entropy::monotonic_now() + timeout;
        let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let now = facets_clock_entropy::monotonic_now();
            let wake_at = match *pending {
                Some(marked) => {
                    let due = (marked.last_marked + DOCUMENT_SEARCH_REINDEX_QUIET)
                        .min(marked.first_marked + DOCUMENT_SEARCH_REINDEX_MAX_DELAY);
                    if now >= due {
                        *pending = None;
                        return true;
                    }
                    due.min(deadline)
                }
                None => deadline,
            };
            if now >= deadline {
                return false;
            }
            pending = self
                .wake
                .wait_timeout(pending, wake_at - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DocumentSearchReindexReport {
    pub indexed: u64,
    pub superseded: u64,
    pub unavailable: u64,
    pub parts_written: u64,
}

enum DocumentSearchReindexOutcome {
    Indexed { parts_written: u64 },
    Superseded { parts_written: u64 },
}

impl<H: super::SearchRuntimeHost + ?Sized> super::RuntimeSearch<'_, H> {
    pub fn mark_document_search_stale(&self) {
        self.document_search_reindex.mark();
    }

    pub fn wait_for_due_document_search_reindex(&self, timeout: Duration) -> bool {
        self.document_search_reindex.wait_until_due(timeout)
    }

    pub fn reindex_stale_document_search_rows(&self) -> DocumentSearchReindexReport {
        let mut report = DocumentSearchReindexReport::default();
        let generation = self.authority.store_access_generation();
        let targets = {
            let Some(_store_ticket) = self.authority.enter_store_access_in_generation(generation)
            else {
                return report;
            };
            if self.host.ensure_local_store_open().is_err() {
                return report;
            }
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            else {
                return report;
            };
            match store.load_stale_document_search_targets() {
                Ok(targets) => targets,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(RuntimeDiagnosticStage::FILES_SEARCH_RECONCILE, RuntimeDiagnosticErrorClass::SYNC_SOURCE_SEARCH_STALE_TARGETS_LOAD, { self.diagnostics.record_store_error_causes(RuntimeDiagnosticStage::FILES_SEARCH_RECONCILE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                    return report;
                }
            }
        };
        for target in targets {
            let Some(_store_ticket) = self.authority.enter_store_access_in_generation(generation)
            else {
                return report;
            };
            match self.reindex_document_search_target(generation, &target) {
                Ok(DocumentSearchReindexOutcome::Indexed { parts_written }) => {
                    report.indexed += 1;
                    report.parts_written += parts_written;
                }
                Ok(DocumentSearchReindexOutcome::Superseded { parts_written }) => {
                    report.superseded += 1;
                    report.parts_written += parts_written;
                }
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(
                        RuntimeDiagnosticStage::FILES_SEARCH_RECONCILE,
                        RuntimeDiagnosticErrorClass::SYNC_SOURCE_SEARCH_DOCUMENT_TARGET_REINDEX,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                RuntimeDiagnosticStage::FILES_SEARCH_RECONCILE,
                                &error,
                            );
                            RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(
                                &error,
                            )
                        },
                        false,
                    );
                    report.unavailable += 1;
                }
            }
        }
        report
    }

    fn reindex_document_search_target(
        &self,
        generation: u64,
        target: &StaleDocumentSearchTarget,
    ) -> Result<DocumentSearchReindexOutcome, RuntimeStoreAccessError> {
        let binding = &target.binding;
        let space_id = facets_sync::SpaceId::from(binding.scope_id.as_str());
        let source_project_id = self
            .host
            .search_source_project_id_from_binding(&binding.scope_id, binding)
            .ok_or({
                RuntimeStoreAccessError::Store(StoreError::Validation(
                    facets_store::StoreValidationFailure::DocumentSearchBindingInvalid,
                ))
            })?;
        self.host.authorize_local_binding_scope(&space_id)?;
        self.host
            .authorize_local_opaque_path(&binding.scope_id, &binding.stream_id)?;
        if self
            .host
            .current_local_space_read_grant(&space_id)?
            .access_kind
            == crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::ActiveMember
        {
            self.host
                .ensure_project_document_baseline_ready(&space_id)?;
        }
        self.host.authorize_local_ydoc_stream_read(
            &space_id,
            &binding.scope_id,
            &binding.stream_id,
        )?;
        let mut updates = Vec::new();
        loop {
            let page = self.host.replay_opaque_updates(
                &binding.scope_id,
                &binding.stream_id,
                updates
                    .last()
                    .map(|update: &StoredOpaqueUpdate| update.sequence),
                Some(DOCUMENT_SEARCH_HISTORY_PAGE_ROWS),
            )?;
            let last_page = page.len() < DOCUMENT_SEARCH_HISTORY_PAGE_ROWS;
            updates.extend(page);
            if last_page {
                break;
            }
        }
        let Some(latest) = updates.last() else {
            return Ok(DocumentSearchReindexOutcome::Superseded { parts_written: 0 });
        };
        let version = latest.sequence;
        let updated_at = unix_ms_to_iso(latest.stored_at_unix_ms);
        let history = updates
            .iter()
            .map(StoredOpaqueUpdate::shape)
            .collect::<Vec<_>>();
        let state = facets_store::verified_ydoc_full_state(&updates).inspect_err(|error| {
            self.diagnostics.record_store_error_causes(
                facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error,
            );
        })?;
        drop(updates);
        let history_unchanged = |store: &mut dyn crate::LocalRuntimeStore| {
            Ok::<_, StoreError>(
                store.head_sequence(&binding.scope_id, &binding.stream_id)? == Some(version)
                    && store.load_opaque_update_shapes(&binding.scope_id, &binding.stream_id)?
                        == history,
            )
        };
        let text =
            facets_store::document_search_text_in_ydoc_state(&state).inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?;
        let document_id = binding.display_id.clone();
        let prepared = PreparedDocumentSearchRow::new(DocumentPlaintextRow {
            search_row_id: format!("document:{space_id}:{source_project_id}:{document_id}"),
            generation: format!("document-search:{document_id}:{version}"),
            document_id,
            space_id: space_id.clone(),
            source_project_id,
            title: text.title,
            body: text.body,
            updated_at: Some(updated_at),
            document_version: Some(version.to_string()),
            projection_version: DOCUMENT_SEARCH_PROJECTION_VERSION,
            content_role: DOCUMENT_SEARCH_CONTENT_ROLE.to_string(),
            extraction_policy: DOCUMENT_SEARCH_EXTRACTION_POLICY.to_string(),
        })?;
        let plan = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            if !history_unchanged(&mut **store)? {
                return Ok(DocumentSearchReindexOutcome::Superseded { parts_written: 0 });
            }
            store.plan_document_search_parts(&prepared)?
        };
        let mut parts_written = 0;
        for batch in &plan.batches {
            let Some(_store_ticket) = self.authority.enter_store_access_in_generation(generation)
            else {
                return Err(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
                .into());
            };
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            if store.head_sequence(&binding.scope_id, &binding.stream_id)? != Some(version) {
                return Ok(DocumentSearchReindexOutcome::Superseded { parts_written });
            }
            store.apply_document_search_part_batch(&prepared, batch)?;
            drop(store);
            parts_written += batch.parts_written();
        }
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        if !history_unchanged(&mut **store)? || !store.finish_document_search_row(&prepared)? {
            return Ok(DocumentSearchReindexOutcome::Superseded { parts_written });
        }
        Ok(DocumentSearchReindexOutcome::Indexed { parts_written })
    }
}

#[cfg(any(test, feature = "test-support"))]
use facets_store::{FileSearchRow, FileSearchRowCount};
use facets_store::{SearchIndexRowCount, SearchMetadataRow};

use crate::ReplaceSpaceOperationalSearchRowsRequest;

impl<H: super::SearchRuntimeHost + ?Sized> super::RuntimeSearch<'_, H> {
    #[cfg(any(test, feature = "test-support"))]
    pub fn upsert_file_search_row(
        &self,
        row: FileSearchRow,
    ) -> Result<FileSearchRowCount, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        self.host.authorize_local_binding_scope(&row.space_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .upsert_file_search_row(row)
            .map_err(RuntimeStoreAccessError::from)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn load_file_search_rows(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<FileSearchRow>, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_file_search_rows(space_id)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn replace_space_operational_search_rows(
        &self,
        request: ReplaceSpaceOperationalSearchRowsRequest,
    ) -> Result<SearchIndexRowCount, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        self.host.authorize_local_binding_scope(&request.space_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .replace_space_operational_search_metadata_rows(&request.space_id, request.rows)
            .map_err(RuntimeStoreAccessError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_replace_search_rows(
        &self,
        rows: Vec<SearchMetadataRow>,
    ) -> Result<SearchIndexRowCount, RuntimeStoreAccessError> {
        self.replace_search_rows(rows)
    }

    pub(crate) fn replace_search_rows(
        &self,
        rows: Vec<SearchMetadataRow>,
    ) -> Result<SearchIndexRowCount, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        for row in &rows {
            if let Some(space_id) = row.space_id.as_deref() {
                self.host
                    .authorize_local_binding_scope(&facets_sync::SpaceId::from(space_id))?;
            }
        }
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .replace_search_metadata_rows(rows)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub(super) fn build_search_metadata_rows(
        &self,
    ) -> Result<Vec<SearchMetadataRow>, RuntimeStoreAccessError> {
        let spaces_snapshot = self.host.load_spaces_read_model()?;
        let mut rows = Vec::new();

        for space in spaces_snapshot.spaces {
            rows.push(SearchMetadataRow {
                search_id: format!("space:{}", space.space_id),
                entity_kind: "space".to_string(),
                entity_id: space.space_id.clone().into_string(),
                space_id: Some(space.space_id),
                source_project_id: None,
                title: space.name,
                body: format!("Space {}", space.membership_role),
                updated_at: None,
            });
        }

        for project in spaces_snapshot
            .projects
            .into_iter()
            .filter(|project| project.is_accessible)
        {
            rows.push(SearchMetadataRow {
                search_id: format!("project:{}:{}", project.space_id, project.source_project_id),
                entity_kind: "project".to_string(),
                entity_id: project.source_project_id.clone(),
                space_id: Some(project.space_id.clone()),
                source_project_id: Some(project.source_project_id.clone()),
                title: project.name,
                body: "Project".to_string(),
                updated_at: None,
            });
        }

        let quick_thoughts = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_quick_thoughts()
            .map_err(RuntimeStoreAccessError::from)?;
        for thought in quick_thoughts {
            if thought.dismissed_at.is_some() {
                continue;
            }
            rows.push(SearchMetadataRow {
                search_id: format!("thought:{}", thought.thought_id),
                entity_kind: "thought".to_string(),
                entity_id: thought.thought_id,
                space_id: None,
                source_project_id: None,
                title: thought.text,
                body: String::new(),
                updated_at: Some(thought.created_at),
            });
        }

        Ok(rows)
    }
}
