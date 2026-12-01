use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::RuntimeProductSyncContext;
use crate::{
    AsyncMlsArtifactReadTransport, AuthenticatedTerminalSelfRemovalCommit, MlsArtifactReceiveError,
    RuntimeCloudSessionRequestFence, RuntimeStoreAccessError, RuntimeSyncConfig,
    RuntimeSyncStartError,
};
use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::MembershipAuthorityCatchupProgress;
use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::{
    AuthorityFrontierStepProgress, MembershipAuthorityCatchupContext,
    MembershipAuthorityCatchupError, MembershipSyncProgressObservation,
};
use facets_runtime_foundation::PersistedSpaceGrantObservation;
use facets_sync::{AsyncRelayTransport, RelayClientError, SyncAuthorityState};

pub trait SpacesMlsPublicationHost {
    fn authorize_prepared_runtime_control_epoch_transition(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        prepared: &facets_runtime_foundation::PreparedRuntimeControlEpochTransition,
        lock_error_state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<(), crate::RuntimeStoreAccessError>;

    fn prepare_runtime_control_epoch_transition(
        &self,
        keying_epoch: facets_crypto::OpenMlsVerifiedEpochAdvance,
        authority: facets_store::NewSyncAuthorityState,
        grant_provenance: Option<facets_store::NewAuthorityGrantProvenanceRecord>,
        frozen_native_relay_sequence: Option<u64>,
        artifact_uploads: Vec<facets_store::NewSyncMlsArtifactUpload>,
        keying_created_at_unix_ms: u64,
    ) -> Result<
        facets_runtime_foundation::PreparedRuntimeControlEpochTransition,
        crate::RuntimeStoreAccessError,
    >;
    fn prepare_space_closure_control_epoch_transition(
        &self,
        keying_epoch: facets_crypto::OpenMlsVerifiedEpochAdvance,
        authority: facets_store::NewSyncAuthorityState,
        artifact: facets_store::NewSyncMlsArtifactUpload,
        job: &facets_store::StoredSpaceMembershipReconciliationJob,
    ) -> Result<
        facets_runtime_foundation::PreparedRuntimeControlEpochTransition,
        crate::RuntimeStoreAccessError,
    >;
}

pub trait SpacesStructureExchangeHost {
    fn current_persisted_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::RuntimeSyncStartError,
    >;
    fn enroll_space_derived_streams_if_absent(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, crate::RuntimeStoreAccessError>;
    fn join_bundle_sealer(
        &self,
        grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        target_epoch: u64,
        signer: facets_crypto::OpenMlsDeviceSigningKeyPair,
    ) -> Result<facets_runtime_foundation::JoinBundleSealer, facets_store::StoreError>;
    fn join_bundle_files_tree_state(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<u8>, crate::FilesRuntimeError>;
    fn project_current_space_authority(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<facets_runtime_foundation::runtime_foundation::space_grant_contracts::ProjectedSpaceAuthority, crate::RuntimeStoreAccessError>;
    fn space_cleanup_status(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<&'static str>, facets_store::StoreError>;
}

pub trait SpacesAdmissionExecutionHost {
    fn background_enqueue_membership_retry_notification(
        &self,
        notification_id: String,
        space_id: facets_sync::SpaceId,
        route_path: String,
        title: String,
        body: String,
        action_id: String,
    ) -> Result<(), crate::BackgroundDenial>;

    fn spaces_enqueue_member_removal_stuck_notice(
        &self,
        space_id: facets_sync::SpaceId,
        removal_job_id: &str,
    ) -> Result<(), crate::BackgroundDenial>;

    fn replay_opaque_updates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<facets_store::StoredOpaqueUpdate>, facets_store::StoreError>;
    fn select_created_space_grant(
        &self,
        grant: crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
    ) -> Result<(), &'static str>;
    fn clear_deleted_space_selection(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), &'static str>;
}

pub trait SpacesRuntimeHost:
    facets_runtime_foundation::SpaceAccessEventDispatch
    + crate::runtime_capabilities::RuntimeHostLocalRoot
    + facets_runtime_foundation::RuntimeUnixClockAccess
    + crate::runtime_capabilities::SpaceAuthorityChangeDelivery
    + crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    + crate::runtime_capabilities::RuntimeRemoteChangePresentation
    + crate::runtime_capabilities::RuntimeSyncProgressCourierAccess
    + SpacesStructureReceiveCourierHost
    + Sync
    + crate::runtime_capabilities::RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeRelayAccess
    + crate::runtime_capabilities::RuntimeMlsApplicationCommitAccess
    + SpacesMlsPublicationHost
    + SpacesStructureExchangeHost
    + SpacesAdmissionExecutionHost
    + SpacesMembershipRecoveryHost
    + crate::runtime_capabilities::RuntimeRemoteAccountAuthority
    + crate::runtime_capabilities::RuntimeDeviceAuthorityAccess
    + crate::runtime_capabilities::RuntimeLocalOpaquePublicationAccess
    + crate::runtime_capabilities::RuntimeDerivedStreamAccess
    + crate::runtime_capabilities::RuntimeHostLocalRoot
    + crate::runtime_capabilities::RuntimeAccountRecordSealing
{
    fn spaces_security_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, facets_runtime_foundation::SecurityFailure>;
    fn spaces_validate_publish_authority(
        &self,
        binding: &facets_runtime_foundation::RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
    ) -> Result<(), facets_runtime_foundation::SecurityFailure>;
    fn spaces_recovery_proof_epoch(&self) -> ([u8; 16], u64);
    fn spaces_consume_recovery_proof(
        &self,
        proof: &crate::RuntimeRecoveryPhraseFreshProof,
    ) -> Result<(), facets_runtime_foundation::FreshProofRequired>;
    fn spaces_admission_lease_received_at(&self, mutation: &str) -> Option<std::time::Instant>;
    fn spaces_clear_admission_lease(&self, mutation: &str);
    fn spaces_upload_join_bundle_parts(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        space_id: &facets_sync::SpaceId,
        request: &facets_sync::SpaceAdmissionDocumentPartsUploadRequest,
    ) -> Result<facets_sync::SpaceAdmissionDocumentPartsUploadResponse, facets_sync::RelayClientError>;
    fn spaces_fetch_join_bundle_lane_heads(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        scope_id: &facets_sync::ScopeId,
        native_lane_id: &str,
        document_lane_id: &str,
    ) -> Result<facets_runtime_foundation::JoinBundleLaneHeads, facets_sync::RelayClientError>;
    fn spaces_list_join_bundle_parts(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
    ) -> Result<Vec<facets_sync::SpaceAdmissionDocumentPartListing>, facets_sync::RelayClientError>;
    fn spaces_delete_own_unfinished_join_bundle_parts(
        &self,
        configured: &facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        parts: Vec<facets_sync::SpaceAdmissionDocumentPartDigest>,
    ) -> Result<(), facets_sync::RelayClientError>;

    fn spaces_record_sync_progress_fixed_cause(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    );
    fn spaces_removal_proof_window_elapsed(
        &self,
        now_unix_ms: u64,
        first_observed_unix_ms: Option<u64>,
    ) -> bool;
    fn spaces_classify_document_lane_admission(
        &self,
        facts: facets_runtime_foundation::DocumentLaneAdmissionFacts,
    ) -> facets_runtime_foundation::DocumentLaneAdmissionPhase;
    fn spaces_package_mls_commit_artifact_upload(
        &self,
        identity: facets_runtime_foundation::MlsCommitStreamIdentity<'_>,
        commit_bytes: Vec<u8>,
        trigger: facets_runtime_foundation::MlsCommitArtifactTrigger,
    ) -> Result<
        facets_store::NewSyncMlsArtifactUpload,
        facets_runtime_foundation::MlsCommitArtifactPackagingRejected,
    >;
    fn spaces_removal_freeze_head_stream_ids(
        &self,
        space_id: &facets_sync::SpaceId,
        native_stream_id: &str,
    ) -> [String; 2];
    fn spaces_removal_manifest_signed_message(
        &self,
        manifest: &facets_sync::RemovalManifest,
        remover_device_id: &str,
    ) -> Vec<u8>;
    fn spaces_next_local_surface_stream_id(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<String, facets_runtime_foundation::RuntimeStoreAccessError>;
    fn spaces_submit_artifacts_from_candidate_upload(
        &self,
        upload: &facets_store::NewSyncMlsArtifactUpload,
    ) -> Result<Vec<facets_sync::SubmitMlsArtifact>, facets_store::StoreError>;
    fn spaces_runtime_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<facets_runtime_foundation::SpaceSyncGrant, facets_runtime_foundation::SecurityFailure>;
    fn spaces_is_pre_admitted_expiry_removal(&self, client_mutation_id: &str) -> bool;
    fn spaces_sync_store_error_to_start_error(
        &self,
        error: facets_store::StoreError,
    ) -> facets_runtime_foundation::RuntimeSyncStartError;
    fn spaces_files_runtime_error_to_store_access(
        &self,
        error: facets_runtime_foundation::FilesRuntimeError,
    ) -> crate::RuntimeStoreAccessError;
    fn clear_removed_space_runtime_selection(&self, removed_space_id: &facets_sync::SpaceId);
    fn refresh_membership_runtime_selection(
        &self,
        authority: &facets_store::NewSyncAuthorityState,
    ) -> Result<(), facets_store::StoreError>;
}

pub trait SpacesStructureReceiveCourierHost {}

pub trait SpacesMembershipRecoveryHost {
    fn sign_account_scope_closed_notice(
        &self,
        envelope: facets_crypto::ScopeClosedNotice,
    ) -> Result<
        Result<facets_crypto::SignedScopeClosedNotice, facets_crypto::ScopeClosedNoticeError>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    >;
    fn load_sync_authority_from_store(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<SyncAuthorityState, RuntimeSyncStartError>;
    fn request_space_frozen_head_catch_up_pulls(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    );
    fn spaces_request_claimed_invite_admission_retry(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    );
    fn apply_local_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        closed_at_epoch: u64,
    ) -> Result<(), MlsArtifactReceiveError>;
    fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, RuntimeStoreAccessError>;
    fn membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError>;
    fn membership_lifecycle_product_sync_context_for_grant(
        &self,
        grant: SpaceSyncGrant,
    ) -> Result<RuntimeProductSyncContext, RuntimeSyncStartError>;
    fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<AuthenticatedTerminalSelfRemovalCommit>, MlsArtifactReceiveError>;
    fn apply_authenticated_terminal_self_removal_commit(
        &self,
        proof: AuthenticatedTerminalSelfRemovalCommit,
    ) -> Result<(), MlsArtifactReceiveError>;
    fn observe_sync_progress_membership(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<MembershipSyncProgressObservation, RuntimeSyncStartError>;
    fn authority_catchup_context_for_grant(
        &self,
        grant: SpaceSyncGrant,
    ) -> Result<MembershipAuthorityCatchupContext, RuntimeSyncStartError>;
    fn advance_next_authority_frontier_step_after_entitled_replay_with_transport_async<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        budget: &mut facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RecoveryWallBudget,
    ) -> impl std::future::Future<
        Output = Result<AuthorityFrontierStepProgress, MembershipAuthorityCatchupError>,
    >
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized;
    fn observe_membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<PersistedSpaceGrantObservation, RuntimeSyncStartError>;
    fn clear_current_cloud_session_after_sync_progress_auth_rejection(
        &self,
        auth_rejected: bool,
        cloud_session_fence: &RuntimeCloudSessionRequestFence,
    );
    fn drain_scoped_invite_upload_for_sync_progress<T>(
        &self,
        transport: T,
        space_id: facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> impl std::future::Future<
        Output = Result<
            Result<
                facets_runtime_foundation::InviteRelayPackageUploadSyncProgressOutcome,
                tokio::task::JoinError,
            >,
            facets_runtime_foundation::SyncProgressExecutorHandoff,
        >,
    >
    where
        T: crate::InvitePackageRelayTransport<Error = RelayClientError> + Send + 'static;
    fn advance_next_authority_frontier_for_sync_progress_with_transport_async<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        budget: &mut facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RecoveryWallBudget,
    ) -> impl std::future::Future<
        Output = Result<
            MembershipAuthorityCatchupProgress,
            facets_runtime_foundation::SyncProgressExecutorHandoff,
        >,
    >
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized;
}
