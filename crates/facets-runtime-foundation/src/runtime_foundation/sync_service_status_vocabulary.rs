#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeSyncServicePhase {
    Disabled,
    LocalOnly,
    WaitingForUnlock,
    WaitingForAccount,
    WaitingForVerification,
    WaitingForGrant,
    WaitingForRuntimeMaterial,
    WaitingForRelay,
    Connecting,
    Online,
    Paused,
    Backoff,
    Error,
    Stopped,
    UpdateRequired,
}

impl RuntimeSyncServicePhase {
    pub fn reason(self) -> Option<&'static str> {
        Some(match self {
            Self::Disabled => "sync-service-disabled",
            Self::LocalOnly => "facets-envelope-sync-local-only",
            Self::WaitingForUnlock => "local-unlock-required",
            Self::WaitingForAccount => "account-binding-required",
            Self::WaitingForVerification => "account-verification-required",
            Self::WaitingForGrant => "workspace-grant-required",
            Self::WaitingForRuntimeMaterial => "runtime-material-required",
            Self::WaitingForRelay => "facets-relay-url-not-configured",
            Self::Paused => "runtime-paused",
            Self::Backoff => "sync-backoff",
            Self::Error => "sync-service-error",
            Self::Stopped => "sync-service-stopped",
            Self::UpdateRequired => "app-update-required",
            Self::Connecting | Self::Online => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSyncWait {
    pub space_id: String,
    pub class: &'static str,
    pub since_unix_ms: u64,
    pub epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSyncServiceStatus {
    pub phase: RuntimeSyncServicePhase,
    pub unavailable_reason: Option<&'static str>,
    pub sync_work_active: bool,
    pub pending_reconnect: bool,
    pub completed_cycles: u64,
    pub coalesced_reconnects: u64,
    pub unsent_work: crate::RuntimeUnsentWorkCounts,
    pub waits: Vec<RuntimeSyncWait>,
}
