use crate::runtime_foundation::sync_config_types_vocabulary::runtime_sync_start_error_class;
use crate::*;
use facets_crypto::EnvelopeCryptoError;
use facets_store::StoreError;
use facets_sync::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSyncConfig {
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub after_sequence: Option<u64>,
    pub replay_limit: Option<u64>,
    pub drain: DrainConfig,
}

pub struct RuntimeProductSyncContext {
    pub config: RuntimeSyncConfig,
    pub replay_fallback_guard: OpenMlsReplayFallbackGuard,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct OpenMlsReplayFallbackGuard;

impl EnvelopeDecryptor for OpenMlsReplayFallbackGuard {
    type Error = EnvelopeCryptoError;

    fn decrypt_and_verify(
        &self,
        _envelope: &SyncEnvelope,
    ) -> Result<VerifiedEnvelopePayload, Self::Error> {
        Err(EnvelopeCryptoError::InvalidPublicData)
    }
}

impl RuntimeSyncConfig {
    pub fn for_space_grant(grant: &SpaceSyncGrant) -> Self {
        Self {
            scope_id: grant.scope_id.clone(),
            stream_id: grant.stream_id.clone(),
            accepted_epoch: grant.accepted_epoch,
            after_sequence: None,
            replay_limit: Some(100),
            drain: DrainConfig::default(),
        }
    }

    pub fn replay_config(&self, authority: SyncAuthorityState) -> ReplayApplyConfig {
        ReplayApplyConfig {
            scope_id: self.scope_id.clone(),
            stream_id: self.stream_id.clone(),
            accepted_epoch: authority.accepted_epoch,
            after_sequence: self.after_sequence,
            limit: self.replay_limit,
            authority: Some(authority),
            device_label: None,
            relay_head: facets_sync::RelayHeadAccess::Served,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuntimeLiveSyncWakeHint {
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,

    pub kind: Option<facets_sync::RelayPushEventKind>,
    pub epoch: Option<u64>,
    pub relay_sequence: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RuntimeSyncCycleReport {
    pub drain: DrainReport,
    pub replay: ReplayApplicationReport,
    pub replay_continuation_required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeSyncCycleError<TransportError> {
    Start(RuntimeSyncStartError),
    Drain(
        DrainError<
            crate::RuntimeStoreAccessError,
            TransportError,
            crate::RuntimeDiagnosticErrorClass,
        >,
    ),
    Replay(ReplayApplyError<TransportError, crate::RuntimeStoreAccessError>),
}

pub fn runtime_sync_cycle_error_class(
    error: &RuntimeSyncCycleError<RelayClientError>,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        RuntimeSyncCycleError::Start(error) => runtime_sync_start_error_class(error),
        RuntimeSyncCycleError::Drain(DrainError::Transport(error))
        | RuntimeSyncCycleError::Replay(ReplayApplyError::Transport(error)) => {
            crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class())
        }
        RuntimeSyncCycleError::Drain(DrainError::Invariant(reason)) => *reason,
        RuntimeSyncCycleError::Drain(DrainError::Outbox(_)) => {
            crate::RuntimeDiagnosticErrorClass::SYNC_OUTBOX_STORE_FAILED
        }
        RuntimeSyncCycleError::Drain(DrainError::NumericRange) => {
            crate::RuntimeDiagnosticErrorClass::SYNC_OUTBOX_NUMERIC_RANGE
        }
        RuntimeSyncCycleError::Replay(ReplayApplyError::Sink(error)) => {
            runtime_sync_access_error_class(error)
        }
        RuntimeSyncCycleError::Replay(ReplayApplyError::HistoryReplaced) => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_HISTORY_REPLACED
        }
        RuntimeSyncCycleError::Replay(ReplayApplyError::NumericRange) => {
            crate::RuntimeDiagnosticErrorClass::REPLAY_NUMERIC_RANGE
        }
    }
}

pub fn sync_progress_store_executor_handoff(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    stage: crate::RuntimeDiagnosticStage,
    error: &RuntimeStoreAccessError,
) -> crate::SyncProgressExecutorHandoff {
    record_sync_progress_handoff_cause(
        runtime,
        sync_progress_store_executor_handoff_and_cause(stage, error),
    )
}

fn sync_progress_store_executor_handoff_and_cause(
    stage: crate::RuntimeDiagnosticStage,
    error: &RuntimeStoreAccessError,
) -> (
    crate::SyncProgressExecutorHandoff,
    Option<RuntimeOperationErrorDiagnostic>,
) {
    if matches!(
        error,
        RuntimeStoreAccessError::SyncGateFailed {
            reason: crate::SyncGateRefusal::SpaceClosureAuthorityCatchupPending,
            ..
        }
    ) {
        return (
            crate::SyncProgressExecutorHandoff::ScopeRetry,
            Some(RuntimeOperationErrorDiagnostic::sync_progress(
                stage,
                crate::RuntimeDiagnosticErrorClass::SPACE_CLOSURE_AUTHORITY_CATCHUP_PENDING,
                true,
            )),
        );
    }
    if matches!(
        error,
        RuntimeStoreAccessError::LocalStoreNotOpen { .. }
            | RuntimeStoreAccessError::Store(
                StoreError::StoreUnavailable { .. } | StoreError::StoreMissing
            )
    ) {
        return (
            crate::SyncProgressExecutorHandoff::GlobalRetry,
            Some(RuntimeOperationErrorDiagnostic::sync_progress(
                stage,
                runtime_sync_access_error_class(error),
                true,
            )),
        );
    }
    (
        crate::SyncProgressExecutorHandoff::ScopeRetry,
        Some(RuntimeOperationErrorDiagnostic::sync_progress(
            stage,
            runtime_sync_access_error_class(error),
            false,
        )),
    )
}

pub fn runtime_sync_cycle_error_breaks_relay_history<TransportError>(
    error: &RuntimeSyncCycleError<TransportError>,
) -> bool {
    matches!(
        error,
        RuntimeSyncCycleError::Replay(
            ReplayApplyError::HistoryReplaced
                | ReplayApplyError::Sink(RuntimeStoreAccessError::Store(
                    StoreError::RelayHistoryReplaced
                ))
        ) | RuntimeSyncCycleError::Drain(DrainError::Outbox(RuntimeStoreAccessError::Store(
            StoreError::RelayHistoryReplaced
        )))
    )
}

pub fn sync_progress_relay_executor_handoff(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    stage: crate::RuntimeDiagnosticStage,
    error: &RelayClientError,
) -> crate::SyncProgressExecutorHandoff {
    record_sync_progress_handoff_cause(
        runtime,
        sync_progress_relay_executor_handoff_and_cause(stage, error),
    )
}

fn sync_progress_relay_executor_handoff_and_cause(
    stage: crate::RuntimeDiagnosticStage,
    error: &RelayClientError,
) -> (
    crate::SyncProgressExecutorHandoff,
    Option<RuntimeOperationErrorDiagnostic>,
) {
    use crate::SyncProgressExecutorHandoff;

    if error.is_scope_denied() {
        return (SyncProgressExecutorHandoff::ScopeDenied, None);
    }
    if let Some(handoff) = relay_waiting_executor_handoff(error) {
        let mut diagnostic = RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
            "sync-cycle",
            stage,
            error,
        );
        diagnostic.retryable = true;
        return (handoff, Some(diagnostic));
    }
    (
        SyncProgressExecutorHandoff::ScopeRetry,
        Some(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                "sync-cycle",
                stage,
                error,
            ),
        ),
    )
}

fn record_sync_progress_handoff_cause(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    (handoff, cause): (
        crate::SyncProgressExecutorHandoff,
        Option<RuntimeOperationErrorDiagnostic>,
    ),
) -> crate::SyncProgressExecutorHandoff {
    if let Some(cause) = cause {
        runtime.record_runtime_operation_error(cause);
    }
    handoff
}

pub fn relay_waiting_executor_handoff(
    error: &RelayClientError,
) -> Option<crate::SyncProgressExecutorHandoff> {
    use crate::SyncProgressExecutorHandoff;

    match error.relay_error().map(|response| response.code) {
        Some(RelayErrorCode::DeviceRelinkRequired | RelayErrorCode::VerificationRequired) => {
            Some(SyncProgressExecutorHandoff::GlobalRetry)
        }
        _ if error.awaits_account() || error.is_retryable() => {
            Some(SyncProgressExecutorHandoff::ScopeRetry)
        }
        _ => None,
    }
}

pub fn runtime_sync_cycle_error_requires_removed_member_catchup<TransportError>(
    error: &RuntimeSyncCycleError<TransportError>,
) -> bool
where
    TransportError: crate::InvitePackageRelayFailure,
{
    match error {
        RuntimeSyncCycleError::Drain(DrainError::Transport(transport))
        | RuntimeSyncCycleError::Replay(ReplayApplyError::Transport(transport)) => {
            relay_refusal_requires_removed_member_catchup(transport)
        }
        _ => false,
    }
}

pub fn relay_refusal_requires_removed_member_catchup<TransportError>(error: &TransportError) -> bool
where
    TransportError: crate::InvitePackageRelayFailure + ?Sized,
{
    error.is_scope_denied() || error.is_scope_closed()
}

pub fn runtime_sync_cycle_error_to_sync_progress_handoff(
    runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    error: RuntimeSyncCycleError<RelayClientError>,
) -> crate::SyncProgressExecutorHandoff {
    record_sync_progress_handoff_cause(
        runtime,
        runtime_sync_cycle_error_sync_progress_handoff_and_cause(&error),
    )
}

pub fn runtime_sync_cycle_error_sync_progress_handoff_and_cause(
    error: &RuntimeSyncCycleError<RelayClientError>,
) -> (
    crate::SyncProgressExecutorHandoff,
    Option<RuntimeOperationErrorDiagnostic>,
) {
    use crate::SyncProgressExecutorHandoff;

    if runtime_sync_cycle_error_requires_removed_member_catchup(error) {
        return (SyncProgressExecutorHandoff::ScopeDenied, None);
    }
    let failed_closed = |stage, reason| {
        (
            SyncProgressExecutorHandoff::ScopeRetry,
            Some(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                    stage, reason, false,
                ),
            ),
        )
    };
    match error {
        RuntimeSyncCycleError::Start(error) => {
            error.clone().sync_progress_executor_handoff_and_cause(
                crate::RuntimeDiagnosticStage::SYNC_CONTEXT_UNAVAILABLE,
            )
        }
        RuntimeSyncCycleError::Drain(DrainError::Transport(error)) => (
            SyncProgressExecutorHandoff::ReclassifyDurableState,
            Some(
                RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                    "sync-cycle",
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    error,
                ),
            ),
        ),
        RuntimeSyncCycleError::Drain(DrainError::Outbox(error)) => {
            sync_progress_store_executor_handoff_and_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                error,
            )
        }
        RuntimeSyncCycleError::Drain(DrainError::Invariant(reason)) => {
            failed_closed(crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH, *reason)
        }
        RuntimeSyncCycleError::Drain(DrainError::NumericRange) => failed_closed(
            crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
            crate::RuntimeDiagnosticErrorClass::SYNC_OUTBOX_NUMERIC_RANGE,
        ),
        RuntimeSyncCycleError::Replay(ReplayApplyError::Transport(error)) => {
            sync_progress_relay_executor_handoff_and_cause(
                crate::RuntimeDiagnosticStage::REPLAY,
                error,
            )
        }
        RuntimeSyncCycleError::Replay(ReplayApplyError::Sink(error)) => {
            sync_progress_store_executor_handoff_and_cause(
                crate::RuntimeDiagnosticStage::REPLAY,
                error,
            )
        }
        RuntimeSyncCycleError::Replay(ReplayApplyError::HistoryReplaced) => failed_closed(
            crate::RuntimeDiagnosticStage::REPLAY,
            crate::RuntimeDiagnosticErrorClass::REPLAY_HISTORY_REPLACED,
        ),
        RuntimeSyncCycleError::Replay(ReplayApplyError::NumericRange) => failed_closed(
            crate::RuntimeDiagnosticStage::REPLAY,
            crate::RuntimeDiagnosticErrorClass::REPLAY_NUMERIC_RANGE,
        ),
    }
}
#[derive(Clone, Copy, Debug)]
pub enum RuntimeSyncAuthorityGrantSource {
    Persisted,
    MembershipLifecycle,
    RemovalCutoffReplay,
}

#[derive(Clone, Copy, Debug)]
pub enum StreamAuthorityCheck {
    PersistedRelay,
    MembershipLifecycle,
    Replay(RuntimeSyncAuthorityGrantSource),
}

#[derive(Debug)]
pub enum StreamAuthorityRefusal {
    Grant(crate::RuntimeSyncStartError),
    Capability(crate::RuntimeSyncStartError),
}

impl StreamAuthorityRefusal {
    pub fn into_start_error(self) -> crate::RuntimeSyncStartError {
        match self {
            Self::Grant(error) | Self::Capability(error) => error,
        }
    }
}

impl RuntimeSyncAuthorityGrantSource {
    pub fn document_lane_entitlement(self) -> facets_store::DocumentLaneEntitlement {
        match self {
            Self::RemovalCutoffReplay => facets_store::DocumentLaneEntitlement::RemovalCutoffReplay,
            Self::Persisted | Self::MembershipLifecycle => {
                facets_store::DocumentLaneEntitlement::ActiveMember
            }
        }
    }
}
