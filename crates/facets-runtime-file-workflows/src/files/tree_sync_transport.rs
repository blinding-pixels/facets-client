use crate::files::{FilesRuntimeHost, RuntimeFiles};
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_store::{
    FileTreeAdmissionStatus, FileTreeNodeKind, FileTreeOperationReseal,
    FileTreeOperationSyncPublishCancellation, NewFileTreeBaselineAdoption, NewFileTreeNode,
    NewFileTreeOperation, NewFileTreeSnapshot, NewOpaqueUpdate, StoreError,
};
use facets_sync::{AcceptedFilesTreeEnvelope, FilesTreeEnvelopeKind, ReplayAppendOutcome};

use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{FilesRuntimeError, RuntimeStoreAccessError};
use facets_runtime_foundation::runtime_foundation::sync_cycle_contracts::{
    ClaimedOutboxEpochReauthorContext, FileTreeOperationEpochResign,
};

use super::tree_manifest_projection::FileTreeOperationAuthorVerdict;
use super::{
    tree::{file_tree_root_node_id, file_tree_trash_node_id},
    tree_baseline_content::{
        decode_file_tree_join_state, encode_confirmed_file_tree_state,
        stored_file_tree_operation_for_projection,
    },
    tree_manifest_projection::validate_file_tree_operation_metadata,
    tree_operation_wire_record::FileTreeOperationWireRecord,
};

const FILE_TREE_OPERATION_ENVELOPE_SCHEMA_VERSION: u64 = 4;
pub(super) use facets_store::FILE_TREE_OPERATION_ORIGIN;
const FILES_TREE_OPERATION_DIAGNOSTIC_STAGE: crate::RuntimeDiagnosticStage =
    crate::RuntimeDiagnosticStage::FILES_TREE_OPERATION_BOUND;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FilesTreeOperationRejection {
    EnvelopeKindInvalid,
    PayloadMalformed,
    SchemaVersionUnsupported,
    AuthorBindingMismatch,
    AuthorSignatureMissing,
    AuthorSignatureInvalid,
    AuthorDeviceUnknown,
    OperationIdOutsideAuthorNamespace,
    EpochBindingMismatch,
    MetadataInvalid,
    IntegrityInvalid,
    PermanentDeleteUnauthorized,
    CreateNotUploaderAuthored,
    AuthorNotActiveAtGeneration,
    PublishUnauthorized,
    BaselineNodeWithoutCreatingOperation,
}

impl From<facets_sync::LengthPrefixedFieldError> for FilesTreeOperationRejection {
    fn from(_: facets_sync::LengthPrefixedFieldError) -> Self {
        Self::PayloadMalformed
    }
}

impl FilesTreeOperationRejection {
    pub(crate) fn error_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::EnvelopeKindInvalid => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_ENVELOPE_KIND_INVALID,
            Self::PayloadMalformed => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_PAYLOAD_MALFORMED,
            Self::SchemaVersionUnsupported => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_SCHEMA_VERSION_UNSUPPORTED
            }
            Self::AuthorBindingMismatch => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_BINDING_MISMATCH
            }
            Self::AuthorSignatureMissing => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_SIGNATURE_MISSING
            }
            Self::AuthorSignatureInvalid => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_SIGNATURE_INVALID
            }
            Self::AuthorDeviceUnknown => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_DEVICE_UNKNOWN,
            Self::OperationIdOutsideAuthorNamespace => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_ID_OUTSIDE_AUTHOR_NAMESPACE
            }
            Self::EpochBindingMismatch => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_EPOCH_BINDING_MISMATCH,
            Self::MetadataInvalid => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_METADATA_INVALID,
            Self::IntegrityInvalid => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_INTEGRITY_INVALID,
            Self::PermanentDeleteUnauthorized => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_PERMANENT_DELETE_UNAUTHORIZED
            }
            Self::CreateNotUploaderAuthored => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_CREATE_NOT_UPLOADER_AUTHORED
            }
            Self::AuthorNotActiveAtGeneration => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_AUTHOR_NOT_ACTIVE_AT_GENERATION
            }
            Self::PublishUnauthorized => crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_OPERATION_PUBLISH_UNAUTHORIZED,
            Self::BaselineNodeWithoutCreatingOperation => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_FILES_TREE_BASELINE_NODE_WITHOUT_CREATING_OPERATION
            }
        }
    }
}

pub(super) enum FilesBaselineAdoptionError {
    Store(StoreError),
    Refused(FilesTreeOperationRejection),
}

struct FilesBaselineJoinTarget<'a> {
    space_id: &'a facets_sync::SpaceId,
    scope_id: &'a facets_sync::ScopeId,
    stream_id: &'a str,
    author_device_id: &'a str,
    epoch: u64,
}

impl From<StoreError> for FilesBaselineAdoptionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

fn author_rejection(
    verdict: FileTreeOperationAuthorVerdict,
) -> Option<FilesTreeOperationRejection> {
    match verdict {
        FileTreeOperationAuthorVerdict::Authorized => None,
        FileTreeOperationAuthorVerdict::PermanentDeleteUnauthorized => {
            Some(FilesTreeOperationRejection::PermanentDeleteUnauthorized)
        }
        FileTreeOperationAuthorVerdict::CreateNotUploaderAuthored => {
            Some(FilesTreeOperationRejection::CreateNotUploaderAuthored)
        }
        FileTreeOperationAuthorVerdict::AuthorNotActiveAtGeneration => {
            Some(FilesTreeOperationRejection::AuthorNotActiveAtGeneration)
        }
        FileTreeOperationAuthorVerdict::PublishUnauthorized => {
            Some(FilesTreeOperationRejection::PublishUnauthorized)
        }
    }
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn resign_claimed_file_tree_operation_for_current_epoch(
        &self,
        claimed: &ClaimedOutboxEpochReauthorContext,
        grant: &SpaceSyncGrant,
        authority: Option<&facets_sync::SyncAuthorityState>,
    ) -> Result<Option<FileTreeOperationEpochResign>, StoreError> {
        let Some(logical_stream_id) = claimed.logical_stream_id.as_deref() else {
            return Ok(None);
        };
        if logical_stream_id != facets_sync::files_tree_stream_id(&grant.space_id) {
            return Ok(None);
        }
        if claimed.scope_id != grant.scope_id
            || claimed.envelope_kind != facets_crypto::EnvelopeKind::Update
            || claimed.published_relay_sequence.is_some()
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        if claimed.carrier_epoch == grant.accepted_epoch {
            return Ok(None);
        }
        if claimed.carrier_epoch > grant.accepted_epoch {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        let publish_denied = match authority {
            Some(authority)
                if authority.scope_id == grant.scope_id
                    && authority.stream_id == grant.stream_id
                    && authority.accepted_epoch == grant.accepted_epoch =>
            {
                let Some(can_publish) =
                    facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_sync_publish_access(
                        authority,
                        &grant.participant_id,
                        &grant.device_id,
                    )
                else {
                    return Ok(None);
                };
                !can_publish
            }
            Some(_) => return Ok(None),
            None => false,
        };
        let local_update_sequence =
            claimed
                .local_update_sequence
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?;
        let update = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let after_sequence = local_update_sequence
                .checked_sub(1)
                .filter(|value| *value > 0);
            store
                .replay_updates(
                    &claimed.scope_id,
                    logical_stream_id,
                    after_sequence,
                    Some(1),
                )?
                .into_iter()
                .next()
                .filter(|update| update.sequence == local_update_sequence)
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?
        };
        if update.origin_id.as_deref() != Some(FILE_TREE_OPERATION_ORIGIN) {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        let author_device_id = match claimed.author_device_id.as_deref() {
            Some(author_device_id) => author_device_id,
            None if claimed.pending_payload_present => grant.device_id.as_str(),
            None => {
                return Err(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })
            }
        };
        let (operation_id, rebound_author_signature, rebound_update_bytes) =
            rebind_file_tree_operation_payload_authority_generation(
                &self.files.store,
                &update.update_bytes,
                claimed.carrier_epoch,
                grant.accepted_epoch,
                author_device_id,
                |payload| {
                    self.author_sign_local_file_tree_operation(
                        &new_file_tree_operation_from_envelope(
                            &grant.space_id,
                            logical_stream_id,
                            payload,
                        ),
                        grant,
                    )
                    .map_err(|error| {
                        super::delegation::report_files_failure(
                            self,
                            crate::RuntimeDiagnosticStage::FILE_TREE_OPERATION_AUTHOR_SIGNATURE,
                            ({ self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::FILE_TREE_OPERATION_AUTHOR_SIGNATURE, &error); error.diagnostic_class() }).into(),
                        );
                        StoreError::InvalidAuthorityState {
                            cause: facets_store::StoreSyncAuthorityCause::Direct,
                        }
                    })
                },
            ).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })?;
        let permanent_delete_denied = self.rebound_permanent_delete_denied(
            &claimed.scope_id,
            &grant.space_id,
            logical_stream_id,
            &operation_id,
            grant.accepted_epoch,
        )?;
        if publish_denied || permanent_delete_denied {
            let cancelled = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .cancel_claimed_file_tree_operation_sync_publish(
                    FileTreeOperationSyncPublishCancellation {
                        outbox_id: claimed.outbox_id,
                        claim_owner_id: self.host.files_outbox_claim_owner_id(),
                        scope_id: claimed.scope_id.clone(),
                        space_id: grant.space_id.clone(),
                        stream_id: logical_stream_id.to_string(),
                        operation_id,
                        local_update_sequence,
                        expected_authority_generation: claimed.carrier_epoch,
                        decided_at_epoch: grant.accepted_epoch,
                        expected_update_bytes: update.update_bytes,
                    },
                )?;
            return Ok(
                matches!(cancelled, facets_store::FileTreeCommit::Committed(true))
                    .then_some(FileTreeOperationEpochResign::Cancelled),
            );
        }
        Ok(Some(FileTreeOperationEpochResign::Resigned(
            FileTreeOperationReseal {
                space_id: grant.space_id.clone(),
                operation_id,
                expected_update_bytes: update.update_bytes,
                rebound_update_bytes,
                rebound_author_signature,
            },
        )))
    }

    fn rebound_permanent_delete_denied(
        &self,
        scope_id: &facets_sync::ScopeId,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
        operation_id: &str,
        rebound_epoch: u64,
    ) -> Result<bool, StoreError> {
        let mut store = self.files.store.files_store_handle_lock()?;
        let Some(operation) = store
            .list_file_tree_operations(space_id, stream_id)?
            .into_iter()
            .find(|operation| operation.operation_id == operation_id)
            .filter(super::tree_manifest_projection::file_tree_operation_is_permanent_delete)
        else {
            return Ok(false);
        };
        let authority = store
            .load_sync_authority_state(scope_id, stream_id)?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        Ok(
            !super::tree_manifest_projection::permanent_delete_authorized_at_epoch(
                &authority,
                &operation,
                rebound_epoch,
            ),
        )
    }

    pub(super) fn ensure_file_tree_sync_stream_ready(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), FilesRuntimeError> {
        let stream_id = facets_sync::files_tree_stream_id(space_id);
        if self
            .host
            .persisted_active_space_grant_for_stream(space_id, &stream_id)
            .map_err(FilesRuntimeError::from)?
            .is_none()
        {
            self.host
                .enroll_derived_sync_stream(space_id, &stream_id)
                .map_err(FilesRuntimeError::from)?;
        }
        Ok(())
    }

    pub(super) fn prepare_file_tree_operation_publish(
        &self,
        operation: &mut NewFileTreeOperation,
    ) -> Result<facets_runtime_foundation::runtime_foundation::mls_local_publication_vocabulary::PreparedLocalOpaquePublish, FilesRuntimeError>
{
        let Some(grant) = self
            .host
            .persisted_active_space_grant_for_stream(&operation.space_id, &operation.stream_id)
            .map_err(FilesRuntimeError::from)?
        else {
            let refusal = crate::FilesAuthorityError::FilesStreamGrantRequired;
            super::delegation::report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_TREE_PUBLICATION,
                refusal.gate_failure(),
            );
            return Err(refusal.into());
        };
        operation.author_signature = Some(
            self.author_sign_local_file_tree_operation(operation, &grant)
                .map_err(FilesRuntimeError::from)?,
        );
        let update_bytes = self.files.encode_file_tree_operation_payload(operation)?;
        self.host
            .prepare_publish_authorized_local_opaque_update(NewOpaqueUpdate {
                scope_id: grant.scope_id.clone(),
                stream_id: operation.stream_id.clone(),
                expected_after_sequence: None,
                update_bytes,
                origin_id: Some(FILE_TREE_OPERATION_ORIGIN.to_string()),
            })
            .map_err(FilesRuntimeError::from)
    }

    pub(super) fn author_sign_local_file_tree_operation(
        &self,
        operation: &NewFileTreeOperation,
        grant: &SpaceSyncGrant,
    ) -> Result<Vec<u8>, RuntimeStoreAccessError> {
        if operation.actor_id != grant.device_id {
            return Err(RuntimeStoreAccessError::from(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ));
        }
        let state = self.authority.state();
        let (binding, device_binding_id) =
            self.host
                .space_grant_authority_context()
                .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: reason.into(),
                })?;
        let (_, signer) = self.host.load_local_device_authority_signer(
            &binding.account_id,
            &device_binding_id,
            &grant.scope_id,
            self.authority.state(),
        )?;
        facets_crypto::sign_openmls_device_authority(
            &signer,
            &super::tree_operation_author_signature::file_tree_operation_author_signing_message(
                operation,
            ),
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::FILES_TREE_OPERATION_BOUND,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::DeviceSigningKeyUnavailable,
            }
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum ReceivedFileSearchRefresh {
    Unchanged,
    File(String),
}

pub(super) struct AppliedFilesTreeEnvelope {
    outcome: ReplayAppendOutcome,
    search_refresh: ReceivedFileSearchRefresh,
    rejection_diagnostic: Option<(
        crate::RuntimeDiagnosticStage,
        crate::RuntimeDiagnosticErrorClass,
    )>,
}

impl AppliedFilesTreeEnvelope {
    fn rejected(
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            outcome: ReplayAppendOutcome::Rejected,
            search_refresh: ReceivedFileSearchRefresh::Unchanged,
            rejection_diagnostic: Some((stage, error_class)),
        }
    }

    fn applied(outcome: ReplayAppendOutcome, search_refresh: ReceivedFileSearchRefresh) -> Self {
        let search_refresh = match outcome {
            ReplayAppendOutcome::Appended | ReplayAppendOutcome::CursorAdvanced => search_refresh,
            _ => ReceivedFileSearchRefresh::Unchanged,
        };
        Self {
            outcome,
            search_refresh,
            rejection_diagnostic: None,
        }
    }

    fn rejected_file_tree_operation(reason: FilesTreeOperationRejection) -> Self {
        Self::rejected(FILES_TREE_OPERATION_DIAGNOSTIC_STAGE, reason.error_class())
    }

    pub(super) fn into_parts(
        self,
    ) -> (
        ReplayAppendOutcome,
        ReceivedFileSearchRefresh,
        Option<(
            crate::RuntimeDiagnosticStage,
            crate::RuntimeDiagnosticErrorClass,
        )>,
    ) {
        (self.outcome, self.search_refresh, self.rejection_diagnostic)
    }
}

impl super::FilesRuntime {
    #[cfg(feature = "test-support")]
    pub fn test_support_encode_file_tree_operation_payload(
        &self,
        operation: &NewFileTreeOperation,
    ) -> Result<Vec<u8>, StoreError> {
        self.encode_file_tree_operation_payload(operation)
    }

    pub(crate) fn encode_file_tree_operation_payload(
        &self,
        operation: &NewFileTreeOperation,
    ) -> Result<Vec<u8>, StoreError> {
        encode_file_tree_operation_payload_value(
            operation,
            self.content_key_carried_with(operation)?,
        )
        .inspect_err(|error| {
            self.store.diagnostics().record_store_error_causes(
                facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error,
            );
        })
    }

    fn content_key_carried_with(
        &self,
        operation: &NewFileTreeOperation,
    ) -> Result<Option<facets_crypto::FileContentKey>, StoreError> {
        if operation.admission_status != FileTreeAdmissionStatus::Local {
            return Ok(None);
        }
        let Some(entry) = super::tree_manifest_projection::file_tree_operation_key_commitment(
            operation,
            &self.store,
        ) else {
            return Ok(None);
        };
        if operation.operation_id
            != super::tree::file_create_operation_id(
                &operation.space_id,
                &entry.file_id,
                &operation.actor_id,
            )
        {
            return Ok(None);
        }
        self.store
            .files_store_handle_lock()?
            .load_file_content_key(&entry.file_id, &entry.revision_id)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn file_tree_transport_state_for_test(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<(bool, Option<u64>), StoreError> {
        let mut store = self.store.files_store_handle_lock()?;
        let authority_exists = store
            .load_sync_authority_state(&facets_sync::ScopeId::for_space(space_id), stream_id)?
            .is_some();
        let head_sequence =
            store.head_sequence(&facets_sync::ScopeId::for_space(space_id), stream_id)?;
        Ok((authority_exists, head_sequence))
    }

    pub(super) fn apply_received_openmls_files_tree_envelope<H: FilesRuntimeHost + ?Sized>(
        &self,
        host: &H,
        public_data: &facets_sync::RelaySignedHeader,
        relay_sequence: u64,
        processed: ProcessedOpenMlsSyncApplication,
    ) -> Result<AppliedFilesTreeEnvelope, StoreError> {
        let payload = processed.payload();
        let Some(space_id) = payload
            .stream_id
            .strip_prefix(facets_sync::FILES_TREE_STREAM_PREFIX)
            .map(str::to_string)
        else {
            return Ok(AppliedFilesTreeEnvelope::rejected(
                crate::RuntimeDiagnosticStage::FILES_TREE_ADMISSION,
                crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_REJECTED,
            ));
        };
        let authority = {
            let mut store = self.store.files_store_handle_lock()?;
            if store.is_deleted_surface_stream(&payload.scope_id, &payload.stream_id)? {
                return Ok(AppliedFilesTreeEnvelope::rejected(
                    crate::RuntimeDiagnosticStage::FILES_TREE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_REJECTED,
                ));
            }
            let stored = store
                .load_sync_authority_state(&payload.scope_id, &payload.stream_id)?
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?;
            host.files_sync_authority_from_store(stored)
                .map_err(|error| { self.store.diagnostics().record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_FILES_TREE_SYNC_SNAPSHOT, { self.store.diagnostics().record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) }, false); StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct } })?
        };
        let Ok(accepted) = facets_authority_judge::admit_verified_files_tree_payload(
            &authority,
            public_data,
            relay_sequence,
            payload,
        ).inspect_err(|error| {
            self.store.record_failure(
                crate::RuntimeDiagnosticStage::FILES_TREE_ADMISSION,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FILES_TREE_ADMISSION_PAYLOAD,
                crate::RuntimeDiagnosticErrorClass::sync_files_tree_admission_source_cause_diagnostic_class(error),
            );
        }) else {
            return Ok(
                AppliedFilesTreeEnvelope::rejected(
                    crate::RuntimeDiagnosticStage::FILES_TREE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::REPLAY_SINK_REJECTED,
                ),
            );
        };
        let logical_stream_id = payload.stream_id.clone();
        let logical_kind = payload.kind;
        let state = processed.into_received_application_state(
            relay_sequence,
            logical_stream_id,
            logical_kind,
        );

        match accepted.envelope_kind {
            FilesTreeEnvelopeKind::OperationV1 => {
                let (operation, content_key) = match decode_accepted_file_tree_operation(
                    self.store.diagnostics(),
                    &accepted,
                ) {
                    Ok(decoded) => decoded,
                    Err(reason) => {
                        return Ok(AppliedFilesTreeEnvelope::rejected_file_tree_operation(
                            reason,
                        ));
                    }
                };
                let Ok(content_key) = received_content_key(&operation, content_key, &self.store)
                else {
                    return Ok(AppliedFilesTreeEnvelope::rejected_file_tree_operation(
                        FilesTreeOperationRejection::IntegrityInvalid,
                    ));
                };
                if !super::tree_manifest_projection::file_tree_operation_integrity_holds(
                    &operation.space_id,
                    &operation,
                ) {
                    return Ok(AppliedFilesTreeEnvelope::rejected_file_tree_operation(
                        FilesTreeOperationRejection::IntegrityInvalid,
                    ));
                }
                if let Some(rejection) =
                    self.file_tree_operation_author_rejection(&operation, &accepted.scope_id)?
                {
                    return Ok(AppliedFilesTreeEnvelope::rejected_file_tree_operation(
                        rejection,
                    ));
                }
                let target_file_id =
                    super::tree_manifest_projection::file_tree_operation_target_file_id(
                        &operation,
                        &self.store,
                    );
                let outcome = self
                    .store
                    .files_store_handle_lock()?
                    .commit_received_mls_file_tree_operation(state, operation, content_key)?;
                let outcome =
                    facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::received_mls_application_outcome_to_replay(
                        outcome,
                    )?;
                if matches!(
                    outcome,
                    ReplayAppendOutcome::Appended | ReplayAppendOutcome::CursorAdvanced
                ) {
                    self.repair_file_tree_projection_after_replay(
                        &accepted.scope_id,
                        &facets_sync::SpaceId::from(space_id.as_str()),
                        &accepted.stream_id,
                        &accepted.admission.author_device_id,
                    )
                    .map_err(|error| { self.store.diagnostics().record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_FILES_TREE_REPAIR_PROJECTION, match &error { facets_runtime_foundation::FilesRuntimeError::Store(error) => { self.store.diagnostics().record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, error => error.diagnostic_class() }, false); StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct } })?;
                }
                Ok(AppliedFilesTreeEnvelope::applied(
                    outcome,
                    target_file_id.map_or(
                        ReceivedFileSearchRefresh::Unchanged,
                        ReceivedFileSearchRefresh::File,
                    ),
                ))
            }
        }
    }

    fn file_tree_operation_author_rejection(
        &self,
        operation: &NewFileTreeOperation,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<Option<FilesTreeOperationRejection>, StoreError> {
        let authority = self
            .store
            .files_store_handle_lock()?
            .load_sync_authority_state(scope_id, &operation.stream_id)?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        if let Some(rejection) =
            super::tree_operation_author_signature::file_tree_operation_author_signature_rejection(
                &self.store,
                &authority.authority,
                operation,
            )
        {
            return Ok(Some(rejection));
        }
        Ok(author_rejection(
            super::tree_manifest_projection::file_tree_operation_author_verdict(
                &authority.authority,
                &operation.space_id,
                &super::tree_baseline_content::stored_file_tree_operation_for_projection(operation),
            ),
        ))
    }

    pub(super) fn prepare_join_bundle_files_baseline_adoption(
        &self,
        settlement: facets_store::JoinBundleEntrySettlement,
        scope_id: &facets_sync::ScopeId,
        seal_epoch: u64,
        author_device_id: &str,
        content: &[u8],
    ) -> Result<NewFileTreeBaselineAdoption, FilesBaselineAdoptionError> {
        let stream_id = settlement.stream_id.clone();
        let space_id = settlement.space_id.clone();
        let join_state =
            decode_file_tree_join_state(self.store.diagnostics(), &space_id, &stream_id, content)
                .inspect_err(|error| {
                self.store.diagnostics().record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?;
        self.prepare_files_baseline_adoption_from_join_state(
            settlement,
            FilesBaselineJoinTarget {
                space_id: &space_id,
                scope_id,
                stream_id: &stream_id,
                author_device_id,
                epoch: seal_epoch,
            },
            join_state,
        )
    }

    fn prepare_files_baseline_adoption_from_join_state(
        &self,
        settlement: facets_store::JoinBundleEntrySettlement,
        target: FilesBaselineJoinTarget<'_>,
        join_state: super::tree_baseline_content::FileTreeJoinState,
    ) -> Result<NewFileTreeBaselineAdoption, FilesBaselineAdoptionError> {
        if join_state.operations.iter().any(|operation| {
            operation.authority_generation == 0 || operation.authority_generation > target.epoch
        }) {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            }
            .into());
        }
        let (existing, authority) = {
            let mut store = self.store.files_store_handle_lock()?;
            (
                store.list_file_tree_operations(target.space_id, target.stream_id)?,
                store
                    .load_sync_authority_state(target.scope_id, target.stream_id)?
                    .ok_or(StoreError::DocumentLaneAuthorityGap(
                        facets_store::DocumentLaneAuthorityGap::FilesTreeAuthorityMissing,
                    ))?
                    .authority,
            )
        };
        let operations = join_state.operations;
        for operation in &operations {
            if !super::tree_manifest_projection::file_tree_operation_integrity_holds(
                target.space_id,
                operation,
            ) {
                return Err(FilesBaselineAdoptionError::Refused(
                    FilesTreeOperationRejection::IntegrityInvalid,
                ));
            }
            if !super::tree::file_tree_operation_id_in_author_namespace(
                &operation.operation_id,
                &operation.actor_id,
            ) {
                return Err(FilesBaselineAdoptionError::Refused(
                    FilesTreeOperationRejection::OperationIdOutsideAuthorNamespace,
                ));
            }
            if let Some(rejection) =
                super::tree_operation_author_signature::file_tree_operation_author_signature_rejection(
                    &self.store,
                    &authority,
                    operation,
                )
            {
                return Err(FilesBaselineAdoptionError::Refused(rejection));
            }
            if let Some(rejection) = author_rejection(
                super::tree_manifest_projection::file_tree_baseline_operation_author_verdict(
                    &authority,
                    target.space_id,
                    &super::tree_baseline_content::stored_file_tree_operation_for_projection(
                        operation,
                    ),
                ),
            ) {
                return Err(FilesBaselineAdoptionError::Refused(rejection));
            }
        }
        if join_state
            .topology
            .iter()
            .flat_map(|topology| &topology.nodes)
            .any(|node| {
                !operations
                    .iter()
                    .any(|operation| operation.child_node_id == node.node_id.as_str())
            })
        {
            return Err(FilesBaselineAdoptionError::Refused(
                FilesTreeOperationRejection::BaselineNodeWithoutCreatingOperation,
            ));
        }
        let mut combined = existing.clone();
        for operation in &operations {
            if let Some(stored) = existing
                .iter()
                .find(|stored| stored.operation_id == operation.operation_id)
            {
                if !stored.matches(operation) {
                    return Err(StoreError::InvalidEnvelope {
                        cause: facets_store::StoreEnvelopeCause::Direct,
                    }
                    .into());
                }
                continue;
            }
            if existing.iter().any(|stored| {
                stored.relay_sequence == operation.relay_sequence
                    && stored.operation_id != operation.operation_id
            }) {
                return Err(StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                }
                .into());
            }
            combined.push(stored_file_tree_operation_for_projection(operation));
        }
        combined.sort_by(|left, right| {
            super::tree::file_tree_operation_fold_position(left)
                .cmp(&super::tree::file_tree_operation_fold_position(right))
        });

        let root_node_id = file_tree_root_node_id(target.space_id);
        let trash_node_id = file_tree_trash_node_id(target.space_id);
        let snapshot = join_state
            .topology
            .clone()
            .map(|topology| {
                Ok::<_, StoreError>(NewFileTreeSnapshot {
                    space_id: target.space_id.clone(),
                    stream_id: target.stream_id.to_string(),
                    relay_sequence: join_state.relay_sequence,
                    confirmed_state: encode_confirmed_file_tree_state(
                        join_state.relay_sequence,
                        topology,
                    )?,
                })
            })
            .transpose()?;
        let mut projection = self
            .prepare_file_tree_projection_adoption(
                target.space_id,
                target.stream_id,
                target.scope_id,
                target.author_device_id,
                &root_node_id,
                &trash_node_id,
                combined,
                join_state.topology,
            )
            .map_err(|error| { self.store.diagnostics().record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_FILES_JOIN_ADOPTION, match &error { facets_runtime_foundation::FilesRuntimeError::Store(error) => { self.store.diagnostics().record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::FILES_TREE_ADMISSION, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, error => error.diagnostic_class() }, false); StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct } })?;
        projection.projected_nodes.splice(
            0..0,
            [
                NewFileTreeNode {
                    space_id: target.space_id.clone(),
                    node_id: root_node_id,
                    parent_node_id: None,
                    node_kind: FileTreeNodeKind::SpaceRoot,
                    file_id: None,
                    legacy_folder_id: None,
                    display_name: "Space root".to_string(),
                    sibling_order_key: "00000000000000000000".to_string(),
                },
                NewFileTreeNode {
                    space_id: target.space_id.clone(),
                    node_id: trash_node_id,
                    parent_node_id: None,
                    node_kind: FileTreeNodeKind::Trash,
                    file_id: None,
                    legacy_folder_id: None,
                    display_name: "Trash".to_string(),
                    sibling_order_key: "trash".to_string(),
                },
            ],
        );
        let baseline_commitments = operations
            .iter()
            .filter_map(|operation| {
                super::tree_manifest_projection::file_tree_operation_key_commitment(
                    operation,
                    &self.store,
                )
            })
            .map(|entry| ((entry.file_id, entry.revision_id), entry.key_commitment))
            .collect::<std::collections::BTreeMap<_, _>>();
        let baseline_deleted_file_ids = projection
            .files_index
            .permanently_deleted
            .iter()
            .map(|deletion| deletion.file_id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        let mut content_keys = Vec::new();
        for ((file_id, revision_id), content_key) in join_state.content_keys {
            let coordinates = (file_id, revision_id);
            let Some(key_commitment) = baseline_commitments.get(&coordinates) else {
                return Err(StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                }
                .into());
            };
            if baseline_deleted_file_ids.contains(coordinates.0.as_str())
                || !super::file_content_key_carriage::content_key_matches_commitment(
                    &content_key,
                    target.space_id,
                    &coordinates.1,
                    key_commitment,
                )
            {
                return Err(FilesBaselineAdoptionError::Refused(
                    FilesTreeOperationRejection::IntegrityInvalid,
                ));
            }
            if projection.files_index.active.iter().any(|live| {
                live.manifest.file_id == coordinates.0 && live.manifest.revision_id == coordinates.1
            }) {
                content_keys.push(facets_store::NewFileContentKey {
                    file_id: coordinates.0,
                    space_id: target.space_id.clone(),
                    revision_id: coordinates.1,
                    content_key,
                });
            }
        }
        Ok(NewFileTreeBaselineAdoption {
            settlement,
            snapshot,
            join_relay_sequence: join_state.relay_sequence,
            operations,
            files_index: projection.files_index.active,
            content_keys,
            permanently_deleted_file_ids: projection
                .files_index
                .permanently_deleted
                .into_iter()
                .map(|deletion| deletion.file_id)
                .collect(),
            projected_nodes: projection.projected_nodes,
            file_node_mappings: projection.file_node_mappings,
            retained_node_ids: projection.retained_node_ids,
        })
    }

    fn repair_file_tree_projection_after_replay(
        &self,
        scope_id: &facets_sync::ScopeId,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
        actor_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        let root_node_id = self.ensure_file_tree_root_node(space_id)?;
        let trash_node_id = self.ensure_file_tree_trash_node(space_id)?;
        self.repair_file_tree_projection_from_operations(
            space_id,
            scope_id,
            stream_id,
            actor_id,
            &root_node_id,
            &trash_node_id,
        )
    }
}

fn encode_file_tree_operation_payload_value(
    operation: &NewFileTreeOperation,
    content_key: Option<facets_crypto::FileContentKey>,
) -> Result<Vec<u8>, StoreError> {
    encode_file_tree_operation_payload_body(
        &FileTreeOperationWireRecord::from_signed_operation(operation)?,
        content_key.as_ref(),
    )
}

fn encode_file_tree_operation_payload_body(
    record: &FileTreeOperationWireRecord,
    content_key: Option<&facets_crypto::FileContentKey>,
) -> Result<Vec<u8>, StoreError> {
    let mut writer = facets_sync::LengthPrefixedFieldWriter::new();
    writer.push_u64(FILE_TREE_OPERATION_ENVELOPE_SCHEMA_VERSION);
    record.write_file_tree_operation_wire_record(&mut writer);
    super::file_content_key_carriage::write_operation_content_key(&mut writer, content_key);
    facets_sync::encode_files_tree_payload(FilesTreeEnvelopeKind::OperationV1, &writer.into_bytes())
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::FilesOperationPayloadEncode(error),
        })
}

fn decode_file_tree_operation_payload_body(
    body: &[u8],
) -> Result<
    (
        FileTreeOperationWireRecord,
        Option<facets_crypto::FileContentKey>,
    ),
    FilesTreeOperationRejection,
> {
    let mut reader = facets_sync::LengthPrefixedFieldReader::new(body);
    if reader.read_u64()? != FILE_TREE_OPERATION_ENVELOPE_SCHEMA_VERSION {
        return Err(FilesTreeOperationRejection::SchemaVersionUnsupported);
    }
    let record = FileTreeOperationWireRecord::read_file_tree_operation_wire_record(&mut reader)?;
    let content_key = super::file_content_key_carriage::read_operation_content_key(&mut reader)?;
    reader.finish()?;
    Ok((record, content_key))
}

fn rebind_file_tree_operation_payload_authority_generation(
    diagnostics: &super::store::FilesStoreHandle,
    update_bytes: &[u8],
    expected_authority_generation: u64,
    rebound_authority_generation: u64,
    expected_actor_id: &str,
    rebound_author_signature: impl FnOnce(&FileTreeOperationWireRecord) -> Result<Vec<u8>, StoreError>,
) -> Result<(String, Vec<u8>, Vec<u8>), StoreError> {
    if expected_authority_generation == 0
        || rebound_authority_generation <= expected_authority_generation
        || expected_actor_id.trim().is_empty()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    let decoded = facets_sync::decode_files_tree_payload(update_bytes)
        .map_err(|error| {
            diagnostics.record_failure(
                crate::RuntimeDiagnosticStage::FILES_TREE_ADMISSION,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_FILES_TREE_REBIND_PAYLOAD,
                crate::RuntimeDiagnosticErrorClass::sync_files_tree_admission_source_cause_diagnostic_class(&error),
            );
            StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::FilesOperationRebindPayloadDecode(error) }
        })?;
    if decoded.envelope_kind != FilesTreeEnvelopeKind::OperationV1 {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }
    let (mut operation, content_key) = decode_file_tree_operation_payload_body(
        &decoded.opaque_payload_bytes,
    )
    .map_err(|rejection| match rejection {
        FilesTreeOperationRejection::SchemaVersionUnsupported => {
            StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            }
        }
        _ => StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        },
    })?;
    if operation.authority_generation != expected_authority_generation
        || operation.actor_id != expected_actor_id
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    operation.authority_generation = rebound_authority_generation;
    let signature = rebound_author_signature(&operation)?;
    if signature.is_empty() {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    operation.author_signature = signature.clone();
    let operation_id = operation.operation_id.clone();
    Ok((
        operation_id,
        signature,
        encode_file_tree_operation_payload_body(&operation, content_key.as_ref())?,
    ))
}

fn new_file_tree_operation_from_envelope(
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    payload: &FileTreeOperationWireRecord,
) -> NewFileTreeOperation {
    NewFileTreeOperation {
        space_id: space_id.clone(),
        stream_id: stream_id.to_string(),
        operation_id: payload.operation_id.clone(),
        actor_id: payload.actor_id.clone(),
        local_order: None,
        relay_sequence: None,
        authority_generation: payload.authority_generation,
        admission_status: FileTreeAdmissionStatus::Local,
        parent_node_id: payload.parent_node_id.clone(),
        child_node_id: payload.child_node_id.clone(),
        metadata_kind: payload.metadata_kind,
        metadata_display_name: payload.metadata_display_name.clone(),
        metadata_sibling_order_key: payload.metadata_sibling_order_key.clone(),
        metadata_bytes: payload.metadata_bytes.clone(),
        author_signature: None,
        envelope_sequence: None,
    }
}

fn received_content_key(
    operation: &NewFileTreeOperation,
    content_key: Option<facets_crypto::FileContentKey>,
    diagnostics: &super::store::FilesStoreHandle,
) -> Result<Option<facets_store::NewFileContentKey>, FilesTreeOperationRejection> {
    let Some(content_key) = content_key else {
        return Ok(None);
    };
    let entry =
        super::tree_manifest_projection::file_tree_operation_key_commitment(operation, diagnostics)
            .ok_or(FilesTreeOperationRejection::IntegrityInvalid)?;
    if operation.operation_id
        != super::tree::file_create_operation_id(
            &operation.space_id,
            &entry.file_id,
            &operation.actor_id,
        )
        || !super::file_content_key_carriage::content_key_matches_commitment(
            &content_key,
            &operation.space_id,
            &entry.revision_id,
            &entry.key_commitment,
        )
    {
        return Err(FilesTreeOperationRejection::IntegrityInvalid);
    }
    Ok(Some(facets_store::NewFileContentKey {
        file_id: entry.file_id,
        space_id: operation.space_id.clone(),
        revision_id: entry.revision_id,
        content_key,
    }))
}

fn decode_accepted_file_tree_operation(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    accepted: &AcceptedFilesTreeEnvelope,
) -> Result<
    (NewFileTreeOperation, Option<facets_crypto::FileContentKey>),
    FilesTreeOperationRejection,
> {
    if accepted.envelope_kind != FilesTreeEnvelopeKind::OperationV1 {
        return Err(FilesTreeOperationRejection::EnvelopeKindInvalid);
    }
    let (payload, content_key) =
        decode_file_tree_operation_payload_body(&accepted.opaque_payload_bytes)?;
    if payload.actor_id != accepted.admission.author_device_id {
        return Err(FilesTreeOperationRejection::AuthorBindingMismatch);
    }
    if !super::tree::file_tree_operation_id_in_author_namespace(
        &payload.operation_id,
        &payload.actor_id,
    ) {
        return Err(FilesTreeOperationRejection::OperationIdOutsideAuthorNamespace);
    }
    if payload.authority_generation != accepted.epoch {
        return Err(FilesTreeOperationRejection::EpochBindingMismatch);
    }
    let operation = NewFileTreeOperation {
        space_id: accepted.space_id.clone(),
        stream_id: accepted.stream_id.clone(),
        operation_id: payload.operation_id,
        actor_id: payload.actor_id,
        local_order: None,
        relay_sequence: Some(accepted.relay_sequence),
        authority_generation: payload.authority_generation,
        admission_status: FileTreeAdmissionStatus::Received,
        parent_node_id: payload.parent_node_id,
        child_node_id: payload.child_node_id,
        metadata_kind: payload.metadata_kind,
        metadata_display_name: payload.metadata_display_name,
        metadata_sibling_order_key: payload.metadata_sibling_order_key,
        metadata_bytes: payload.metadata_bytes,
        author_signature: Some(payload.author_signature),
        envelope_sequence: None,
    };
    validate_file_tree_operation_metadata(
        diagnostics,
        operation.metadata_kind,
        &operation.metadata_display_name,
        &operation.metadata_sibling_order_key,
        &operation.metadata_bytes,
    )
    .map_err(|_| FilesTreeOperationRejection::MetadataInvalid)?;
    Ok((operation, content_key))
}
