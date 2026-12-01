use facets_crypto::{validate_openmls_persisted_epoch, OpenMlsPersistedEpoch};
pub(crate) use facets_runtime_foundation::diagnostics::runtime_sync_store_error_class;
pub(crate) use facets_runtime_foundation::runtime_foundation::sync_config_types_vocabulary::runtime_sync_start_error_class;
pub use facets_runtime_foundation::RuntimeSyncStartError;
use facets_store::StoreError;
use facets_sync::{DrainError, RelayClientError, ReplayApplyError, SyncAuthorityState};

pub fn openmls_replay_fallback_guard_for_current_authority(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    persisted_epoch: OpenMlsPersistedEpoch,
    authority: &SyncAuthorityState,
    local_participant_id: &str,
) -> Result<OpenMlsReplayFallbackGuard, RuntimeSyncStartError> {
    validate_openmls_replay_guard_context(
        diagnostics,
        persisted_epoch,
        authority,
        local_participant_id,
        authority.accepted_epoch,
    )
}

pub fn openmls_replay_fallback_guard_for_pending_authority_transition(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    persisted_epoch: OpenMlsPersistedEpoch,
    authority: &SyncAuthorityState,
    local_participant_id: &str,
) -> Result<OpenMlsReplayFallbackGuard, RuntimeSyncStartError> {
    let pending_epoch = authority
        .accepted_epoch
        .checked_add(1)
        .ok_or(RuntimeSyncStartError::SyncKeyingStateMismatch)?;
    validate_openmls_replay_guard_context(
        diagnostics,
        persisted_epoch,
        authority,
        local_participant_id,
        pending_epoch,
    )
}

fn validate_openmls_replay_guard_context(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    persisted_epoch: OpenMlsPersistedEpoch,
    authority: &SyncAuthorityState,
    local_participant_id: &str,
    expected_mls_epoch: u64,
) -> Result<OpenMlsReplayFallbackGuard, RuntimeSyncStartError> {
    validate_openmls_replay_guard_locator(
        diagnostics,
        &persisted_epoch,
        &authority.scope_id,
        &authority.stream_id,
        expected_mls_epoch,
    )?;
    if local_participant_id.trim().is_empty()
        || !authority.participants.iter().any(|participant| {
            participant.participant_id == local_participant_id
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                participant.granted_at_epoch,
                participant.removed_at_epoch,
                authority.accepted_epoch,
            )
        })
    {
        return Err(RuntimeSyncStartError::SpaceGrantMismatch);
    }
    Ok(OpenMlsReplayFallbackGuard)
}

pub fn validate_openmls_replay_guard_locator(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    persisted_epoch: &OpenMlsPersistedEpoch,
    expected_scope_id: &facets_sync::ScopeId,
    expected_stream_id: &str,
    expected_mls_epoch: u64,
) -> Result<(), RuntimeSyncStartError> {
    if persisted_epoch.scope_id != *expected_scope_id
        || persisted_epoch.stream_id != expected_stream_id
        || persisted_epoch.epoch != expected_mls_epoch
    {
        return Err(RuntimeSyncStartError::SpaceGrantMismatch);
    }
    validate_openmls_persisted_epoch(persisted_epoch).map_err(|error| {
        diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::KEYING_LOAD,
            facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
        RuntimeSyncStartError::SyncKeyingStateMismatch
    })?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeLiveSyncDrain {
    pub inbox_activity: bool,
    pub wake_hints: Vec<RuntimeLiveSyncWakeHint>,
    pub newly_subscribed: Vec<RuntimeLiveSyncWakeHint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeLiveSyncError {
    SessionNotConnected,
    MissingRelayConfig,
    RelayConfig(RelayClientError),
    CloudSession(crate::RuntimeCloudSessionError),
    Transport(RelayClientError),
    Cycle(RuntimeSyncCycleError<RelayClientError>),
    Store(StoreError),
}

impl RuntimeLiveSyncError {
    pub fn source_cause_diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::SessionNotConnected => crate::RuntimeDiagnosticErrorClass::SESSION_NOT_CONNECTED,
            Self::MissingRelayConfig => crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_MISSING,
            Self::RelayConfig(error) | Self::Transport(error) => crate::diagnostics::runtime_relay_diagnostic_class(error.source_diagnostic_class()),
            Self::Store(error) => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
            Self::CloudSession(error) => crate::RuntimeDiagnosticErrorClass::sync_cloud_source_cause_diagnostic_class(*error),
            Self::Cycle(error) => crate::RuntimeDiagnosticErrorClass::sync_cycle_source_cause_diagnostic_class(error),
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Cycle(error) => runtime_sync_cycle_error_class(error),
            Self::Transport(error) | Self::RelayConfig(error) => {
                crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class())
            }
            Self::CloudSession(_) => crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_FAILED,
            Self::SessionNotConnected => crate::RuntimeDiagnosticErrorClass::SESSION_NOT_CONNECTED,
            Self::MissingRelayConfig => crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_MISSING,
            Self::Store(_) => crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_FAILED,
        }
    }

    pub fn relay_client_error(&self) -> Option<&RelayClientError> {
        match self {
            Self::RelayConfig(error) | Self::Transport(error) => Some(error),
            Self::Cycle(RuntimeSyncCycleError::Drain(DrainError::Transport(error)))
            | Self::Cycle(RuntimeSyncCycleError::Replay(ReplayApplyError::Transport(error))) => {
                Some(error)
            }
            Self::SessionNotConnected
            | Self::MissingRelayConfig
            | Self::CloudSession(_)
            | Self::Cycle(RuntimeSyncCycleError::Start(_))
            | Self::Cycle(RuntimeSyncCycleError::Drain(DrainError::Outbox(_)))
            | Self::Cycle(RuntimeSyncCycleError::Drain(DrainError::Invariant(_)))
            | Self::Cycle(RuntimeSyncCycleError::Drain(DrainError::NumericRange))
            | Self::Cycle(RuntimeSyncCycleError::Replay(ReplayApplyError::Sink(_)))
            | Self::Cycle(RuntimeSyncCycleError::Replay(ReplayApplyError::HistoryReplaced))
            | Self::Cycle(RuntimeSyncCycleError::Replay(ReplayApplyError::NumericRange))
            | Self::Store(_) => None,
        }
    }

    pub fn safe_http_status(&self) -> Option<u16> {
        self.relay_client_error()
            .and_then(RelayClientError::safe_http_status)
    }

    pub fn safe_response_coordinates(&self) -> Option<&facets_sync::SafeRelayResponseCoordinates> {
        self.relay_client_error()
            .and_then(RelayClientError::safe_response_coordinates)
    }

    pub fn relay_correlation_id(&self) -> Option<&str> {
        self.relay_client_error()
            .and_then(RelayClientError::relay_correlation_id)
    }
}

pub use facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::{
    OpenMlsReplayFallbackGuard, RuntimeLiveSyncWakeHint, RuntimeProductSyncContext,
    RuntimeSyncConfig, RuntimeSyncCycleError, RuntimeSyncCycleReport,
};

pub(crate) use facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::runtime_sync_cycle_error_class;
