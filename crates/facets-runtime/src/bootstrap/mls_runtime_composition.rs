use crate::mls::MlsEpochCourierHost;
use crate::mls::{
    MlsControlPersistenceHost, MlsRuntimeHost, MlsSpaceAdmissionHost, MlsSyncPublicationHost,
    RuntimeMls,
};
use crate::FacetsRuntime;
use facets_runtime_foundation::runtime_authority::selection_lifecycle::select_runtime_space;

impl FacetsRuntime {
    pub fn mls(&self) -> RuntimeMls<'_, Self> {
        RuntimeMls::new(
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            &self.host_vault_material,
            &self.openmls_application_diagnostics,
            self,
        )
    }
}

use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{LocalRuntimeStore, RuntimeStoreAccessError, RuntimeSyncStartError};
use facets_store::{NewSyncAuthorityState, StoreError, StoredSpaceMembershipReconciliationJob};

impl MlsSyncPublicationHost for FacetsRuntime {
    fn ensure_local_surface_sync_alignment_for_stream(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        self.ensure_local_surface_sync_alignment_for_stream(scope_id, stream_id, accepted_epoch)
    }
    fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), RuntimeSyncStartError> {
        self.ensure_product_service_sync_gates(scope_id, stream_id, accepted_epoch)
    }
    fn local_surface_stream_is_bound(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let binding = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .load_surface_binding_by_stream(scope_id, stream_id)
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(binding.is_some())
    }
    fn persisted_active_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        self.persisted_active_space_grant_for_sync_path(scope_id, stream_id)
    }
    fn persisted_space_grant_for_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError> {
        self.persisted_space_grant_for_authority(scope_id, stream_id, accepted_epoch)
    }
}

impl MlsSpaceAdmissionHost for FacetsRuntime {
    fn pre_admitted_invite_deadline(
        &self,
        invite_id: &str,
    ) -> Result<Option<(u64, Option<String>)>, RuntimeStoreAccessError> {
        self.invites().pre_admitted_invite_deadline(invite_id)
    }
    fn space_closure_worker_grant(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        self.spaces().space_closure_worker_grant(job)
    }
    fn install_bootstrapped_space_grant(&self, grant: SpaceSyncGrant) {
        let active_space_id = grant.space_id.clone();
        {
            let mut state = self
                .authority
                .lock_transition_state()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let mut selection = self
                .authority
                .lock_transition_selection()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let next_state = select_runtime_space(&mut selection, grant, *state);
            *state = next_state;
            if matches!(
                next_state,
                crate::runtime_foundation::command_status::LocalRuntimeState::Locked
                    | crate::runtime_foundation::command_status::LocalRuntimeState::Error
            ) {
                return;
            }
        }
        if let Err(error) = self
            .spaces()
            .reconcile_surface_bindings_for_space(&active_space_id)
        {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::JOINER_BOOTSTRAP_SURFACE_RECONCILE,
                    error.diagnostic_class(),
                ),
            );
        }
    }
}

impl MlsControlPersistenceHost for FacetsRuntime {
    fn authorize_runtime_authored_sync_authority_persistence(
        &self,
        store: &mut dyn LocalRuntimeStore,
        current_authority: &facets_store::SyncStreamAuthorityState,
        next_authority: &NewSyncAuthorityState,
    ) -> Result<(), StoreError> {
        self.runtime_control()
            .authorize_runtime_authored_sync_authority_persistence(
                store,
                current_authority,
                next_authority,
            )
    }
}

impl MlsEpochCourierHost for FacetsRuntime {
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
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.ordered_lane_engine()
            .accept_transport_relay_history_generation(transport, scope_id, stream_id)
    }
    fn apply_replay_control_envelope_after_mls_keying(
        &self,
        store: crate::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: facets_sync::ReplayControlEnvelope,
        payload: crate::runtime_control::RuntimeControlEnvelopePayload,
        current_authority: facets_store::StoredSyncAuthorityState,
        received_application: facets_store::ReceivedMlsApplicationState,
        received_commit_keying: Option<facets_store::NewSyncMlsKeyingTransition>,
    ) -> Result<facets_sync::ReplayAppendOutcome, facets_store::StoreError> {
        self.apply_replay_control_envelope_after_mls_keying(
            store,
            control,
            payload,
            current_authority,
            received_application,
            received_commit_keying,
        )
    }
    fn authenticate_terminal_self_removal_commit(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removed_at_epoch: u64,
        commit_payload: &[u8],
        closure: Option<facets_crypto::OpenMlsSpaceClosureMarker>,
        update_path_present: bool,
        retired_by_own_device: bool,
    ) -> Result<crate::sync::space_membership_mls_artifact_transport::AuthenticatedTerminalSelfRemovalCommit, crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError>{
        self.sync_authority_progression()
            .authenticate_terminal_self_removal_commit(
                scope_id,
                stream_id,
                removed_at_epoch,
                commit_payload,
                closure,
                update_path_present,
                retired_by_own_device,
            )
    }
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
        T: facets_sync::AsyncRelayTransport + ?Sized,
    {
        self.ordered_lane_engine()
            .bind_persisted_relay_history_generation(transport, scope_id, stream_id)
    }
    fn ensure_sync_generations_current(
        &self,
        generation: Option<u64>,
        live_generation: Option<u64>,
    ) -> Result<(), facets_store::StoreError> {
        self.ordered_lane_engine()
            .ensure_sync_generations_current(generation, live_generation)
    }
    fn existing_device_commit_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
    ) -> Result<bool, crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError>
    {
        self.sync_authority_progression()
            .existing_device_commit_already_applied(scope_id, stream_id, artifact)
    }
    fn load_deferred_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<crate::sync::space_membership_mls_artifact_transport::AuthenticatedTerminalSelfRemovalCommit>, crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError>{
        self.load_deferred_space_closure(scope_id, stream_id)
    }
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
            crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError,
        >,
    >
    where
        T: crate::sync::space_membership_mls_artifact_transport::AsyncMlsArtifactReadTransport
            + ?Sized,
    {
        async move {
            self.sync_authority_progression()
                .read_device_mls_artifacts_after_epoch_async(
                    scope_id,
                    stream_id,
                    target_device_id,
                    since_epoch_exclusive,
                    transport,
                )
                .await
        }
    }
    fn read_existing_device_mls_artifacts_with_transport_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        target_device_id: &str,
        transport: &mut T,
    ) -> impl std::future::Future<
        Output = Result<
            facets_sync::ReadMlsArtifactsForDeviceResponse,
            crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError,
        >,
    >
    where
        T: crate::sync::space_membership_mls_artifact_transport::AsyncMlsArtifactReadTransport
            + ?Sized,
    {
        async move {
            self.sync_authority_progression()
                .read_existing_device_mls_artifacts_with_transport_async(
                    scope_id,
                    stream_id,
                    target_device_id,
                    transport,
                )
                .await
        }
    }
    fn resolve_removal_boundaries_before_merge_async<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
        transport: &mut T,
        live_generation: Option<u64>,
    ) -> impl std::future::Future<
        Output = Result<
            (),
            crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError,
        >,
    >
    where
        T: facets_sync::AsyncRelayTransport<Error = crate::RelayClientError> + ?Sized,
    {
        async move {
            Box::pin(
                self.sync_authority_progression()
                    .resolve_removal_boundaries_before_merge_async(
                        scope_id,
                        stream_id,
                        artifact,
                        transport,
                        live_generation,
                    ),
            )
            .await
        }
    }
    fn verify_admitted_participants_against_published_assertions(
        &self,
        current_authority: &facets_store::SyncStreamAuthorityState,
        next_authority: &facets_store::SyncStreamAuthorityState,
    ) -> Result<
        crate::identity::identity_admission_assertion_gate::AdmittedParticipantIdentityVerdict,
        facets_store::StoreError,
    > {
        self.identity()
            .verify_admitted_participants_against_published_assertions(
                current_authority,
                next_authority,
            )
    }
    fn authorize_received_openmls_removals(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        parent_epoch: u64,
        removals: &[facets_crypto::OpenMlsRemovalProposal],
        closure: Option<&facets_crypto::OpenMlsAuthenticatedSpaceClosure>,
    ) -> Result<(), crate::spaces::space_membership_authorization::ReceivedCommitAuthorizationError>
    {
        crate::spaces::RuntimeSpaces::lifecycle_authorize_received_openmls_removals(
            &self.spaces(),
            scope_id,
            stream_id,
            parent_epoch,
            removals,
            closure,
        )
    }
    fn validate_received_removal_manifest(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        previous_epoch: u64,
        artifact: &facets_sync::StoredMlsArtifact,
        removals: &[facets_crypto::OpenMlsRemovalProposal],
        closure: Option<&facets_crypto::OpenMlsAuthenticatedSpaceClosure>,
    ) -> Result<
        Vec<facets_sync::ScopeFrozenRelayHead>,
        crate::sync::space_membership_mls_artifact_transport::MlsArtifactReceiveError,
    > {
        self.mls().validate_removal_manifest_from_authority(
            scope_id,
            stream_id,
            previous_epoch,
            artifact,
            removals,
            closure,
        )
    }
    fn unresolved_removal_cutoff(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        frozen_heads: &[facets_sync::ScopeFrozenRelayHead],
        removes_this_device: bool,
    ) -> Result<
        Option<crate::sync::removed_device_row_line::FrozenHeadAhead>,
        crate::MlsArtifactReceiveError,
    > {
        crate::sync::removed_device_row_line::unresolved_removal_cutoff(
            &self.diagnostics,
            &self.store,
            scope_id,
            stream_id,
            frozen_heads,
            removes_this_device,
        )
    }
}

use facets_runtime_foundation::runtime_foundation::{
    account_contracts::RuntimeAccountBinding,
    background_delivery_contracts::ClaimedInviteProcessingCandidate,
};
use facets_store::TrustPinStoreError;

impl MlsRuntimeHost for FacetsRuntime {
    fn ensure_local_store_open(&self) -> Result<(), RuntimeStoreAccessError> {
        self.ensure_local_store_open()
    }
    fn authorize_local_opaque_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.authorize_local_opaque_path(scope_id, stream_id)
    }
    fn space_grant_authority_context(&self) -> Result<(RuntimeAccountBinding, String), facets_runtime_foundation::runtime_foundation::space_grant_contracts::SpaceGrantAuthorityError>{
        self.space_grant_authority_context()
    }
    fn record_runtime_relay_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &impl facets_runtime_foundation::runtime_foundation::sync_invite_package_relay_vocabulary::InvitePackageRelayFailure,
    ) {
        crate::runtime_capabilities::RuntimeRelayAccess::record_runtime_relay_failure(
            self, operation, stage, error,
        )
    }
    fn current_security_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, facets_runtime_foundation::SecurityFailure>
    {
        self.security.current_context()
    }
    fn source_project_id_from_binding(
        &self,
        scope_id: &facets_sync::ScopeId,
        binding: &facets_store::StoredSurfaceBinding,
    ) -> Option<String> {
        crate::spaces::projection_snapshots::source_project_id_from_binding(scope_id, binding)
    }
    fn project_document_binding_prefix(&self) -> &'static str {
        crate::spaces::projection_snapshots::PROJECT_DOCUMENT_BINDING_PREFIX
    }
    fn map_trust_pin_persistence_error(&self, error: TrustPinStoreError) -> StoreError {
        crate::identity::member_profile::trust_pin_store_error(error)
    }
    fn claimed_invite_already_applied(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        invite: &ClaimedInviteProcessingCandidate,
    ) -> Result<bool, StoreError> {
        crate::runtime_authority::claimed_invite_already_applied(store, invite)
    }
}
