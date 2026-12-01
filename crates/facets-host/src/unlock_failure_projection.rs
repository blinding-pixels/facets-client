use crate::unlock::{
    PlatformUnlockErrorPayload, PlatformUnlockOperation as NativePlatformUnlockOperation,
};
use facets_runtime::{
    NativeUnlockFailure, NativeUnlockFailureSite, RuntimeDiagnosticErrorClass as Class,
};

pub(crate) fn native_platform_unlock_failure_diagnostic_class(
    payload: Option<&PlatformUnlockErrorPayload>,
    operation: NativePlatformUnlockOperation,
) -> (Class, Option<&'static str>) {
    let Some(payload) = payload else {
        return (
            match operation {
                NativePlatformUnlockOperation::Create => {
                    Class::NATIVE_UNLOCK_CREATE_ERROR_PAYLOAD_MISSING
                }
                NativePlatformUnlockOperation::Unwrap => {
                    Class::NATIVE_UNLOCK_UNWRAP_ERROR_PAYLOAD_MISSING
                }
                NativePlatformUnlockOperation::SignChallenge => {
                    Class::NATIVE_UNLOCK_SIGNCHALLENGE_ERROR_PAYLOAD_MISSING
                }
                NativePlatformUnlockOperation::DiscardAll => {
                    Class::NATIVE_UNLOCK_DISCARDALL_ERROR_PAYLOAD_MISSING
                }
            },
            None,
        );
    };
    if payload.stage == "authorization-error"
        && payload.domain.as_deref() == Some("facets.platform-unlock-key")
    {
        let class = if payload.code == Some(1) {
            Class::NATIVE_UNLOCK_AUTHORIZATION_TIMEOUT
        } else if payload.code == Some(3) {
            Class::NATIVE_UNLOCK_AUTHORIZATION_LOCK_CANCELLED
        } else {
            Class::NATIVE_UNLOCK_AUTHORIZATION_FACETS_CODE_UNKNOWN
        };
        return (class, None);
    }
    if payload.stage == "bridge-error"
        && payload.domain.as_deref() == Some("platform-unlock-encoding")
    {
        return (Class::NATIVE_UNLOCK_RESPONSE_ENCODING_FAILED, None);
    }
    if payload.stage == "config-error"
        && payload.domain.as_deref() == Some("platform-unlock-config")
    {
        let class = if payload.code == Some(1) {
            Class::NATIVE_UNLOCK_REQUEST_MISSING
        } else if payload.code == Some(5) {
            Class::NATIVE_UNLOCK_THREADING_MAIN_THREAD
        } else {
            Class::NATIVE_UNLOCK_CONFIGURATION_CODE_UNKNOWN
        };
        return (class, None);
    }
    const FIXED: &[(&str, &str, Class)] = &[
        (
            "key-id-empty",
            "config-error",
            Class::NATIVE_UNLOCK_KEY_ID_EMPTY_REFUSED,
        ),
        (
            "key-id-too-long",
            "config-error",
            Class::NATIVE_UNLOCK_KEY_ID_TOO_LONG_REFUSED,
        ),
        (
            "public-key-copy-failed",
            "config-error",
            Class::NATIVE_UNLOCK_PUBLIC_KEY_COPY_FAILED_REFUSED,
        ),
        (
            "peer-key-encoding-invalid",
            "config-error",
            Class::NATIVE_UNLOCK_PEER_KEY_ENCODING_INVALID_REFUSED,
        ),
        (
            "peer-key-length-invalid",
            "config-error",
            Class::NATIVE_UNLOCK_PEER_KEY_LENGTH_INVALID_REFUSED,
        ),
        (
            "secure-enclave-unavailable",
            "secure-enclave-unavailable",
            Class::NATIVE_UNLOCK_SECURE_ENCLAVE_UNAVAILABLE_REFUSED,
        ),
    ];
    if let Some((_, original, class)) = FIXED.iter().find(|(stage, _, _)| *stage == payload.stage) {
        return (*class, Some(*original));
    }
    const STEPS: &[(&str, &str, NativeUnlockFailureSite)] = &[
        (
            "access-control-failed",
            "key-creation-failed",
            NativeUnlockFailureSite::AccessControlFailed,
        ),
        (
            "key-create-failed",
            "key-creation-failed",
            NativeUnlockFailureSite::KeyCreateFailed,
        ),
        (
            "public-key-export-failed",
            "key-creation-failed",
            NativeUnlockFailureSite::PublicKeyExportFailed,
        ),
        (
            "peer-key-import-failed",
            "config-error",
            NativeUnlockFailureSite::PeerKeyImportFailed,
        ),
        (
            "key-lookup-failed",
            "key-agreement-failed",
            NativeUnlockFailureSite::KeyLookupFailed,
        ),
        (
            "key-lookup-item-missing",
            "key-agreement-failed",
            NativeUnlockFailureSite::KeyLookupItemMissing,
        ),
        (
            "key-lookup-type-invalid",
            "key-agreement-failed",
            NativeUnlockFailureSite::KeyLookupTypeInvalid,
        ),
        (
            "key-not-found",
            "key-not-found",
            NativeUnlockFailureSite::KeyNotFound,
        ),
        (
            "key-agreement-failed",
            "key-agreement-failed",
            NativeUnlockFailureSite::KeyAgreementFailed,
        ),
        (
            "authorization-error",
            "authorization-error",
            NativeUnlockFailureSite::AuthorizationError,
        ),
        (
            "authorization-cancelled",
            "authorization-cancelled",
            NativeUnlockFailureSite::AuthorizationCancelled,
        ),
        (
            "key-discard-failed",
            "key-discard-failed",
            NativeUnlockFailureSite::KeyDiscardFailed,
        ),
        (
            "bridge-error",
            "bridge-error",
            NativeUnlockFailureSite::BridgeError,
        ),
        (
            "request-decode-failed",
            "config-error",
            NativeUnlockFailureSite::RequestDecodeFailed,
        ),
    ];
    const CAUSES: &[(&str, NativeUnlockFailure)] = &[
        ("native-error-missing", NativeUnlockFailure::Missing),
        (
            "native-error-domain-unknown",
            NativeUnlockFailure::DomainUnknown,
        ),
        ("native-error-la-unknown", NativeUnlockFailure::LaUnknown),
        ("native-error-os-unknown", NativeUnlockFailure::OsUnknown),
        (
            "native-error-la-auth-failed",
            NativeUnlockFailure::LaAuthFailed,
        ),
        (
            "native-error-la-user-cancel",
            NativeUnlockFailure::LaUserCancel,
        ),
        (
            "native-error-la-user-fallback",
            NativeUnlockFailure::LaUserFallback,
        ),
        (
            "native-error-la-system-cancel",
            NativeUnlockFailure::LaSystemCancel,
        ),
        (
            "native-error-la-passcode-not-set",
            NativeUnlockFailure::LaPasscodeNotSet,
        ),
        (
            "native-error-la-biometry-unavailable",
            NativeUnlockFailure::LaBiometryUnavailable,
        ),
        (
            "native-error-la-biometry-not-enrolled",
            NativeUnlockFailure::LaBiometryNotEnrolled,
        ),
        (
            "native-error-la-biometry-lockout",
            NativeUnlockFailure::LaBiometryLockout,
        ),
        (
            "native-error-la-app-cancel",
            NativeUnlockFailure::LaAppCancel,
        ),
        (
            "native-error-la-invalid-context",
            NativeUnlockFailure::LaInvalidContext,
        ),
        (
            "native-error-la-not-interactive",
            NativeUnlockFailure::LaNotInteractive,
        ),
        ("native-error-os-success", NativeUnlockFailure::OsSuccess),
        (
            "native-error-os-auth-failed",
            NativeUnlockFailure::OsAuthFailed,
        ),
        (
            "native-error-os-user-cancel",
            NativeUnlockFailure::OsUserCancel,
        ),
        (
            "native-error-os-interaction-not-allowed",
            NativeUnlockFailure::OsInteractionNotAllowed,
        ),
        (
            "native-error-os-missing-entitlement",
            NativeUnlockFailure::OsMissingEntitlement,
        ),
        (
            "native-error-os-not-available",
            NativeUnlockFailure::OsNotAvailable,
        ),
        (
            "native-error-os-item-not-found",
            NativeUnlockFailure::OsItemNotFound,
        ),
        (
            "native-error-os-duplicate-item",
            NativeUnlockFailure::OsDuplicateItem,
        ),
        (
            "native-error-os-parameter-invalid",
            NativeUnlockFailure::OsParameterInvalid,
        ),
        (
            "native-error-os-decode-failed",
            NativeUnlockFailure::OsDecodeFailed,
        ),
        (
            "native-error-os-allocation-failed",
            NativeUnlockFailure::OsAllocationFailed,
        ),
        (
            "native-error-os-unimplemented",
            NativeUnlockFailure::OsUnimplemented,
        ),
        ("native-error-os-read-only", NativeUnlockFailure::OsReadOnly),
        (
            "native-error-os-keychain-missing",
            NativeUnlockFailure::OsKeychainMissing,
        ),
        (
            "native-error-os-keychain-invalid",
            NativeUnlockFailure::OsKeychainInvalid,
        ),
        (
            "native-error-decode-data-corrupted",
            NativeUnlockFailure::DecodeDataCorrupted,
        ),
        (
            "native-error-decode-key-missing",
            NativeUnlockFailure::DecodeKeyMissing,
        ),
        (
            "native-error-decode-type-mismatch",
            NativeUnlockFailure::DecodeTypeMismatch,
        ),
        (
            "native-error-decode-value-missing",
            NativeUnlockFailure::DecodeValueMissing,
        ),
    ];
    if let Some((_, original, site)) = STEPS.iter().find(|(stage, _, _)| *stage == payload.stage) {
        let cause = CAUSES
            .iter()
            .find(|(token, _)| Some(*token) == payload.domain.as_deref())
            .map_or(NativeUnlockFailure::CauseTokenUnknown, |(_, cause)| *cause);
        return (site.class(cause), Some(*original));
    }
    (
        match operation {
            NativePlatformUnlockOperation::Create => Class::NATIVE_UNLOCK_CREATE_STAGE_UNKNOWN,
            NativePlatformUnlockOperation::Unwrap => Class::NATIVE_UNLOCK_UNWRAP_STAGE_UNKNOWN,
            NativePlatformUnlockOperation::SignChallenge => {
                Class::NATIVE_UNLOCK_SIGNCHALLENGE_STAGE_UNKNOWN
            }
            NativePlatformUnlockOperation::DiscardAll => {
                Class::NATIVE_UNLOCK_DISCARDALL_STAGE_UNKNOWN
            }
        },
        None,
    )
}

pub(crate) fn platform_unlock_error_reason(
    payload: Option<&PlatformUnlockErrorPayload>,
    operation: NativePlatformUnlockOperation,
) -> &'static str {
    let Some(payload) = payload else {
        return platform_unlock_fallback_reason(operation);
    };
    let (_, original_stage) =
        native_platform_unlock_failure_diagnostic_class(Some(payload), operation);
    let stage = original_stage.map_or(payload.stage.as_str(), |original| original);
    if stage == "config-error" {
        if payload.domain.as_deref() == Some("platform-unlock-config") && payload.code == Some(5) {
            "platform-unlock-threading-invalid"
        } else {
            "platform-unlock-config-error"
        }
    } else if stage == "secure-enclave-unavailable" {
        "secure-enclave-unavailable"
    } else if stage == "key-not-found" {
        "platform-unlock-key-not-found"
    } else if stage == "authorization-cancelled" {
        "platform-unlock-cancelled"
    } else if stage == "authorization-error" {
        if payload.domain.as_deref() == Some("facets.platform-unlock-key")
            && payload.code == Some(1)
        {
            "platform-unlock-timeout"
        } else if payload.domain.as_deref() == Some("facets.platform-unlock-key")
            && payload.code == Some(3)
        {
            "platform-unlock-cancelled"
        } else {
            "platform-unlock-authorization-failed"
        }
    } else if stage == "key-creation-failed" {
        "platform-unlock-key-creation-failed"
    } else if stage == "key-discard-failed" {
        "platform-unlock-key-discard-failed"
    } else {
        platform_unlock_fallback_reason(operation)
    }
}

fn platform_unlock_fallback_reason(operation: NativePlatformUnlockOperation) -> &'static str {
    match operation {
        NativePlatformUnlockOperation::Create => "platform-unlock-key-creation-failed",
        NativePlatformUnlockOperation::DiscardAll => "platform-unlock-key-discard-failed",
        NativePlatformUnlockOperation::Unwrap | NativePlatformUnlockOperation::SignChallenge => {
            "platform-unlock-failed"
        }
    }
}

#[cfg(test)]
#[path = "unlock_failure_projection_tests.rs"]
mod tests;
