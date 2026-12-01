use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{LocalRuntimeStore, RuntimeStoreAccessError, RuntimeSyncStartError};
use facets_store::{NewSyncAuthorityState, StoreError, StoredSpaceMembershipReconciliationJob};

pub trait MlsSyncPublicationHost {
    fn ensure_local_surface_sync_alignment_for_stream(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeStoreAccessError>;
    fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), RuntimeSyncStartError>;
    fn local_surface_stream_is_bound(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<bool, RuntimeStoreAccessError>;
    fn persisted_active_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError>;
    fn persisted_space_grant_for_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError>;
}

pub trait MlsSpaceAdmissionHost {
    fn pre_admitted_invite_deadline(
        &self,
        invite_id: &str,
    ) -> Result<Option<(u64, Option<String>)>, RuntimeStoreAccessError>;
    fn space_closure_worker_grant(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError>;
    fn install_bootstrapped_space_grant(&self, grant: SpaceSyncGrant);
}

pub trait MlsControlPersistenceHost:
    crate::runtime_capabilities::RuntimeReplayDiagnosticsAccess
{
    fn authorize_runtime_authored_sync_authority_persistence(
        &self,
        store: &mut dyn LocalRuntimeStore,
        current_authority: &facets_store::SyncStreamAuthorityState,
        next_authority: &NewSyncAuthorityState,
    ) -> Result<(), StoreError>;
}

pub trait MlsRuntimeHost:
    facets_runtime_foundation::SpaceAccessEventDispatch
    + facets_runtime_foundation::RuntimeUnixClockAccess
    + MlsEpochCourierHost
    + crate::runtime_capabilities::RuntimeProviderAvailability
    + crate::runtime_capabilities::RuntimeHostLocalRoot
    + MlsSyncPublicationHost
    + MlsSpaceAdmissionHost
    + MlsControlPersistenceHost
    + facets_runtime_foundation::RuntimeSpaceAuthorityGuard
{
    fn ensure_local_store_open(&self) -> Result<(), RuntimeStoreAccessError>;
    fn authorize_local_opaque_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), RuntimeStoreAccessError>;
    fn space_grant_authority_context(&self) -> Result<(RuntimeAccountBinding, String), facets_runtime_foundation::runtime_foundation::space_grant_contracts::SpaceGrantAuthorityError>;
    fn record_runtime_relay_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &impl facets_runtime_foundation::runtime_foundation::sync_invite_package_relay_vocabulary::InvitePackageRelayFailure,
    );
    fn current_security_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, facets_runtime_foundation::SecurityFailure>;
    fn source_project_id_from_binding(
        &self,
        scope_id: &facets_sync::ScopeId,
        binding: &facets_store::StoredSurfaceBinding,
    ) -> Option<String>;
    fn project_document_binding_prefix(&self) -> &'static str;

    fn map_trust_pin_persistence_error(&self, error: TrustPinStoreError) -> StoreError;
    fn claimed_invite_already_applied(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        invite: &ClaimedInviteProcessingCandidate,
    ) -> Result<bool, StoreError>;
}

pub trait MlsEpochCourierHost {
    fn accept_transport_relay_history_generation<T>(
        &self,
        transport: &T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<String>,
        facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn apply_replay_control_envelope_after_mls_keying(
        &self,
        store: facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: facets_sync::ReplayControlEnvelope,
        payload: facets_runtime_foundation::runtime_foundation::runtime_control_contracts::RuntimeControlEnvelopePayload,
        current_authority: facets_store::StoredSyncAuthorityState,
        received_application: facets_store::ReceivedMlsApplicationState,
        received_commit_keying: Option<facets_store::NewSyncMlsKeyingTransition>,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError>;
    fn authenticate_terminal_self_removal_commit(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removed_at_epoch: u64,
        commit_payload: &[u8],
        closure: Option<facets_crypto::OpenMlsSpaceClosureMarker>,
        update_path_present: bool,
        retired_by_own_device: bool,
    ) -> Result<crate::AuthenticatedTerminalSelfRemovalCommit, crate::MlsArtifactReceiveError>;
    fn bind_persisted_relay_history_generation<T>(
        &self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<String>,
        facets_sync::ReplayApplyError<T::Error, crate::RuntimeStoreAccessError>,
    >
    where
        T: facets_sync::AsyncRelayTransport + ?Sized;
    fn ensure_sync_generations_current(
        &self,
        generation: Option<u64>,
        live_generation: Option<u64>,
    ) -> Result<(), facets_store::StoreError>;
    fn existing_device_commit_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
    ) -> Result<bool, crate::MlsArtifactReceiveError>;
    fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::AuthenticatedTerminalSelfRemovalCommit>, crate::MlsArtifactReceiveError>;
    fn read_device_mls_artifacts_after_epoch_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        since_epoch_exclusive: Option<u64>,
        transport: &mut T,
    ) -> impl std::future::Future<
        Output = Result<
            facets_sync::ReadMlsArtifactsForDeviceResponse,
            crate::MlsArtifactReceiveError,
        >,
    >
    where
        T: crate::AsyncMlsArtifactReadTransport + ?Sized;
    fn read_existing_device_mls_artifacts_with_transport_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
    ) -> impl std::future::Future<
        Output = Result<
            facets_sync::ReadMlsArtifactsForDeviceResponse,
            crate::MlsArtifactReceiveError,
        >,
    >
    where
        T: crate::AsyncMlsArtifactReadTransport + ?Sized;
    fn resolve_removal_boundaries_before_merge_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> impl std::future::Future<Output = Result<(), crate::MlsArtifactReceiveError>>
    where
        T: facets_sync::AsyncRelayTransport<Error = crate::RelayClientError> + ?Sized;
    fn verify_admitted_participants_against_published_assertions(
        &self,
        current_authority: &facets_store::SyncStreamAuthorityState,
        next_authority: &facets_store::SyncStreamAuthorityState,
    ) -> Result<
        facets_runtime_foundation::AdmittedParticipantIdentityVerdict,
        facets_store::StoreError,
    >;
    fn authorize_received_openmls_removals(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        parent_epoch: u64,
        removals: &[facets_crypto::OpenMlsRemovalProposal],
        closure: Option<&facets_crypto::OpenMlsAuthenticatedSpaceClosure>,
    ) -> Result<(), facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::ReceivedCommitAuthorizationError>;
    fn validate_received_removal_manifest(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        previous_epoch: u64,
        artifact: &facets_sync::StoredMlsArtifact,
        removals: &[facets_crypto::OpenMlsRemovalProposal],
        closure: Option<&facets_crypto::OpenMlsAuthenticatedSpaceClosure>,
    ) -> Result<Vec<facets_sync::ScopeFrozenRelayHead>, crate::MlsArtifactReceiveError>;
    fn unresolved_removal_cutoff(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        frozen_heads: &[facets_sync::ScopeFrozenRelayHead],
        removes_this_device: bool,
    ) -> Result<
        Option<
            facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::FrozenHeadAhead,
        >,
        crate::MlsArtifactReceiveError,
    >;
}

use facets_runtime_foundation::runtime_foundation::{
    account_contracts::RuntimeAccountBinding,
    background_delivery_contracts::ClaimedInviteProcessingCandidate,
};
use facets_store::TrustPinStoreError;
