use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use facets_crypto::{
    create_openmls_application_message_with_persisted_state, issue_mls_sync_application_payload,
    EnvelopeHeadAttestation, EnvelopeKind, MlsSyncApplicationPayloadIssueRequest,
};
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProcessedOpenMlsSyncApplication;
use facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::ProjectionReceiveOutcome;
use facets_store::ShellMutationRequest;
use facets_store::{
    canonical_frontier_metadata_v1, compute_authority_frontier_id_v1, NewFileFolderNode,
    NewHostProjectStructureRecord, NewHostSpaceStructureRecord, NewOpaqueUpdate,
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceGrantRecord,
    NewSpaceMemberAuthorityRecord, NewSurfaceBinding, NewSyncAuthorityState, NewSyncKeyingEpoch,
    NewSyncOutboxItem, SpaceAuthorityState, SpaceDeviceState, SpaceGrantState,
    SpaceMembershipState, SpaceRole, StoreError, StoredHostProjectStructureRecord,
    StoredHostSpaceStructureRecord, StoredShellMutationLedgerEntry, StoredSurfaceBinding,
    SyncDeviceAuthority, SyncDeviceState, SyncMemberState, SyncParticipantAuthority,
    SyncParticipantPublishAuthority, SyncStreamAuthorityState,
};
use facets_sync::{ReplayOpaqueUpdate, ScopeId, SpaceId, SyncEnvelope};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{
    runtime_foundation::host_mutations::parse_host_mutation_envelope,
    runtime_foundation::host_mutations::record_applied_host_mutation_with_payload,
    runtime_foundation::runtime_control_contracts::RuntimeControlEnvelopePayload,
    runtime_foundation::spaces_read_model_query_vocabulary::STRUCTURE_AUTHORITY_EVENT_ID_PREFIX,
    runtime_foundation::spaces_read_model_query_vocabulary::STRUCTURE_CHILD_ID_PREFIX,
    runtime_foundation::spaces_read_model_query_vocabulary::STRUCTURE_SCOPE_ID_PREFIX,
    RuntimeStoreAccessError,
};
use facets_sync::SPACE_AUTHORITY_STREAM_ID;

const DEFAULT_SPACE_COLOR_TONE: &str = "primary";
const STRUCTURE_PROJECT_UPDATE_SCHEMA_V1: &str = "facets.space-project-structure.v1";

const STRUCTURE_PROJECT_UPDATE_ORIGIN: &str = "host-project-structure";
const CREATE_SPACE_MUTATION_KIND: &str = "spaces.create-space";
const CREATE_PROJECT_MUTATION_KIND: &str = "spaces.create-project";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReorderSpaceProjectsRequest {
    pub space_id: facets_sync::SpaceId,
    pub ordered_project_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceBindingReconciliationReport {
    pub scanned: usize,
    pub announced: usize,
    pub enrolled: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceProjectMutationResult {
    pub status: SpaceProjectMutationStatus,
    pub refusal: Option<SpaceProjectMutationRefusal>,
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn create_space(&self, request: CreateSpaceRequest) -> CreateSpaceResult {
        self.create_space_with_authority_fingerprint(request, None)
    }

    pub fn create_space_for_local_bridge(
        &self,
        request: CreateSpaceRequest,
        expected_authority_fingerprint: &str,
    ) -> CreateSpaceResult {
        self.create_space_with_authority_fingerprint(request, Some(expected_authority_fingerprint))
    }

    fn create_space_with_authority_fingerprint(
        &self,
        request: CreateSpaceRequest,
        expected_authority_fingerprint: Option<&str>,
    ) -> CreateSpaceResult {
        let name = match normalize_display_name(&request.name) {
            Ok(name) => name,
            Err(reason) => return denied_create_space(reason),
        };
        let color_tone = request
            .color_tone
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or(DEFAULT_SPACE_COLOR_TONE)
            .to_string();
        let Ok(client_mutation_id) =
            facets_crypto::ClientMutationId::parse(&request.client_mutation_id)
        else {
            return denied_create_space(SpaceProjectMutationRefusal::Store(
                StoreError::EmptyClientMutationId,
            ));
        };
        let ledger_request = ShellMutationRequest::new(
            facets_store::ShellMutationScope::Account,
            client_mutation_id,
            CREATE_SPACE_MUTATION_KIND,
            serde_json::json!([name, color_tone]),
        );
        let _store_access = match self.authority.enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return unavailable_create_space(SpaceProjectMutationRefusal::Busy(
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                ));
            }
        };
        let context = match self.authorized_structure_mutation_context(None) {
            Ok(context) => context,
            Err(error) => {
                return unavailable_create_space(SpaceProjectMutationRefusal::Access(error));
            }
        };
        let account_device_id = match self
            .host
            .current_local_device_id_for_state(&context.binding.account_id, context.state)
        {
            Ok(device_id) => device_id,
            Err(error) => {
                return unavailable_create_space(SpaceProjectMutationRefusal::Access(error));
            }
        };
        if let Some(expected_authority_fingerprint) = expected_authority_fingerprint {
            if self.authority.local_bridge_authority_fingerprint() != expected_authority_fingerprint
            {
                return denied_create_space(SpaceProjectMutationRefusal::Gate(
                    crate::SyncGateRefusal::CliGrantStale,
                ));
            }
        }
        let recorded_replay = {
            let mut store = match self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            {
                Ok(store) => store,
                Err(diagnostic_discard_error) => {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_CREATE_REPLAY_STORE;
                    self.diagnostics.record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_step,
                        false,
                    );
                    self.diagnostics.record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_error.diagnostic().error_class,
                        false,
                    );
                    return unavailable_create_space(SpaceProjectMutationRefusal::Store(
                        StoreError::StoreUnavailable {
                            cause: facets_store::StoreUnavailableCause::Direct,
                            prior_cause: None,
                        },
                    ));
                }
            };
            let recorded_replay = match replayed_create_space_result(&mut **store, &ledger_request)
            {
                Ok(recorded_replay) => recorded_replay,
                Err(StoreError::ClientMutationConflict) => {
                    return denied_create_space(SpaceProjectMutationRefusal::Store(
                        StoreError::ClientMutationConflict,
                    ));
                }
                Err(error) => {
                    return unavailable_create_space(SpaceProjectMutationRefusal::Store(error));
                }
            };
            if recorded_replay.is_none() {
                match store
                    .load_account_deletion_request(&context.binding.account_id)
                    .inspect_err(|error| {
                        if let facets_store::StoreError::InvalidFileMaterializationState { cause } =
                            error
                        {
                            if *cause != facets_store::StoreFileMaterializationCause::Direct {
                                self.diagnostics.record_runtime_local_failure(
                                    "provider-cleanup",
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    {
                                        self.diagnostics.record_store_error_causes(
                                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                            error,
                                        );
                                        facets_runtime_foundation::runtime_sync_store_error_class(
                                            error,
                                        )
                                    },
                                    false,
                                );
                            }
                        }
                    }) {
                    Ok(Some(_)) => {
                        return denied_create_space(
                            SpaceProjectMutationRefusal::AccountDeletionPending,
                        );
                    }
                    Ok(None) => {}
                    Err(error) => {
                        return unavailable_create_space(SpaceProjectMutationRefusal::Store(error));
                    }
                }
            }
            recorded_replay
        };
        if let Some(result) = recorded_replay {
            if let Some(recorded_space_id) = result.space_id.as_deref() {
                if let Err(error) =
                    self.host
                        .enroll_space_derived_streams_if_absent(&facets_sync::SpaceId::from(
                            recorded_space_id,
                        ))
                {
                    return unavailable_create_space(SpaceProjectMutationRefusal::Access(error));
                }
            }
            return result;
        }
        let space_id = deterministic_structure_client_id(
            STRUCTURE_SCOPE_ID_PREFIX,
            "create-space",
            &request.client_mutation_id,
        );
        let root_folder_id = format!(
            "file-root-{}",
            deterministic_structure_client_id(
                "folder",
                "create-space-root-folder",
                &request.client_mutation_id
            )
        );
        let participant_id = deterministic_structure_client_id(
            "participant",
            "create-space-owner-participant",
            &request.client_mutation_id,
        );
        let device_id = founder_space_device_label(&request.client_mutation_id);
        let certified_authority = match self
            .host
            .load_local_certified_device_authority_for_participant(
                &context.binding.account_id,
                &account_device_id,
                &context.device_binding_id,
                &participant_id,
                context.state,
            ) {
            Ok(authority) => authority,
            Err(error) => {
                return unavailable_create_space(SpaceProjectMutationRefusal::Access(error));
            }
        };
        let (
            certified_authority_mls_leaf_signing_public_key,
            certified_authority_mls_leaf_signer,
            _,
            _,
            certified_authority_device_identity_certificate_bytes,
            certified_authority_mls_leaf_certificate_bytes,
        ) = certified_authority.into_certified_device_authority_parts();

        let grant_space_id = SpaceId::from(space_id.as_str());
        let space_grant = SpaceSyncGrant {
            scope_id: ScopeId::for_space(&grant_space_id),
            space_id: grant_space_id,
            stream_id: SPACE_AUTHORITY_STREAM_ID.to_string(),
            accepted_epoch: 1,
            participant_id: participant_id.clone(),
            device_id: device_id.clone(),
            grant_epoch: 1,
        };
        let initial_sync_keying_epoch =
            match facets_crypto::create_openmls_initial_epoch_for_certified_device(
                &space_grant.scope_id,
                &space_grant.stream_id,
                &participant_id,
                &certified_authority_mls_leaf_signer,
                certified_authority_device_identity_certificate_bytes.clone(),
                certified_authority_mls_leaf_certificate_bytes.clone(),
            ) {
                Ok(epoch) if epoch.epoch == space_grant.accepted_epoch => epoch,
                Ok(_) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_INITIAL_EPOCH_MISMATCH, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_INITIAL_EPOCH_MISMATCH, false);
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
                Err(diagnostic_discard_error) => {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_INITIAL_EPOCH_CRYPTO,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &diagnostic_discard_error,
                        ),
                        false,
                    );
                    self.diagnostics.record_runtime_local_failure(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::AUTHORITY_BOOTSTRAP_PERSIST,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &diagnostic_discard_error,
                        ),
                        false,
                    );
                    let diagnostic_discard_context =
                        facets_runtime_foundation::EnvelopeFailureSite::SpacesInitialEpoch.class(facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesInitialEpochShape, Some(crate::RuntimeDiagnosticErrorClass::SPACES_INITIAL_EPOCH_STEP), &diagnostic_discard_error);
                    self.diagnostics
                        .record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_EPOCH_CLOSED_DETAIL,
                        diagnostic_discard_context,
                        false,
                    );
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
            };
        let account_binding_public_key = {
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            else {
                return unavailable_create_space(SpaceProjectMutationRefusal::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                ));
            };
            match store.load_account_authority_binding_public_key(&context.binding.account_id) {
                Ok(Some(key)) if !key.is_empty() => key,
                Ok(Some(_)) => {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_ACCOUNT_KEY_EMPTY,
                        crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_KEY_EMPTY,
                        false,
                    );
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
                Ok(None) => {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_ACCOUNT_KEY_ABSENT,
                        crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_KEY_ABSENT,
                        false,
                    );
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
                Err(diagnostic_discard_error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_ACCOUNT_KEY_READ, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, &diagnostic_discard_error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) }, false);
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_INITIAL_BINDING_KEY;
                    self.diagnostics.record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_step,
                        false,
                    );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) },
                            false,
                        );
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
            }
        };
        let profile_key = match self.host.with_host_local_root(|local_root| {
            facets_crypto::ProfileKey::of_account(local_root)
                .bytes()
                .to_vec()
        }) {
            Ok(profile_key) => profile_key,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_PROFILE_KEY,
                    error.reason.diagnostic_class(),
                    false,
                );
                return unavailable_create_space(
                    SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                );
            }
        };
        let mut sync_authority = SyncStreamAuthorityState {
            space_id: space_id.clone().into(),
            scope_id: space_grant.scope_id.clone(),
            stream_id: space_grant.stream_id.clone(),
            accepted_epoch: space_grant.accepted_epoch,
            authority_frontier_id: String::new(),
            frontier_epoch: space_grant.accepted_epoch,
            participants: vec![SyncParticipantAuthority {
                participant_id: participant_id.clone(),
                account_subject: context.binding.account_id.clone(),
                account_binding_public_key,
                profile_key,
                role: SpaceRole::Owner,
                role_history: vec![facets_store::SyncParticipantRoleAssignment {
                    role: SpaceRole::Owner,
                    effective_at_epoch: 1,
                }],
                member_state: SyncMemberState::Active,
                granted_at_epoch: 1,
                publish_authority: SyncParticipantPublishAuthority::Allowed,
                publish_denied_at_epoch: None,
                removed_at_epoch: None,
            }],
            devices: vec![SyncDeviceAuthority {
                device_id: device_id.clone(),
                device_binding_id: context.device_binding_id.clone(),
                participant_id: participant_id.clone(),
                signing_public_key: certified_authority_mls_leaf_signing_public_key.clone(),
                device_state: SyncDeviceState::Active,
                granted_at_epoch: 1,
                revoked_at_epoch: None,
            }],
        };
        sync_authority.authority_frontier_id =
            match canonical_frontier_metadata_v1(&sync_authority, sync_authority.accepted_epoch)
                .inspect_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_INITIAL_FRONTIER_METADATA;
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_FRONTIER_METADATA, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, diagnostic_discard_error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(diagnostic_discard_error) }, false);

                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(diagnostic_discard_error) },
                            false,
                        );
                })
                .and_then(|metadata| {
                    compute_authority_frontier_id_v1(&metadata).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority-frontier", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } }).inspect_err(
                        |diagnostic_discard_error| {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::SPACES_INITIAL_FRONTIER_DIGEST;
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_FRONTIER_DIGEST, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, diagnostic_discard_error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(diagnostic_discard_error) }, false);

                            self.diagnostics
                                .record_runtime_local_failure(
                                    diagnostic_discard_step.as_str(),
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    diagnostic_discard_step,
                                    false,
                                );
                            self.diagnostics
                                .record_runtime_local_failure(
                                    diagnostic_discard_step.as_str(),
                                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(diagnostic_discard_error) },
                                    false,
                                );
                        },
                    )
                }) {
                Ok(frontier_id) => frontier_id,
                Err(diagnostic_discard_error) => {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_FRONTIER_BOOTSTRAP, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, &diagnostic_discard_error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) }, false);
                    drop(diagnostic_discard_error);
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
            };
        let sync_authority = NewSyncAuthorityState {
            authority: sync_authority,
        };
        let initial_control_payload = match RuntimeControlEnvelopePayload::encode(
            sync_authority.clone(),
            None,
            self.diagnostics,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_CONTROL_CODEC_ENCODE,
        ) {
            Ok(payload) => payload,
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_INITIAL_CONTROL;
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_CONTROL_ENCODE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, &diagnostic_discard_error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) }, false);

                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    false,
                );
                self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) },
                            false,
                        );
                return unavailable_create_space(
                    SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                );
            }
        };
        let issued_at_unix_ms = match facets_clock_entropy::positive_unix_time_ms() {
            Some(timestamp) => timestamp,
            None => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_ISSUED_AT_CLOCK,
                    crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_POSITIVE_CLOCK_UNAVAILABLE,
                    false,
                );
                return unavailable_create_space(
                    SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                );
            }
        };
        let initial_head_attestation = EnvelopeHeadAttestation {
            highest_seen: BTreeMap::from([(device_id.clone(), 1)]),
            contiguous_frontier: BTreeMap::from([(device_id.clone(), 1)]),
        };
        let initial_head_attestation_digest = match initial_head_attestation.digest() {
            Ok(digest) => digest,
            Err(diagnostic_discard_error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_HEAD_DIGEST,
                    facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                        &diagnostic_discard_error,
                    ),
                    false,
                );

                let diagnostic_discard_context =
                    facets_runtime_foundation::EnvelopeFailureSite::SpacesInitialHeadDigest.class(facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesInitialHeadDigestShape, Some(crate::RuntimeDiagnosticErrorClass::SPACES_INITIAL_HEAD_DIGEST_STEP), &diagnostic_discard_error);
                self.diagnostics
                    .record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_HEAD_DIGEST_CLOSED_DETAIL,
                        diagnostic_discard_context,
                        false,
                    );
                return unavailable_create_space(
                    SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                );
            }
        };
        let initial_signed_control_payload = match issue_mls_sync_application_payload(
            &certified_authority_mls_leaf_signer,
            MlsSyncApplicationPayloadIssueRequest {
                space_id: space_id.clone(),
                stream_id: space_grant.stream_id.clone(),
                epoch: space_grant.accepted_epoch,
                sequence: 1,
                kind: EnvelopeKind::Control,
                authority_frontier_id: sync_authority.authority.authority_frontier_id.clone(),
                frontier_epoch: sync_authority.authority.frontier_epoch,
                sender_account_id: context.binding.account_id.clone(),
                sender_device_id: device_id.clone(),
                sender_participant_id: participant_id.clone(),
                issued_at_unix_ms,
                payload_bytes: initial_control_payload,
                head_attestation: Some(initial_head_attestation),
            },
        ) {
            Ok(payload) => payload,
            Err(diagnostic_discard_error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_PAYLOAD_ISSUE, facets_runtime_foundation::diagnostics::runtime_mls_application_message_error_class(&diagnostic_discard_error), false);
                self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, facets_runtime_foundation::diagnostics::runtime_mls_application_message_error_class(&diagnostic_discard_error), false);

                let diagnostic_discard_context =
                    crate::RuntimeDiagnosticErrorClass::spaces_initial_signature_diagnostic_class(
                        &diagnostic_discard_error,
                    );
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_SIGNATURE_CLOSED_DETAIL,
                        diagnostic_discard_context, false);
                return unavailable_create_space(
                    SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                );
            }
        };
        let initial_header = facets_sync::RelaySignedHeader {
            author_participant_id: participant_id.clone(),
            author_device_id: device_id.clone(),
            signed_epoch: space_grant.accepted_epoch,
            lane_sequence: 1,
            protection_profile: facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage,
            head_attestation_digest: Some(initial_head_attestation_digest),
            commit_sha256: None,
            authority_frontier_id: sync_authority.authority.authority_frontier_id.clone(),
            frontier_epoch: sync_authority.authority.frontier_epoch,
        };
        let initial_authenticated_data = facets_sync::relay_header_authenticated_data(
            &space_grant.scope_id,
            &space_grant.stream_id,
            space_grant.accepted_epoch,
            1,
            EnvelopeKind::Control,
            &initial_header,
        );
        let (initial_control_message_bytes, updated_initial_epoch) =
            match create_openmls_application_message_with_persisted_state(
                &initial_sync_keying_epoch,
                Some(&initial_authenticated_data),
                &initial_signed_control_payload,
            ) {
                Ok(message) => message,
                Err(diagnostic_discard_error) => {
                    self.diagnostics.record_runtime_local_failure(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &diagnostic_discard_error,
                        ),
                        false,
                    );

                    let diagnostic_discard_context =
                        facets_runtime_foundation::EnvelopeFailureSite::SpacesInitialMessage.class(facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesInitialMessageShape, Some(crate::RuntimeDiagnosticErrorClass::SPACES_INITIAL_MESSAGE_STEP), &diagnostic_discard_error);
                    self.diagnostics
                        .record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INITIAL_MESSAGE_CLOSED_DETAIL,
                        diagnostic_discard_context,
                        false,
                    );
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_APPLICATION_MESSAGE,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &diagnostic_discard_error,
                        ),
                        false,
                    );
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
            };
        let initial_control_envelope = SyncEnvelope {
            scope_id: space_grant.scope_id.clone(),
            stream_id: space_grant.stream_id.clone(),
            epoch: space_grant.accepted_epoch,
            lane_sequence: 1,
            kind: EnvelopeKind::Control,
            protected_body: facets_sync::ProtectedSyncBody::OpenMlsPrivateMessage {
                bytes: initial_control_message_bytes,
            },
            relay_signed_header_json: match serde_json::to_string(&initial_header) {
                Ok(header) => header,
                Err(diagnostic_discard_error) => {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_HEADER_JSON,
                        crate::JsonFailureSite::SyncCauseJson
                            .class(diagnostic_discard_error.classify()),
                        false,
                    );
                    let diagnostic_discard_cause = crate::RuntimeDiagnosticErrorClass::spaces_initial_header_json_diagnostic_class(diagnostic_discard_error.classify());
                    self.diagnostics.record_runtime_local_failure(
                        diagnostic_discard_cause.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_cause,
                        false,
                    );
                    return unavailable_create_space(
                        SpaceProjectMutationRefusal::AuthorityBootstrapFailed,
                    );
                }
            },
        };
        let initial_control_outbox = NewSyncOutboxItem {
            authorship: facets_store::SyncOutboxAuthorship::Authored {
                envelope: initial_control_envelope,
            },
        };
        let sync_keying_epoch = NewSyncKeyingEpoch {
            epoch: updated_initial_epoch,
            created_at_unix_ms: issued_at_unix_ms,
        };
        let mut store = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        {
            Ok(store) => store,
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_CREATE_COMMIT_STORE;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    false,
                );
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_error.diagnostic().error_class,
                    false,
                );
                return unavailable_create_space(SpaceProjectMutationRefusal::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                ));
            }
        };
        let existing_space = match store
            .load_host_space_structure_record(&facets_sync::SpaceId::from(space_id.as_str()))
        {
            Ok(existing) => existing,
            Err(error) => {
                return unavailable_create_space(SpaceProjectMutationRefusal::Store(error));
            }
        };
        match existing_space {
            Some(existing)
                if existing.display_name == name
                    && existing.color_tone == color_tone
                    && existing.owner_account_subject == context.binding.account_id =>
            {
                drop(store);
                if let Err(error) =
                    self.host
                        .enroll_space_derived_streams_if_absent(&facets_sync::SpaceId::from(
                            space_id.as_str(),
                        ))
                {
                    return unavailable_create_space(SpaceProjectMutationRefusal::Access(error));
                }
                let mut store = match self
                    .store
                    .main_store_handle_lock_or_record_failure(self.diagnostics)
                {
                    Ok(store) => store,
                    Err(diagnostic_discard_error) => {
                        let diagnostic_discard_step =
                            crate::RuntimeDiagnosticErrorClass::SPACES_CREATE_FAILURE_STORE;
                        self.diagnostics.record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                        self.diagnostics.record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_error.diagnostic().error_class,
                            false,
                        );
                        return unavailable_create_space(SpaceProjectMutationRefusal::Store(
                            StoreError::StoreUnavailable {
                                cause: facets_store::StoreUnavailableCause::Direct,
                                prior_cause: None,
                            },
                        ));
                    }
                };
                if let Err(error) = record_create_space_mutation(
                    &mut **store,
                    ledger_request.clone(),
                    &facets_sync::SpaceId::from(space_id.as_str()),
                ) {
                    return unavailable_create_space(SpaceProjectMutationRefusal::Store(error));
                }
                return replayed_create_space(space_id.into());
            }
            Some(_) => {
                return denied_create_space(SpaceProjectMutationRefusal::Store(
                    StoreError::ClientMutationConflict,
                ));
            }
            None => {}
        }
        if let Err(error) = store
            .create_host_space_structure_with_authority_and_space_grant(
                NewSpaceAuthorityRecord {
                    space_id: space_id.clone().into(),
                    authority_state: SpaceAuthorityState::Active,
                    current_epoch: 1,
                    accepted_epoch: 1,
                    sync_scope_id: space_grant.scope_id.clone(),
                    sync_stream_id: SPACE_AUTHORITY_STREAM_ID.to_string(),
                    last_authority_event_id: Some(deterministic_structure_client_id(
                        STRUCTURE_AUTHORITY_EVENT_ID_PREFIX,
                        "create-space-authority-event",
                        &request.client_mutation_id,
                    )),
                },
                NewSpaceMemberAuthorityRecord {
                    space_id: space_id.clone().into(),
                    participant_id: participant_id.clone(),
                    account_subject: context.binding.account_id.clone(),
                    role: SpaceRole::Owner,
                    membership_state: SpaceMembershipState::Active,
                    granted_at_epoch: 1,
                    publish_denied_at_epoch: None,
                    revoked_at_epoch: None,
                },
                NewSpaceDeviceAuthorityRecord {
                    space_id: space_id.clone().into(),
                    participant_id: participant_id.clone(),
                    device_id: device_id.clone(),
                    account_subject: context.binding.account_id.clone(),
                    device_binding_id: context.device_binding_id.clone(),
                    signing_public_key: certified_authority_mls_leaf_signing_public_key,
                    key_package_bytes: Vec::new(),
                    device_state: SpaceDeviceState::Active,
                    admitted_at_epoch: 1,
                    revoked_at_epoch: None,
                },
                NewHostSpaceStructureRecord {
                    space_id: space_id.clone().into(),
                    display_name: name,
                    color_tone,
                    is_visible: true,
                    owner_account_subject: context.binding.account_id.clone(),
                },
                NewFileFolderNode {
                    folder_id: root_folder_id,
                    space_id: space_id.clone().into(),
                    parent_folder_id: None,
                },
                NewSpaceGrantRecord {
                    vault_id: context.binding.vault_id.clone(),
                    space_id: Some(space_id.clone().into()),
                    scope_id: space_grant.scope_id.clone(),
                    stream_id: space_grant.stream_id.clone(),
                    account_subject: context.binding.account_id,
                    participant_id: space_grant.participant_id.clone(),
                    space_device_label: space_grant.device_id.clone(),
                    local_device_id: account_device_id.clone(),
                    accepted_epoch: space_grant.accepted_epoch,
                    grant_epoch: space_grant.grant_epoch,
                    grant_state: SpaceGrantState::Active,
                },
                sync_keying_epoch,
                sync_authority,
                initial_control_outbox,
            ).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
        {
            if matches!(error, StoreError::Validation(facets_store::StoreValidationFailure::AccountDeletionPending)) {
                return denied_create_space(SpaceProjectMutationRefusal::AccountDeletionPending);
            }
            return unavailable_create_space(SpaceProjectMutationRefusal::Store(error));
        }
        drop(store);
        if let Err(error) = self
            .host
            .enroll_space_derived_streams_if_absent(&facets_sync::SpaceId::from(space_id.as_str()))
        {
            return unavailable_create_space(SpaceProjectMutationRefusal::Access(error));
        }
        let mut store = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        {
            Ok(store) => store,
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_CREATE_RESULT_STORE;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    false,
                );
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_error.diagnostic().error_class,
                    false,
                );
                return unavailable_create_space(SpaceProjectMutationRefusal::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                ));
            }
        };
        if let Err(error) = record_create_space_mutation(
            &mut **store,
            ledger_request,
            &facets_sync::SpaceId::from(space_id.as_str()),
        ) {
            return unavailable_create_space(SpaceProjectMutationRefusal::Store(error));
        }
        drop(store);

        if self.host.select_created_space_grant(space_grant).is_err() {
            return unavailable_create_space(SpaceProjectMutationRefusal::Gate(
                crate::SyncGateRefusal::RuntimeStateUnavailable,
            ));
        }

        CreateSpaceResult {
            status: SpaceProjectMutationStatus::Applied,
            space_id: Some(space_id.into()),
            refusal: None,
        }
    }

    pub fn create_project(&self, request: CreateProjectRequest) -> CreateProjectResult {
        let name = match normalize_display_name(&request.name) {
            Ok(name) => name,
            Err(reason) => return denied_create_project(reason),
        };
        let Ok(client_mutation_id) =
            facets_crypto::ClientMutationId::parse(&request.client_mutation_id)
        else {
            return denied_create_project(SpaceProjectMutationRefusal::Store(
                StoreError::EmptyClientMutationId,
            ));
        };
        let ledger_request = ShellMutationRequest::new(
            facets_store::ShellMutationScope::Space(request.space_id.clone()),
            client_mutation_id,
            CREATE_PROJECT_MUTATION_KIND,
            serde_json::json!([name, request.is_pinned]),
        );
        let context = match self.authorized_structure_mutation_context(Some(&request.space_id)) {
            Ok(context) => context,
            Err(error) => {
                return unavailable_create_project(SpaceProjectMutationRefusal::Access(error));
            }
        };
        let authority = match self.host.project_current_space_authority(&request.space_id) {
            Ok(authority) => authority,
            Err(error) => {
                return unavailable_create_project(SpaceProjectMutationRefusal::Access(error));
            }
        };
        if let Some(reason) = project_structure_mutation_denial_reason(&authority) {
            return denied_create_project(SpaceProjectMutationRefusal::Gate(reason));
        }
        if let Err(error) = self.validate_structure_publish_context(&context) {
            return unavailable_create_project(SpaceProjectMutationRefusal::Access(error));
        }
        self.space_project_structure_mutation
            .serialize(|| {
                {
                    let mut store = match self
                        .store
                        .main_store_handle_lock_or_record_failure(self.diagnostics)
                    {
                        Ok(store) => store,
                        Err(diagnostic_discard_error) => {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::SPACES_PROJECT_REPLAY_STORE;
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_error.diagnostic().error_class,
                                false,
                            );
                            return unavailable_create_project(SpaceProjectMutationRefusal::Store(
                                StoreError::StoreUnavailable {
                                    cause: facets_store::StoreUnavailableCause::Direct,
                                    prior_cause: None,
                                },
                            ));
                        }
                    };
                    match replayed_create_project_result(&mut **store, &ledger_request) {
                        Ok(Some(result)) => return result,
                        Ok(None) => {}
                        Err(StoreError::ClientMutationConflict) => {
                            return denied_create_project(SpaceProjectMutationRefusal::Store(
                                StoreError::ClientMutationConflict,
                            ))
                        }
                        Err(error) => {
                            return unavailable_create_project(SpaceProjectMutationRefusal::Store(
                                error,
                            ))
                        }
                    }
                }
                let project_id = deterministic_structure_client_id(
                    STRUCTURE_CHILD_ID_PREFIX,
                    "create-project",
                    &request.client_mutation_id,
                );
                let mut store = match self
                    .store
                    .main_store_handle_lock_or_record_failure(self.diagnostics)
                {
                    Ok(store) => store,
                    Err(diagnostic_discard_error) => {
                        let diagnostic_discard_step =
                            crate::RuntimeDiagnosticErrorClass::SPACES_PROJECT_RECONCILE_STORE;
                        self.diagnostics.record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                        self.diagnostics.record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_error.diagnostic().error_class,
                            false,
                        );
                        return unavailable_create_project(SpaceProjectMutationRefusal::Store(
                            StoreError::StoreUnavailable {
                                cause: facets_store::StoreUnavailableCause::Direct,
                                prior_cause: None,
                            },
                        ));
                    }
                };
                let host_space = match store.load_host_space_structure_record(&request.space_id) {
                    Ok(Some(space)) => space,
                    Ok(None) => {
                        match store.upsert_host_space_structure_record(
                            NewHostSpaceStructureRecord {
                                space_id: request.space_id.clone(),
                                display_name: "Shared Space".to_string(),
                                color_tone: DEFAULT_SPACE_COLOR_TONE.to_string(),
                                is_visible: true,
                                owner_account_subject: context.binding.account_id.clone(),
                            },
                        ) {
                            Ok(space) => space,
                            Err(error) => {
                                return unavailable_create_project(
                                    SpaceProjectMutationRefusal::Store(error),
                                )
                            }
                        }
                    }
                    Err(error) => {
                        return unavailable_create_project(SpaceProjectMutationRefusal::Store(
                            error,
                        ))
                    }
                };
                let visible_order =
                    match store.list_host_project_structure_records(&request.space_id) {
                        Ok(projects) => projects.len() as u64,
                        Err(error) => {
                            return unavailable_create_project(SpaceProjectMutationRefusal::Store(
                                error,
                            ))
                        }
                    };
                match store.load_host_project_structure_record(&project_id) {
                    Ok(Some(existing))
                        if existing.space_id == request.space_id
                            && existing.display_name == name
                            && request
                                .is_pinned
                                .is_none_or(|is_pinned| existing.is_pinned == is_pinned) =>
                    {
                        if let Err(error) = record_create_project_mutation(
                            &mut **store,
                            ledger_request.clone(),
                            &project_id,
                        ) {
                            return unavailable_create_project(SpaceProjectMutationRefusal::Store(
                                error,
                            ));
                        }
                        return replayed_create_project(project_id);
                    }
                    Ok(Some(_)) => {
                        return denied_create_project(SpaceProjectMutationRefusal::Store(
                            StoreError::ClientMutationConflict,
                        ))
                    }
                    Ok(None) => {}
                    Err(error) => {
                        return unavailable_create_project(SpaceProjectMutationRefusal::Store(
                            error,
                        ))
                    }
                }
                let project_record = NewHostProjectStructureRecord {
                    project_id: project_id.clone(),
                    space_id: request.space_id.clone(),
                    display_name: name,
                    is_pinned: request.is_pinned.unwrap_or(visible_order == 0),
                    is_accessible: true,
                    visible_order,
                };
                drop(store);

                let mut store =
                    match self.write_project_structure(&context, &host_space, project_record) {
                        Ok(store) => store,
                        Err(refusal) => return unavailable_create_project(refusal),
                    };
                if let Err(error) = record_create_project_mutation(
                    &mut **store,
                    ledger_request.clone(),
                    &project_id,
                ) {
                    return unavailable_create_project(SpaceProjectMutationRefusal::Store(error));
                }
                CreateProjectResult {
                    status: SpaceProjectMutationStatus::Applied,
                    project_id: Some(project_id),
                    refusal: None,
                }
            })
            .unwrap_or_else(|_| {
                unavailable_create_project(SpaceProjectMutationRefusal::Gate(
                    crate::SyncGateRefusal::RuntimeBusy,
                ))
            })
    }

    pub fn create_project_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        source_project_id: &str,
        binding_key: &str,
        display_id: &str,
    ) -> Result<StoredSurfaceBinding, RuntimeStoreAccessError> {
        let context = self.authorized_structure_mutation_context(Some(space_id))?;
        let authority = self.host.project_current_space_authority(space_id)?;
        if let Some(reason) = project_structure_mutation_denial_reason(&authority) {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason,
            });
        }
        self.validate_structure_publish_context(&context)?;
        validate_surface_binding_announcement_parts(
            &facets_sync::ScopeId::for_space(space_id),
            source_project_id,
            binding_key,
            display_id,
        )
        .map_err(RuntimeStoreAccessError::Store)?;
        facets_store::require_host_project_in_space(
            &mut **self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?,
            space_id,
            source_project_id,
        )?;

        let stream_id = self
            .host
            .spaces_next_local_surface_stream_id(&facets_sync::ScopeId::for_space(space_id))?;
        let binding = NewSurfaceBinding {
            scope_id: ScopeId::for_space(&(space_id).clone()).into_string().into(),
            binding_key: binding_key.to_string(),
            stream_id,
            display_id: display_id.to_string(),
        };
        let update_bytes =
            encode_surface_binding_structure_update(source_project_id, &binding, self.diagnostics)
                .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason,
                })?;
        let prepared_publish =
            self.host
                .prepare_publish_authorized_local_opaque_update(NewOpaqueUpdate {
                    scope_id: context
                        .space_grant
                        .as_ref()
                        .ok_or(StoreError::InvalidSpaceAuthorityState {
                            cause: facets_store::StoreSpaceAuthorityCause::Direct,
                        })?
                        .scope_id
                        .clone(),
                    stream_id: SPACE_AUTHORITY_STREAM_ID.to_string(),
                    expected_after_sequence: None,
                    update_bytes,
                    origin_id: Some(STRUCTURE_PROJECT_UPDATE_ORIGIN.to_string()),
                })?;
        let (prepared_update, prepared_outbox_item) = prepared_publish.into_parts();

        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let (stored_binding, _, _) = store
            .create_surface_binding_and_sync_outbox_item(
                Some(space_id),
                binding,
                prepared_update,
                prepared_outbox_item,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(stored_binding)
    }

    pub fn delete_project_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        source_project_id: &str,
        binding: StoredSurfaceBinding,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<(), RuntimeStoreAccessError> {
        let context = self.authorized_structure_mutation_context(Some(space_id))?;
        let authority = self.host.project_current_space_authority(space_id)?;
        if let Some(reason) = project_structure_mutation_denial_reason(&authority) {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason,
            });
        }
        self.validate_structure_publish_context(&context)?;
        if binding.scope_id != facets_sync::ScopeId::for_space(space_id) {
            return Err(RuntimeStoreAccessError::Store(
                StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                },
            ));
        }
        validate_surface_binding_announcement_parts(
            &facets_sync::ScopeId::for_space(space_id),
            source_project_id,
            &binding.binding_key,
            &binding.display_id,
        )
        .map_err(RuntimeStoreAccessError::Store)?;
        if !surface_stream_id_matches_scope(
            &facets_sync::ScopeId::for_space(space_id),
            &binding.stream_id,
        ) {
            return Err(RuntimeStoreAccessError::Store(
                StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                },
            ));
        }
        let binding = new_surface_binding_from_stored(&binding);
        let update_bytes = encode_surface_binding_removal_structure_update(
            source_project_id,
            &binding,
            self.diagnostics,
        )
        .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason,
        })?;
        let prepared_publish =
            self.host
                .prepare_publish_authorized_local_opaque_update(NewOpaqueUpdate {
                    scope_id: context
                        .space_grant
                        .as_ref()
                        .ok_or(StoreError::InvalidSpaceAuthorityState {
                            cause: facets_store::StoreSpaceAuthorityCause::Direct,
                        })?
                        .scope_id
                        .clone(),
                    stream_id: SPACE_AUTHORITY_STREAM_ID.to_string(),
                    expected_after_sequence: None,
                    update_bytes,
                    origin_id: Some(STRUCTURE_PROJECT_UPDATE_ORIGIN.to_string()),
                })?;
        let (prepared_update, prepared_outbox_item) = prepared_publish.into_parts();

        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        store
            .delete_surface_binding_stream_and_append_update(
                space_id,
                binding,
                prepared_update,
                prepared_outbox_item,
                client_mutation_id,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .inspect_err(|error| {
                if let facets_store::StoreError::Validation(
                    facets_store::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                        cause,
                    },
                ) = error
                {
                    if *cause != facets_store::StoreOpaqueBaselineSequenceCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "product-sync",
                            crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(())
    }

    pub fn reconcile_surface_bindings_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SurfaceBindingReconciliationReport, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        self.reconcile_surface_bindings_for_space_inner(space_id)
    }

    fn reconcile_surface_bindings_for_space_inner(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SurfaceBindingReconciliationReport, RuntimeStoreAccessError> {
        let context = self.authorized_structure_mutation_context(Some(space_id))?;
        self.validate_structure_publish_context(&context)?;
        let structure_grant =
            context
                .space_grant
                .as_ref()
                .ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_RECONCILE_SURFACE_BINDINGS_FOR_SPACE_INNER_SPACE_GRANT_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SPACE_GRANT_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                    state: context.state,
                    reason: crate::SyncGateRefusal::SpaceGrantMismatch,
                }
})?;
        if structure_grant.stream_id != SPACE_AUTHORITY_STREAM_ID {
            return Ok(SurfaceBindingReconciliationReport {
                scanned: 0,
                announced: 0,
                enrolled: 0,
            });
        }

        let authored = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .authored_surface_binding_keys(
                &facets_sync::ScopeId::for_space(space_id),
                "project-",
            )?;
        let mut bindings = self
            .host
            .list_local_surface_bindings(space_id, "project-")?;
        bindings.retain(|binding| authored.contains(&binding.binding_key));
        let mut report = SurfaceBindingReconciliationReport {
            scanned: bindings.len(),
            announced: 0,
            enrolled: 0,
        };
        if self.host.enroll_space_derived_streams_if_absent(space_id)? {
            report.enrolled += 1;
        }
        let files_tree_stream_id = facets_sync::files_tree_stream_id(space_id);
        let files_tree_grant_before = self
            .host
            .persisted_active_space_grant_for_stream(space_id, &files_tree_stream_id)?
            .is_some();
        if !files_tree_grant_before {
            self.host
                .enroll_derived_sync_stream(space_id, &files_tree_stream_id)?;
            report.enrolled += 1;
        }
        for binding in bindings {
            let Some(source_project_id) = source_project_id_from_surface_binding(
                &facets_sync::ScopeId::for_space(space_id),
                &binding,
            ) else {
                continue;
            };
            if !surface_stream_id_matches_scope(
                &facets_sync::ScopeId::for_space(space_id),
                &binding.stream_id,
            ) {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidEnvelope {
                        cause: facets_store::StoreEnvelopeCause::Direct,
                    },
                ));
            }
            if !self.surface_binding_announcement_exists(space_id, &source_project_id, &binding)? {
                self.publish_existing_surface_binding_announcement(
                    space_id,
                    &source_project_id,
                    binding.clone(),
                )?;
                report.announced += 1;
            }
        }
        Ok(report)
    }

    pub fn reorder_projects(
        &self,
        request: ReorderSpaceProjectsRequest,
    ) -> SpaceProjectMutationResult {
        let context = match self.authorized_structure_mutation_context(Some(&request.space_id)) {
            Ok(context) => context,
            Err(error) => {
                return unavailable_project_change(SpaceProjectMutationRefusal::Access(error));
            }
        };
        let authority = match self.host.project_current_space_authority(&request.space_id) {
            Ok(authority) => authority,
            Err(error) => {
                return unavailable_project_change(SpaceProjectMutationRefusal::Access(error));
            }
        };
        if let Some(reason) = project_structure_mutation_denial_reason(&authority) {
            return denied_project_change(SpaceProjectMutationRefusal::Gate(reason));
        }
        if let Err(error) = self.validate_structure_publish_context(&context) {
            return unavailable_project_change(SpaceProjectMutationRefusal::Access(error));
        }
        let mut store = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        {
            Ok(store) => store,
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_REORDER_STORE;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    false,
                );
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_error.diagnostic().error_class,
                    false,
                );
                return unavailable_project_change(SpaceProjectMutationRefusal::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                ));
            }
        };
        let existing = match store.list_host_project_structure_records(&request.space_id) {
            Ok(projects) => projects,
            Err(error) => {
                return unavailable_project_change(SpaceProjectMutationRefusal::Store(error));
            }
        };
        if let Err(refusal) =
            validate_project_reorder_request(&existing, &request.ordered_project_ids)
        {
            return denied_project_change(refusal);
        }
        if let Err(error) = store
            .reorder_host_project_structure_records(&request.space_id, &request.ordered_project_ids)
        {
            return unavailable_project_change(SpaceProjectMutationRefusal::Store(error));
        }
        project_change(SpaceProjectMutationStatus::Applied)
    }

    pub fn delete_project(
        &self,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
    ) -> SpaceProjectMutationResult {
        let context = match self.authorized_structure_mutation_context(Some(space_id)) {
            Ok(context) => context,
            Err(error) => {
                return unavailable_project_change(SpaceProjectMutationRefusal::Access(error))
            }
        };
        match self.host.project_current_space_authority(space_id) {
            Ok(authority) => {
                if let Some(reason) = project_structure_mutation_denial_reason(&authority) {
                    return denied_project_change(SpaceProjectMutationRefusal::Gate(reason));
                }
            }
            Err(error) => {
                return unavailable_project_change(SpaceProjectMutationRefusal::Access(error))
            }
        }
        if let Err(error) = self.validate_structure_publish_context(&context) {
            return unavailable_project_change(SpaceProjectMutationRefusal::Access(error));
        }
        self.space_project_structure_mutation
            .serialize(|| {
                self.mark_project_deleted(&context, space_id, project_id)
                    .unwrap_or_else(|refusal| match refusal {
                        SpaceProjectMutationRefusal::ProjectOrderStale => {
                            denied_project_change(refusal)
                        }
                        refusal => unavailable_project_change(refusal),
                    })
            })
            .unwrap_or_else(|_| {
                unavailable_project_change(SpaceProjectMutationRefusal::Gate(
                    crate::SyncGateRefusal::RuntimeBusy,
                ))
            })
    }

    fn mark_project_deleted(
        &self,
        context: &AuthorizedStructureMutationContext,
        space_id: &facets_sync::SpaceId,
        project_id: &str,
    ) -> Result<SpaceProjectMutationResult, SpaceProjectMutationRefusal> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(SpaceProjectMutationRefusal::Store)?;
        let space = store
            .load_host_space_structure_record(space_id)
            .map_err(SpaceProjectMutationRefusal::Store)?;
        let project = store
            .load_host_project_structure_record(project_id)
            .map_err(SpaceProjectMutationRefusal::Store)?;
        drop(store);
        let (Some(space), Some(project)) = (space, project.filter(|p| p.space_id == *space_id))
        else {
            return Err(SpaceProjectMutationRefusal::ProjectOrderStale);
        };
        if !project.is_accessible {
            return Ok(project_change(SpaceProjectMutationStatus::Replayed));
        }
        let record = NewHostProjectStructureRecord {
            project_id: project.project_id,
            space_id: project.space_id,
            display_name: project.display_name,
            is_pinned: project.is_pinned,
            is_accessible: false,
            visible_order: project.visible_order,
        };
        self.write_project_structure(context, &space, record)?;
        Ok(project_change(SpaceProjectMutationStatus::Applied))
    }

    fn write_project_structure(
        &self,
        context: &AuthorizedStructureMutationContext,
        space: &StoredHostSpaceStructureRecord,
        record: NewHostProjectStructureRecord,
    ) -> Result<
        facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'_>,
        SpaceProjectMutationRefusal,
    > {
        let update_bytes = encode_project_structure_update(space, &record, self.diagnostics)
            .map_err(SpaceProjectMutationRefusal::Gate)?;
        let prepared_publish =
            match self
                .host
                .prepare_publish_authorized_local_opaque_update(NewOpaqueUpdate {
                    scope_id: context.space_grant.as_ref().map_or_else(
                        || ScopeId::for_space(&record.space_id),
                        |grant| grant.scope_id.clone(),
                    ),
                    stream_id: SPACE_AUTHORITY_STREAM_ID.to_string(),
                    expected_after_sequence: None,
                    update_bytes,
                    origin_id: Some(STRUCTURE_PROJECT_UPDATE_ORIGIN.to_string()),
                }) {
                Ok(prepared_publish) => Some(prepared_publish.into_parts()),
                Err(RuntimeStoreAccessError::SyncGateFailed {
                    reason: crate::SyncGateRefusal::SpaceGrantMismatch,
                    ..
                }) => None,
                Err(error) => return Err(SpaceProjectMutationRefusal::Access(error)),
            };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|diagnostic_discard_error| {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_PROJECT_COMMIT_STORE;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    false,
                );
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_error.diagnostic().error_class,
                    false,
                );
                SpaceProjectMutationRefusal::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?;
        match prepared_publish {
            Some((update, outbox_item)) => store
                .upsert_host_project_structure_record_and_sync_outbox_item(
                    record,
                    update,
                    outbox_item,
                )
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .map(drop),
            None => store.upsert_host_project_structure_record(record).map(drop),
        }
        .map_err(SpaceProjectMutationRefusal::Store)?;
        Ok(store)
    }

    pub(crate) fn authorized_structure_mutation_context(
        &self,
        space_id: Option<&facets_sync::SpaceId>,
    ) -> Result<AuthorizedStructureMutationContext, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        let space_grant = space_id
            .map(|space_id| self.host.current_local_surface_grant(space_id))
            .transpose()?;
        let state = self.authority.state();
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_AUTHORIZED_STRUCTURE_MUTATION_CONTEXT_ACCOUNT_BINDING_POISONED_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_POISONED, false);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_STRUCTURE_BINDING_POISONED;
                self.diagnostics
                    .record_runtime_local_failure(
                        diagnostic_discard_cause.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_cause,
                        false,
                    );
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                }
            })?
            .clone()
            .ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_AUTHORIZED_STRUCTURE_MUTATION_CONTEXT_ACCOUNT_BINDING_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            }
})?;
        let context = self.host.spaces_security_context().map_err(|error| {
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: error.into(),
            }
        })?;
        if context.account_subject != binding.account_id {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountMismatch,
                ),
            });
        }
        Ok(AuthorizedStructureMutationContext {
            state,
            binding,
            device_binding_id: context.device_binding_id,
            space_grant,
        })
    }

    fn validate_structure_publish_context(
        &self,
        context: &AuthorizedStructureMutationContext,
    ) -> Result<(), RuntimeStoreAccessError> {
        let grant =
            context
                .space_grant
                .as_ref()
                .ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACE_VALIDATE_STRUCTURE_PUBLISH_CONTEXT_SPACE_GRANT_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SPACE_GRANT_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                    state: context.state,
                    reason: crate::SyncGateRefusal::SpaceGrantMismatch,
                }
})?;
        self.host
            .spaces_validate_publish_authority(&context.binding, grant)
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state: context.state,
                reason: error.into(),
            })
    }
}

pub(crate) struct AuthorizedStructureMutationContext {
    state: LocalRuntimeState,
    binding: crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
    device_binding_id: String,
    space_grant: Option<SpaceSyncGrant>,
}

pub(crate) enum SpaceProjectStructureReplayUpdate {
    UpsertProject {
        space: NewHostSpaceStructureRecord,
        project: NewHostProjectStructureRecord,
    },
    AnnounceSurfaceBinding {
        source_project_id: String,
        binding: NewSurfaceBinding,
    },
    RemoveSurfaceBinding {
        binding: NewSurfaceBinding,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpaceProjectStructureUpdateV1 {
    schema: String,
    #[serde(flatten)]
    kind: SpaceProjectStructureUpdateKindV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum SpaceProjectStructureUpdateKindV1 {
    UpsertProject {
        space: SpaceProjectStructureSpaceV1,
        project: SpaceProjectStructureProjectV1,
    },
    AnnounceSurfaceBinding {
        binding: SpaceProjectStructureSurfaceBindingV1,
    },
    RemoveSurfaceBinding {
        binding: SpaceProjectStructureSurfaceBindingV1,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpaceProjectStructureSpaceV1 {
    space_id: facets_sync::SpaceId,
    display_name: String,
    color_tone: String,
    is_visible: bool,
    owner_account_subject: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpaceProjectStructureProjectV1 {
    project_id: String,
    space_id: facets_sync::SpaceId,
    display_name: String,
    is_pinned: bool,
    is_accessible: bool,
    visible_order: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SpaceProjectStructureSurfaceBindingV1 {
    binding_key: String,
    stream_id: String,
    display_id: String,
    source_project_id: String,
}

fn encode_project_structure_update(
    space: &StoredHostSpaceStructureRecord,
    project: &NewHostProjectStructureRecord,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, crate::SyncGateRefusal> {
    let update = SpaceProjectStructureUpdateV1 {
        schema: STRUCTURE_PROJECT_UPDATE_SCHEMA_V1.to_string(),
        kind: SpaceProjectStructureUpdateKindV1::UpsertProject {
            space: SpaceProjectStructureSpaceV1 {
                space_id: space.space_id.clone(),
                display_name: space.display_name.clone(),
                color_tone: space.color_tone.clone(),
                is_visible: space.is_visible,
                owner_account_subject: space.owner_account_subject.clone(),
            },
            project: SpaceProjectStructureProjectV1 {
                project_id: project.project_id.clone(),
                space_id: project.space_id.clone(),
                display_name: project.display_name.clone(),
                is_pinned: project.is_pinned,
                is_accessible: project.is_accessible,
                visible_order: project.visible_order,
            },
        },
    };
    serde_json::to_vec(&update).map_err(|diagnostic_discard_error| {
        let diagnostic_discard_cause = crate::JsonFailureSite::SpacesProjectStructureJson
            .class(diagnostic_discard_error.classify());
        diagnostics.record_runtime_local_failure(
            diagnostic_discard_cause.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            diagnostic_discard_cause,
            false,
        );
        crate::SyncGateRefusal::StructureUpdateEncodeFailed
    })
}

fn encode_surface_binding_structure_update(
    source_project_id: &str,
    binding: &NewSurfaceBinding,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, crate::SyncGateRefusal> {
    let update = SpaceProjectStructureUpdateV1 {
        schema: STRUCTURE_PROJECT_UPDATE_SCHEMA_V1.to_string(),
        kind: SpaceProjectStructureUpdateKindV1::AnnounceSurfaceBinding {
            binding: SpaceProjectStructureSurfaceBindingV1 {
                binding_key: binding.binding_key.clone(),
                stream_id: binding.stream_id.clone(),
                display_id: binding.display_id.clone(),
                source_project_id: source_project_id.to_string(),
            },
        },
    };
    serde_json::to_vec(&update).map_err(|diagnostic_discard_error| {
        let diagnostic_discard_cause =
            crate::RuntimeDiagnosticErrorClass::spaces_binding_structure_json_diagnostic_class(
                diagnostic_discard_error.classify(),
            );
        diagnostics.record_runtime_local_failure(
            diagnostic_discard_cause.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            diagnostic_discard_cause,
            false,
        );
        crate::SyncGateRefusal::StructureUpdateEncodeFailed
    })
}

fn encode_surface_binding_removal_structure_update(
    source_project_id: &str,
    binding: &NewSurfaceBinding,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, crate::SyncGateRefusal> {
    let update = SpaceProjectStructureUpdateV1 {
        schema: STRUCTURE_PROJECT_UPDATE_SCHEMA_V1.to_string(),
        kind: SpaceProjectStructureUpdateKindV1::RemoveSurfaceBinding {
            binding: SpaceProjectStructureSurfaceBindingV1 {
                binding_key: binding.binding_key.clone(),
                stream_id: binding.stream_id.clone(),
                display_id: binding.display_id.clone(),
                source_project_id: source_project_id.to_string(),
            },
        },
    };
    serde_json::to_vec(&update).map_err(|diagnostic_discard_error| {
        let diagnostic_discard_cause = crate::JsonFailureSite::SpacesBindingRemoveJson
            .class(diagnostic_discard_error.classify());
        diagnostics.record_runtime_local_failure(
            diagnostic_discard_cause.as_str(),
            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            diagnostic_discard_cause,
            false,
        );
        crate::SyncGateRefusal::StructureUpdateEncodeFailed
    })
}

pub(crate) fn decode_space_project_structure_replay_update(
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    update_bytes: &[u8],
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<Option<SpaceProjectStructureReplayUpdate>, StoreError> {
    if stream_id != SPACE_AUTHORITY_STREAM_ID {
        return Ok(None);
    }
    let update = serde_json::from_slice::<SpaceProjectStructureUpdateV1>(update_bytes).map_err(
        |diagnostic_discard_error| {
            let diagnostic_discard_cause =
                crate::RuntimeDiagnosticErrorClass::spaces_project_replay_json_diagnostic_class(
                    diagnostic_discard_error.classify(),
                );
            diagnostics.record_runtime_local_failure(
                diagnostic_discard_cause.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_cause,
                false,
            );
            StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::SpaceStructureReplayJsonDecode(
                    diagnostic_discard_error.classify(),
                ),
            }
        },
    )?;
    if update.schema != STRUCTURE_PROJECT_UPDATE_SCHEMA_V1 {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }

    match update.kind {
        SpaceProjectStructureUpdateKindV1::UpsertProject { space, project } => {
            if facets_sync::ScopeId::for_space(&space.space_id) != *scope_id
                || facets_sync::ScopeId::for_space(&project.space_id) != *scope_id
                || project.space_id != space.space_id
            {
                return Err(StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                });
            }
            let space = NewHostSpaceStructureRecord {
                space_id: space.space_id,
                display_name: space.display_name,
                color_tone: space.color_tone,
                is_visible: space.is_visible,
                owner_account_subject: space.owner_account_subject,
            };
            let project = NewHostProjectStructureRecord {
                project_id: project.project_id,
                space_id: project.space_id,
                display_name: project.display_name,
                is_pinned: project.is_pinned,
                is_accessible: project.is_accessible,
                visible_order: project.visible_order,
            };
            facets_store::validate_new_host_space_structure_record(&space)
                .inspect_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_REPLAY_SPACE_VALIDATE;
                    diagnostics.record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_step,
                        false,
                    );
                    diagnostics.record_runtime_local_failure(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(diagnostic_discard_error) },
                        false,
                    );
                })
                .and_then(|()| {
                    facets_store::validate_new_host_project_structure_record(&project).inspect_err(
                        |diagnostic_discard_error| {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::SPACES_REPLAY_PROJECT_VALIDATE;
                            diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                            diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(diagnostic_discard_error) },
                                false,
                            );
                        },
                    )
                })
                .map_err(|diagnostic_discard_error| {
                    StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::SpaceStructureReplayValidation(Box::new(diagnostic_discard_error)) }
                })?;
            Ok(Some(SpaceProjectStructureReplayUpdate::UpsertProject {
                space,
                project,
            }))
        }
        SpaceProjectStructureUpdateKindV1::AnnounceSurfaceBinding { binding } => {
            validate_surface_binding_announcement_parts(
                scope_id,
                &binding.source_project_id,
                &binding.binding_key,
                &binding.display_id,
            )?;
            if !surface_stream_id_matches_scope(scope_id, &binding.stream_id) {
                return Err(StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                });
            }
            Ok(Some(
                SpaceProjectStructureReplayUpdate::AnnounceSurfaceBinding {
                    source_project_id: binding.source_project_id,
                    binding: NewSurfaceBinding {
                        scope_id: scope_id.clone(),
                        binding_key: binding.binding_key,
                        stream_id: binding.stream_id,
                        display_id: binding.display_id,
                    },
                },
            ))
        }
        SpaceProjectStructureUpdateKindV1::RemoveSurfaceBinding { binding } => {
            validate_surface_binding_announcement_parts(
                scope_id,
                &binding.source_project_id,
                &binding.binding_key,
                &binding.display_id,
            )?;
            if !surface_stream_id_matches_scope(scope_id, &binding.stream_id) {
                return Err(StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                });
            }
            Ok(Some(
                SpaceProjectStructureReplayUpdate::RemoveSurfaceBinding {
                    binding: NewSurfaceBinding {
                        scope_id: scope_id.clone(),
                        binding_key: binding.binding_key,
                        stream_id: binding.stream_id,
                        display_id: binding.display_id,
                    },
                },
            ))
        }
    }
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub(crate) fn prepare_derived_structure_retained_projection_updates(
        &self,
        space_id: &facets_sync::SpaceId,
        retained: &[facets_store::DerivedStructureRetainedNativeUpdate],
    ) -> Result<Vec<facets_store::DerivedStructureRetainedProjectionUpdate>, StoreError> {
        let scope_id = &facets_sync::ScopeId::for_space(space_id);
        retained
            .iter()
            .map(|update| {
                let schema = serde_json::from_slice::<serde_json::Value>(&update.update_bytes)
                    .map_or_else(|diagnostic_discard_error| { let diagnostic_discard_cause = crate::JsonFailureSite::SpacesRetainedSchemaJson.class(diagnostic_discard_error.classify());
self.diagnostics.record_runtime_local_failure(diagnostic_discard_cause.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_cause, false,); None }, Some)
                    .and_then(|value| value.get("schema").and_then(serde_json::Value::as_str).map(str::to_string));
                let effect = if schema.as_deref()
                    == Some(facets_store::STRUCTURE_SNAPSHOT_SCHEMA_V2)
                {
                    crate::spaces::structure_snapshot_document_baseline::decode_structure_snapshot_v2(
                        space_id,
                        &update.update_bytes,
                    )
                    .map_err(|diagnostic_discard_error| { let diagnostic_discard_cause = crate::RuntimeDiagnosticErrorClass::spaces_retained_snapshot_decode_diagnostic_class(&diagnostic_discard_error);
self.diagnostics.record_runtime_local_failure(diagnostic_discard_cause.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_cause, false,);  { self.diagnostics.record_runtime_local_failure(facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_DERIVED_STRUCTURE_CARRIER_DECODE.as_str(), facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, facets_runtime_foundation::runtime_structure_snapshot_v2_codec_error_class(&diagnostic_discard_error), false); StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::Direct } } })?;
                    facets_store::DerivedStructureRetainedProjectionEffect::Carrier
                } else {
                    let replay = decode_space_project_structure_replay_update(
                        scope_id,
                        SPACE_AUTHORITY_STREAM_ID,
                        &update.update_bytes,
                     self.diagnostics,).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })?
                    .ok_or(StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::Direct })?;
                    match replay {
                        SpaceProjectStructureReplayUpdate::UpsertProject { space, project } => {
                            facets_store::DerivedStructureRetainedProjectionEffect::UpsertProject {
                                space,
                                project,
                            }
                        }
                        SpaceProjectStructureReplayUpdate::AnnounceSurfaceBinding { binding, .. } => {
                            facets_store::DerivedStructureRetainedProjectionEffect::AnnounceSurfaceBinding {
                                binding,
                            }
                        }
                        SpaceProjectStructureReplayUpdate::RemoveSurfaceBinding { binding } => {
                            facets_store::DerivedStructureRetainedProjectionEffect::RemoveSurfaceBinding {
                                binding,
                            }
                        }
                    }
                };
                Ok(facets_store::DerivedStructureRetainedProjectionUpdate {
                    local_sequence: update.local_sequence,
                    update_bytes: update.update_bytes.clone(),
                    effect,
                })
            })
            .collect()
    }

    pub fn apply_received_openmls_projection_update(
        &self,
        space_id: &facets_sync::SpaceId,
        processed: ProcessedOpenMlsSyncApplication,
        relay_sequence: u64,
        origin_id: &str,
    ) -> Result<ProjectionReceiveOutcome, StoreError> {
        let payload = processed.payload();
        let logical_stream_id = payload.stream_id.clone();
        let logical_kind = payload.kind;
        if logical_kind != facets_crypto::EnvelopeKind::Update {
            self.host
                .commit_openmls_sync_application_without_effect(processed, relay_sequence)?;
            return Ok(ProjectionReceiveOutcome::RejectedWithProgress);
        }
        let update = ReplayOpaqueUpdate {
            scope_id: payload.scope_id.clone(),
            stream_id: payload.stream_id.clone(),
            remote_sequence: relay_sequence,
            update_bytes: payload.payload_bytes.clone(),
        };

        let replay_update = match decode_space_project_structure_replay_update(
            &update.scope_id,
            &update.stream_id,
            &update.update_bytes,
            self.diagnostics,
        )
        .inspect_err(|error| {
            self.diagnostics.record_store_error_causes(
                facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error,
            );
        }) {
            Ok(decoded) => decoded,
            Err(StoreError::InvalidEnvelope { .. }) => {
                self.host
                    .commit_openmls_sync_application_without_effect(processed, relay_sequence)?;
                return Ok(ProjectionReceiveOutcome::RejectedWithProgress);
            }
            Err(error) => return Err(error),
        };
        let replay_update = replay_update.ok_or(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        })?;

        let state = processed.into_received_application_state(
            relay_sequence,
            logical_stream_id,
            logical_kind,
        );

        let update = NewOpaqueUpdate {
            scope_id: update.scope_id.clone(),
            stream_id: update.stream_id.clone(),
            expected_after_sequence: None,
            update_bytes: update.update_bytes,
            origin_id: Some(origin_id.to_string()),
        };
        let outcome = match replay_update {
            SpaceProjectStructureReplayUpdate::UpsertProject { space, project } => self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .commit_received_mls_space_project_structure_records(state, space, project, update)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })?,
            SpaceProjectStructureReplayUpdate::AnnounceSurfaceBinding {
                source_project_id,
                binding,
            } => self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .commit_received_mls_surface_binding_announcement(
                    Some(space_id),
                    state,
                    &source_project_id,
                    binding,
                    update,
                )
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })?,
            SpaceProjectStructureReplayUpdate::RemoveSurfaceBinding { binding } => self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .commit_received_mls_surface_binding_deletion(
                    Some(space_id),
                    state,
                    binding,
                    update,
                )
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })?,
        };
        let parked = outcome
            == facets_store::ReceivedMlsApplicationOutcome::AwaitingDependency(
                facets_store::ReceiptDependency::Project,
            );
        if parked {
            self.diagnostics.record_runtime_sync_transition(
                crate::RuntimeDiagnosticStage::REPLAY_PROJECTION_COMMIT,
                "binding-parked",
            );
        }
        if parked
            && self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_document_join_install(space_id)?
                .is_none()
        {
            self.diagnostics.record_runtime_local_failure(
                "product-sync",
                crate::RuntimeDiagnosticStage::REPLAY_PROJECTION_COMMIT,
                crate::RuntimeDiagnosticErrorClass::STRUCTURE_BINDING_PROJECT_MISSING,
                false,
            );
        }
        facets_runtime_foundation::runtime_foundation::runtime_delivery_contracts::received_mls_application_outcome_to_replay(outcome)
            .map(ProjectionReceiveOutcome::Applied)
    }
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    fn publish_existing_surface_binding_announcement(
        &self,
        space_id: &facets_sync::SpaceId,
        source_project_id: &str,
        binding: StoredSurfaceBinding,
    ) -> Result<(), RuntimeStoreAccessError> {
        let grant = self.host.current_local_surface_grant(space_id)?;
        let update_bytes = encode_surface_binding_structure_update(
            source_project_id,
            &new_surface_binding_from_stored(&binding),
            self.diagnostics,
        )
        .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason,
        })?;
        let prepared_publish =
            self.host
                .prepare_publish_authorized_local_opaque_update(NewOpaqueUpdate {
                    scope_id: grant.scope_id,
                    stream_id: SPACE_AUTHORITY_STREAM_ID.to_string(),
                    expected_after_sequence: None,
                    update_bytes,
                    origin_id: Some(STRUCTURE_PROJECT_UPDATE_ORIGIN.to_string()),
                })?;
        let (prepared_update, prepared_outbox_item) = prepared_publish.into_parts();
        let new_binding = new_surface_binding_from_stored(&binding);
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        store
            .create_surface_binding_and_sync_outbox_item(
                Some(space_id),
                new_binding,
                prepared_update,
                prepared_outbox_item,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(())
    }

    fn surface_binding_announcement_exists(
        &self,
        space_id: &facets_sync::SpaceId,
        source_project_id: &str,
        binding: &StoredSurfaceBinding,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let grant = self.host.current_local_surface_grant(space_id)?;
        let expected = encode_surface_binding_structure_update(
            source_project_id,
            &NewSurfaceBinding {
                scope_id: binding.scope_id.clone(),
                binding_key: binding.binding_key.clone(),
                stream_id: binding.stream_id.clone(),
                display_id: binding.display_id.clone(),
            },
            self.diagnostics,
        )
        .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason,
        })?;
        let updates = self.host.replay_opaque_updates(
            &grant.scope_id,
            SPACE_AUTHORITY_STREAM_ID,
            None,
            None,
        )?;
        Ok(updates.iter().any(|update| update.update_bytes == expected))
    }
}

pub(crate) fn project_structure_mutation_denial_reason(
    authority: &facets_runtime_foundation::runtime_foundation::space_grant_contracts::ProjectedSpaceAuthority,
) -> Option<crate::SyncGateRefusal> {
    if !authority.current_role.may_publish() {
        return Some(crate::SyncGateRefusal::Security(
            crate::SecurityFailureCode::SpacePublishDenied,
        ));
    }
    None
}

fn normalize_display_name(value: &str) -> Result<String, SpaceProjectMutationRefusal> {
    let normalized = value.trim();
    if normalized.is_empty() {
        return Err(SpaceProjectMutationRefusal::DisplayNameRequired);
    }
    Ok(normalized.to_string())
}

fn denied_create_space(refusal: SpaceProjectMutationRefusal) -> CreateSpaceResult {
    CreateSpaceResult {
        status: SpaceProjectMutationStatus::Denied,
        space_id: None,
        refusal: Some(refusal),
    }
}

fn unavailable_create_space(refusal: SpaceProjectMutationRefusal) -> CreateSpaceResult {
    CreateSpaceResult {
        status: SpaceProjectMutationStatus::Unavailable,
        space_id: None,
        refusal: Some(refusal),
    }
}

fn replayed_create_space(space_id: facets_sync::SpaceId) -> CreateSpaceResult {
    CreateSpaceResult {
        status: SpaceProjectMutationStatus::Replayed,
        space_id: Some(space_id),
        refusal: None,
    }
}

fn denied_create_project(refusal: SpaceProjectMutationRefusal) -> CreateProjectResult {
    CreateProjectResult {
        status: SpaceProjectMutationStatus::Denied,
        project_id: None,
        refusal: Some(refusal),
    }
}

fn unavailable_create_project(refusal: SpaceProjectMutationRefusal) -> CreateProjectResult {
    CreateProjectResult {
        status: SpaceProjectMutationStatus::Unavailable,
        project_id: None,
        refusal: Some(refusal),
    }
}

fn replayed_create_project(project_id: String) -> CreateProjectResult {
    CreateProjectResult {
        status: SpaceProjectMutationStatus::Replayed,
        project_id: Some(project_id),
        refusal: None,
    }
}

fn project_change(status: SpaceProjectMutationStatus) -> SpaceProjectMutationResult {
    SpaceProjectMutationResult {
        status,
        refusal: None,
    }
}

fn denied_project_change(refusal: SpaceProjectMutationRefusal) -> SpaceProjectMutationResult {
    SpaceProjectMutationResult {
        status: SpaceProjectMutationStatus::Denied,
        refusal: Some(refusal),
    }
}

fn unavailable_project_change(refusal: SpaceProjectMutationRefusal) -> SpaceProjectMutationResult {
    SpaceProjectMutationResult {
        status: SpaceProjectMutationStatus::Unavailable,
        refusal: Some(refusal),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CreateSpaceMutationPayload {
    space_id: facets_sync::SpaceId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CreateProjectMutationPayload {
    project_id: String,
}

fn replayed_create_space_result(
    store: &mut dyn crate::LocalRuntimeStore,
    ledger_request: &ShellMutationRequest,
) -> Result<Option<CreateSpaceResult>, StoreError> {
    let Some(stored) = store.load_shell_mutation_replay(ledger_request)? else {
        return Ok(None);
    };
    let payload = parse_create_space_payload(&stored)?;
    Ok(Some(replayed_create_space(payload.space_id)))
}

fn replayed_create_project_result(
    store: &mut dyn crate::LocalRuntimeStore,
    ledger_request: &ShellMutationRequest,
) -> Result<Option<CreateProjectResult>, StoreError> {
    let Some(stored) = store.load_shell_mutation_replay(ledger_request)? else {
        return Ok(None);
    };
    let payload = parse_create_project_payload(&stored)?;
    Ok(Some(replayed_create_project(payload.project_id)))
}

fn parse_create_space_payload(
    stored: &StoredShellMutationLedgerEntry,
) -> Result<CreateSpaceMutationPayload, StoreError> {
    parse_host_mutation_envelope::<CreateSpaceMutationPayload>(&stored.response_envelope_json)?
        .payload
        .ok_or({
            StoreError::Validation(
                facets_store::StoreValidationFailure::CreateSpaceReplayPayloadMissing,
            )
        })
}

fn parse_create_project_payload(
    stored: &StoredShellMutationLedgerEntry,
) -> Result<CreateProjectMutationPayload, StoreError> {
    parse_host_mutation_envelope::<CreateProjectMutationPayload>(&stored.response_envelope_json)?
        .payload
        .ok_or({
            StoreError::Validation(
                facets_store::StoreValidationFailure::CreateProjectReplayPayloadMissing,
            )
        })
}

fn record_create_space_mutation(
    store: &mut dyn crate::LocalRuntimeStore,
    ledger_request: ShellMutationRequest,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    record_applied_host_mutation_with_payload(
        store,
        ledger_request,
        Some(CreateSpaceMutationPayload {
            space_id: space_id.clone(),
        }),
    )?;
    Ok(())
}

fn record_create_project_mutation(
    store: &mut dyn crate::LocalRuntimeStore,
    ledger_request: ShellMutationRequest,
    project_id: &str,
) -> Result<(), StoreError> {
    record_applied_host_mutation_with_payload(
        store,
        ledger_request,
        Some(CreateProjectMutationPayload {
            project_id: project_id.to_string(),
        }),
    )?;
    Ok(())
}

fn founder_space_device_label(client_mutation_id: &str) -> String {
    let digest = facets_crypto::space_structure_client_mutation_id_sha256_hex(
        "create-space-founder-device-label",
        client_mutation_id,
    );
    format!(
        "{}{}",
        facets_crypto::SPACE_DEVICE_LABEL_PREFIX,
        &digest[..32]
    )
}

fn deterministic_structure_client_id(
    prefix: &str,
    domain: &str,
    client_mutation_id: &str,
) -> String {
    let suffix =
        facets_crypto::space_structure_client_mutation_id_sha256_hex(domain, client_mutation_id);
    format!("{prefix}-client-{suffix}")
}

fn new_surface_binding_from_stored(binding: &StoredSurfaceBinding) -> NewSurfaceBinding {
    NewSurfaceBinding {
        scope_id: binding.scope_id.clone(),
        binding_key: binding.binding_key.clone(),
        stream_id: binding.stream_id.clone(),
        display_id: binding.display_id.clone(),
    }
}

fn validate_surface_binding_announcement_parts(
    scope_id: &facets_sync::ScopeId,
    source_project_id: &str,
    binding_key: &str,
    display_id: &str,
) -> Result<(), StoreError> {
    if scope_id.trim().is_empty()
        || source_project_id.trim().is_empty()
        || binding_key.trim().is_empty()
        || binding_key.contains('\0')
        || display_id.trim().is_empty()
    {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }
    let mut parts = binding_key.split(':');
    let binding_family = parts.next().ok_or(StoreError::InvalidEnvelope {
        cause: facets_store::StoreEnvelopeCause::Direct,
    })?;
    let key_scope_id = parts.next().ok_or(StoreError::InvalidEnvelope {
        cause: facets_store::StoreEnvelopeCause::Direct,
    })?;
    let key_source_project_id = parts.next().ok_or(StoreError::InvalidEnvelope {
        cause: facets_store::StoreEnvelopeCause::Direct,
    })?;
    let key_display_id = parts.next().ok_or(StoreError::InvalidEnvelope {
        cause: facets_store::StoreEnvelopeCause::Direct,
    })?;
    if binding_family.trim().is_empty()
        || parts.next().is_some()
        || key_scope_id != scope_id
        || key_source_project_id != source_project_id
        || key_display_id != display_id
    {
        return Err(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

fn source_project_id_from_surface_binding(
    scope_id: &facets_sync::ScopeId,
    binding: &StoredSurfaceBinding,
) -> Option<String> {
    let mut parts = binding.binding_key.split(':');
    let _binding_family = parts.next()?;
    let key_scope_id = parts.next()?;
    let source_project_id = parts.next()?;
    let display_id = parts.next()?;
    if parts.next().is_some()
        || key_scope_id != scope_id
        || display_id != binding.display_id
        || source_project_id.trim().is_empty()
    {
        return None;
    }
    Some(source_project_id.to_string())
}

fn surface_stream_id_matches_scope(scope_id: &facets_sync::ScopeId, stream_id: &str) -> bool {
    let Some(rest) = stream_id.strip_prefix("local-surface:") else {
        return false;
    };
    let Some((stream_scope_id, suffix)) = rest.split_once(':') else {
        return false;
    };
    stream_scope_id == scope_id && !suffix.trim().is_empty() && !suffix.contains('\0')
}

fn validate_project_reorder_request(
    existing: &[StoredHostProjectStructureRecord],
    ordered_project_ids: &[String],
) -> Result<(), SpaceProjectMutationRefusal> {
    if existing.len() != ordered_project_ids.len() {
        return Err(SpaceProjectMutationRefusal::ProjectOrderStale);
    }
    let existing_ids = existing
        .iter()
        .map(|record| record.project_id.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let mut requested_ids = std::collections::BTreeSet::new();
    for project_id in ordered_project_ids {
        if project_id.trim().is_empty() || project_id.contains('\0') {
            return Err(SpaceProjectMutationRefusal::ProjectOrderInvalid);
        }
        if !requested_ids.insert(project_id.as_str()) {
            return Err(SpaceProjectMutationRefusal::ProjectOrderInvalid);
        }
        if !existing_ids.contains(project_id.as_str()) {
            return Err(SpaceProjectMutationRefusal::ProjectOrderStale);
        }
    }
    Ok(())
}

pub use facets_runtime_foundation::runtime_foundation::space_mutation_contracts::{
    CreateProjectRequest, CreateProjectResult, CreateSpaceRequest, CreateSpaceResult,
    SpaceProjectMutationRefusal, SpaceProjectMutationStatus,
};
