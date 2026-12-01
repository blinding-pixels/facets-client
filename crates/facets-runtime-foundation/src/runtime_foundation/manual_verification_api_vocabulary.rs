use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use facets_store::TrustPinSource;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeginManualVerificationRequest {
    pub peer_account_id: String,
    pub peer_display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeginManualVerificationForMemberRequest {
    pub space_id: facets_sync::SpaceId,
    pub member_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualVerificationNativeDisplay {
    pub session_id: String,
    pub peer_account_id: String,
    pub peer_display_name: String,
    pub algorithm_id: String,
    pub words: Vec<String>,
    pub checksum_word: String,
    pub expires_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeginManualVerificationReport {
    pub command: RuntimeCommandReport,
    pub native_display: Option<ManualVerificationNativeDisplay>,
}

impl BeginManualVerificationReport {
    pub fn applied(
        state: LocalRuntimeState,
        native_display: ManualVerificationNativeDisplay,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            native_display: Some(native_display),
        }
    }

    pub fn unavailable(
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::unavailable(state, reason),
            native_display: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmManualVerificationRequest {
    pub session_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmManualVerificationReport {
    pub command: RuntimeCommandReport,
    pub pin_entry_id: Option<String>,
    pub trust_source: Option<TrustPinSource>,
    pub user_presence_method_class: Option<String>,
}

impl ConfirmManualVerificationReport {
    pub fn applied(
        state: LocalRuntimeState,
        pin_entry_id: String,
        trust_source: TrustPinSource,
        user_presence_method_class: String,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            pin_entry_id: Some(pin_entry_id),
            trust_source: Some(trust_source),
            user_presence_method_class: Some(user_presence_method_class),
        }
    }

    pub fn unavailable(
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::unavailable(state, reason),
            pin_entry_id: None,
            trust_source: None,
            user_presence_method_class: None,
        }
    }
}
