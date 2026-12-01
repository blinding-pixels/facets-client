use facets_runtime::{
    ConfirmManualVerificationRequest, FacetsRuntime, ManualVerificationNativeDisplay,
};
use facets_sync::SpaceId;
use serde::{Deserialize, Serialize};

use crate::{
    command_from_report, BackendCommandDto, HostRefusalReason,
    ManualVerificationUnavailableReasonDto,
};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BeginManualVerificationForMemberRequestDto {
    pub space_id: SpaceId,
    pub member_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ManualVerificationFlowStatusDto {
    pub state: ManualVerificationFlowStateDto,
    pub session_id: Option<String>,
    pub peer_account_id: Option<String>,
    pub algorithm_id: Option<String>,
    pub expires_at_unix_ms: Option<u64>,
    pub unavailable_reason: Option<ManualVerificationUnavailableReasonDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ManualVerificationFlowStateDto {
    Started,
    Dismissed,
    Failed,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BeginManualVerificationResponseDto {
    pub command: BackendCommandDto,
    pub flow: Option<ManualVerificationFlowStatusDto>,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmManualVerificationRequestDto {
    pub session_id: String,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ConfirmManualVerificationResponseDto {
    pub command: BackendCommandDto,
    pub pin_entry_id: Option<String>,
    pub trust_source: Option<ManualVerificationTrustSourceDto>,
    pub user_presence_method_class: Option<String>,
}

pub fn confirm_manual_verification(
    runtime: &FacetsRuntime,
    request: ConfirmManualVerificationRequestDto,
) -> ConfirmManualVerificationResponseDto {
    let report =
        runtime
            .security_engine()
            .confirm_manual_verification(ConfirmManualVerificationRequest {
                session_id: request.session_id,
            });
    ConfirmManualVerificationResponseDto {
        command: manual_verification_command_from_report(
            "confirm-manual-verification",
            runtime,
            report.command,
        ),
        pin_entry_id: report.pin_entry_id,
        trust_source: report
            .trust_source
            .map(ManualVerificationTrustSourceDto::from),
        user_presence_method_class: report.user_presence_method_class,
    }
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ManualVerificationTrustSourceDto {
    ProviderAsserted,
    ManuallyVerified,
}

impl From<facets_store::TrustPinSource> for ManualVerificationTrustSourceDto {
    fn from(source: facets_store::TrustPinSource) -> Self {
        match source {
            facets_store::TrustPinSource::ProviderAsserted => Self::ProviderAsserted,
            facets_store::TrustPinSource::ManuallyVerified => Self::ManuallyVerified,
        }
    }
}

fn manual_verification_command_from_report(
    command_name: &'static str,
    runtime: &FacetsRuntime,
    report: facets_runtime::RuntimeCommandReport,
) -> BackendCommandDto {
    let mut command = command_from_report(command_name, runtime, report);
    command.unavailable_reason = command
        .unavailable_reason
        .map(|reason| collapse_member_manual_verification_reason(&reason).to_string());
    command
}

pub fn begin_manual_verification_member_response(
    runtime: &FacetsRuntime,
    report: facets_runtime::BeginManualVerificationReport,
) -> BeginManualVerificationResponseDto {
    let command = manual_verification_command_from_report(
        "begin-manual-verification-for-member",
        runtime,
        report.command,
    );
    BeginManualVerificationResponseDto {
        flow: report
            .native_display
            .filter(|_| command.status == crate::BackendCommandStatusDto::Applied)
            .map(started_manual_verification_flow),
        command,
    }
}

pub fn manual_verification_terminal_response(
    mut command: BackendCommandDto,
    state: ManualVerificationFlowStateDto,
    unavailable_reason: Option<&'static str>,
) -> BeginManualVerificationResponseDto {
    let cancelled = matches!(
        unavailable_reason,
        Some(
            "native-manual-verification-dismissed" | "native-manual-verification-window-cancelled"
        )
    );
    let reason = unavailable_reason
        .filter(|_| !cancelled)
        .map(manual_verification_unavailable_reason);
    command.status = if cancelled {
        crate::BackendCommandStatusDto::Applied
    } else {
        crate::BackendCommandStatusDto::Unavailable
    };
    command.unavailable_reason = reason.map(|reason| reason.as_str().to_string());
    BeginManualVerificationResponseDto {
        command,
        flow: Some(ManualVerificationFlowStatusDto {
            state: if cancelled {
                ManualVerificationFlowStateDto::Dismissed
            } else {
                state
            },
            session_id: None,
            peer_account_id: None,
            algorithm_id: None,
            expires_at_unix_ms: None,
            unavailable_reason: reason,
        }),
    }
}

fn started_manual_verification_flow(
    native_display: ManualVerificationNativeDisplay,
) -> ManualVerificationFlowStatusDto {
    ManualVerificationFlowStatusDto {
        state: ManualVerificationFlowStateDto::Started,
        session_id: Some(native_display.session_id),
        peer_account_id: Some(native_display.peer_account_id),
        algorithm_id: Some(native_display.algorithm_id),
        expires_at_unix_ms: Some(native_display.expires_at_unix_ms),
        unavailable_reason: None,
    }
}

pub(crate) fn collapse_member_manual_verification_reason(reason: &str) -> &'static str {
    manual_verification_unavailable_reason(reason).as_str()
}

fn manual_verification_unavailable_reason(reason: &str) -> ManualVerificationUnavailableReasonDto {
    use ManualVerificationUnavailableReasonDto as Reason;
    match reason {
        "local-unlock-required" => Reason::LocalStoreNotOpen,
        "space-invite-identity-resolution-required"
        | "space-member-not-found"
        | "trust-pin-required" => Reason::PeerUnavailable,
        reason => Reason::from_str(reason).unwrap_or(Reason::Unavailable),
    }
}
