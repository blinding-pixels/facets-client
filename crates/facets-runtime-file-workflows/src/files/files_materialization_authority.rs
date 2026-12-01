use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::FileAuthorityContext;
pub use facets_runtime_foundation::FilesAuthorityError;
use facets_store::{
    FileAuthorityState, FileRestoreState, NewFileAuthorityRecord, StoredFileAuthorityRecord,
    StoredFileManifestRow, StoredFileMetadata, StoredFileRestoreRecord,
};

#[derive(Clone, Copy)]
pub(super) enum FileMaterializationAuthorityMode {
    Ingest,
    Download,
}

use super::store::FilesStoreGuard;
use super::FilesRuntime;

pub(super) type FileAuthorityNow<'a> =
    &'a dyn Fn(&mut FilesStoreGuard<'_>, &FileAuthorityContext) -> Result<u64, FilesAuthorityError>;

pub(super) fn minted_in_this_hold(
    _: &mut FilesStoreGuard<'_>,
    context: &FileAuthorityContext,
) -> Result<u64, FilesAuthorityError> {
    Ok(context.grant().accepted_epoch)
}

impl FilesRuntime {
    pub(super) fn file_materialization_authority_hold(
        &self,
    ) -> Result<FilesStoreGuard<'_>, FilesAuthorityError> {
        self.store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })
    }

    pub(super) fn ensure_file_materialization_authority_in_store(
        &self,
        store: &mut FilesStoreGuard<'_>,
        file_id: &str,
        context: &FileAuthorityContext,
    ) -> Result<(), FilesAuthorityError> {
        let restore_record = store
            .load_file_restore_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_2, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        if restore_record.is_some() {
            return Err(FilesAuthorityError::RestorePendingRevalidation);
        }
        if store
            .load_file_authority_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_BINDING_3, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?
            .is_some_and(|record| {
                !authority_record_binding_matches_context(&record, context)
                    || record.accepted_epoch > context.grant().accepted_epoch
            })
        {
            return Err(FilesAuthorityError::InvalidFileAuthority);
        }
        Ok(())
    }

    pub(super) fn ensure_file_materialization_authority_for_revision(
        &self,
        file_id: &str,
        revision_id: &str,
        context: &FileAuthorityContext,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<(), FilesAuthorityError> {
        let mut store = self
            .store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        let restore = store
            .load_file_restore_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_2, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        let metadata = store
            .load_file_metadata(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_3, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        let manifest = store
            .load_file_manifest_row(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_4, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        let authority = store
            .load_file_authority_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_MATERIALIZATION_AUTHORITY_FOR_REVISION_5, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        ensure_existing_file_records_match_materialization(
            metadata.as_ref(),
            manifest.as_ref(),
            authority.as_ref(),
            restore.as_ref(),
            file_id,
            revision_id,
            context,
            FileMaterializationAuthorityMode::Ingest,
        )?;
        authority_now(&mut store, context).map(|_| ())
    }

    pub(super) fn file_download_materialization_authority_hold(
        &self,
    ) -> Result<FilesStoreGuard<'_>, FilesAuthorityError> {
        self.store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })
    }

    pub(super) fn ensure_file_download_materialization_authority(
        &self,
        file_id: &str,
        revision_id: &str,
        context: &FileAuthorityContext,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<(), FilesAuthorityError> {
        let mut store = self.file_download_materialization_authority_hold()?;
        self.ensure_file_download_materialization_authority_in_store(
            &mut store,
            file_id,
            revision_id,
            context,
            authority_now,
        )
    }

    pub(super) fn ensure_file_download_materialization_authority_in_store(
        &self,
        store: &mut FilesStoreGuard<'_>,
        file_id: &str,
        revision_id: &str,
        context: &FileAuthorityContext,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<(), FilesAuthorityError> {
        let restore_record = store
            .load_file_restore_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_2, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        let metadata = store
            .load_file_metadata(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_3, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        let manifest = store
            .load_file_manifest_row(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_4, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        let authority = store
            .load_file_authority_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_FILE_DOWNLOAD_MATERIALIZATION_AUTHORITY_5, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?;
        ensure_existing_file_records_match_materialization(
            metadata.as_ref(),
            manifest.as_ref(),
            authority.as_ref(),
            restore_record.as_ref(),
            file_id,
            revision_id,
            context,
            FileMaterializationAuthorityMode::Download,
        )?;
        authority_now(store, context).map(|_| ())
    }

    pub(crate) fn file_scope_id(
        &self,
        file_id: &str,
    ) -> Result<facets_sync::ScopeId, FilesAuthorityError> {
        self.store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILE_SCOPE_ID_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?
            .load_file_metadata(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILE_SCOPE_ID_2, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?
            .map(|metadata| metadata.scope_id)
            .ok_or(FilesAuthorityError::InvalidFileAuthority)
    }

    pub(super) fn file_preview_authority_state(
        &self,
        metadata: &StoredFileMetadata,
        context: &FileAuthorityContext,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<
        Option<FileAuthorityState>,
        crate::files::preview_policy::DiagnosedFilesPreviewPolicyError,
    > {
        let mut store = self
            .store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILE_PREVIEW_AUTHORITY_STATE_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); facets_store::StoreError::StoreUnavailable { cause: facets_store::StoreUnavailableCause::Direct, prior_cause: None } })?;
        let restore = store.load_file_restore_record(&metadata.file_id)?;
        if restore.is_some() {
            return Err(crate::FilesPreviewPolicyError::Unavailable(
                crate::RuntimeDiagnosticErrorClass::RESTORE_PENDING_REVALIDATION.into(),
            )
            .into());
        }
        let manifest = store.load_file_manifest_row(&metadata.file_id)?;
        let authority = store.load_file_authority_record(&metadata.file_id)?;
        if let Some(diagnostic_reason) = file_authority_mismatch_diagnostic(
            Some(metadata),
            manifest.as_ref(),
            authority.as_ref(),
            &metadata.file_id,
            &metadata.revision_id,
            context,
        ) {
            return Err(
                crate::files::preview_policy::DiagnosedFilesPreviewPolicyError::authority_mismatch(
                    diagnostic_reason,
                ),
            );
        }
        if let Err(error) = authority_now(&mut store, context) {
            return Err(crate::FilesPreviewPolicyError::Unavailable(error.gate_failure()).into());
        }
        Ok(authority.map(|record| record.authority_state))
    }

    pub(super) fn materialized_file_access_authority_hold(
        &self,
    ) -> Result<FilesStoreGuard<'_>, FilesAuthorityError> {
        self.store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })
    }

    pub(super) fn ensure_materialized_file_access_authority(
        &self,
        file_id: &str,
        context: &FileAuthorityContext,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<(), FilesAuthorityError> {
        let mut store = self.materialized_file_access_authority_hold()?;
        self.ensure_materialized_file_access_authority_in_store(
            &mut store,
            file_id,
            context,
            authority_now,
        )
    }

    pub(super) fn ensure_materialized_file_access_authority_in_store(
        &self,
        store: &mut FilesStoreGuard<'_>,
        file_id: &str,
        context: &FileAuthorityContext,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<(), FilesAuthorityError> {
        let metadata = store
            .load_file_metadata(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_2, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?
            .ok_or(FilesAuthorityError::InvalidFileAuthority)?;
        let record = store
            .load_file_authority_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_ENSURE_MATERIALIZED_FILE_ACCESS_AUTHORITY_3, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?
            .ok_or(FilesAuthorityError::InvalidFileAuthority)?;
        match record.authority_state {
            FileAuthorityState::Active => {}
            FileAuthorityState::WorkspaceGrantRevoked if context.is_closed_space_read_only() => {}
            FileAuthorityState::CleanupPending => {
                return Err(FilesAuthorityError::LocalStoreRequired(
                    LocalRuntimeState::Error,
                ));
            }
            FileAuthorityState::UnlockRequired => {
                return Err(FilesAuthorityError::LocalUnlockRequired);
            }
            FileAuthorityState::WorkspaceGrantRevoked => {
                return Err(FilesAuthorityError::SpaceGrantMismatch);
            }
            FileAuthorityState::MemberRevoked => return Err(FilesAuthorityError::MemberRevoked),
            FileAuthorityState::DeviceRevoked => return Err(FilesAuthorityError::DeviceRevoked),
            FileAuthorityState::ProviderUnavailable => {
                return Err(FilesAuthorityError::ProviderUnavailable);
            }
            FileAuthorityState::RestorePendingRevalidation => {
                return Err(FilesAuthorityError::RestorePendingRevalidation);
            }
        }
        if record.revision_id != metadata.revision_id
            || metadata.scope_id != record.scope_id
            || metadata.scope_id != context.grant().scope_id
            || record.scope_id != context.grant().scope_id
            || record.stream_id != context.grant().stream_id
            || record.space_id != context.grant().space_id
            || record.vault_id != context.binding().vault_id
            || record.account_subject != context.binding().account_id
            || record.device_binding_id != context.device_binding_id()
        {
            return Err(FilesAuthorityError::InvalidFileAuthority);
        }
        authority_now(store, context).map(|_| ())
    }
    pub(super) fn persist_file_authority_context(
        &self,
        file_id: &str,
        revision_id: &str,
        context: &FileAuthorityContext,
        state: FileAuthorityState,
        cleanup_reason: Option<&str>,
        authority_now: FileAuthorityNow<'_>,
    ) -> Result<(), crate::FilesRuntimeError> {
        let mut store = self
            .store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_PERSIST_FILE_AUTHORITY_CONTEXT_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); facets_store::StoreError::StoreUnavailable { cause: facets_store::StoreUnavailableCause::Direct, prior_cause: None } })?;
        let metadata = store
            .load_file_metadata(file_id)?
            .ok_or(FilesAuthorityError::InvalidFileAuthority)?;
        if metadata.revision_id != revision_id || metadata.scope_id != context.grant().scope_id {
            return Err(FilesAuthorityError::InvalidFileAuthority.into());
        }
        if let Some(manifest) = store.load_file_manifest_row(file_id)? {
            if manifest.revision_id != revision_id
                || manifest.space_id != context.grant().space_id
                || manifest.scope_id != context.grant().scope_id
            {
                return Err(FilesAuthorityError::InvalidFileAuthority.into());
            }
        }
        let existing = store.load_file_authority_record(file_id)?;
        if existing.as_ref().is_some_and(|record| {
            record.revision_id != revision_id
                || !authority_record_binding_matches_context(record, context)
        }) {
            return Err(FilesAuthorityError::InvalidFileAuthority.into());
        }
        let current_epoch = authority_now(&mut store, context)?;
        let next = NewFileAuthorityRecord {
            file_id: file_id.to_string(),
            revision_id: revision_id.to_string(),
            vault_id: context.binding().vault_id.clone(),
            account_subject: context.binding().account_id.clone(),
            device_binding_id: context.device_binding_id().to_string(),
            space_id: context.grant().space_id.clone(),
            scope_id: context.grant().scope_id.clone(),
            stream_id: context.grant().stream_id.clone(),
            accepted_epoch: current_epoch,
            authority_state: state,
            cleanup_reason: cleanup_reason.map(str::to_string),
        };
        match existing {
            Some(existing) => store
                .update_file_authority_record_if_current(
                    next,
                    existing.authority_state,
                    existing.updated_at_unix_ms,
                )?
                .ok_or(FilesAuthorityError::InvalidFileAuthority)
                .map(|_| ())
                .map_err(crate::FilesRuntimeError::from),
            None => store
                .upsert_file_authority_record(next)
                .map(|_| ())
                .map_err(crate::FilesRuntimeError::from),
        }
    }

    pub(crate) fn load_file_authority_record(
        &self,
        file_id: &str,
    ) -> Result<Option<StoredFileAuthorityRecord>, FilesAuthorityError> {
        self.store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILES_RUNTIME_LOAD_FILE_AUTHORITY_RECORD_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })?
            .load_file_authority_record(file_id)
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_FILES_RUNTIME_LOAD_FILE_AUTHORITY_RECORD_2, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); FilesAuthorityError::LocalStoreRequired(LocalRuntimeState::Error) })
    }

    pub(crate) fn clear_file_restore_pending_revalidation(
        &self,
        file_id: &str,
    ) -> Result<(), crate::FilesRuntimeError> {
        self.store
            .files_store_handle_lock()
            .map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,crate::RuntimeDiagnosticErrorClass::FILES_AUTHORITY_CLEAR_FILE_RESTORE_PENDING_REVALIDATION_1, { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }); facets_store::StoreError::StoreUnavailable { cause: facets_store::StoreUnavailableCause::Direct, prior_cause: None } })?
            .delete_file_restore_record(file_id)
            .map_err(crate::FilesRuntimeError::from)
    }
}

pub(super) fn restore_record_matches_context(
    record: &StoredFileRestoreRecord,
    context: &FileAuthorityContext,
) -> bool {
    record.vault_id == context.binding().vault_id
        && record.account_subject == context.binding().account_id
        && record.device_binding_id == context.device_binding_id()
        && record.space_id == context.grant().space_id
        && record.scope_id == context.grant().scope_id
        && record.stream_id == context.grant().stream_id
        && record.accepted_epoch == context.grant().accepted_epoch
}

pub(super) fn authority_record_binding_matches_context(
    record: &StoredFileAuthorityRecord,
    context: &FileAuthorityContext,
) -> bool {
    record.vault_id == context.binding().vault_id
        && record.account_subject == context.binding().account_id
        && record.device_binding_id == context.device_binding_id()
        && record.space_id == context.grant().space_id
        && record.scope_id == context.grant().scope_id
        && record.stream_id == context.grant().stream_id
}

pub(super) fn ensure_existing_file_records_match_materialization(
    metadata: Option<&StoredFileMetadata>,
    manifest: Option<&StoredFileManifestRow>,
    authority: Option<&StoredFileAuthorityRecord>,
    restore: Option<&StoredFileRestoreRecord>,
    file_id: &str,
    revision_id: &str,
    context: &FileAuthorityContext,
    mode: FileMaterializationAuthorityMode,
) -> Result<(), FilesAuthorityError> {
    if let Some(restore) = restore {
        let valid_download_revalidation =
            matches!(mode, FileMaterializationAuthorityMode::Download)
                && restore.restore_state == FileRestoreState::PendingRevalidation
                && restore.file_id == file_id
                && restore.revision_id == revision_id
                && restore_record_matches_context(restore, context);
        if !valid_download_revalidation {
            return Err(FilesAuthorityError::RestorePendingRevalidation);
        }
    }
    if metadata.is_some_and(|metadata| {
        metadata.file_id != file_id
            || metadata.revision_id != revision_id
            || metadata.scope_id != context.grant().scope_id
    }) || manifest.is_some_and(|manifest| {
        manifest.file_id != file_id
            || manifest.revision_id != revision_id
            || manifest.scope_id != context.grant().scope_id
            || manifest.space_id != context.grant().space_id
    }) || authority.is_some_and(|authority| {
        authority.file_id != file_id
            || authority.revision_id != revision_id
            || !authority_record_binding_matches_context(authority, context)
    }) {
        return Err(FilesAuthorityError::InvalidFileAuthority);
    }
    Ok(())
}

fn file_authority_mismatch_diagnostic(
    metadata: Option<&StoredFileMetadata>,
    manifest: Option<&StoredFileManifestRow>,
    authority: Option<&StoredFileAuthorityRecord>,
    file_id: &str,
    revision_id: &str,
    context: &FileAuthorityContext,
) -> Option<crate::RuntimeDiagnosticErrorClass> {
    if metadata.is_some_and(|metadata| metadata.revision_id != revision_id)
        || manifest.is_some_and(|manifest| manifest.revision_id != revision_id)
        || authority.is_some_and(|authority| authority.revision_id != revision_id)
    {
        return Some(crate::RuntimeDiagnosticErrorClass::FILE_AUTHORITY_REVISION_MISMATCH);
    }
    if metadata.is_some_and(|metadata| {
        metadata.file_id != file_id || metadata.scope_id != context.grant().scope_id
    }) || manifest.is_some_and(|manifest| {
        manifest.file_id != file_id
            || manifest.scope_id != context.grant().scope_id
            || manifest.space_id != context.grant().space_id
    }) || authority.is_some_and(|authority| {
        authority.file_id != file_id
            || authority.scope_id != context.grant().scope_id
            || authority.stream_id != context.grant().stream_id
            || authority.space_id != context.grant().space_id
            || authority.vault_id != context.binding().vault_id
    }) {
        return Some(crate::RuntimeDiagnosticErrorClass::FILE_AUTHORITY_ROUTING_MISMATCH);
    }
    if authority.is_some_and(|authority| authority.account_subject != context.binding().account_id)
    {
        return Some(crate::RuntimeDiagnosticErrorClass::FILE_AUTHORITY_ACCOUNT_MISMATCH);
    }
    if authority.is_some_and(|authority| authority.device_binding_id != context.device_binding_id())
    {
        return Some(crate::RuntimeDiagnosticErrorClass::FILE_AUTHORITY_DEVICE_MISMATCH);
    }
    None
}
