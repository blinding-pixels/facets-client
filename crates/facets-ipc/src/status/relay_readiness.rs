use crate::RelayUnavailableReasonDto;
use facets_runtime::{FacetsRuntime, RuntimeSyncServicePhase, RuntimeSyncServiceStatus};
use serde::Serialize;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum RelayReadinessStateDto {
    Ready,
    Unconfigured,
    Unavailable,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RelayReadinessDto {
    pub state: RelayReadinessStateDto,
    pub unavailable_reason: Option<RelayUnavailableReasonDto>,
}

pub fn relay_status_from_runtime(runtime: &FacetsRuntime) -> RelayReadinessDto {
    relay_status_from_sync_service_status(
        &runtime.sync_service_status(),
        runtime.cloud_session().relay_url_configured(),
    )
}

pub(super) fn relay_status_from_sync_service_status(
    status: &RuntimeSyncServiceStatus,
    relay_url_configured: bool,
) -> RelayReadinessDto {
    if !relay_url_configured {
        return RelayReadinessDto {
            state: RelayReadinessStateDto::Unconfigured,
            unavailable_reason: Some(RelayUnavailableReasonDto::RelayNotConfigured),
        };
    }
    let (state, unavailable_reason) = match status.phase {
        RuntimeSyncServicePhase::Online => (RelayReadinessStateDto::Ready, None),
        RuntimeSyncServicePhase::WaitingForRelay
        | RuntimeSyncServicePhase::Connecting
        | RuntimeSyncServicePhase::Backoff => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::SyncReconnecting),
        ),
        RuntimeSyncServicePhase::Disabled | RuntimeSyncServicePhase::LocalOnly => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::SyncServiceDisabled),
        ),
        RuntimeSyncServicePhase::WaitingForUnlock => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::LocalUnlockRequired),
        ),
        RuntimeSyncServicePhase::WaitingForAccount => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::AccountBindingRequired),
        ),
        RuntimeSyncServicePhase::WaitingForVerification => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::AccountVerificationRequired),
        ),
        RuntimeSyncServicePhase::WaitingForGrant => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::WorkspaceGrantRequired),
        ),
        RuntimeSyncServicePhase::WaitingForRuntimeMaterial => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::RuntimeMaterialRequired),
        ),
        RuntimeSyncServicePhase::Paused => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::RuntimePaused),
        ),
        RuntimeSyncServicePhase::Error => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::SyncServiceError),
        ),
        RuntimeSyncServicePhase::Stopped => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::SyncServiceStopped),
        ),
        RuntimeSyncServicePhase::UpdateRequired => (
            RelayReadinessStateDto::Unavailable,
            Some(RelayUnavailableReasonDto::UpdateRequired),
        ),
    };
    RelayReadinessDto {
        state,
        unavailable_reason,
    }
}
