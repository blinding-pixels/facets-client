use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{RuntimeOperationErrorDiagnostic, RuntimeStoreAccessError, SyncGateRefusal};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeSyncStartError {
    LocalStoreNotOpen {
        state: LocalRuntimeState,
    },
    InvalidSyncLocator,
    AccountBindingRequired,
    SpaceGrantRequired,
    SpaceCapabilityRequired,
    RuntimeMaterialRequired,
    SpaceGrantMismatch,
    SpaceCapabilityMismatch,
    RuntimeMaterialMismatch,
    SyncKeyingStateMismatch,
    SyncAuthorityRequired,
    AcceptedEpochMismatch {
        configured: u64,
        authority: u64,
    },
    RuntimePaused,
    ScopeSyncBusy,
    AccountVerificationRequired,
    AccountVerificationUnavailable,
    AccountFrozen,
    AccountSessionInvalid,
    AccountSessionExpired,
    UnknownSyncGate {
        state: LocalRuntimeState,
        reason: SyncGateRefusal,
    },
}

impl RuntimeSyncStartError {
    pub fn reason(&self) -> &'static str {
        SyncGateRefusal::from(self).as_str()
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        SyncGateRefusal::from(self).diagnostic_class()
    }

    pub fn sync_progress_diagnostic_retryable(&self) -> Option<bool> {
        match self {
            Self::LocalStoreNotOpen { .. }
            | Self::RuntimePaused
            | Self::AccountBindingRequired
            | Self::AccountVerificationRequired
            | Self::AccountVerificationUnavailable
            | Self::AccountFrozen
            | Self::AccountSessionInvalid
            | Self::AccountSessionExpired
            | Self::RuntimeMaterialRequired
            | Self::ScopeSyncBusy => Some(true),
            Self::InvalidSyncLocator
            | Self::SpaceGrantRequired
            | Self::SpaceCapabilityRequired
            | Self::SpaceGrantMismatch
            | Self::SpaceCapabilityMismatch
            | Self::RuntimeMaterialMismatch
            | Self::SyncKeyingStateMismatch
            | Self::SyncAuthorityRequired
            | Self::AcceptedEpochMismatch { .. }
            | Self::UnknownSyncGate { .. } => Some(false),
        }
    }

    pub fn into_sync_progress_executor_handoff(
        self,
        runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
        stage: crate::RuntimeDiagnosticStage,
    ) -> crate::SyncProgressExecutorHandoff {
        let (handoff, cause) = self.sync_progress_executor_handoff_and_cause(stage);
        if let Some(cause) = cause {
            runtime.record_runtime_operation_error(cause);
        }
        handoff
    }

    pub fn sync_progress_executor_handoff_and_cause(
        self,
        stage: crate::RuntimeDiagnosticStage,
    ) -> (
        crate::SyncProgressExecutorHandoff,
        Option<RuntimeOperationErrorDiagnostic>,
    ) {
        use crate::SyncProgressExecutorHandoff;

        let error_class = runtime_sync_start_error_class(&self);
        match self {
            Self::LocalStoreNotOpen { .. } => (
                SyncProgressExecutorHandoff::GlobalRetry,
                Some(RuntimeOperationErrorDiagnostic::sync_progress(
                    stage,
                    error_class,
                    true,
                )),
            ),
            Self::RuntimePaused
            | Self::AccountBindingRequired
            | Self::AccountVerificationRequired
            | Self::AccountVerificationUnavailable
            | Self::AccountFrozen
            | Self::AccountSessionInvalid
            | Self::AccountSessionExpired => (
                SyncProgressExecutorHandoff::GlobalRetry,
                Some(RuntimeOperationErrorDiagnostic::sync_progress(
                    stage,
                    error_class,
                    true,
                )),
            ),
            Self::RuntimeMaterialRequired | Self::ScopeSyncBusy => (
                SyncProgressExecutorHandoff::ScopeRetry,
                Some(RuntimeOperationErrorDiagnostic::sync_progress(
                    stage,
                    error_class,
                    true,
                )),
            ),
            error @ (Self::InvalidSyncLocator
            | Self::SpaceGrantRequired
            | Self::SpaceCapabilityRequired
            | Self::SpaceGrantMismatch
            | Self::SpaceCapabilityMismatch
            | Self::RuntimeMaterialMismatch
            | Self::SyncKeyingStateMismatch
            | Self::SyncAuthorityRequired
            | Self::AcceptedEpochMismatch { .. }
            | Self::UnknownSyncGate { .. }) => (
                SyncProgressExecutorHandoff::ScopeRetry,
                Some(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        stage,
                        runtime_sync_start_error_class(&error),
                        false,
                    ),
                ),
            ),
        }
    }
}

pub fn runtime_sync_start_error_class(
    error: &RuntimeSyncStartError,
) -> crate::RuntimeDiagnosticErrorClass {
    SyncGateRefusal::from(error).diagnostic_class()
}

impl From<RuntimeStoreAccessError> for RuntimeSyncStartError {
    fn from(error: RuntimeStoreAccessError) -> Self {
        match error {
            RuntimeStoreAccessError::LocalStoreNotOpen { state } => {
                Self::LocalStoreNotOpen { state }
            }
            RuntimeStoreAccessError::SyncGateFailed { state, reason } => {
                sync_gate_reason_to_start_error(state, reason)
            }
            RuntimeStoreAccessError::Store(_) => Self::LocalStoreNotOpen {
                state: LocalRuntimeState::Error,
            },
        }
    }
}

fn sync_gate_reason_to_start_error(
    state: LocalRuntimeState,
    reason: SyncGateRefusal,
) -> RuntimeSyncStartError {
    use crate::SecurityFailureCode as Code;
    match reason {
        SyncGateRefusal::Security(Code::AccountBindingRequired) => {
            RuntimeSyncStartError::AccountBindingRequired
        }
        SyncGateRefusal::InvalidSyncLocator => RuntimeSyncStartError::InvalidSyncLocator,
        SyncGateRefusal::SpaceGrantRequired => RuntimeSyncStartError::SpaceGrantRequired,
        SyncGateRefusal::Security(Code::SpaceCapabilityRequired) => {
            RuntimeSyncStartError::SpaceCapabilityRequired
        }
        SyncGateRefusal::SpaceGrantMismatch => RuntimeSyncStartError::SpaceGrantMismatch,
        SyncGateRefusal::Security(Code::SpaceCapabilityMismatch) => {
            RuntimeSyncStartError::SpaceCapabilityMismatch
        }
        SyncGateRefusal::RuntimeMaterialRequired => RuntimeSyncStartError::RuntimeMaterialRequired,
        SyncGateRefusal::RuntimeMaterialMismatch => RuntimeSyncStartError::RuntimeMaterialMismatch,
        SyncGateRefusal::RuntimePaused => RuntimeSyncStartError::RuntimePaused,
        SyncGateRefusal::AccountVerificationRequired => {
            RuntimeSyncStartError::AccountVerificationRequired
        }
        SyncGateRefusal::AccountVerificationUnavailable => {
            RuntimeSyncStartError::AccountVerificationUnavailable
        }
        SyncGateRefusal::AccountFrozen => RuntimeSyncStartError::AccountFrozen,
        SyncGateRefusal::AccountSessionInvalid => RuntimeSyncStartError::AccountSessionInvalid,
        SyncGateRefusal::AccountSessionExpired => RuntimeSyncStartError::AccountSessionExpired,
        reason => RuntimeSyncStartError::UnknownSyncGate { state, reason },
    }
}

impl From<&crate::RuntimeSyncStartError> for crate::SyncGateRefusal {
    fn from(error: &crate::RuntimeSyncStartError) -> Self {
        match error {
            RuntimeSyncStartError::LocalStoreNotOpen { .. } => Self::LocalStoreNotOpen,
            RuntimeSyncStartError::InvalidSyncLocator => Self::InvalidSyncLocator,
            RuntimeSyncStartError::AccountBindingRequired => {
                Self::Security(crate::SecurityFailureCode::AccountBindingRequired)
            }
            RuntimeSyncStartError::SpaceGrantRequired => Self::SpaceGrantRequired,
            RuntimeSyncStartError::SpaceCapabilityRequired => {
                Self::Security(crate::SecurityFailureCode::SpaceCapabilityRequired)
            }
            RuntimeSyncStartError::RuntimeMaterialRequired => Self::RuntimeMaterialRequired,
            RuntimeSyncStartError::SpaceGrantMismatch => Self::SpaceGrantMismatch,
            RuntimeSyncStartError::SpaceCapabilityMismatch => {
                Self::Security(crate::SecurityFailureCode::SpaceCapabilityMismatch)
            }
            RuntimeSyncStartError::RuntimeMaterialMismatch => Self::RuntimeMaterialMismatch,
            RuntimeSyncStartError::SyncKeyingStateMismatch => Self::SyncKeyingStateMismatch,
            RuntimeSyncStartError::SyncAuthorityRequired => {
                Self::Security(crate::SecurityFailureCode::SyncAuthorityRequired)
            }
            RuntimeSyncStartError::AcceptedEpochMismatch { .. } => Self::SyncAcceptedEpochMismatch,
            RuntimeSyncStartError::RuntimePaused => Self::RuntimePaused,
            RuntimeSyncStartError::ScopeSyncBusy => Self::SyncScopeBusy,
            RuntimeSyncStartError::AccountVerificationRequired => Self::AccountVerificationRequired,
            RuntimeSyncStartError::AccountVerificationUnavailable => {
                Self::AccountVerificationUnavailable
            }
            RuntimeSyncStartError::AccountFrozen => Self::AccountFrozen,
            RuntimeSyncStartError::AccountSessionInvalid => Self::AccountSessionInvalid,
            RuntimeSyncStartError::AccountSessionExpired => Self::AccountSessionExpired,
            RuntimeSyncStartError::UnknownSyncGate { reason, .. } => reason.clone(),
        }
    }
}

impl From<crate::RuntimeSyncStartError> for crate::SyncGateRefusal {
    fn from(error: crate::RuntimeSyncStartError) -> Self {
        Self::from(&error)
    }
}
