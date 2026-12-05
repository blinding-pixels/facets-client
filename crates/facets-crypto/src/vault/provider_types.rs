use super::{LocalRootSecret, WrappedLocalRoot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultProviderKind {
    LocalDevice,
    Recovery,
    BackgroundKey,
}

impl VaultProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalDevice => "local-device",
            Self::Recovery => "recovery",
            Self::BackgroundKey => "background-key",
        }
    }
}

impl std::str::FromStr for VaultProviderKind {
    type Err = VaultProviderFailure;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "local-device" => Ok(Self::LocalDevice),
            "recovery" => Ok(Self::Recovery),
            "background-key" => Ok(Self::BackgroundKey),
            _ => Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::UnknownProviderKind,
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultPortabilityClass {
    DeviceBound,
    Portable,
}

impl VaultPortabilityClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DeviceBound => "device-bound",
            Self::Portable => "portable",
        }
    }
}

impl std::str::FromStr for VaultPortabilityClass {
    type Err = VaultProviderFailure;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "device-bound" => Ok(Self::DeviceBound),
            "portable" => Ok(Self::Portable),
            _ => Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::UnknownPortabilityClass,
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultDenialCategory {
    AccountMismatch,
    DeviceMismatch,
    ProviderUnavailable,
    PortableRecoveryRequired,
    PlatformUnlockRequired,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum VaultProviderDiagnosticClass {
    PlatformUnlockKeyRequired,
    PlatformUnlockStageUnwrapPoisoned,
    PlatformUnlockStageCreatedKeyPoisoned,
    PlatformUnlockTakeCreatedKeyPoisoned,
    PlatformUnlockTakeUnwrapPoisoned,
    PlatformUnlockStagedDerivationMissing,
    PlatformUnlockStagedPeerMismatch,
    ProviderStateUnavailable,
    ProviderAccountMismatch,
    ProviderKindMismatch,
    ProviderPortabilityMismatch,
    WrapMetadataInvalid,
    TestWrapMetadataJsonIo,
    TestWrapMetadataJsonSyntax,
    TestWrapMetadataJsonData,
    TestWrapMetadataJsonEof,
    PlatformUnlockKeyMissing,
    PlatformUnlockPublicKeyBase64InvalidByte,
    PlatformUnlockPublicKeyBase64InvalidLength,
    PlatformUnlockPublicKeyBase64InvalidLastSymbol,
    PlatformUnlockPublicKeyBase64InvalidPadding,
    PlatformUnlockPublicKeyLengthInvalid,
    PlatformUnlockPublicKeyPrefixInvalid,
    PlatformUnlockPublicKeyCurveInvalid,
    PlatformUnlockRetainedPublicKeyCurveInvalid,
    PlatformUnlockSecretInvalid,
    BackgroundOpenKeyShapeInvalid,
    BackgroundOpenWrapKindInvalid,
    UnavailableProviderContext,
    UnavailableProviderProvision,
    UnavailableProviderUnwrap,
    WrapEncryptKeyUnavailable,
    WrapDecryptKeyUnavailable,
    WrappedRootHeaderTruncated,
    WrappedRootLengthInvalid,
    WrapMetadataJsonIo,
    WrapMetadataJsonSyntax,
    WrapMetadataJsonData,
    WrapMetadataJsonEof,
    WrapPlatformKeyIdMissing,
    WrapPlatformEphemeralKeyMissing,
    PlatformUnlockWrapPublicKeyBase64InvalidByte,
    PlatformUnlockWrapPublicKeyBase64InvalidLength,
    PlatformUnlockWrapPublicKeyBase64InvalidLastSymbol,
    PlatformUnlockWrapPublicKeyBase64InvalidPadding,
    PlatformUnlockWrapPublicKeyLengthInvalid,
    PlatformUnlockWrapPublicKeyPrefixInvalid,
    PlatformUnlockWrapPublicKeyCurveInvalid,
    RecoveryBindingMacCreateKeyUnavailable,
    RecoveryBindingMacVerifyKeyUnavailable,
    RecoveryBindingProviderKindMismatch,
    RecoveryBindingPortabilityMismatch,
    RecoveryMetadataVaultIdBlank,
    RecoveryMetadataWrapIdMismatch,
    RecoveryMetadataGenerationZero,
    RecoveryMetadataJsonIo,
    RecoveryMetadataJsonSyntax,
    RecoveryMetadataJsonData,
    RecoveryMetadataJsonEof,
    RecoveryMetadataLineageMissing,
    PlatformUnlockKeyIdBlank,
    PlatformUnlockKeyIdTooLong,
    PlatformUnlockKeyIdControlCharacter,
    PlatformUnlockWrapProviderKindMismatch,
    PlatformUnlockWrapPortabilityMismatch,
    PlatformUnlockWrapMetadataJsonIo,
    PlatformUnlockWrapMetadataJsonSyntax,
    PlatformUnlockWrapMetadataJsonData,
    PlatformUnlockWrapMetadataJsonEof,
    PlatformUnlockProofPeerMismatch,
    PlatformUnlockProofSecretMismatch,
    PlatformUnlockContextReadPoisoned,
    PlatformUnlockContextWritePoisoned,
    PlatformUnlockContextAccountRequired,
    PlatformUnlockContextDeviceRequired,
    PlatformUnlockProvisionAccountMismatch,
    PlatformUnlockUnwrapAccountMismatch,
    PlatformUnlockCreatedResponseIo,
    PlatformUnlockCreatedResponseSyntax,
    PlatformUnlockCreatedResponseData,
    PlatformUnlockCreatedResponseEof,
    PlatformUnlockUnwrapResponseIo,
    PlatformUnlockUnwrapResponseSyntax,
    PlatformUnlockUnwrapResponseData,
    PlatformUnlockUnwrapResponseEof,
    PlatformUnlockChallengeResponseIo,
    PlatformUnlockChallengeResponseSyntax,
    PlatformUnlockChallengeResponseData,
    PlatformUnlockChallengeResponseEof,
    PlatformUnlockCreatedKeyIdMismatch,
    PlatformUnlockAnswerPeerPublicKeyBase64InvalidByte,
    PlatformUnlockAnswerPeerPublicKeyBase64InvalidLength,
    PlatformUnlockAnswerPeerPublicKeyBase64InvalidLastSymbol,
    PlatformUnlockAnswerPeerPublicKeyBase64InvalidPadding,
    PlatformUnlockAnswerPeerPublicKeyLengthInvalid,
    PlatformUnlockAnswerPeerPublicKeyPrefixInvalid,
    PlatformUnlockAnswerPeerPublicKeyCurveInvalid,
    PlatformUnlockAnswerKeyIdMismatch,
    PlatformUnlockAnswerPeerMismatch,
    PlatformUnlockAnswerSecretInvalidByte,
    PlatformUnlockAnswerSecretInvalidLength,
    PlatformUnlockAnswerSecretInvalidLastSymbol,
    PlatformUnlockAnswerSecretInvalidPadding,
    WrappedRootSuiteUnknown,
    LocalRootShapeInvalid,
    WrapEncryptionFailed,
    WrapDecryptionFailed,
    WrappedRootSuiteMismatch,
    WrappedRootFormatUnsupported,
    RecoveryWrapBindingMismatch,
    RecoveryWrapSuiteInvalid,
    UnknownProviderKind,
    UnknownPortabilityClass,
    ProviderContextFixed,
    RecoveryProviderProvisionUnsupported,
    VaultBindingMismatch,
    AccountBindingMismatch,
    DeviceBindingMismatch,
    RecoveryPhraseInvalid,
    RecoveryPhraseBadWordCount,
    RecoveryPhraseUnknownWord,
    RecoveryPhraseBadEntropyBitCount,
    RecoveryPhraseInvalidChecksum,
    RecoveryPhraseAmbiguousLanguages,
    RecoveryPhraseNormalizationFailed,
    RecoveryPhraseRenderingFailed,
    RecoveryPhraseRestoreShapeInvalid,

    RecoveryProviderSeedUnavailable,
    RecoveryPhrasePublicKeyUnavailable,
    RecoveryPhraseXWingKeyUnavailable,
    ProviderUnavailable,
    EmptyLocalRoot,
    EmptyWrappedRoot,
}

impl VaultProviderDiagnosticClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PlatformUnlockKeyRequired => "platform-unlock-key-required",
            Self::PlatformUnlockStageUnwrapPoisoned => "platform-unlock-stage-unwrap-poisoned",
            Self::PlatformUnlockStageCreatedKeyPoisoned => {
                "platform-unlock-stage-created-key-poisoned"
            }
            Self::PlatformUnlockTakeCreatedKeyPoisoned => {
                "platform-unlock-take-created-key-poisoned"
            }
            Self::PlatformUnlockTakeUnwrapPoisoned => "platform-unlock-take-unwrap-poisoned",
            Self::PlatformUnlockStagedDerivationMissing => {
                "platform-unlock-staged-derivation-missing"
            }
            Self::PlatformUnlockStagedPeerMismatch => "platform-unlock-staged-peer-mismatch",
            Self::ProviderStateUnavailable => "provider-state-unavailable",
            Self::ProviderAccountMismatch => "provider-account-mismatch",
            Self::ProviderKindMismatch => "provider-kind-mismatch",
            Self::ProviderPortabilityMismatch => "provider-portability-mismatch",
            Self::WrapMetadataInvalid => "wrap-metadata-invalid",
            Self::TestWrapMetadataJsonIo => "test-wrap-metadata-json-io",
            Self::TestWrapMetadataJsonSyntax => "test-wrap-metadata-json-syntax",
            Self::TestWrapMetadataJsonData => "test-wrap-metadata-json-data",
            Self::TestWrapMetadataJsonEof => "test-wrap-metadata-json-eof",
            Self::PlatformUnlockKeyMissing => "platform-unlock-key-missing",
            Self::PlatformUnlockPublicKeyBase64InvalidByte => {
                "platform-unlock-public-key-base64-invalid-byte"
            }
            Self::PlatformUnlockPublicKeyBase64InvalidLength => {
                "platform-unlock-public-key-base64-invalid-length"
            }
            Self::PlatformUnlockPublicKeyBase64InvalidLastSymbol => {
                "platform-unlock-public-key-base64-invalid-last-symbol"
            }
            Self::PlatformUnlockPublicKeyBase64InvalidPadding => {
                "platform-unlock-public-key-base64-invalid-padding"
            }
            Self::PlatformUnlockPublicKeyLengthInvalid => {
                "platform-unlock-public-key-length-invalid"
            }
            Self::PlatformUnlockPublicKeyPrefixInvalid => {
                "platform-unlock-public-key-prefix-invalid"
            }
            Self::PlatformUnlockPublicKeyCurveInvalid => "platform-unlock-public-key-curve-invalid",
            Self::PlatformUnlockRetainedPublicKeyCurveInvalid => {
                "platform-unlock-retained-public-key-curve-invalid"
            }
            Self::PlatformUnlockSecretInvalid => "platform-unlock-secret-invalid",
            Self::BackgroundOpenKeyShapeInvalid => "background-open-key-shape-invalid",
            Self::BackgroundOpenWrapKindInvalid => "background-open-wrap-kind-invalid",
            Self::UnavailableProviderContext => "unavailable-provider-context",
            Self::UnavailableProviderProvision => "unavailable-provider-provision",
            Self::UnavailableProviderUnwrap => "unavailable-provider-unwrap",
            Self::WrapEncryptKeyUnavailable => "wrap-encrypt-key-unavailable",
            Self::WrapDecryptKeyUnavailable => "wrap-decrypt-key-unavailable",
            Self::WrappedRootHeaderTruncated => "wrapped-root-header-truncated",
            Self::WrappedRootLengthInvalid => "wrapped-root-length-invalid",
            Self::WrapMetadataJsonIo => "wrap-metadata-json-io",
            Self::WrapMetadataJsonSyntax => "wrap-metadata-json-syntax",
            Self::WrapMetadataJsonData => "wrap-metadata-json-data",
            Self::WrapMetadataJsonEof => "wrap-metadata-json-eof",
            Self::WrapPlatformKeyIdMissing => "wrap-platform-key-id-missing",
            Self::WrapPlatformEphemeralKeyMissing => "wrap-platform-ephemeral-key-missing",
            Self::PlatformUnlockWrapPublicKeyBase64InvalidByte => {
                "platform-unlock-wrap-public-key-base64-invalid-byte"
            }
            Self::PlatformUnlockWrapPublicKeyBase64InvalidLength => {
                "platform-unlock-wrap-public-key-base64-invalid-length"
            }
            Self::PlatformUnlockWrapPublicKeyBase64InvalidLastSymbol => {
                "platform-unlock-wrap-public-key-base64-invalid-last-symbol"
            }
            Self::PlatformUnlockWrapPublicKeyBase64InvalidPadding => {
                "platform-unlock-wrap-public-key-base64-invalid-padding"
            }
            Self::PlatformUnlockWrapPublicKeyLengthInvalid => {
                "platform-unlock-wrap-public-key-length-invalid"
            }
            Self::PlatformUnlockWrapPublicKeyPrefixInvalid => {
                "platform-unlock-wrap-public-key-prefix-invalid"
            }
            Self::PlatformUnlockWrapPublicKeyCurveInvalid => {
                "platform-unlock-wrap-public-key-curve-invalid"
            }
            Self::RecoveryBindingMacCreateKeyUnavailable => {
                "recovery-binding-mac-create-key-unavailable"
            }
            Self::RecoveryBindingMacVerifyKeyUnavailable => {
                "recovery-binding-mac-verify-key-unavailable"
            }
            Self::RecoveryBindingProviderKindMismatch => "recovery-binding-provider-kind-mismatch",
            Self::RecoveryBindingPortabilityMismatch => "recovery-binding-portability-mismatch",
            Self::RecoveryMetadataVaultIdBlank => "recovery-metadata-vault-id-blank",
            Self::RecoveryMetadataWrapIdMismatch => "recovery-metadata-wrap-id-mismatch",
            Self::RecoveryMetadataGenerationZero => "recovery-metadata-generation-zero",
            Self::RecoveryMetadataJsonIo => "recovery-metadata-json-io",
            Self::RecoveryMetadataJsonSyntax => "recovery-metadata-json-syntax",
            Self::RecoveryMetadataJsonData => "recovery-metadata-json-data",
            Self::RecoveryMetadataJsonEof => "recovery-metadata-json-eof",
            Self::RecoveryMetadataLineageMissing => "recovery-metadata-lineage-missing",
            Self::PlatformUnlockKeyIdBlank => "platform-unlock-key-id-blank",
            Self::PlatformUnlockKeyIdTooLong => "platform-unlock-key-id-too-long",
            Self::PlatformUnlockKeyIdControlCharacter => "platform-unlock-key-id-control-character",
            Self::PlatformUnlockWrapProviderKindMismatch => {
                "platform-unlock-wrap-provider-kind-mismatch"
            }
            Self::PlatformUnlockWrapPortabilityMismatch => {
                "platform-unlock-wrap-portability-mismatch"
            }
            Self::PlatformUnlockWrapMetadataJsonIo => "platform-unlock-wrap-metadata-json-io",
            Self::PlatformUnlockWrapMetadataJsonSyntax => {
                "platform-unlock-wrap-metadata-json-syntax"
            }
            Self::PlatformUnlockWrapMetadataJsonData => "platform-unlock-wrap-metadata-json-data",
            Self::PlatformUnlockWrapMetadataJsonEof => "platform-unlock-wrap-metadata-json-eof",
            Self::PlatformUnlockProofPeerMismatch => "platform-unlock-proof-peer-mismatch",
            Self::PlatformUnlockProofSecretMismatch => "platform-unlock-proof-secret-mismatch",
            Self::PlatformUnlockContextReadPoisoned => "platform-unlock-context-read-poisoned",
            Self::PlatformUnlockContextWritePoisoned => "platform-unlock-context-write-poisoned",
            Self::PlatformUnlockContextAccountRequired => {
                "platform-unlock-context-account-required"
            }
            Self::PlatformUnlockContextDeviceRequired => "platform-unlock-context-device-required",
            Self::PlatformUnlockProvisionAccountMismatch => {
                "platform-unlock-provision-account-mismatch"
            }
            Self::PlatformUnlockUnwrapAccountMismatch => "platform-unlock-unwrap-account-mismatch",
            Self::PlatformUnlockCreatedResponseIo => "platform-unlock-created-response-io",
            Self::PlatformUnlockCreatedResponseSyntax => "platform-unlock-created-response-syntax",
            Self::PlatformUnlockCreatedResponseData => "platform-unlock-created-response-data",
            Self::PlatformUnlockCreatedResponseEof => "platform-unlock-created-response-eof",
            Self::PlatformUnlockUnwrapResponseIo => "platform-unlock-unwrap-response-io",
            Self::PlatformUnlockUnwrapResponseSyntax => "platform-unlock-unwrap-response-syntax",
            Self::PlatformUnlockUnwrapResponseData => "platform-unlock-unwrap-response-data",
            Self::PlatformUnlockUnwrapResponseEof => "platform-unlock-unwrap-response-eof",
            Self::PlatformUnlockChallengeResponseIo => "platform-unlock-challenge-response-io",
            Self::PlatformUnlockChallengeResponseSyntax => {
                "platform-unlock-challenge-response-syntax"
            }
            Self::PlatformUnlockChallengeResponseData => "platform-unlock-challenge-response-data",
            Self::PlatformUnlockChallengeResponseEof => "platform-unlock-challenge-response-eof",
            Self::PlatformUnlockCreatedKeyIdMismatch => "platform-unlock-created-key-id-mismatch",
            Self::PlatformUnlockAnswerPeerPublicKeyBase64InvalidByte => {
                "platform-unlock-answer-peer-public-key-base64-invalid-byte"
            }
            Self::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLength => {
                "platform-unlock-answer-peer-public-key-base64-invalid-length"
            }
            Self::PlatformUnlockAnswerPeerPublicKeyBase64InvalidLastSymbol => {
                "platform-unlock-answer-peer-public-key-base64-invalid-last-symbol"
            }
            Self::PlatformUnlockAnswerPeerPublicKeyBase64InvalidPadding => {
                "platform-unlock-answer-peer-public-key-base64-invalid-padding"
            }
            Self::PlatformUnlockAnswerPeerPublicKeyLengthInvalid => {
                "platform-unlock-answer-peer-public-key-length-invalid"
            }
            Self::PlatformUnlockAnswerPeerPublicKeyPrefixInvalid => {
                "platform-unlock-answer-peer-public-key-prefix-invalid"
            }
            Self::PlatformUnlockAnswerPeerPublicKeyCurveInvalid => {
                "platform-unlock-answer-peer-public-key-curve-invalid"
            }
            Self::PlatformUnlockAnswerKeyIdMismatch => "platform-unlock-answer-key-id-mismatch",
            Self::PlatformUnlockAnswerPeerMismatch => "platform-unlock-answer-peer-mismatch",
            Self::PlatformUnlockAnswerSecretInvalidByte => {
                "platform-unlock-answer-secret-invalid-byte"
            }
            Self::PlatformUnlockAnswerSecretInvalidLength => {
                "platform-unlock-answer-secret-invalid-length"
            }
            Self::PlatformUnlockAnswerSecretInvalidLastSymbol => {
                "platform-unlock-answer-secret-invalid-last-symbol"
            }
            Self::PlatformUnlockAnswerSecretInvalidPadding => {
                "platform-unlock-answer-secret-invalid-padding"
            }
            Self::WrappedRootSuiteUnknown => "wrapped-root-suite-unknown",
            Self::LocalRootShapeInvalid => "local-root-shape-invalid",
            Self::WrapEncryptionFailed => "wrap-encryption-failed",
            Self::WrapDecryptionFailed => "wrap-decryption-failed",
            Self::WrappedRootSuiteMismatch => "wrapped-root-suite-mismatch",
            Self::WrappedRootFormatUnsupported => "wrapped-root-format-unsupported",
            Self::RecoveryWrapBindingMismatch => "recovery-wrap-binding-mismatch",
            Self::RecoveryWrapSuiteInvalid => "recovery-wrap-suite-invalid",
            Self::UnknownProviderKind => "unknown-provider-kind",
            Self::UnknownPortabilityClass => "unknown-portability-class",
            Self::ProviderContextFixed => "provider-context-fixed",
            Self::RecoveryProviderProvisionUnsupported => "recovery-provider-provision-unsupported",
            Self::VaultBindingMismatch => "vault-binding-mismatch",
            Self::AccountBindingMismatch => "account-binding-mismatch",
            Self::DeviceBindingMismatch => "device-binding-mismatch",
            Self::RecoveryPhraseInvalid => "recovery-phrase-invalid",
            Self::RecoveryPhraseBadWordCount => "recovery-phrase-bad-word-count",
            Self::RecoveryPhraseUnknownWord => "recovery-phrase-unknown-word",
            Self::RecoveryPhraseBadEntropyBitCount => "recovery-phrase-bad-entropy-bit-count",
            Self::RecoveryPhraseInvalidChecksum => "recovery-phrase-invalid-checksum",
            Self::RecoveryPhraseAmbiguousLanguages => "recovery-phrase-ambiguous-languages",
            Self::RecoveryPhraseNormalizationFailed => "recovery-phrase-normalization-failed",
            Self::RecoveryPhraseRenderingFailed => "recovery-phrase-rendering-failed",
            Self::RecoveryPhraseRestoreShapeInvalid => "recovery-phrase-restore-shape-invalid",

            Self::RecoveryProviderSeedUnavailable => "recovery-provider-seed-unavailable",
            Self::RecoveryPhrasePublicKeyUnavailable => "recovery-phrase-public-key-unavailable",
            Self::RecoveryPhraseXWingKeyUnavailable => "recovery-phrase-xwing-key-unavailable",
            Self::ProviderUnavailable => "provider-unavailable",
            Self::EmptyLocalRoot => "empty-local-root",
            Self::EmptyWrappedRoot => "empty-wrapped-root",
        }
    }
}

impl VaultProviderDiagnosticClass {
    pub fn public_reason(self) -> &'static str {
        if matches!(
            self,
            Self::TestWrapMetadataJsonIo
                | Self::TestWrapMetadataJsonSyntax
                | Self::TestWrapMetadataJsonData
                | Self::TestWrapMetadataJsonEof
        ) {
            "wrap-metadata-invalid"
        } else if matches!(
            self,
            Self::RecoveryPhraseBadWordCount
                | Self::RecoveryPhraseUnknownWord
                | Self::RecoveryPhraseBadEntropyBitCount
                | Self::RecoveryPhraseInvalidChecksum
                | Self::RecoveryPhraseAmbiguousLanguages
                | Self::RecoveryPhraseNormalizationFailed
                | Self::RecoveryPhraseRenderingFailed
                | Self::RecoveryPhraseRestoreShapeInvalid
        ) {
            "recovery-phrase-invalid"
        } else {
            self.as_str()
        }
    }
}

impl std::fmt::Debug for VaultProviderDiagnosticClass {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(&self.as_str(), f)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultProviderFailure {
    category: VaultDenialCategory,
    diagnostic: VaultProviderDiagnosticClass,
}

impl VaultProviderFailure {
    pub fn new(category: VaultDenialCategory, diagnostic: VaultProviderDiagnosticClass) -> Self {
        Self {
            category,
            diagnostic,
        }
    }

    pub fn category(&self) -> VaultDenialCategory {
        self.category
    }

    pub fn diagnostic_class(&self) -> VaultProviderDiagnosticClass {
        self.diagnostic
    }
}

impl std::fmt::Display for VaultProviderFailure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.diagnostic_class().public_reason())
    }
}

impl std::error::Error for VaultProviderFailure {}

#[derive(Clone, PartialEq, Eq)]
pub struct VaultProviderContext {
    pub account_subject: String,
    pub device_binding_id: String,
    pub provider_kind: VaultProviderKind,
    pub portability_class: VaultPortabilityClass,
}

impl std::fmt::Debug for VaultProviderContext {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultProviderContext")
            .field("account_subject", &"redacted")
            .field("device_binding_id", &"redacted")
            .field("provider_kind", &self.provider_kind)
            .field("portability_class", &self.portability_class)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct VaultWrapMetadata {
    pub vault_id: String,
    pub wrap_id: String,
    pub provider_kind: VaultProviderKind,
    pub portability_class: VaultPortabilityClass,
    pub root_generation: u64,
    pub public_metadata_json: String,
}

impl std::fmt::Debug for VaultWrapMetadata {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultWrapMetadata")
            .field("vault_id", &self.vault_id)
            .field("wrap_id", &self.wrap_id)
            .field("provider_kind", &self.provider_kind)
            .field("portability_class", &self.portability_class)
            .field("root_generation", &self.root_generation)
            .field("public_metadata_json", &"redacted")
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct VaultWrapRequest {
    pub vault_id: String,
    pub account_subject: String,
}

impl std::fmt::Debug for VaultWrapRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultWrapRequest")
            .field("vault_id", &self.vault_id)
            .field("account_subject", &"redacted")
            .finish()
    }
}

pub struct ProvisionedVaultWrap {
    pub local_root: LocalRootSecret,
    pub wrapped_root: WrappedLocalRoot,
    pub metadata: VaultWrapMetadata,
}

pub struct UnwrappedVaultRoot {
    pub local_root: LocalRootSecret,
}

pub trait VaultWrapProvider: Send + Sync {
    fn current_context(&self) -> Result<VaultProviderContext, VaultProviderFailure>;

    fn set_bootstrap_context(
        &self,
        _account_subject: &str,
        _device_binding_id: &str,
    ) -> Result<(), VaultProviderFailure> {
        Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::ProviderContextFixed,
        ))
    }

    fn provision_wrap(
        &self,
        request: &VaultWrapRequest,
    ) -> Result<ProvisionedVaultWrap, VaultProviderFailure>;

    fn unwrap_wrap(
        &self,
        metadata: &VaultWrapMetadata,
        wrapped_root: &WrappedLocalRoot,
        account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure>;
}

impl<T> VaultWrapProvider for Box<T>
where
    T: VaultWrapProvider + ?Sized,
{
    fn current_context(&self) -> Result<VaultProviderContext, VaultProviderFailure> {
        (**self).current_context()
    }

    fn set_bootstrap_context(
        &self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<(), VaultProviderFailure> {
        (**self).set_bootstrap_context(account_subject, device_binding_id)
    }

    fn provision_wrap(
        &self,
        request: &VaultWrapRequest,
    ) -> Result<ProvisionedVaultWrap, VaultProviderFailure> {
        (**self).provision_wrap(request)
    }

    fn unwrap_wrap(
        &self,
        metadata: &VaultWrapMetadata,
        wrapped_root: &WrappedLocalRoot,
        account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
        (**self).unwrap_wrap(metadata, wrapped_root, account_subject)
    }
}
