use super::{ProjectDocumentsRuntimeHost, RuntimeProjectDocuments};
use std::collections::{BTreeMap, BTreeSet};

use facets_crypto::decode_document_join_bundle_part;
use facets_store::{
    DocumentJoinBundleFetchedPart, DocumentJoinBundleInstall, DocumentJoinBundleInstallOutcome,
    DocumentJoinBundleStagedPart, DocumentJoinInstall, JoinBundleEntrySettlement,
    JoinBundleEntryStream,
};
use facets_sync::{
    RelayClientError, SpaceAdmissionDocumentPart, SpaceAdmissionDocumentPartDigest,
    SpaceAdmissionDocumentPartsFetchRequest, SpaceAdmissionDocumentPartsListRequest,
    RELAY_ADMISSION_DOCUMENT_PART_LIST_PAGE_SIZE, RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_REQUEST,
};

use super::project_document_join_publication_search::DocumentJoinPublicationSearch;
use crate::project_documents::space_document_lane_id;
use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_runtime_foundation::{AsyncMembershipReconciliationTransport, JoinBundleDomainEntry};

pub(crate) const DOCUMENT_JOIN_BUNDLE_INSTALL_RETRY_MS: u64 = 5_000;

pub(crate) const DOCUMENT_JOIN_PUBLICATION_AWAIT_MS: u64 = 120_000;

#[derive(Default)]
struct JoinBundleInstallPass {
    awaiting_structure: BTreeSet<[u8; 32]>,
    openers: BTreeMap<u64, super::project_document_lane_authorship::JoinBundleOpener>,
}

enum JoinPublicationProgress {
    Fetched,
    Exhausted,
    NoneComplete,
}

struct JoinBundleOpening {
    space_id: facets_sync::SpaceId,
    scope_id: facets_sync::ScopeId,
    admission_epoch: u64,
    accepted_epoch: u64,
    devices: Vec<facets_sync::SyncDeviceAuthority>,
}

impl JoinBundleOpening {
    fn listing_pages_per_epoch(&self) -> u64 {
        let authors_active_at_epoch = u64::try_from(self.possible_author_count())
            .unwrap_or(u64::MAX)
            .max(1);
        facets_sync::RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_TARGET_EPOCH
            .saturating_mul(authors_active_at_epoch)
            .div_ceil(RELAY_ADMISSION_DOCUMENT_PART_LIST_PAGE_SIZE as u64)
    }

    fn sweep_from(&self, epoch: u64) -> DocumentJoinPublicationSearch {
        DocumentJoinPublicationSearch::Sweeping {
            epoch,
            after: None,
            pages_remaining: self.listing_pages_per_epoch(),
            complete: Vec::new(),
            revisiting: false,
        }
    }

    fn possible_author_count(&self) -> usize {
        self.devices
            .iter()
            .filter(|device| {
                MembershipLifecycle::epoch_is_active(
                    device.granted_at_epoch,
                    device.revoked_at_epoch,
                    device.granted_at_epoch.max(self.admission_epoch),
                )
            })
            .count()
    }

    fn author_signing_public_key(&self, device_id: &str, seal_epoch: u64) -> Option<&[u8]> {
        self.devices
            .iter()
            .find(|device| {
                device.device_id == device_id
                    && MembershipLifecycle::epoch_is_active(
                        device.granted_at_epoch,
                        device.revoked_at_epoch,
                        seal_epoch,
                    )
            })
            .map(|device| device.signing_public_key.as_slice())
    }
}

impl<H: ProjectDocumentsRuntimeHost> RuntimeProjectDocuments<'_, H> {
    pub fn arriving_join_document_ids(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<BTreeSet<String>, RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(space_id)?
            .map(|install| install.arriving_document_ids.into_iter().collect())
            .unwrap_or_default())
    }

    pub fn document_join_install_attempt_unix_ms(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(space_id)?
            .map(|install| {
                if install.next_attempt_unix_ms
                    > now_unix_ms.saturating_add(DOCUMENT_JOIN_BUNDLE_INSTALL_RETRY_MS)
                {
                    now_unix_ms
                } else {
                    install.next_attempt_unix_ms
                }
            }))
    }

    pub fn document_join_publication_overdue(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let Some(install) = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(space_id)?
        else {
            return Ok(false);
        };
        Ok(self.join_install_progress_overdue(&install, now_unix_ms))
    }

    fn join_install_progress_overdue(
        &self,
        install: &DocumentJoinInstall,
        now_unix_ms: u64,
    ) -> bool {
        let last_progress_unix_ms = self
            .join_publication_searches
            .last_install_progress_unix_ms(&install.space_id)
            .unwrap_or(0)
            .max(install.recorded_at_unix_ms);
        now_unix_ms >= last_progress_unix_ms.saturating_add(DOCUMENT_JOIN_PUBLICATION_AWAIT_MS)
    }

    pub async fn install_document_join_bundles_async<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<DocumentJoinBundleInstallReport, DocumentJoinBundleInstallError>
    where
        T: AsyncMembershipReconciliationTransport + facets_sync::AsyncRelayTransport + ?Sized,
    {
        let mut report = DocumentJoinBundleInstallReport::default();
        let installed = self
            .install_document_join_bundles_once_async(transport, space_id, now_unix_ms, &mut report)
            .await;
        let scheduled = self.schedule_next_document_join_install_attempt(space_id, now_unix_ms);
        self.record_document_join_bundle_install(space_id, &report, installed.as_ref().err());
        installed?;
        scheduled?;
        Ok(report)
    }

    async fn install_document_join_bundles_once_async<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
        report: &mut DocumentJoinBundleInstallReport,
    ) -> Result<(), DocumentJoinBundleInstallError>
    where
        T: AsyncMembershipReconciliationTransport + facets_sync::AsyncRelayTransport + ?Sized,
    {
        let Some(install) = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(space_id)?
        else {
            return Ok(());
        };
        if self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .finish_complete_document_join_install(space_id)?
        {
            self.host.note_remote_change_pending_presentation();
            return Ok(());
        }
        let opening = self.join_bundle_opening(&install)?;
        if opening.accepted_epoch < opening.admission_epoch {
            self.join_publication_searches
                .record_install_progress(space_id, now_unix_ms);
            return Ok(());
        }
        let mut pass = JoinBundleInstallPass::default();
        self.install_complete_document_join_bundles(&opening, &mut pass, report)?;
        let fetched = self
            .fetch_and_install_document_join_bundles_async(
                transport,
                &opening,
                &mut pass,
                report,
                now_unix_ms,
            )
            .await;
        self.settle_document_join_held_lane_edits(transport, space_id, report)
            .await?;
        let publication = fetched?;
        let still_pending = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(space_id)?
            .is_some();
        report.publication_unavailable = still_pending
            && report.installed_documents == 0
            && report.installed_space_entries == 0
            && match publication {
                JoinPublicationProgress::Fetched => false,
                JoinPublicationProgress::Exhausted => true,
                JoinPublicationProgress::NoneComplete => {
                    self.join_install_progress_overdue(&install, now_unix_ms)
                }
            };
        Ok(())
    }

    fn schedule_next_document_join_install_attempt(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<(), DocumentJoinBundleInstallError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        if store.load_document_join_install(space_id)?.is_none() {
            return Ok(());
        }
        store.schedule_document_join_install_attempt(
            space_id,
            now_unix_ms.saturating_add(DOCUMENT_JOIN_BUNDLE_INSTALL_RETRY_MS),
        )?;
        Ok(())
    }

    fn join_bundle_opening(
        &self,
        install: &DocumentJoinInstall,
    ) -> Result<JoinBundleOpening, DocumentJoinBundleInstallError> {
        let document_lane_id = space_document_lane_id(&install.space_id);
        let scope_id = facets_sync::ScopeId::for_space(&install.space_id);
        let authority = self.host.load_document_lane_sync_authority(
            &scope_id,
            &document_lane_id,
            None,
            facets_store::DocumentLaneEntitlement::ActiveMember,
        )?;
        Ok(JoinBundleOpening {
            space_id: install.space_id.clone(),
            scope_id: authority.scope_id,
            admission_epoch: install.admission_epoch,
            accepted_epoch: authority.accepted_epoch,
            devices: authority.devices,
        })
    }

    async fn fetch_and_install_document_join_bundles_async<T>(
        &self,
        transport: &mut T,
        opening: &JoinBundleOpening,
        pass: &mut JoinBundleInstallPass,
        report: &mut DocumentJoinBundleInstallReport,
        now_unix_ms: u64,
    ) -> Result<JoinPublicationProgress, DocumentJoinBundleInstallError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        let mut searched_again = false;
        'select: loop {
            if self.document_join_install_finished(&opening.space_id)? {
                return Ok(JoinPublicationProgress::Fetched);
            }
            let known = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_document_join_bundle_part_digests(&opening.space_id)?;
            let mut selection = self
                .newest_complete_document_join_publication_async(transport, opening, &known, false)
                .await?;
            if let Some((_, unseen, false)) = &selection {
                if unseen.is_empty() {
                    selection = self
                        .newest_complete_document_join_publication_async(
                            transport, opening, &known, true,
                        )
                        .await?;
                }
            }
            let Some((publication_epoch, unseen, _)) = selection else {
                return Ok(JoinPublicationProgress::NoneComplete);
            };
            if unseen.is_empty() {
                self.join_publication_searches.restart(&opening.space_id);
                return Ok(JoinPublicationProgress::Exhausted);
            }
            for requested in unseen.chunks(RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_REQUEST) {
                if self.document_join_install_finished(&opening.space_id)? {
                    return Ok(JoinPublicationProgress::Fetched);
                }
                let fetched = transport
                    .fetch_space_admission_document_parts_async(
                        &opening.space_id,
                        SpaceAdmissionDocumentPartsFetchRequest {
                            target_epoch: publication_epoch,
                            parts: requested.to_vec(),
                        },
                    )
                    .await
                    .map_err(|error| DocumentJoinBundleInstallError::Relay(Box::new(error)))?;
                if fetched.parts.is_empty() {
                    self.join_publication_searches.restart(&opening.space_id);
                    if searched_again {
                        return Ok(JoinPublicationProgress::NoneComplete);
                    }
                    searched_again = true;
                    continue 'select;
                }
                let classified = fetched
                    .parts
                    .into_iter()
                    .filter_map(|part| {
                        self.classify_fetched_join_bundle_part(opening, &mut pass.openers, part)
                    })
                    .collect::<Vec<_>>();
                report.refused_parts += classified
                    .iter()
                    .filter(|part| matches!(part, DocumentJoinBundleFetchedPart::Refused { .. }))
                    .count() as u64;
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .stage_document_join_bundle_parts(&opening.space_id, classified)?;
                self.join_publication_searches
                    .record_install_progress(&opening.space_id, now_unix_ms);
                self.install_complete_document_join_bundles(opening, pass, report)?;
            }
            return Ok(JoinPublicationProgress::Fetched);
        }
    }

    fn document_join_install_finished(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, DocumentJoinBundleInstallError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(space_id)?
            .is_none())
    }

    async fn newest_complete_document_join_publication_async<T>(
        &self,
        transport: &mut T,
        opening: &JoinBundleOpening,
        known: &BTreeSet<[u8; 32]>,
        revalidate_selection: bool,
    ) -> Result<
        Option<(u64, Vec<SpaceAdmissionDocumentPartDigest>, bool)>,
        DocumentJoinBundleInstallError,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        let searches = self.join_publication_searches;
        let mut search = match searches.resume(&opening.space_id, opening.admission_epoch) {
            Some(DocumentJoinPublicationSearch::Selected { epoch, .. }) if revalidate_selection => {
                DocumentJoinPublicationSearch::Sweeping {
                    epoch,
                    after: None,
                    pages_remaining: opening.listing_pages_per_epoch(),
                    complete: Vec::new(),
                    revisiting: true,
                }
            }
            Some(resumed) => resumed,
            None => opening.sweep_from(opening.accepted_epoch),
        };
        let mut listed_this_pass = false;
        loop {
            searches.record_search(&opening.space_id, opening.admission_epoch, search.clone());
            let (epoch, after, pages_remaining, mut complete, revisiting) = match search {
                DocumentJoinPublicationSearch::Selected { epoch, complete } => {
                    return Ok(Some((
                        epoch,
                        complete
                            .into_iter()
                            .filter(|listing| !known.contains(&listing.part_sha256))
                            .map(|listing| listing.digest())
                            .collect(),
                        listed_this_pass,
                    )));
                }
                DocumentJoinPublicationSearch::Sweeping {
                    epoch,
                    after,
                    pages_remaining,
                    complete,
                    revisiting,
                } => (epoch, after, pages_remaining, complete, revisiting),
            };
            if pages_remaining == 0 {
                searches.restart(&opening.space_id);
                return Err(DocumentJoinBundleInstallError::Relay(Box::new(
                    RelayClientError::Protocol(
                        "admission document part listing exceeds the per-author row bound of the epoch's devices",
                    ),
                )));
            }
            let page = transport
                .list_space_admission_document_parts_async(
                    &opening.space_id,
                    SpaceAdmissionDocumentPartsListRequest {
                        target_epoch: epoch,
                        after,
                    },
                )
                .await
                .map_err(|error| DocumentJoinBundleInstallError::Relay(Box::new(error)))?;
            listed_this_pass = true;
            complete.extend(
                page.parts
                    .iter()
                    .filter(|listing| listing.complete)
                    .copied(),
            );
            search = match page.next_after {
                Some(next) if after.is_none_or(|previous| next > previous) => {
                    DocumentJoinPublicationSearch::Sweeping {
                        epoch,
                        after: Some(next),
                        pages_remaining: pages_remaining - 1,
                        complete,
                        revisiting,
                    }
                }
                _ if !complete.is_empty() => {
                    DocumentJoinPublicationSearch::Selected { epoch, complete }
                }
                _ if revisiting => opening.sweep_from(opening.accepted_epoch),
                _ if epoch > opening.admission_epoch => opening.sweep_from(epoch - 1),
                _ => {
                    searches.restart(&opening.space_id);
                    return Ok(None);
                }
            };
        }
    }

    fn install_complete_document_join_bundles(
        &self,
        opening: &JoinBundleOpening,
        pass: &mut JoinBundleInstallPass,
        report: &mut DocumentJoinBundleInstallReport,
    ) -> Result<(), DocumentJoinBundleInstallError> {
        let mut structure_pending = self.join_install_structure_pending(&opening.space_id)?;
        if !structure_pending {
            pass.awaiting_structure.clear();
        }
        loop {
            let Some(bundle) = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_next_complete_document_join_bundle(
                    &opening.space_id,
                    &pass.awaiting_structure,
                )?
            else {
                return Ok(());
            };
            let parts = bundle
                .encoded_parts
                .iter()
                .map(|encoded| decode_document_join_bundle_part(encoded).inspect_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::BUNDLE_VALIDATE, crate::RuntimeDiagnosticErrorClass::document_join_part_decode_diagnostic_class(error), facets_runtime_foundation::diagnostics::runtime_document_join_bundle_error_class(error), false); }))
                .collect::<Result<Vec<_>, _>>();
            let header = match &parts {
                Ok(parts) => parts.first().map(|part| part.header.clone()),
                Err(error) => {
                    let _ = error;
                    None
                }
            };
            let opened = match (parts, header.as_ref()) {
                (Ok(parts), Some(header)) => {
                    let opener = match pass.openers.entry(header.target_epoch) {
                        std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
                        std::collections::btree_map::Entry::Vacant(entry) => entry.insert(
                            self.join_bundle_opener(&opening.scope_id, header.target_epoch)?,
                        ),
                    };
                    opener.open_parts(&parts).map_or_else(|diagnostic_discard_error| { let diagnostic_discard_context = crate::RuntimeDiagnosticErrorClass::document_join_part_open_diagnostic_class(&diagnostic_discard_error);
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_context, facets_runtime_foundation::diagnostics::runtime_document_join_bundle_error_class(&diagnostic_discard_error), false); None }, Some)
                }
                _ => None,
            };
            let (Some(body), Some(header)) = (opened, header) else {
                report.refused_bundles += 1;
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .refuse_document_join_bundle(&opening.space_id, &bundle.bundle_id)?;
                continue;
            };
            let kind = JoinBundleEntryStream::of(&opening.space_id, &body.document_id);
            if structure_pending && kind != Some(JoinBundleEntryStream::Structure) {
                pass.awaiting_structure.insert(bundle.bundle_id);
                continue;
            }
            let outcome = match kind {
                Some(
                    kind @ (JoinBundleEntryStream::Structure | JoinBundleEntryStream::FilesTree),
                ) => self.host.install_join_bundle_domain_entry(
                    kind,
                    JoinBundleDomainEntry {
                        settlement: JoinBundleEntrySettlement {
                            space_id: opening.space_id.clone(),
                            target_epoch: opening.admission_epoch,
                            bundle_id: bundle.bundle_id,
                            stream_id: body.document_id,
                        },
                        seal_epoch: header.target_epoch,
                        author_device_id: header.author_device_id,
                        full_state: body.full_state,
                    },
                )?,
                Some(JoinBundleEntryStream::Document | JoinBundleEntryStream::Operational)
                | None => self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .install_document_join_bundle(DocumentJoinBundleInstall {
                        space_id: opening.space_id.clone(),
                        target_epoch: opening.admission_epoch,
                        bundle_id: bundle.bundle_id,
                        document_id: body.document_id,
                        full_state: body.full_state,
                    })
                    .inspect_err(|error| {
                        self.diagnostics.record_store_error_causes(
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            error,
                        );
                    })?,
            };
            match outcome {
                DocumentJoinBundleInstallOutcome::Installed => {
                    if kind == Some(JoinBundleEntryStream::Document) {
                        report.installed_documents += 1;
                        self.host.mark_document_search_stale();
                    } else {
                        report.installed_space_entries += 1;
                    }
                    if kind == Some(JoinBundleEntryStream::Structure) {
                        structure_pending = false;
                        pass.awaiting_structure.clear();
                    }
                    self.host.note_remote_change_pending_presentation();
                }
                DocumentJoinBundleInstallOutcome::AwaitingStructure => {
                    pass.awaiting_structure.insert(bundle.bundle_id);
                }
                DocumentJoinBundleInstallOutcome::NotArriving => {}
                DocumentJoinBundleInstallOutcome::Refused(_) => {
                    report.refused_bundles += 1;
                    self.store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                        .refuse_document_join_bundle(&opening.space_id, &bundle.bundle_id)?;
                }
            }
        }
    }

    fn join_install_structure_pending(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, DocumentJoinBundleInstallError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_document_join_install(space_id)?
            .is_some_and(|install| install.structure_pending()))
    }

    async fn settle_document_join_held_lane_edits<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
        report: &DocumentJoinBundleInstallReport,
    ) -> Result<(), DocumentJoinBundleInstallError>
    where
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        if report.installed_documents == 0 && report.installed_space_entries == 0 {
            return Ok(());
        }
        let document_lane_id = space_document_lane_id(space_id);
        let authority = self.host.load_document_lane_sync_authority(
            &facets_sync::ScopeId::for_space(space_id),
            &document_lane_id,
            None,
            facets_store::DocumentLaneEntitlement::ActiveMember,
        )?;
        self.settle_held_document_lane_part_groups(
            transport,
            &authority,
            facets_runtime_foundation::RuntimeSyncAuthorityGrantSource::Persisted,
            None,
        )
        .await?;
        Ok(())
    }

    fn classify_fetched_join_bundle_part(
        &self,
        opening: &JoinBundleOpening,
        openers: &mut BTreeMap<u64, super::project_document_lane_authorship::JoinBundleOpener>,
        part: SpaceAdmissionDocumentPart,
    ) -> Option<DocumentJoinBundleFetchedPart> {
        let relay_part_sha256 = part.digest().part_sha256;
        let refused = Some(DocumentJoinBundleFetchedPart::Refused { relay_part_sha256 });
        let sealed = match decode_document_join_bundle_part(&part.sealed_part) {
            Ok(sealed) => sealed,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::BUNDLE_VALIDATE, facets_runtime_foundation::diagnostics::runtime_document_join_bundle_error_class(&error), false);
                return refused;
            }
        };
        let seal_epoch = sealed.header.target_epoch;
        if sealed.header.scope_id != opening.scope_id.as_str()
            || seal_epoch < opening.admission_epoch
        {
            return refused;
        }
        if seal_epoch > opening.accepted_epoch {
            return None;
        }
        let opener = match openers.entry(seal_epoch) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                match self.join_bundle_opener(&opening.scope_id, seal_epoch) {
                    Ok(opener) => entry.insert(opener),
                    Err(error) => {
                        self.diagnostics.record_runtime_local_failure(
                            "product-sync",
                            crate::RuntimeDiagnosticStage::KEYING_LOAD,
                            {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::BUNDLE_VALIDATE,
                                    &error,
                                );
                                error.diagnostic_class()
                            },
                            error.diagnostic_retryable(),
                        );
                        return refused;
                    }
                }
            }
        };
        if opening
            .author_signing_public_key(&sealed.header.author_device_id, seal_epoch)
            .is_none_or(|key| match opener.verify_part(key, &sealed) {
                Ok(()) => false,
                Err(error) => { self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::BUNDLE_VALIDATE, facets_runtime_foundation::diagnostics::runtime_document_join_bundle_error_class(&error), false); true }
            })
        {
            return refused;
        }
        Some(DocumentJoinBundleFetchedPart::Verified(
            DocumentJoinBundleStagedPart {
                relay_part_sha256,
                bundle_id: sealed.header.bundle_id,
                part_index: sealed.header.part_index,
                part_count: sealed.header.part_count,
                encoded_part: part.sealed_part,
            },
        ))
    }

    fn record_document_join_bundle_install(
        &self,
        space_id: &facets_sync::SpaceId,
        report: &DocumentJoinBundleInstallReport,
        failure: Option<&DocumentJoinBundleInstallError>,
    ) {
        let error_category = failure.map(|failure| match failure {
            DocumentJoinBundleInstallError::Store(error) => {
                crate::runtime_sync_access_error_class(error).as_str()
            }
            DocumentJoinBundleInstallError::Relay(error) => {
                match facets_sync::classify_relay_client_error(error) {
                    facets_sync::RelayFailureClass::Retryable(_) => {
                        "document-join-bundle-relay-unavailable"
                    }
                    _ => "document-join-bundle-relay-refused",
                }
            }
        });
        self.diagnostics.record_runtime_document_lane_state(
            space_id,
            crate::diagnostics::RuntimeDocumentLaneDiagnostic {
                message_code: "document-join-bundle-install",
                status: if failure.is_none() {
                    "progressed"
                } else {
                    "deferred"
                },
                error_category,
                expected_part_count: None,
                authored_part_count: None,
                receipted_part_count: None,
                fetched_count: None,
                applied_count: Some(report.installed_documents),
                denied_count: Some(report.refused_parts + report.refused_bundles),
                document_count: None,
                outbox_count: None,
                opaque_update_count: None,
                mutation_ledger_count: None,
                search_projection_count: None,
            },
        );
    }
}

pub use facets_runtime_foundation::DocumentJoinBundleInstallError;
pub use facets_runtime_foundation::DocumentJoinBundleInstallReport;
