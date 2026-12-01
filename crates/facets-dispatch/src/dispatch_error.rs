use crate::{DispatchRequirementBlockedState, DispatchRequirementDeniedReason};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandlerErrorKind {
    InvalidRequest,
    Unavailable,
    Internal,
}

#[derive(Clone, PartialEq, Eq)]
pub struct HandlerError {
    pub kind: HandlerErrorKind,
    pub native_diagnostic: &'static str,
    pub native_cause: Option<facets_runtime::RuntimeDiagnosticErrorClass>,
}

impl fmt::Debug for HandlerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HandlerError")
            .field("kind", &self.kind)
            .field("native_diagnostic", &"<redacted>")
            .finish()
    }
}

impl HandlerError {
    pub fn internal(native_diagnostic: &'static str) -> Self {
        Self {
            kind: HandlerErrorKind::Internal,
            native_diagnostic,
            native_cause: None,
        }
    }

    pub fn invalid_request(native_diagnostic: &'static str) -> Self {
        Self {
            kind: HandlerErrorKind::InvalidRequest,
            native_diagnostic,
            native_cause: None,
        }
    }

    pub fn unavailable(native_diagnostic: &'static str) -> Self {
        Self {
            kind: HandlerErrorKind::Unavailable,
            native_diagnostic,
            native_cause: None,
        }
    }

    pub fn with_native_cause(mut self, cause: facets_runtime::RuntimeDiagnosticErrorClass) -> Self {
        self.native_cause = Some(cause);
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DispatchResult {
    Handled(crate::DispatchResponse),
    Blocked(DispatchRequirementBlockedState),
    Denied(DispatchRequirementDeniedReason),
    HandlerError(HandlerError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchFailureClass {
    AccessDenied,
    InvalidRequest,
    HostUnavailable,
    InternalError,
    Locked,
    NotReady,
}

impl HandlerErrorKind {
    pub fn failure_class(self) -> DispatchFailureClass {
        match self {
            HandlerErrorKind::InvalidRequest => DispatchFailureClass::InvalidRequest,
            HandlerErrorKind::Unavailable => DispatchFailureClass::HostUnavailable,
            HandlerErrorKind::Internal => DispatchFailureClass::InternalError,
        }
    }
}

impl DispatchResult {
    pub fn failure_class(&self) -> Option<DispatchFailureClass> {
        match self {
            DispatchResult::Denied(_) => Some(DispatchFailureClass::AccessDenied),
            DispatchResult::HandlerError(error) => Some(error.kind.failure_class()),
            DispatchResult::Blocked(DispatchRequirementBlockedState::VaultLocked) => {
                Some(DispatchFailureClass::Locked)
            }
            DispatchResult::Blocked(DispatchRequirementBlockedState::SpaceGrantRequired) => {
                Some(DispatchFailureClass::NotReady)
            }
            DispatchResult::Blocked(DispatchRequirementBlockedState::CliGrantRequired) => {
                Some(DispatchFailureClass::AccessDenied)
            }
            DispatchResult::Handled(_) => None,
        }
    }

    pub fn native_diagnostic(&self) -> Option<&'static str> {
        match self {
            DispatchResult::HandlerError(error) => Some(error.native_diagnostic),
            DispatchResult::Denied(DispatchRequirementDeniedReason::UnknownCommand) => {
                Some("dispatch-denied-unknown-command")
            }
            DispatchResult::Denied(DispatchRequirementDeniedReason::TransportNotAllowed) => {
                Some("dispatch-denied-transport-not-allowed")
            }
            DispatchResult::Denied(DispatchRequirementDeniedReason::CliSessionRequired) => {
                Some("dispatch-denied-cli-session-required")
            }
            DispatchResult::Denied(DispatchRequirementDeniedReason::CliGrantInsufficient) => {
                Some("dispatch-denied-cli-grant-insufficient")
            }
            DispatchResult::Blocked(DispatchRequirementBlockedState::VaultLocked) => {
                Some("dispatch-blocked-vault-locked")
            }
            DispatchResult::Blocked(DispatchRequirementBlockedState::SpaceGrantRequired) => {
                Some("dispatch-blocked-space-grant-required")
            }
            DispatchResult::Blocked(DispatchRequirementBlockedState::CliGrantRequired) => {
                Some("dispatch-blocked-cli-grant-required")
            }
            DispatchResult::Handled(_) => None,
        }
    }

    pub fn native_cause(&self) -> Option<facets_runtime::RuntimeDiagnosticErrorClass> {
        match self {
            Self::HandlerError(error) => error.native_cause,
            Self::Handled(_) | Self::Blocked(_) | Self::Denied(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handler_error_debug_redacts_native_diagnostic() {
        let error = HandlerError::internal("provider=https://private.example token=secret");
        let debug = format!("{error:?}");

        assert!(debug.contains("Internal"));
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("private.example"));
        assert!(!debug.contains("token=secret"));
    }

    #[test]
    fn dispatch_result_debug_redacts_handler_native_diagnostic() {
        let result = DispatchResult::HandlerError(HandlerError::unavailable("sqlcipher-key"));
        let debug = format!("{result:?}");

        assert!(debug.contains("HandlerError"));
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("sqlcipher-key"));
    }

    #[test]
    fn dispatch_failure_class_owns_denied_and_handler_classification() {
        assert_eq!(
            DispatchResult::Denied(DispatchRequirementDeniedReason::UnknownCommand).failure_class(),
            Some(DispatchFailureClass::AccessDenied)
        );
        assert_eq!(
            DispatchResult::HandlerError(HandlerError::invalid_request("bad-json")).failure_class(),
            Some(DispatchFailureClass::InvalidRequest)
        );
        assert_eq!(
            DispatchResult::HandlerError(HandlerError::unavailable("store-unavailable"))
                .failure_class(),
            Some(DispatchFailureClass::HostUnavailable)
        );
        assert_eq!(
            DispatchResult::HandlerError(HandlerError::internal("panic")).failure_class(),
            Some(DispatchFailureClass::InternalError)
        );
        assert_eq!(
            DispatchResult::Blocked(DispatchRequirementBlockedState::VaultLocked).failure_class(),
            Some(DispatchFailureClass::Locked)
        );
    }
}
