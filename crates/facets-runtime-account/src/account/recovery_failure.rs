#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeAccountRecoveryFailure {
    SystemTimeUnavailable,
    EntropyUnavailable,
    LinkUrlUntrusted,
    UnlockPathInvalid,
    LinkExpired,
    LinkConsumed,
    AuthenticationRequired,
    WrapUnavailable,
    CoolingDown,
    ProviderUnavailable,
    Store(crate::RuntimeDiagnosticErrorClass),
    Security(crate::RuntimeDiagnosticErrorClass),
    Cloud(crate::RuntimeDiagnosticErrorClass),
    Relay {
        reason: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    },
    CloudSessionStale,
    NoticeDenied,
    NoticeUnavailable,
    AuthorityInvalid,
    WrapMissing,
    WrapAccountRequired,
    WrapMetadataTooLarge,
    WrapPublicMetadataInvalid,
    WrapRootBase64(facets_runtime_foundation::Base64Failure),
    WrapPublishedAssertionBase64(facets_runtime_foundation::Base64Failure),
    WrapBindingBase64(facets_runtime_foundation::Base64Failure),
    WrapRootEmpty,
    WrapRootTooLarge,
    WrapBindingLengthInvalid,
    WrapRootEncodingNoncanonical,
    WrapBindingEncodingNoncanonical,
    RelayPendingExpiryUnexpected,
    RelayAcknowledgementExpiryMissing,
    RelayAcknowledgementExpiryMismatch,
    RelayStatusUnsupported,
    DiscardProfileMissing,
    PrepareProfileMissing,
    PrepareLifecycleInvalid,
    PrepareCommittedGenerationInvalid,
    PreparePendingGenerationPresent,
    NoticeBootstrapMissing,
    NoticeBindingPublicKeyMissing,
    NoticeBindingPayloadMissing,
    NoticeBindingSignatureMissing,
    DiscardStorePoisoned,
    PrepareStorePoisoned,
    PrepareStageStorePoisoned,
    WrapMetadataInvalid(facets_crypto::VaultProviderDiagnosticClass),
    WrapRootInvalid(facets_crypto::VaultProviderDiagnosticClass),
    WrapPublicMetadataStore(crate::RuntimeDiagnosticErrorClass),
}

impl RuntimeAccountRecoveryFailure {
    pub(crate) fn from_relay(
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
        error: &facets_sync::RelayClientError,
        force_retryable: bool,
    ) -> Self {
        diagnostics.record_runtime_local_failure(
            "account-recovery",
            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
            crate::diagnostics::runtime_relay_diagnostic_class(error.source_diagnostic_class()),
            force_retryable || error.is_retryable(),
        );
        Self::Relay {
            reason: crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()),
            retryable: force_retryable || error.is_retryable(),
        }
    }

    pub(crate) fn from_relay_awaiting_account_authority(
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
        error: &facets_sync::RelayClientError,
    ) -> Self {
        Self::from_relay(diagnostics, error, error.awaits_account())
    }

    pub fn reason(self) -> &'static str {
        match self {
            Self::WrapAccountRequired
            | Self::WrapMetadataTooLarge
            | Self::WrapPublicMetadataInvalid
            | Self::WrapRootBase64(_)
            | Self::WrapPublishedAssertionBase64(_)
            | Self::WrapBindingBase64(_)
            | Self::WrapRootEmpty
            | Self::WrapRootTooLarge
            | Self::WrapBindingLengthInvalid
            | Self::WrapRootEncodingNoncanonical
            | Self::WrapBindingEncodingNoncanonical
            | Self::WrapMetadataInvalid(_)
            | Self::WrapRootInvalid(_)
            | Self::WrapPublicMetadataStore(_) => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_INVALID.as_str()
            }
            Self::RelayPendingExpiryUnexpected
            | Self::RelayAcknowledgementExpiryMissing
            | Self::RelayAcknowledgementExpiryMismatch
            | Self::RelayStatusUnsupported => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_DENIED.as_str()
            }
            Self::DiscardProfileMissing
            | Self::PrepareProfileMissing
            | Self::PrepareLifecycleInvalid
            | Self::PrepareCommittedGenerationInvalid
            | Self::PreparePendingGenerationPresent
            | Self::NoticeBootstrapMissing
            | Self::NoticeBindingPublicKeyMissing
            | Self::NoticeBindingPayloadMissing
            | Self::NoticeBindingSignatureMissing => {
                crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY.as_str()
            }
            Self::DiscardStorePoisoned
            | Self::PrepareStorePoisoned
            | Self::PrepareStageStorePoisoned => {
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE.as_str()
            }
            Self::SystemTimeUnavailable
            | Self::EntropyUnavailable
            | Self::LinkUrlUntrusted
            | Self::UnlockPathInvalid
            | Self::LinkExpired
            | Self::LinkConsumed
            | Self::AuthenticationRequired
            | Self::WrapUnavailable
            | Self::CoolingDown
            | Self::ProviderUnavailable
            | Self::Store(_)
            | Self::Security(_)
            | Self::Cloud(_)
            | Self::Relay { .. }
            | Self::CloudSessionStale
            | Self::NoticeDenied
            | Self::NoticeUnavailable
            | Self::AuthorityInvalid
            | Self::WrapMissing => self.diagnostic_class().as_str(),
        }
    }

    pub fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::SystemTimeUnavailable => {
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE
            }
            Self::EntropyUnavailable => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_UNAVAILABLE
            }
            Self::LinkUrlUntrusted => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_LINK_URL_UNTRUSTED
            }
            Self::UnlockPathInvalid => {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID
            }
            Self::LinkExpired => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_LINK_EXPIRED,
            Self::LinkConsumed => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_LINK_CONSUMED
            }
            Self::AuthenticationRequired => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_AUTHENTICATION_REQUIRED
            }
            Self::WrapUnavailable => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_UNAVAILABLE
            }
            Self::CoolingDown => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_COOLING_DOWN,
            Self::ProviderUnavailable => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PROVIDER_UNAVAILABLE
            }
            Self::Store(reason) | Self::Security(reason) | Self::Cloud(reason) => reason,
            Self::Relay { reason, .. } => reason,
            Self::CloudSessionStale => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_CLOUD_SESSION_STALE
            }
            Self::NoticeDenied => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_NOTICE_DENIED
            }
            Self::NoticeUnavailable => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_NOTICE_UNAVAILABLE
            }
            Self::AuthorityInvalid => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_AUTHORITY_INVALID
            }
            Self::WrapMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_MISSING,
            Self::WrapAccountRequired => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_ACCOUNT_REQUIRED,
            Self::WrapMetadataTooLarge => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_METADATA_TOO_LARGE,
            Self::WrapPublicMetadataInvalid => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_PUBLIC_METADATA_INVALID,
            Self::WrapRootBase64(failure) => facets_runtime_foundation::Base64FailureSite::AccountRecoveryWrapRootBase64.class(failure),
            Self::WrapPublishedAssertionBase64(failure) => facets_runtime_foundation::Base64FailureSite::AccountRecoveryWrapPublishedAssertionBase64.class(failure),
            Self::WrapBindingBase64(failure) => facets_runtime_foundation::Base64FailureSite::AccountRecoveryWrapBindingBase64.class(failure),
            Self::WrapRootEmpty => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_ROOT_EMPTY,
            Self::WrapRootTooLarge => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_ROOT_TOO_LARGE,
            Self::WrapBindingLengthInvalid => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_BINDING_LENGTH_INVALID,
            Self::WrapRootEncodingNoncanonical => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_ROOT_ENCODING_NONCANONICAL,
            Self::WrapBindingEncodingNoncanonical => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_WRAP_BINDING_ENCODING_NONCANONICAL,
            Self::RelayPendingExpiryUnexpected => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_RELAY_PENDING_EXPIRY_UNEXPECTED,
            Self::RelayAcknowledgementExpiryMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_RELAY_ACKNOWLEDGEMENT_EXPIRY_MISSING,
            Self::RelayAcknowledgementExpiryMismatch => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_RELAY_ACKNOWLEDGEMENT_EXPIRY_MISMATCH,
            Self::RelayStatusUnsupported => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_RELAY_STATUS_UNSUPPORTED,
            Self::DiscardProfileMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_DISCARD_PROFILE_MISSING,
            Self::PrepareProfileMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PREPARE_PROFILE_MISSING,
            Self::PrepareLifecycleInvalid => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PREPARE_LIFECYCLE_INVALID,
            Self::PrepareCommittedGenerationInvalid => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PREPARE_COMMITTED_GENERATION_INVALID,
            Self::PreparePendingGenerationPresent => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PREPARE_PENDING_GENERATION_PRESENT,
            Self::NoticeBootstrapMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_NOTICE_BOOTSTRAP_MISSING,
            Self::NoticeBindingPublicKeyMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_NOTICE_BINDING_PUBLIC_KEY_MISSING,
            Self::NoticeBindingPayloadMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_NOTICE_BINDING_PAYLOAD_MISSING,
            Self::NoticeBindingSignatureMissing => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_NOTICE_BINDING_SIGNATURE_MISSING,
            Self::DiscardStorePoisoned => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_DISCARD_STORE_POISONED,
            Self::PrepareStorePoisoned => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PREPARE_STORE_POISONED,
            Self::PrepareStageStorePoisoned => crate::RuntimeDiagnosticErrorClass::ACCOUNT_RECOVERY_PREPARE_STAGE_STORE_POISONED,
            Self::WrapMetadataInvalid(cause) | Self::WrapRootInvalid(cause) => crate::diagnostics::runtime_vault_provider_diagnostic_class(cause),
            Self::WrapPublicMetadataStore(cause) => cause,
        }
    }

    pub fn retryable(self) -> bool {
        matches!(
            self,
            Self::AuthenticationRequired
                | Self::ProviderUnavailable
                | Self::CloudSessionStale
                | Self::NoticeUnavailable
        ) || matches!(
            self,
            Self::Relay {
                retryable: true,
                ..
            }
        )
    }
}
