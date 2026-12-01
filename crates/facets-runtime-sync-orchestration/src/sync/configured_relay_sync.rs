use crate::sync::membership_authority_catchup::MembershipAuthorityCatchupError;
#[cfg(any(test, feature = "test-support"))]
use facets_runtime_foundation::RemovedMemberCatchupProgress;
const _: () = assert!(
    facets_store::SYNC_OUTBOX_PUBLISHING_LEASE_MS as u128
        >= 2 * facets_sync::RelayClientConfig::DEFAULT_TIMEOUT.as_millis()
);

use facets_store::{SpaceGrantState, StoreError};
#[cfg(any(test, feature = "test-support"))]
use facets_sync::HttpRelayClient;
#[cfg(any(test, feature = "test-support"))]
use facets_sync::RelayClientConfig;
use facets_sync::{DrainError, RelayClientError, ReplayApplyError};

use crate::openmls_replay_fallback_guard_for_current_authority;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::sync_authority_from_store;
use crate::validate_persisted_sync_keying_epoch_alignment;
use crate::MembershipReconciliationDrainError;
use crate::MlsArtifactReceiveError;
use crate::RuntimeCloudRelayConfigError;
use crate::RuntimeCloudSessionRequestFence;
use crate::RuntimeProductSyncContext;
use crate::RuntimeSyncConfig;
use crate::RuntimeSyncStartError;
use facets_runtime_foundation::RuntimeSyncCycleError;
#[derive(Debug)]
pub enum ConfiguredRelaySyncError {
    MissingRelayConfig,
    RelayConfig(RelayClientError),
    RelayUnavailable(RelayClientError),
    AccountVerification(RuntimeSyncStartError),
    CloudSession(crate::RuntimeCloudSessionError),
    MembershipReconciliation(MembershipReconciliationDrainError<RelayClientError>),
    MlsArtifactReceive(MlsArtifactReceiveError),
    Cycle(RuntimeSyncCycleError<RelayClientError>),
}

impl From<MembershipAuthorityCatchupError> for ConfiguredRelaySyncError {
    fn from(error: MembershipAuthorityCatchupError) -> Self {
        match error {
            MembershipAuthorityCatchupError::ArtifactReceive(error) => {
                Self::MlsArtifactReceive(error)
            }
            MembershipAuthorityCatchupError::Cycle(error) => Self::Cycle(error),
        }
    }
}

impl ConfiguredRelaySyncError {
    pub fn record_local_cause(
        &self,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) {
        let (context, cause) = match self { Self::MissingRelayConfig => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_MISSING_RELAY_CONFIG, crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_MISSING),
Self::RelayConfig(error) => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_RELAY_CONFIG, crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class())),
Self::RelayUnavailable(error) => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_RELAY_UNAVAILABLE, crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class())),
Self::AccountVerification(error) => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_ACCOUNT_VERIFICATION, error.diagnostic_class()),
Self::CloudSession(error) => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_CLOUD_SESSION, crate::RuntimeDiagnosticErrorClass::files_cloud_session_fence_diagnostic_class(*error)),
Self::MembershipReconciliation(error) => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_MEMBERSHIP_RECONCILIATION, match error { MembershipReconciliationDrainError::MissingRelayConfig => crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_MISSING, MembershipReconciliationDrainError::RelayConfig(error) => crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()), MembershipReconciliationDrainError::Start(error) => error.diagnostic_class(), MembershipReconciliationDrainError::Store(error) => { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY, error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error) }, MembershipReconciliationDrainError::Invariant(_) => crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_MEMBERSHIP_INVARIANT, MembershipReconciliationDrainError::NumericRange => crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_MEMBERSHIP_NUMERIC_RANGE }),
Self::MlsArtifactReceive(error) => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_MLS_ARTIFACT_RECEIVE, match error { MlsArtifactReceiveError::Relay { error, .. } => crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()), error => error.diagnostic_class() }),
Self::Cycle(error) => (crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_CONFIGURED_CYCLE, match error { RuntimeSyncCycleError::Drain(DrainError::Outbox(error)) => crate::runtime_sync_access_error_class(error), error => crate::runtime_sync_cycle_error_class(error) }), };
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
            context,
            cause,
            true,
        );
    }
    pub fn from_cloud_relay_config_error(error: RuntimeCloudRelayConfigError) -> Self {
        match error {
            RuntimeCloudRelayConfigError::MissingRelayConfig => Self::MissingRelayConfig,
            RuntimeCloudRelayConfigError::RelayConfig(error) => Self::RelayConfig(error),
            RuntimeCloudRelayConfigError::AccountVerification(error) => {
                Self::AccountVerification(error)
            }
            RuntimeCloudRelayConfigError::CloudSession(error) => Self::CloudSession(error),
        }
    }

    pub(crate) fn is_relay_auth_rejection(&self) -> bool {
        match self {
            Self::RelayUnavailable(error) | Self::RelayConfig(error) => {
                relay_client_error_is_auth_rejection(error)
            }
            Self::Cycle(error) => sync_cycle_error_is_auth_rejection(error),
            Self::MembershipReconciliation(error) => {
                membership_reconciliation_error_is_auth_rejection(error)
            }
            Self::MlsArtifactReceive(_) => false,
            Self::MissingRelayConfig | Self::AccountVerification(_) | Self::CloudSession(_) => {
                false
            }
        }
    }

    pub fn into_configured_sync_progress_handoff(
        self,
        runtime: &crate::sync::RuntimeCourierService<
            '_,
            impl crate::sync::CourierServiceRuntimeHost,
        >,
    ) -> crate::sync::product_sync_progress::SyncProgressExecutorHandoff {
        use crate::sync::product_sync_progress::SyncProgressExecutorHandoff;

        if self.is_relay_auth_rejection() {
            record_configured_sync_progress_auth_rejection(runtime, &self);
            return SyncProgressExecutorHandoff::ScopeRetry;
        }
        match self {
            Self::MissingRelayConfig => {
                runtime.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                        crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_MISSING,
                        true,
                    ),
                );
                SyncProgressExecutorHandoff::ScopeRetry
            }
            Self::CloudSession(_) => {
                runtime.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_FAILED,
                        true,
                    ),
                );
                SyncProgressExecutorHandoff::ScopeRetry
            }
            Self::RelayConfig(error) | Self::RelayUnavailable(error) => {
                crate::sync_progress_relay_executor_handoff(
                    runtime,
                    crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                    &error,
                )
            }
            Self::AccountVerification(error) => error.into_sync_progress_executor_handoff(
                runtime,
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
            ),
            Self::MembershipReconciliation(error) => {
                error.into_membership_reconciliation_sync_progress_handoff(runtime)
            }
            Self::MlsArtifactReceive(error) => {
                error.into_mls_artifact_receive_sync_progress_handoff(runtime)
            }
            Self::Cycle(error) => {
                crate::runtime_sync_cycle_error_to_sync_progress_handoff(runtime, error)
            }
        }
    }
}

#[derive(Clone, Copy)]
enum ProductSyncContextGate {
    Persisted,
    MembershipLifecycle,
}

impl<H: crate::sync::CourierServiceRuntimeHost> crate::sync::RuntimeCourierService<'_, H> {
    pub fn locally_authorized_product_sync_contexts(
        &self,
    ) -> Vec<Result<RuntimeProductSyncContext, RuntimeSyncStartError>> {
        self.locally_authorized_outer_route_space_grants()
            .into_iter()
            .map(|grant| grant.and_then(|grant| self.product_service_sync_context_for_grant(grant)))
            .collect()
    }

    pub fn locally_authorized_sync_route_count(&self) -> usize {
        self.locally_authorized_outer_route_space_grants()
            .iter()
            .filter(|route| route.is_ok())
            .count()
    }

    pub(crate) fn locally_authorized_outer_route_space_grants(
        &self,
    ) -> Vec<Result<SpaceSyncGrant, RuntimeSyncStartError>> {
        let grants = match self.locally_authorized_space_grants() {
            Ok(grants) => grants,
            Err(error) => return vec![Err(error)],
        };
        self.outer_route_space_grants(grants)
    }

    fn outer_route_space_grants(
        &self,
        grants: Vec<SpaceSyncGrant>,
    ) -> Vec<Result<SpaceSyncGrant, RuntimeSyncStartError>> {
        let mut routes = Vec::new();
        for grant in grants {
            if facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_space_id(&grant.stream_id).is_some() {
                continue;
            }
            match self.grant_uses_active_outer_route(&grant) {
                Ok(true) => routes.push(Ok(grant.clone())),
                Ok(false) => continue,
                Err(error) => {
                    routes.push(Err(error));
                    continue;
                }
            }
            let lane_id = facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_id(&grant.space_id);
            match self
                .host
                .projected_document_lane_grant_for_sync_path(&grant.scope_id, &lane_id)
            {
                Ok(Some(document_grant)) => routes.push(Ok(document_grant)),
                Ok(None) => {}
                Err(error) => routes.push(Err(error.into())),
            }
        }
        routes
    }

    pub fn locally_authorized_space_grants(
        &self,
    ) -> Result<Vec<SpaceSyncGrant>, RuntimeSyncStartError> {
        self.persisted_active_space_grants()
    }

    fn grant_uses_active_outer_route(
        &self,
        grant: &SpaceSyncGrant,
    ) -> Result<bool, RuntimeSyncStartError> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            }
        })?;
        let authority = store
            .load_space_authority_record(&grant.space_id)
            .map_err(crate::RuntimeStoreAccessError::from)
            .map_err(RuntimeSyncStartError::from)?;
        let Some(authority) = authority else {
            return Ok(true);
        };
        if grant.scope_id == authority.sync_scope_id && grant.stream_id == authority.sync_stream_id
        {
            return Ok(true);
        }
        Ok(grant.stream_id == facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_id(&grant.space_id))
    }

    pub fn persisted_active_space_grants(
        &self,
    ) -> Result<Vec<SpaceSyncGrant>, RuntimeSyncStartError> {
        self.host
            .ensure_local_store_open()
            .map_err(RuntimeSyncStartError::from)?;
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeSyncStartError::UnknownSyncGate {
                    state: LocalRuntimeState::Error,
                    reason: crate::SyncGateRefusal::RuntimeAccountBindingUnavailable,
                },
            )?
            .clone()
            .ok_or(RuntimeSyncStartError::AccountBindingRequired)?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            }
        })?;
        let stored_grants = store
            .load_space_grant_records(&binding.vault_id)
            .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?;
        let mut grants = Vec::new();
        for stored_grant in stored_grants {
            if stored_grant.account_subject != binding.account_id
                || stored_grant.grant_state != SpaceGrantState::Active
            {
                continue;
            }
            let grant = self
                .host
                .runtime_grant_from_stored(stored_grant)
                .map_err(|error| RuntimeSyncStartError::UnknownSyncGate {
                    state: LocalRuntimeState::Error,
                    reason: error.into(),
                })?;
            push_unique_space_grant(&mut grants, grant);
        }
        Ok(grants)
    }

    pub(crate) fn product_service_sync_context_for_grant(
        &self,
        grant: SpaceSyncGrant,
    ) -> Result<RuntimeProductSyncContext, RuntimeSyncStartError> {
        self.product_sync_context_for_grant_with_gate(grant, ProductSyncContextGate::Persisted)
    }

    pub fn membership_lifecycle_product_sync_context_for_grant(
        &self,
        grant: SpaceSyncGrant,
    ) -> Result<RuntimeProductSyncContext, RuntimeSyncStartError> {
        self.product_sync_context_for_grant_with_gate(
            grant,
            ProductSyncContextGate::MembershipLifecycle,
        )
    }

    fn product_sync_context_for_grant_with_gate(
        &self,
        grant: SpaceSyncGrant,
        gate: ProductSyncContextGate,
    ) -> Result<RuntimeProductSyncContext, RuntimeSyncStartError> {
        if facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_space_id(&grant.stream_id).is_some() {
            return self.document_lane_product_sync_context(grant, gate);
        }
        match gate {
            ProductSyncContextGate::Persisted => self.host.ensure_product_service_sync_gates(
                &grant.scope_id,
                &grant.stream_id,
                grant.accepted_epoch,
            )?,
            ProductSyncContextGate::MembershipLifecycle => {
                self.host.ensure_membership_lifecycle_sync_gates(
                    &grant.scope_id,
                    &grant.stream_id,
                    grant.accepted_epoch,
                )?
            }
        }

        let (authority, persisted_epoch) = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeSyncStartError::LocalStoreNotOpen {
                        state: LocalRuntimeState::Error,
                    }
                }
            })?;
            let stored_authority = store
                .load_sync_authority_state(&grant.scope_id, &grant.stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
                .ok_or(RuntimeSyncStartError::SyncAuthorityRequired)?;
            let authority = sync_authority_from_store(stored_authority).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority-frontier", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?;
            if authority.accepted_epoch != grant.accepted_epoch {
                return Err(RuntimeSyncStartError::AcceptedEpochMismatch {
                    configured: grant.accepted_epoch,
                    authority: authority.accepted_epoch,
                });
            }
            let stored_epoch = store
                .load_sync_keying_epoch(&grant.scope_id, &grant.stream_id, grant.accepted_epoch)
                .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
                .ok_or_else(|| {
                    self.host.report_product_sync_keying_mismatch(
                        crate::RuntimeDiagnosticStage::ACCEPTED_EPOCH_KEYING_MISSING,
                    );
                    RuntimeSyncStartError::SyncKeyingStateMismatch
                })?;
            if let Err(error) = validate_persisted_sync_keying_epoch_alignment(
                store.as_mut(),
                &grant.scope_id,
                &grant.stream_id,
                grant.accepted_epoch,
            ) {
                let stage = match store
                    .load_latest_sync_keying_epoch(&grant.scope_id, &grant.stream_id)
                {
                    Ok(None) => crate::RuntimeDiagnosticStage::LATEST_KEYING_MISSING,
                    Ok(Some(latest)) if latest.epoch.epoch < grant.accepted_epoch => {
                        crate::RuntimeDiagnosticStage::KEYING_BEHIND_AUTHORITY
                    }
                    Ok(Some(latest)) if latest.epoch.epoch > grant.accepted_epoch => {
                        crate::RuntimeDiagnosticStage::KEYING_AHEAD_OF_AUTHORITY
                    }
                    Ok(Some(latest)) if latest.epoch != stored_epoch.epoch => {
                        crate::RuntimeDiagnosticStage::ACCEPTED_LATEST_KEYING_DIVERGED
                    }
                    Ok(Some(_)) => crate::RuntimeDiagnosticStage::ACCEPTED_KEYING_INVALID,
                    Err(error) => {
                        self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::KEYING_LOAD, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PRODUCT_CONTEXT_LATEST_KEYING, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::KEYING_LOAD, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false);
                        crate::RuntimeDiagnosticStage::KEYING_DIAGNOSTIC_UNAVAILABLE
                    }
                };
                self.host.report_product_sync_keying_mismatch(stage);
                return Err(sync_store_error_to_start_error(self.diagnostics, error));
            }
            (authority, stored_epoch.epoch)
        };

        self.host
            .ensure_stream_authority_by_authority(
                &authority,
                match gate {
                    ProductSyncContextGate::Persisted => {
                        facets_runtime_foundation::StreamAuthorityCheck::PersistedRelay
                    }
                    ProductSyncContextGate::MembershipLifecycle => {
                        facets_runtime_foundation::StreamAuthorityCheck::MembershipLifecycle
                    }
                },
            )
            .map_err(facets_runtime_foundation::StreamAuthorityRefusal::into_start_error)?;
        let replay_fallback_guard = openmls_replay_fallback_guard_for_current_authority(
            self.diagnostics,
            persisted_epoch,
            &authority,
            &grant.participant_id,
        )
        .inspect_err(|error| {
            if matches!(error, RuntimeSyncStartError::SyncKeyingStateMismatch) {
                self.host.report_product_sync_keying_mismatch(
                    crate::RuntimeDiagnosticStage::AUTHORITY_KEY_DERIVATION_INVALID,
                );
            }
        })?;

        Ok(RuntimeProductSyncContext {
            config: RuntimeSyncConfig::for_space_grant(&grant),
            replay_fallback_guard,
        })
    }

    fn document_lane_product_sync_context(
        &self,
        grant: SpaceSyncGrant,
        gate: ProductSyncContextGate,
    ) -> Result<RuntimeProductSyncContext, RuntimeSyncStartError> {
        if matches!(gate, ProductSyncContextGate::MembershipLifecycle) {
            return Err(RuntimeSyncStartError::SpaceGrantRequired);
        }
        self.host.ensure_product_service_sync_gates(
            &grant.scope_id,
            &grant.stream_id,
            grant.accepted_epoch,
        )?;
        let (binding, _) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeSyncStartError::UnknownSyncGate {
                state: self.authority.state(),
                reason: reason.into(),
            })?;
        let (native_authority, persisted_epoch) = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeSyncStartError::LocalStoreNotOpen {
                        state: LocalRuntimeState::Error,
                    }
                }
            })?;
            let view = store
                .load_document_lane_authority_view(&binding.vault_id, &grant.space_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
                .ok_or(RuntimeSyncStartError::SpaceGrantRequired)?;
            view.require_active_document_authority()
                .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?;
            if view.scope_id != grant.scope_id
                || view.document_lane_id != grant.stream_id
                || view.native_epoch != grant.accepted_epoch
                || view.local_participant_id != grant.participant_id
                || view.local_device_id != grant.device_id
            {
                return Err(RuntimeSyncStartError::SpaceGrantMismatch);
            }
            let native_stream_id = view.native_stream_id.clone();
            let authority = sync_authority_from_store(facets_store::StoredSyncAuthorityState {
                authority: view.native_authority,
                updated_at_unix_ms: 1,
            })
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?;
            let stored_epoch = store
                .load_sync_keying_epoch(&grant.scope_id, &native_stream_id, grant.accepted_epoch)
                .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
                .ok_or(RuntimeSyncStartError::SyncKeyingStateMismatch)?;
            validate_persisted_sync_keying_epoch_alignment(
                store.as_mut(),
                &grant.scope_id,
                &native_stream_id,
                grant.accepted_epoch,
            )
            .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?;
            (authority, stored_epoch.epoch)
        };
        let replay_fallback_guard = openmls_replay_fallback_guard_for_current_authority(
            self.diagnostics,
            persisted_epoch,
            &native_authority,
            &grant.participant_id,
        )?;
        Ok(RuntimeProductSyncContext {
            config: RuntimeSyncConfig::for_space_grant(&grant),
            replay_fallback_guard,
        })
    }

    pub(crate) fn record_lane_exchange_failure(
        &self,
        cloud_session_fence: Option<&RuntimeCloudSessionRequestFence>,
        error: &RuntimeSyncCycleError<RelayClientError>,
    ) {
        let error = ConfiguredRelaySyncError::Cycle(error.clone());
        self.record_configured_relay_sync_failure("product-sync", &error);
        if let Some(fence) = cloud_session_fence {
            self.clear_cloud_session_if_auth_rejected(Some(&error), fence);
        }
    }

    pub(crate) fn configured_sync_progress_context_for_grant(
        &self,
        grant: SpaceSyncGrant,
    ) -> Result<
        RuntimeProductSyncContext,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    > {
        self.product_service_sync_context_for_grant(grant)
            .map_err(|error| {
                error.into_sync_progress_executor_handoff(
                    self,
                    crate::RuntimeDiagnosticStage::SYNC_CONTEXT_UNAVAILABLE,
                )
            })
    }

    pub(crate) fn configured_sync_progress_refreshed_context_for_stream(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        RuntimeProductSyncContext,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    > {
        let grant = self
            .host
            .current_persisted_space_grant_for_sync_path(scope_id, stream_id)
            .map_err(|error| {
                error.into_sync_progress_executor_handoff(
                    self,
                    crate::RuntimeDiagnosticStage::SYNC_CONTEXT_UNAVAILABLE,
                )
            })?;
        self.configured_sync_progress_context_for_grant(grant)
    }

    pub(crate) fn configured_sync_progress_active_grant_for_stream(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<
        Option<SpaceSyncGrant>,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    > {
        self.host
            .persisted_active_space_grant_for_sync_path(scope_id, stream_id)
            .map_err(RuntimeSyncStartError::from)
            .map_err(|error| {
                error.into_sync_progress_executor_handoff(
                    self,
                    crate::RuntimeDiagnosticStage::SYNC_CONTEXT_UNAVAILABLE,
                )
            })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn complete_self_removal_with_relay_config_async(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
        relay_config: RelayClientConfig,
    ) -> Result<bool, ConfiguredRelaySyncError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(ConfiguredRelaySyncError::AccountVerification)?;
        let mut relay_client =
            HttpRelayClient::new(relay_config).map_err(ConfiguredRelaySyncError::RelayConfig)?;
        self.host
            .complete_removed_member_catchup_with_transport_async(
                &mut relay_client,
                scope_id,
                stream_id,
                accepted_epoch,
                None,
            )
            .await
            .map(|progress| progress == RemovedMemberCatchupProgress::SelfRemoved)
            .map_err(ConfiguredRelaySyncError::from)
    }

    pub fn clear_cloud_session_if_auth_rejected(
        &self,
        error: Option<&ConfiguredRelaySyncError>,
        cloud_session_fence: &RuntimeCloudSessionRequestFence,
    ) {
        self.clear_current_cloud_session_after_sync_progress_auth_rejection(
            error.is_some_and(ConfiguredRelaySyncError::is_relay_auth_rejection),
            cloud_session_fence,
        );
    }

    pub fn clear_current_cloud_session_after_sync_progress_auth_rejection(
        &self,
        auth_rejected: bool,
        cloud_session_fence: &RuntimeCloudSessionRequestFence,
    ) {
        if auth_rejected {
            self.host
                .clear_cloud_session_if_fence_current(cloud_session_fence);
        }
    }

    fn record_configured_relay_sync_failure(
        &self,
        operation: &'static str,
        error: &ConfiguredRelaySyncError,
    ) {
        let relay_failure = match error {
            ConfiguredRelaySyncError::RelayConfig(error) => {
                Some((crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE, error))
            }
            ConfiguredRelaySyncError::RelayUnavailable(error) => {
                Some((crate::RuntimeDiagnosticStage::RELAY_HEALTH, error))
            }
            ConfiguredRelaySyncError::Cycle(RuntimeSyncCycleError::Drain(
                DrainError::Transport(error),
            )) => Some((crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, error)),
            ConfiguredRelaySyncError::Cycle(RuntimeSyncCycleError::Replay(
                ReplayApplyError::Transport(error),
            )) => Some((crate::RuntimeDiagnosticStage::REPLAY, error)),
            ConfiguredRelaySyncError::MembershipReconciliation(
                MembershipReconciliationDrainError::RelayConfig(error),
            ) => Some((
                crate::RuntimeDiagnosticStage::MEMBERSHIP_RELAY_CLIENT_CREATE,
                error,
            )),
            ConfiguredRelaySyncError::MissingRelayConfig
            | ConfiguredRelaySyncError::AccountVerification(_)
            | ConfiguredRelaySyncError::CloudSession(_)
            | ConfiguredRelaySyncError::MembershipReconciliation(_)
            | ConfiguredRelaySyncError::MlsArtifactReceive(_)
            | ConfiguredRelaySyncError::Cycle(_) => None,
        };
        if let Some((stage, relay_failure)) = relay_failure {
            self.host
                .record_runtime_relay_failure(operation, stage, relay_failure);
        }
    }
}

fn record_configured_sync_progress_auth_rejection(
    runtime: &crate::sync::RuntimeCourierService<'_, impl crate::sync::CourierServiceRuntimeHost>,
    error: &ConfiguredRelaySyncError,
) {
    let failure = match error {
        ConfiguredRelaySyncError::RelayConfig(error)
        | ConfiguredRelaySyncError::RelayUnavailable(error) => {
            Some((crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE, error))
        }
        ConfiguredRelaySyncError::Cycle(RuntimeSyncCycleError::Drain(DrainError::Transport(
            error,
        ))) => Some((crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, error)),
        ConfiguredRelaySyncError::Cycle(RuntimeSyncCycleError::Replay(
            ReplayApplyError::Transport(error),
        )) => Some((crate::RuntimeDiagnosticStage::REPLAY, error)),
        ConfiguredRelaySyncError::MembershipReconciliation(
            MembershipReconciliationDrainError::RelayConfig(error),
        ) => Some((
            crate::RuntimeDiagnosticStage::MEMBERSHIP_RELAY_CLIENT_CREATE,
            error,
        )),
        _ => None,
    };
    if let Some((stage, failure)) = failure {
        runtime.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                "sync-cycle",
                stage,
                failure,
            ),
        );
    }
}

pub fn sync_store_error_to_start_error(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    error: StoreError,
) -> RuntimeSyncStartError {
    diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::KEYING_LOAD,
            { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::KEYING_LOAD, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
            false,
        );
    match error {
        StoreError::InvalidAuthorityState { .. } | StoreError::DocumentLaneAuthorityGap(_) => {
            RuntimeSyncStartError::SyncAuthorityRequired
        }
        StoreError::InvalidKeyingState | StoreError::InvalidKeyingStateCrypto(_) => {
            RuntimeSyncStartError::SyncKeyingStateMismatch
        }
        _ => RuntimeSyncStartError::LocalStoreNotOpen {
            state: LocalRuntimeState::Error,
        },
    }
}

fn push_unique_space_grant(grants: &mut Vec<SpaceSyncGrant>, grant: SpaceSyncGrant) {
    if grants.iter().any(|existing| {
        existing.scope_id == grant.scope_id
            && existing.stream_id == grant.stream_id
            && existing.accepted_epoch == grant.accepted_epoch
    }) {
        return;
    }
    grants.push(grant);
}

fn membership_reconciliation_error_is_auth_rejection(
    error: &MembershipReconciliationDrainError<RelayClientError>,
) -> bool {
    match error {
        MembershipReconciliationDrainError::RelayConfig(error) => {
            relay_client_error_is_auth_rejection(error)
        }
        MembershipReconciliationDrainError::MissingRelayConfig
        | MembershipReconciliationDrainError::Start(_)
        | MembershipReconciliationDrainError::Store(_)
        | MembershipReconciliationDrainError::Invariant(_)
        | MembershipReconciliationDrainError::NumericRange => false,
    }
}

fn sync_cycle_error_is_auth_rejection(error: &RuntimeSyncCycleError<RelayClientError>) -> bool {
    match error {
        RuntimeSyncCycleError::Drain(DrainError::Transport(error))
        | RuntimeSyncCycleError::Replay(ReplayApplyError::Transport(error)) => {
            relay_client_error_is_auth_rejection(error)
        }
        RuntimeSyncCycleError::Start(_)
        | RuntimeSyncCycleError::Drain(DrainError::Outbox(_))
        | RuntimeSyncCycleError::Drain(DrainError::Invariant(_))
        | RuntimeSyncCycleError::Drain(DrainError::NumericRange)
        | RuntimeSyncCycleError::Replay(ReplayApplyError::Sink(_))
        | RuntimeSyncCycleError::Replay(ReplayApplyError::HistoryReplaced)
        | RuntimeSyncCycleError::Replay(ReplayApplyError::NumericRange) => false,
    }
}

fn relay_client_error_is_auth_rejection(error: &RelayClientError) -> bool {
    error.is_session_expired()
}
