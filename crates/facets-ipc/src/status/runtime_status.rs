use facets_runtime::{
    BackgroundContinuityState, BackgroundKernelMode, FacetsRuntime, LocalRuntimeState,
    RuntimeCommandReport, RuntimeCommandStatus, RuntimeSyncServicePhase, RuntimeSyncServiceStatus,
};
use serde::Serialize;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum BackendStateDto {
    Locked,
    Unlocked,
    AccountBound,
    WorkspaceGranted,
    LocalStoreOpen,
    SyncEnrolled,
    RuntimeMaterialReady,
    Paused,
    Offline,
    Error,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum BackendEngineDto {
    SecurityEngine,
}

impl From<LocalRuntimeState> for BackendStateDto {
    fn from(state: LocalRuntimeState) -> Self {
        match state {
            LocalRuntimeState::Locked => Self::Locked,
            LocalRuntimeState::Unlocked => Self::Unlocked,
            LocalRuntimeState::AccountBound => Self::AccountBound,
            LocalRuntimeState::SpaceGranted => Self::WorkspaceGranted,
            LocalRuntimeState::LocalStoreOpen => Self::LocalStoreOpen,
            LocalRuntimeState::SyncEnrolled => Self::SyncEnrolled,
            LocalRuntimeState::RuntimeMaterialReady => Self::RuntimeMaterialReady,
            LocalRuntimeState::Paused => Self::Paused,
            LocalRuntimeState::Offline => Self::Offline,
            LocalRuntimeState::Error => Self::Error,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum BackendCommandStatusDto {
    Applied,
    Unavailable,
}

impl From<RuntimeCommandStatus> for BackendCommandStatusDto {
    fn from(status: RuntimeCommandStatus) -> Self {
        match status {
            RuntimeCommandStatus::Applied => Self::Applied,
            RuntimeCommandStatus::Unavailable => Self::Unavailable,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum LocalStoreStateDto {
    Closed,
    Open,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SyncStateDto {
    Offline,
    Online,
    Error,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SyncServicePhaseDto {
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

impl From<RuntimeSyncServicePhase> for SyncServicePhaseDto {
    fn from(phase: RuntimeSyncServicePhase) -> Self {
        match phase {
            RuntimeSyncServicePhase::Disabled => Self::Disabled,
            RuntimeSyncServicePhase::LocalOnly => Self::LocalOnly,
            RuntimeSyncServicePhase::WaitingForUnlock => Self::WaitingForUnlock,
            RuntimeSyncServicePhase::WaitingForAccount => Self::WaitingForAccount,
            RuntimeSyncServicePhase::WaitingForVerification => Self::WaitingForVerification,
            RuntimeSyncServicePhase::WaitingForGrant => Self::WaitingForGrant,
            RuntimeSyncServicePhase::WaitingForRuntimeMaterial => Self::WaitingForRuntimeMaterial,
            RuntimeSyncServicePhase::WaitingForRelay => Self::WaitingForRelay,
            RuntimeSyncServicePhase::Connecting => Self::Connecting,
            RuntimeSyncServicePhase::Online => Self::Online,
            RuntimeSyncServicePhase::Paused => Self::Paused,
            RuntimeSyncServicePhase::Backoff => Self::Backoff,
            RuntimeSyncServicePhase::Error => Self::Error,
            RuntimeSyncServicePhase::Stopped => Self::Stopped,
            RuntimeSyncServicePhase::UpdateRequired => Self::UpdateRequired,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum BackgroundKernelModeDto {
    Inactive,
    Attached,
    Detached,
}

impl From<BackgroundKernelMode> for BackgroundKernelModeDto {
    fn from(mode: BackgroundKernelMode) -> Self {
        match mode {
            BackgroundKernelMode::Inactive => Self::Inactive,
            BackgroundKernelMode::Attached => Self::Attached,
            BackgroundKernelMode::Detached => Self::Detached,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum BackgroundContinuityStateDto {
    Inactive,
    Ready,
    Denied,
}

impl From<BackgroundContinuityState> for BackgroundContinuityStateDto {
    fn from(state: BackgroundContinuityState) -> Self {
        match state {
            BackgroundContinuityState::Inactive => Self::Inactive,
            BackgroundContinuityState::Ready => Self::Ready,
            BackgroundContinuityState::Denied => Self::Denied,
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum HostMaterialStateDto {
    NotExposed,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct LocalStoreStatusDto {
    pub state: LocalStoreStateDto,
    pub host_material: HostMaterialStateDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SyncStatusDto {
    pub state: SyncStateDto,
    pub transport: String,
    pub unavailable_reason: Option<crate::RelayUnavailableReasonDto>,
    pub service_phase: SyncServicePhaseDto,
    pub sync_work_active: bool,
    pub pending_reconnect: bool,
    pub unsent_work: UnsentWorkCountsDto,
    pub waits: Vec<SyncWaitDto>,
    pub update_deadline: Option<UpdateDeadlineDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateDeadlineDto {
    pub stops_syncing_at_unix_ms: u64,
    pub days_left: u32,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UnsentWorkCountsDto {
    pub changes: u64,
    pub invites: u64,
    pub membership_steps: u64,
    pub uploads: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SyncActivityItemDto {
    Changes {
        count: u64,
    },
    Invite {
        email: Option<String>,
    },
    InviteAwaitingRecipient {
        email: String,
    },
    MembershipSteps {
        count: u64,
    },
    Upload {
        name: String,
        percent: Option<u8>,
    },
    SpaceSend {
        recipient: Option<String>,
        percent: u8,
    },
    SpaceSendRefused {
        recipient: Option<String>,
    },
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SyncActivityDto {
    pub items: Vec<SyncActivityItemDto>,
    pub unavailable_reason: Option<crate::BackgroundUnavailableReasonDto>,
}

pub fn sync_activity_from_runtime(runtime: &FacetsRuntime) -> SyncActivityDto {
    let work = match runtime.unsent_work() {
        Ok(work) => work,
        Err(reason) => {
            runtime.record_app_runtime_surface_failure(
                facets_runtime::RuntimeDiagnosticStage::LOCAL_STORE,
                reason,
                false,
            );
            return SyncActivityDto {
                items: Vec::new(),
                unavailable_reason: Some(crate::BackgroundUnavailableReasonDto::Unavailable),
            };
        }
    };
    let mut items = Vec::new();
    if work.changes > 0 {
        items.push(SyncActivityItemDto::Changes {
            count: work.changes,
        });
    }
    items.extend(
        work.invite_recipient_emails
            .into_iter()
            .map(|email| SyncActivityItemDto::Invite { email }),
    );
    items.extend(
        work.invites_awaiting_recipient_emails
            .into_iter()
            .map(|email| SyncActivityItemDto::InviteAwaitingRecipient { email }),
    );
    if work.membership_steps > 0 {
        items.push(SyncActivityItemDto::MembershipSteps {
            count: work.membership_steps,
        });
    }
    items.extend(
        work.uploads
            .into_iter()
            .map(|upload| SyncActivityItemDto::Upload {
                name: upload.display_name,
                percent: upload.percent,
            }),
    );
    items.extend(work.space_sends.into_iter().map(|send| {
        if send.refused_over_byte_cap {
            SyncActivityItemDto::SpaceSendRefused {
                recipient: send.recipient,
            }
        } else {
            SyncActivityItemDto::SpaceSend {
                recipient: send.recipient,
                percent: send.percent,
            }
        }
    }));
    SyncActivityDto {
        items,
        unavailable_reason: None,
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SyncWaitDto {
    pub space_id: String,
    pub class: String,
    pub history_stop: Option<crate::SyncHistoryStopReasonDto>,
    pub since_unix_ms: u64,
    pub epoch: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BackgroundServicesStatusDto {
    pub sync: BackgroundContinuityStateDto,
    pub reminder_scheduler: BackgroundContinuityStateDto,
    pub notification_router: BackgroundContinuityStateDto,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BackgroundStatusDto {
    pub authority_generation: u64,
    pub reminder_states: Vec<LocalReminderStateDto>,
    pub mode: BackgroundKernelModeDto,
    pub keepalive_active: bool,
    pub attached_window_count: usize,
    pub services: BackgroundServicesStatusDto,
    pub notifications_blocked: bool,
    pub unavailable_reason: Option<crate::BackgroundUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BackendStatusDto {
    pub state: BackendStateDto,
    pub backend: BackendEngineDto,
    pub unsupported_reason: Option<String>,
    pub local_store: LocalStoreStatusDto,
    pub sync: SyncStatusDto,
    pub authority_generation: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BackendCommandDto {
    pub command: String,
    pub status: BackendCommandStatusDto,
    pub unavailable_reason: Option<String>,
    pub backend: BackendStatusDto,
}

pub fn status_from_runtime(runtime: &FacetsRuntime) -> BackendStatusDto {
    let (presented_state, data_state, authority_generation) =
        runtime.authority().presented_authority_snapshot();
    BackendStatusDto {
        state: presented_state.into(),
        backend: BackendEngineDto::SecurityEngine,
        unsupported_reason: runtime
            .authority()
            .startup_unavailable_reason()
            .map(str::to_string),
        local_store: local_store_status_from_state(data_state),
        sync: sync_status_from_runtime(runtime),
        authority_generation,
    }
}

pub fn background_status_from_runtime(runtime: &FacetsRuntime) -> BackgroundStatusDto {
    let (_, _, authority_generation) = runtime.authority().presented_authority_snapshot();
    match runtime.background().background_kernel_status() {
        Ok(status) => {
            let (reminder_states, unavailable_reason) =
                match runtime.background().background_local_reminder_states() {
                    Ok(states) => (states.into_iter().map(Into::into).collect(), None),
                    Err(denial) => (Vec::new(), Some(background_unavailable_reason(denial))),
                };
            BackgroundStatusDto {
                authority_generation,
                reminder_states,
                mode: status.mode.into(),
                keepalive_active: status.keepalive_active,
                attached_window_count: status.attached_windows.len(),
                services: BackgroundServicesStatusDto {
                    sync: status.services.sync.into(),
                    reminder_scheduler: status.services.reminder_scheduler.into(),
                    notification_router: status.services.notification_router.into(),
                },
                notifications_blocked: status.notifications_blocked,
                unavailable_reason,
            }
        }
        Err(denial) => BackgroundStatusDto {
            authority_generation,
            reminder_states: Vec::new(),
            mode: BackgroundKernelModeDto::Inactive,
            keepalive_active: false,
            attached_window_count: 0,
            services: BackgroundServicesStatusDto {
                sync: BackgroundContinuityStateDto::Denied,
                reminder_scheduler: BackgroundContinuityStateDto::Denied,
                notification_router: BackgroundContinuityStateDto::Denied,
            },
            notifications_blocked: false,
            unavailable_reason: Some(background_unavailable_reason(denial)),
        },
    }
}

fn background_unavailable_reason(
    denial: facets_runtime::BackgroundDenial,
) -> crate::BackgroundUnavailableReasonDto {
    match denial {
        facets_runtime::BackgroundDenial::Locked => crate::BackgroundUnavailableReasonDto::Locked,
        facets_runtime::BackgroundDenial::Unavailable => {
            crate::BackgroundUnavailableReasonDto::Unavailable
        }
        facets_runtime::BackgroundDenial::AccountBindingUnavailable => {
            crate::BackgroundUnavailableReasonDto::AccountBindingUnavailable
        }
        facets_runtime::BackgroundDenial::GrantRevoked => {
            crate::BackgroundUnavailableReasonDto::GrantRevoked
        }
        facets_runtime::BackgroundDenial::ProviderUnavailable => {
            crate::BackgroundUnavailableReasonDto::ProviderUnavailable
        }
    }
}

pub fn vault_recover_bootstrap(
    runtime: &FacetsRuntime,
    input: facets_runtime::RuntimeRecoveryBootstrapInput,
) -> BackendCommandDto {
    command_from_report(
        "vault-recover-bootstrap",
        runtime,
        runtime.vault_recover_bootstrap(input),
    )
}

pub fn sync_status_from_runtime(runtime: &FacetsRuntime) -> SyncStatusDto {
    sync_status_from_service_status(
        runtime.sync_service_status(),
        runtime.cloud_session().relay_url_configured(),
    )
}

pub fn command_from_report(
    command: &'static str,
    runtime: &FacetsRuntime,
    report: RuntimeCommandReport,
) -> BackendCommandDto {
    BackendCommandDto {
        command: command.into(),
        status: report.status.into(),
        unavailable_reason: report.reason.map(|reason| reason.as_str().to_string()),
        backend: status_from_runtime(runtime),
    }
}

pub fn unavailable_command(
    command: &'static str,
    runtime: &FacetsRuntime,
    reason: &'static str,
) -> BackendCommandDto {
    BackendCommandDto {
        command: command.into(),
        status: BackendCommandStatusDto::Unavailable,
        unavailable_reason: Some(reason.into()),
        backend: status_from_runtime(runtime),
    }
}

fn local_store_status_from_state(state: LocalRuntimeState) -> LocalStoreStatusDto {
    let store_state = match state {
        LocalRuntimeState::LocalStoreOpen
        | LocalRuntimeState::SyncEnrolled
        | LocalRuntimeState::RuntimeMaterialReady
        | LocalRuntimeState::Paused => LocalStoreStateDto::Open,
        LocalRuntimeState::SpaceGranted => LocalStoreStateDto::Closed,
        _ => LocalStoreStateDto::Unavailable,
    };

    LocalStoreStatusDto {
        state: store_state,
        host_material: HostMaterialStateDto::NotExposed,
    }
}

fn sync_status_from_service_status(
    service: RuntimeSyncServiceStatus,
    relay_url_configured: bool,
) -> SyncStatusDto {
    let sync_state = sync_state_from_service_phase(service.phase);
    let transport = match sync_state {
        SyncStateDto::Offline => "unavailable",
        SyncStateDto::Online | SyncStateDto::Error => "available",
    };
    let unavailable_reason = super::relay_readiness::relay_status_from_sync_service_status(
        &service,
        relay_url_configured,
    )
    .unavailable_reason;

    SyncStatusDto {
        state: sync_state,
        transport: transport.into(),
        unavailable_reason,
        service_phase: service.phase.into(),
        sync_work_active: service.sync_work_active,
        pending_reconnect: service.pending_reconnect,
        unsent_work: UnsentWorkCountsDto {
            changes: service.unsent_work.changes,
            invites: service.unsent_work.invites,
            membership_steps: service.unsent_work.membership_steps,
            uploads: service.unsent_work.uploads,
        },
        waits: service
            .waits
            .into_iter()
            .map(|wait| SyncWaitDto {
                space_id: wait.space_id,
                history_stop:
                    <crate::SyncHistoryStopReasonDto as crate::HostRefusalReason>::from_str(
                        wait.class,
                    ),
                class: wait.class.into(),
                since_unix_ms: wait.since_unix_ms,
                epoch: wait.epoch,
            })
            .collect(),
        update_deadline: update_deadline(),
    }
}

fn update_deadline() -> Option<UpdateDeadlineDto> {
    const DAY_MS: u64 = 24 * 60 * 60 * 1000;
    let stops_syncing_at_unix_ms =
        facets_sync::relay_client_protocol_deadline_unix_seconds()?.saturating_mul(1000);
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()?;
    let days_left = stops_syncing_at_unix_ms
        .saturating_sub(now_unix_ms)
        .div_ceil(DAY_MS);
    Some(UpdateDeadlineDto {
        stops_syncing_at_unix_ms,
        days_left: u32::try_from(days_left).unwrap_or(u32::MAX),
    })
}

fn sync_state_from_service_phase(phase: RuntimeSyncServicePhase) -> SyncStateDto {
    match phase {
        RuntimeSyncServicePhase::Online => SyncStateDto::Online,
        RuntimeSyncServicePhase::Error | RuntimeSyncServicePhase::UpdateRequired => {
            SyncStateDto::Error
        }
        RuntimeSyncServicePhase::Disabled
        | RuntimeSyncServicePhase::LocalOnly
        | RuntimeSyncServicePhase::WaitingForUnlock
        | RuntimeSyncServicePhase::WaitingForAccount
        | RuntimeSyncServicePhase::WaitingForVerification
        | RuntimeSyncServicePhase::WaitingForGrant
        | RuntimeSyncServicePhase::WaitingForRuntimeMaterial
        | RuntimeSyncServicePhase::WaitingForRelay
        | RuntimeSyncServicePhase::Connecting
        | RuntimeSyncServicePhase::Paused
        | RuntimeSyncServicePhase::Backoff
        | RuntimeSyncServicePhase::Stopped => SyncStateDto::Offline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_status_serializes_only_safe_service_state() {
        let runtime = FacetsRuntime::default();
        let status = sync_status_from_runtime(&runtime);
        let json = serde_json::to_string(&status).expect("sync status should serialize");

        assert!(json.contains("servicePhase"));
        assert!(json.contains("syncWorkActive"));
        assert!(json.contains("pendingReconnect"));
        assert!(
            !json.contains("serviceGeneration"),
            "the internal sync-attempt fence must not cross IPC: {json}"
        );
        for forbidden in [
            concat!("sql", "cipher"),
            "workspaceKey",
            "envelopeKey",
            "bearer",
            "relayCredential",
            "runtimeMaterial",
            "keyId",
            "ciphertext",
        ] {
            assert!(
                !json.contains(forbidden),
                "safe sync status must not expose {forbidden}: {json}"
            );
        }
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct LocalReminderStateDto {
    pub space_id: facets_sync::SpaceId,
    pub reminder_id: String,
    pub schedule_generation: String,
    pub state: String,
    pub next_remind_at: Option<String>,
}

impl From<facets_runtime::LocalReminderState> for LocalReminderStateDto {
    fn from(value: facets_runtime::LocalReminderState) -> Self {
        Self {
            space_id: value.space_id,
            reminder_id: value.reminder_id,
            schedule_generation: value.schedule_generation,
            next_remind_at: value.next_remind_at,
            state: match value.state {
                facets_store::BackgroundNotificationState::Pending => "pending",
                facets_store::BackgroundNotificationState::Delivered => "delivered",
                facets_store::BackgroundNotificationState::Dismissed => "dismissed",
                facets_store::BackgroundNotificationState::Clicked => "clicked",
                facets_store::BackgroundNotificationState::Cancelled => "cancelled",
            }
            .into(),
        }
    }
}
