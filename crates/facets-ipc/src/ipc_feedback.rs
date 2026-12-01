use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FeedbackKindDto {
    Feedback,
    Problem,
}

#[derive(Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FeedbackSendRequestDto {
    pub kind: FeedbackKindDto,
    pub text: String,
    pub client_mutation_id: String,
    pub problem_bundle: Option<Vec<u8>>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(tag = "status", rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum FeedbackSendResultDto {
    Sent { id: String },
    Offline,
    TooLarge,
    Rejected,
    Unavailable,
}

impl FeedbackSendResultDto {
    pub fn feedback_send_result_diagnostic_class(
        &self,
    ) -> Option<facets_runtime::RuntimeDiagnosticErrorClass> {
        match self {
            Self::Sent { .. } => None,
            Self::Offline => Some(facets_runtime::RuntimeDiagnosticErrorClass::FEEDBACK_OFFLINE),
            Self::TooLarge => Some(facets_runtime::RuntimeDiagnosticErrorClass::FEEDBACK_TOO_LARGE),
            Self::Rejected => Some(facets_runtime::RuntimeDiagnosticErrorClass::FEEDBACK_REJECTED),
            Self::Unavailable => {
                Some(facets_runtime::RuntimeDiagnosticErrorClass::FEEDBACK_UNAVAILABLE)
            }
        }
    }
}
