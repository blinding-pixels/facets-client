#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalRuntimeState {
    Locked,
    Unlocked,
    AccountBound,
    SpaceGranted,
    LocalStoreOpen,
    SyncEnrolled,
    RuntimeMaterialReady,
    Paused,
    Offline,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeCommandStatus {
    Applied,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeCommandReport {
    pub status: RuntimeCommandStatus,
    pub state: LocalRuntimeState,
    pub reason: Option<crate::RuntimeDiagnosticErrorClass>,
}

impl RuntimeCommandReport {
    pub fn applied(state: LocalRuntimeState) -> Self {
        Self {
            status: RuntimeCommandStatus::Applied,
            state,
            reason: None,
        }
    }

    pub fn unavailable(
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            status: RuntimeCommandStatus::Unavailable,
            state,
            reason: Some(reason),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeInviteProcessingReport {
    pub command: RuntimeCommandReport,
    pub durable_transition_count: usize,
}

impl RuntimeInviteProcessingReport {
    pub fn applied(state: LocalRuntimeState, durable_transition_count: usize) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            durable_transition_count,
        }
    }

    pub fn unavailable(
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
        durable_transition_count: usize,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::unavailable(state, reason),
            durable_transition_count,
        }
    }
}
