use crate::{EnvelopeShapeError, TlsCodecFailure};

macro_rules! failure_sites {
    ($site_ty:ident, $cause_ty:ty, $causes:tt, { $($site:ident => $prefix:literal => $public:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $site_ty {
            $($site),+
        }

        impl $site_ty {
            const ALL: &'static [Self] = &[$(Self::$site),+];
            const CAUSES: &'static [$cause_ty] = failure_sites!(@causes $causes);

            const fn code(self, cause: $cause_ty) -> &'static str {
                match self {
                    $(Self::$site => failure_sites!(@code cause, $prefix, $causes)),+
                }
            }

            const fn public_projection(self) -> OpenMlsApplicationRejectionCode {
                match self {
                    $(Self::$site => OpenMlsApplicationRejectionCode::$public),+
                }
            }
        }
    };
    (@causes { $($cause:path => $suffix:literal),+ $(,)? }) => {
        &[$($cause),+]
    };
    (@code $cause:ident, $prefix:literal, { $($variant:path => $suffix:literal),+ $(,)? }) => {
        match $cause {
            $($variant => concat!($prefix, "-", $suffix)),+
        }
    };
}

macro_rules! rejection_codes {
    ({ $($variant:ident => $code:literal),+ $(,)? }, sites { $($family:ident($site:ident, $cause:ty)),+ $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq)]
        pub enum OpenMlsApplicationRejectionCode {
            $($variant,)+
            $($family($site, $cause),)+
        }

        impl OpenMlsApplicationRejectionCode {
            const UNIT: &'static [Self] = &[$(Self::$variant),+];
            const COUNT: usize = Self::UNIT.len() $(+ $site::ALL.len() * $site::CAUSES.len())+;
            pub const ALL: &'static [Self] = &Self::all();

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $code,)+
                    $(Self::$family(site, cause) => site.code(cause),)+
                }
            }

            const fn all() -> [Self; Self::COUNT] {
                let mut all = [Self::UNIT[0]; Self::COUNT];
                let mut next = 0;
                while next < Self::UNIT.len() {
                    all[next] = Self::UNIT[next];
                    next += 1;
                }
                $(
                    let mut site = 0;
                    while site < $site::ALL.len() {
                        let mut cause = 0;
                        while cause < $site::CAUSES.len() {
                            all[next] = Self::$family($site::ALL[site], $site::CAUSES[cause]);
                            next += 1;
                            cause += 1;
                        }
                        site += 1;
                    }
                )+
                all
            }
        }

        $(
            impl $site {
                pub(crate) fn rejection(
                    self,
                    failure: impl Into<$cause>,
                ) -> OpenMlsApplicationRejectionCode {
                    OpenMlsApplicationRejectionCode::$family(self, failure.into())
                }
            }
        )+
    };
}

rejection_codes!({
    EmptyMessage => "empty-message",
    GroupStateLoad => "group-state-load",
    OpenmlsLibrary => "openmls-library",
    SenderNotMember => "sender-not-member",
    CredentialTypeInvalid => "credential-type-invalid",
    AuthenticatedSenderMissing => "authenticated-sender-missing",
    CredentialLeafKeyMismatch => "credential-leaf-key-mismatch",
    ContentNotApplication => "content-not-application",
    EmptyApplication => "empty-application",
    OwnLeafChanged => "own-leaf-changed",
    ExporterSecret => "exporter-secret",
    GroupStatePersist => "group-state-persist",
    GroupStateCoordinates => "group-state-coordinates",
    MessageTruncated => "message-truncated",
    MessageTrailingData => "message-trailing-data",
    MessageDecoding => "message-decoding",
    ProtocolMessageConversion => "protocol-message-conversion",
    AuthenticatedCredentialUnsupported => "authenticated-credential-unsupported",
    AuthenticatedCredentialInvalid => "authenticated-credential-invalid",
    ValidationWrongGroup => "validation-wrong-group",
    ValidationWrongEpoch => "validation-wrong-epoch",
    ValidationUnknownMember => "validation-unknown-member",
    DecryptGenerationUnavailable => "decrypt-generation-unavailable",
    DecryptGenerationTooDistantPast => "decrypt-generation-too-distant-past",
    DecryptGenerationTooDistantFuture => "decrypt-generation-too-distant-future",
    DecryptAuthentication => "decrypt-authentication",
    DecryptWireFormat => "decrypt-wire-format",
    DecryptMalformedContent => "decrypt-malformed-content",
    DecryptSecretTree => "decrypt-secret-tree",
    ValidationSignature => "validation-signature",
    DecryptOwnMessage => "decrypt-own-message",
    DecryptPastEpochUnavailable => "decrypt-past-epoch-unavailable",
    ValidationWireFormat => "validation-wire-format",
    ValidationUnencryptedApplication => "validation-unencrypted-application",
    ValidationNonMemberApplication => "validation-non-member-application",
    ValidationOther => "validation-other",
    WireFormatPolicy => "wire-format-policy",
    GroupState => "group-state",
    ProviderStorage => "provider-storage",
    InvalidCommit => "invalid-commit",
    UnauthorizedExternalApplication => "unauthorized-external-application",
    UnauthorizedExternalCommit => "unauthorized-external-commit",
    UnsupportedProposal => "unsupported-proposal",
    CryptoInitialGroupCreateLibraryError => "mls-crypto-initial-group-create-library-error",
    CryptoInitialGroupCreateNoMatchingKeyPackage => "mls-crypto-initial-group-create-no-matching-key-package",
    CryptoInitialGroupCreateUnsupportedProposalType => "mls-crypto-initial-group-create-unsupported-proposal-type",
    CryptoInitialGroupCreateUnsupportedExtensionType => "mls-crypto-initial-group-create-unsupported-extension-type",
    CryptoInitialGroupCreateGroupAlreadyExists => "mls-crypto-initial-group-create-group-already-exists",
    CryptoInitialGroupCreateUnsupportedCiphersuite => "mls-crypto-initial-group-create-unsupported-ciphersuite",
    CryptoInitialGroupSelfUpdateLibraryError => "mls-crypto-initial-group-self-update-library-error",
    CryptoInitialGroupSelfUpdateCommitBuilderStageErrorLibraryError => "mls-crypto-initial-group-self-update-commit-builder-stage-error-library-error",
    CryptoInitialPendingCommitMergeMergeCommitErrorLibraryError => "mls-crypto-initial-pending-commit-merge-merge-commit-error-library-error",
    CryptoInitialExporterSecretLibraryError => "mls-crypto-initial-exporter-secret-library-error",
    CryptoInitialExporterSecretKeyLengthTooLong => "mls-crypto-initial-exporter-secret-key-length-too-long",
    CryptoApplicationMessageCreateLibraryError => "mls-crypto-application-message-create-library-error",
    CryptoApplicationMessageEncodeUnableToDecode => "mls-crypto-application-message-encode-unable-to-decode",
    CryptoApplicationMessageEncodeUnableToEncode => "mls-crypto-application-message-encode-unable-to-encode",
    CryptoAddMemberCommitCreateLibraryError => "mls-crypto-add-member-commit-create-library-error",
    CryptoAddMemberCommitCreateEmptyInputAddMembers => "mls-crypto-add-member-commit-create-empty-input-add-members",
    CryptoAddMemberCommitCreateEmptyInputRemoveMembers => "mls-crypto-add-member-commit-create-empty-input-remove-members",
    CryptoAddMemberCommitCreateCommitBuilderStageErrorLibraryError => "mls-crypto-add-member-commit-create-commit-builder-stage-error-library-error",
    CryptoAddMemberPendingCommitMergeMergeCommitErrorLibraryError => "mls-crypto-add-member-pending-commit-merge-merge-commit-error-library-error",
    CryptoWelcomeGroupCreateGroupSecretsDecryptionFailed => "mls-crypto-welcome-group-create-group-secrets-decryption-failed",
    CryptoWelcomeGroupCreateGroupSecretsMalformed => "mls-crypto-welcome-group-create-group-secrets-malformed",
    CryptoWelcomeGroupCreatePrivateInitKeyNotFound => "mls-crypto-welcome-group-create-private-init-key-not-found",
    CryptoWelcomeGroupCreateLibraryError => "mls-crypto-welcome-group-create-library-error",
    CryptoWelcomeGroupCreateCiphersuiteMismatch => "mls-crypto-welcome-group-create-ciphersuite-mismatch",
    CryptoWelcomeGroupCreateUnsupportedCiphersuite => "mls-crypto-welcome-group-create-unsupported-ciphersuite",
    CryptoWelcomeGroupCreateKeyScheduleLibraryError => "mls-crypto-welcome-group-create-key-schedule-library-error",
    CryptoWelcomeGroupCreateKeyScheduleInvalidStateInit => "mls-crypto-welcome-group-create-key-schedule-invalid-state-init",
    CryptoWelcomeGroupCreateKeyScheduleInvalidStateContext => "mls-crypto-welcome-group-create-key-schedule-invalid-state-context",
    CryptoWelcomeGroupCreateGroupInfoDecryptionFailed => "mls-crypto-welcome-group-create-group-info-decryption-failed",
    CryptoWelcomeGroupCreateGroupInfoMalformed => "mls-crypto-welcome-group-create-group-info-malformed",
    CryptoWelcomeGroupCreateJoinerSecretNotFound => "mls-crypto-welcome-group-create-joiner-secret-not-found",
    CryptoWelcomeGroupCreateMissingRatchetTree => "mls-crypto-welcome-group-create-missing-ratchet-tree",
    CryptoWelcomeGroupCreateConfirmationTagMismatch => "mls-crypto-welcome-group-create-confirmation-tag-mismatch",
    CryptoWelcomeGroupCreateInvalidGroupInfoSignature => "mls-crypto-welcome-group-create-invalid-group-info-signature",
    CryptoWelcomeGroupCreateUnsupportedMlsVersion => "mls-crypto-welcome-group-create-unsupported-mls-version",
    CryptoWelcomeGroupCreateUnsupportedCapability => "mls-crypto-welcome-group-create-unsupported-capability",
    CryptoWelcomeGroupCreateUnknownSender => "mls-crypto-welcome-group-create-unknown-sender",
    CryptoWelcomeGroupCreateNotAWelcomeMessage => "mls-crypto-welcome-group-create-not-a-welcome-message",
    CryptoWelcomeGroupCreateMalformedWelcomeMessage => "mls-crypto-welcome-group-create-malformed-welcome-message",
    CryptoWelcomeGroupCreateUnableToDecrypt => "mls-crypto-welcome-group-create-unable-to-decrypt",
    CryptoWelcomeGroupCreateUnsupportedExtensions => "mls-crypto-welcome-group-create-unsupported-extensions",
    CryptoWelcomeGroupCreateNoMatchingEncryptionKey => "mls-crypto-welcome-group-create-no-matching-encryption-key",
    CryptoWelcomeGroupCreateNoMatchingKeyPackage => "mls-crypto-welcome-group-create-no-matching-key-package",
    CryptoWelcomeGroupCreatePublicGroupErrorLibraryError => "mls-crypto-welcome-group-create-public-group-error-library-error",
    CryptoWelcomeGroupCreatePublicGroupErrorUnsupportedCiphersuite => "mls-crypto-welcome-group-create-public-group-error-unsupported-ciphersuite",
    CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorLibraryError => "mls-crypto-welcome-group-create-public-group-error-tree-sync-error-library-error",
    CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorMissingNodes => "mls-crypto-welcome-group-create-public-group-error-tree-sync-error-ratchet-tree-error-missing-nodes",
    CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorTrailingBlankNodes => "mls-crypto-welcome-group-create-public-group-error-tree-sync-error-ratchet-tree-error-trailing-blank-nodes",
    CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorInvalidNodeSignature => "mls-crypto-welcome-group-create-public-group-error-tree-sync-error-ratchet-tree-error-invalid-node-signature",
    CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorWrongNodeType => "mls-crypto-welcome-group-create-public-group-error-tree-sync-error-ratchet-tree-error-wrong-node-type",
    CryptoWelcomeGroupCreatePublicGroupErrorUnknownSender => "mls-crypto-welcome-group-create-public-group-error-unknown-sender",
    CryptoWelcomeGroupCreatePublicGroupErrorInvalidGroupInfoSignature => "mls-crypto-welcome-group-create-public-group-error-invalid-group-info-signature",
    CryptoWelcomeGroupCreatePublicGroupErrorTreeHashMismatch => "mls-crypto-welcome-group-create-public-group-error-tree-hash-mismatch",
    CryptoWelcomeGroupCreatePublicGroupErrorUnsupportedMlsVersion => "mls-crypto-welcome-group-create-public-group-error-unsupported-mls-version",
    CryptoWelcomeGroupCreatePublicGroupErrorUnmergedLeafNotADescendant => "mls-crypto-welcome-group-create-public-group-error-unmerged-leaf-not-a-descendant",
    CryptoWelcomeGroupCreatePublicGroupErrorIntermediateNodeMissingUnmergedLeaf => "mls-crypto-welcome-group-create-public-group-error-intermediate-node-missing-unmerged-leaf",
    CryptoWelcomeGroupCreatePublicGroupErrorDuplicateEncryptionKey => "mls-crypto-welcome-group-create-public-group-error-duplicate-encryption-key",
    CryptoWelcomeGroupCreatePublicGroupErrorDuplicateSignatureKey => "mls-crypto-welcome-group-create-public-group-error-duplicate-signature-key",
    CryptoWelcomeGroupCreateGroupAlreadyExists => "mls-crypto-welcome-group-create-group-already-exists",
    CryptoWelcomeKeyPackageHashLibraryOpaque => "mls-crypto-welcome-key-package-hash-library-opaque",
    CryptoReceivedCommitProtocolConvertWrongWireFormat => "mls-crypto-received-commit-protocol-convert-wrong-wire-format",
    CryptoReceivedCommitProcessLibraryError => "mls-crypto-received-commit-process-library-error",
    CryptoReceivedCommitProcessIncompatibleWireFormat => "mls-crypto-received-commit-process-incompatible-wire-format",
    CryptoReceivedCommitProcessValidationErrorLibraryError => "mls-crypto-received-commit-process-validation-error-library-error",
    CryptoReceivedCommitProcessValidationErrorWrongGroupId => "mls-crypto-received-commit-process-validation-error-wrong-group-id",
    CryptoReceivedCommitProcessValidationErrorWrongEpoch => "mls-crypto-received-commit-process-validation-error-wrong-epoch",
    CryptoReceivedCommitProcessValidationErrorNotACommit => "mls-crypto-received-commit-process-validation-error-not-a-commit",
    CryptoReceivedCommitProcessValidationErrorNotAnExternalAddProposal => "mls-crypto-received-commit-process-validation-error-not-an-external-add-proposal",
    CryptoReceivedCommitProcessValidationErrorNoPath => "mls-crypto-received-commit-process-validation-error-no-path",
    CryptoReceivedCommitProcessValidationErrorUnencryptedApplicationMessage => "mls-crypto-received-commit-process-validation-error-unencrypted-application-message",
    CryptoReceivedCommitProcessValidationErrorUnknownMember => "mls-crypto-received-commit-process-validation-error-unknown-member",
    CryptoReceivedCommitProcessValidationErrorMissingMembershipTag => "mls-crypto-received-commit-process-validation-error-missing-membership-tag",
    CryptoReceivedCommitProcessValidationErrorInvalidMembershipTag => "mls-crypto-received-commit-process-validation-error-invalid-membership-tag",
    CryptoReceivedCommitProcessValidationErrorMissingConfirmationTag => "mls-crypto-received-commit-process-validation-error-missing-confirmation-tag",
    CryptoReceivedCommitProcessValidationErrorWrongWireFormat => "mls-crypto-received-commit-process-validation-error-wrong-wire-format",
    CryptoReceivedCommitProcessValidationErrorInvalidSignature => "mls-crypto-received-commit-process-validation-error-invalid-signature",
    CryptoReceivedCommitProcessValidationErrorNonMemberApplicationMessage => "mls-crypto-received-commit-process-validation-error-non-member-application-message",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptLibraryError => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-library-error",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptGenerationOutOfBound => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-generation-out-of-bound",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptAeadError => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-aead-error",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptWrongWireFormat => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-wrong-wire-format",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptMalformedContent => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-malformed-content",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorTooDistantInThePast => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-too-distant-in-the-past",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorTooDistantInTheFuture => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-too-distant-in-the-future",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorIndexOutOfBounds => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-index-out-of-bounds",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorSecretReuseError => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-secret-reuse-error",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorRatchetTypeError => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-ratchet-type-error",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorRatchetTooLong => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-ratchet-too-long",
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorLibraryError => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-library-error",
    CryptoReceivedCommitProcessValidationErrorNoPastEpochData => "mls-crypto-received-commit-process-validation-error-no-past-epoch-data",
    CryptoReceivedCommitProcessValidationErrorUnauthorizedExternalSender => "mls-crypto-received-commit-process-validation-error-unauthorized-external-sender",
    CryptoReceivedCommitProcessValidationErrorNoExternalSendersExtension => "mls-crypto-received-commit-process-validation-error-no-external-senders-extension",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorLibraryError => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-library-error",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorMissingLifetime => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-missing-lifetime",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorUnsupportedExtension => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-unsupported-extension",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidSignature => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-invalid-signature",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidLeafNodeSignature => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-invalid-leaf-node-signature",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidLeafNodeSourceType => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-invalid-leaf-node-source-type",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInitKeyEqualsEncryptionKey => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-init-key-equals-encryption-key",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidProtocolVersion => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-invalid-protocol-version",
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorExtensionTypeNotValidInKeyPackage => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-extension-type-not-valid-in-key-package",
    CryptoReceivedCommitProcessValidationErrorUpdatePathErrorInvalidType => "mls-crypto-received-commit-process-validation-error-update-path-error-invalid-type",
    CryptoReceivedCommitProcessValidationErrorInvalidLeafNodeSignature => "mls-crypto-received-commit-process-validation-error-invalid-leaf-node-signature",
    CryptoReceivedCommitProcessValidationErrorInvalidLeafNodeSourceType => "mls-crypto-received-commit-process-validation-error-invalid-leaf-node-source-type",
    CryptoReceivedCommitProcessValidationErrorInvalidSenderType => "mls-crypto-received-commit-process-validation-error-invalid-sender-type",
    CryptoReceivedCommitProcessValidationErrorCommitterIncludedOwnUpdate => "mls-crypto-received-commit-process-validation-error-committer-included-own-update",
    CryptoReceivedCommitProcessValidationErrorInvalidAddProposalCiphersuite => "mls-crypto-received-commit-process-validation-error-invalid-add-proposal-ciphersuite",
    CryptoReceivedCommitProcessInvalidCommitLibraryError => "mls-crypto-received-commit-process-invalid-commit-library-error",
    CryptoReceivedCommitProcessInvalidCommitEpochMismatch => "mls-crypto-received-commit-process-invalid-commit-epoch-mismatch",
    CryptoReceivedCommitProcessInvalidCommitOwnCommit => "mls-crypto-received-commit-process-invalid-commit-own-commit",
    CryptoReceivedCommitProcessInvalidCommitOwnCommitMismatch => "mls-crypto-received-commit-process-invalid-commit-own-commit-mismatch",
    CryptoReceivedCommitProcessInvalidCommitWrongPlaintextContentType => "mls-crypto-received-commit-process-invalid-commit-wrong-plaintext-content-type",
    CryptoReceivedCommitProcessInvalidCommitPathLeafNodeVerificationFailure => "mls-crypto-received-commit-process-invalid-commit-path-leaf-node-verification-failure",
    CryptoReceivedCommitProcessInvalidCommitRequiredPathNotFound => "mls-crypto-received-commit-process-invalid-commit-required-path-not-found",
    CryptoReceivedCommitProcessInvalidCommitConfirmationTagMissing => "mls-crypto-received-commit-process-invalid-commit-confirmation-tag-missing",
    CryptoReceivedCommitProcessInvalidCommitConfirmationTagMismatch => "mls-crypto-received-commit-process-invalid-commit-confirmation-tag-mismatch",
    CryptoReceivedCommitProcessInvalidCommitAttemptedSelfRemoval => "mls-crypto-received-commit-process-invalid-commit-attempted-self-removal",
    CryptoReceivedCommitProcessInvalidCommitMissingProposal => "mls-crypto-received-commit-process-invalid-commit-missing-proposal",
    CryptoReceivedCommitProcessInvalidCommitOwnKeyNotFound => "mls-crypto-received-commit-process-invalid-commit-own-key-not-found",
    CryptoReceivedCommitProcessInvalidCommitInconsistentSenderIndex => "mls-crypto-received-commit-process-invalid-commit-inconsistent-sender-index",
    CryptoReceivedCommitProcessInvalidCommitSenderTypeExternal => "mls-crypto-received-commit-process-invalid-commit-sender-type-external",
    CryptoReceivedCommitProcessInvalidCommitSenderTypeNewMemberProposal => "mls-crypto-received-commit-process-invalid-commit-sender-type-new-member-proposal",
    CryptoReceivedCommitProcessInvalidCommitTooManyNewMembers => "mls-crypto-received-commit-process-invalid-commit-too-many-new-members",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorLibraryError => "mls-crypto-received-commit-process-invalid-commit-update-path-error-library-error",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorPathLengthMismatch => "mls-crypto-received-commit-process-invalid-commit-update-path-error-path-length-mismatch",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorPathMismatch => "mls-crypto-received-commit-process-invalid-commit-update-path-error-path-mismatch",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorParentHashMismatch => "mls-crypto-received-commit-process-invalid-commit-update-path-error-parent-hash-mismatch",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingParentHash => "mls-crypto-received-commit-process-invalid-commit-update-path-error-missing-parent-hash",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorUnableToDecrypt => "mls-crypto-received-commit-process-invalid-commit-update-path-error-unable-to-decrypt",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingSender => "mls-crypto-received-commit-process-invalid-commit-update-path-error-missing-sender",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorTreeFull => "mls-crypto-received-commit-process-invalid-commit-update-path-error-tree-full",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorInconsistentSenderIndex => "mls-crypto-received-commit-process-invalid-commit-update-path-error-inconsistent-sender-index",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingOwnLeaf => "mls-crypto-received-commit-process-invalid-commit-update-path-error-missing-own-leaf",
    CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingCiphertext => "mls-crypto-received-commit-process-invalid-commit-update-path-error-missing-ciphertext",
    CryptoReceivedCommitProcessInvalidCommitMissingDecryptionKey => "mls-crypto-received-commit-process-invalid-commit-missing-decryption-key",
    CryptoReceivedCommitProcessInvalidCommitVerifiedUpdatePathErrorInvalidType => "mls-crypto-received-commit-process-invalid-commit-verified-update-path-error-invalid-type",
    CryptoReceivedCommitProcessInvalidCommitDuplicatePskId => "mls-crypto-received-commit-process-invalid-commit-duplicate-psk-id",
    CryptoReceivedCommitProcessUnauthorizedExternalApplicationMessage => "mls-crypto-received-commit-process-unauthorized-external-application-message",
    CryptoReceivedCommitProcessUnauthorizedExternalCommitMessage => "mls-crypto-received-commit-process-unauthorized-external-commit-message",
    CryptoReceivedCommitProcessUnsupportedProposalType => "mls-crypto-received-commit-process-unsupported-proposal-type",
    CryptoReceivedCommitPanicPanicPayload => "mls-crypto-received-commit-panic-panic-payload",
    CryptoReceivedCommitMergeLibraryError => "mls-crypto-received-commit-merge-library-error",
    CryptoTestTerminalCommitStageLibraryError => "mls-crypto-test-terminal-commit-stage-library-error",
    CryptoMembershipPendingCommitMergeMergeCommitErrorLibraryError => "mls-crypto-membership-pending-commit-merge-merge-commit-error-library-error",
    CryptoClosureSelfUpdateCreateLibraryError => "mls-crypto-closure-self-update-create-library-error",
    CryptoClosureSelfUpdateCreateCommitBuilderStageErrorLibraryError => "mls-crypto-closure-self-update-create-commit-builder-stage-error-library-error",
    CryptoClosureRemovalCreateLibraryError => "mls-crypto-closure-removal-create-library-error",
    CryptoClosureRemovalCreateEmptyInputAddMembers => "mls-crypto-closure-removal-create-empty-input-add-members",
    CryptoClosureRemovalCreateEmptyInputRemoveMembers => "mls-crypto-closure-removal-create-empty-input-remove-members",
    CryptoClosureRemovalCreateCommitBuilderStageErrorLibraryError => "mls-crypto-closure-removal-create-commit-builder-stage-error-library-error",
    CryptoClosureRemovalCreateUnknownMember => "mls-crypto-closure-removal-create-unknown-member",
    CryptoMemberRemovalCreateLibraryError => "mls-crypto-member-removal-create-library-error",
    CryptoMemberRemovalCreateEmptyInputAddMembers => "mls-crypto-member-removal-create-empty-input-add-members",
    CryptoMemberRemovalCreateEmptyInputRemoveMembers => "mls-crypto-member-removal-create-empty-input-remove-members",
    CryptoMemberRemovalCreateCommitBuilderStageErrorLibraryError => "mls-crypto-member-removal-create-commit-builder-stage-error-library-error",
    CryptoMemberRemovalCreateUnknownMember => "mls-crypto-member-removal-create-unknown-member",
    CryptoMemberSelfUpdateCreateLibraryError => "mls-crypto-member-self-update-create-library-error",
    CryptoMemberSelfUpdateCreateCommitBuilderStageErrorLibraryError => "mls-crypto-member-self-update-create-commit-builder-stage-error-library-error",
    CryptoKeyPackageGenerateLibraryError => "mls-crypto-key-package-generate-library-error",
    CryptoKeyPackageGenerateCiphersuiteSignatureSchemeMismatch => "mls-crypto-key-package-generate-ciphersuite-signature-scheme-mismatch",
    CryptoKeyPackageGenerateUnsupportedCiphersuite => "mls-crypto-key-package-generate-unsupported-ciphersuite",
    CryptoKeyPackageGenerateStorageError => "mls-crypto-key-package-generate-storage-error",
    CryptoKeyPackageVerifyLibraryError => "mls-crypto-key-package-verify-library-error",
    CryptoKeyPackageVerifyMissingLifetime => "mls-crypto-key-package-verify-missing-lifetime",
    CryptoKeyPackageVerifyUnsupportedExtension => "mls-crypto-key-package-verify-unsupported-extension",
    CryptoKeyPackageVerifyInvalidSignature => "mls-crypto-key-package-verify-invalid-signature",
    CryptoKeyPackageVerifyInvalidLeafNodeSignature => "mls-crypto-key-package-verify-invalid-leaf-node-signature",
    CryptoKeyPackageVerifyInvalidLeafNodeSourceType => "mls-crypto-key-package-verify-invalid-leaf-node-source-type",
    CryptoKeyPackageVerifyInitKeyEqualsEncryptionKey => "mls-crypto-key-package-verify-init-key-equals-encryption-key",
    CryptoKeyPackageVerifyInvalidProtocolVersion => "mls-crypto-key-package-verify-invalid-protocol-version",
    CryptoKeyPackageVerifyExtensionTypeNotValidInKeyPackage => "mls-crypto-key-package-verify-extension-type-not-valid-in-key-package",
    CryptoStreamExporterSecretLibraryError => "mls-crypto-stream-exporter-secret-library-error",
    CryptoStreamExporterSecretKeyLengthTooLong => "mls-crypto-stream-exporter-secret-key-length-too-long",
    CryptoDocumentEpochExporterSecretLibraryError => "mls-crypto-document-epoch-exporter-secret-library-error",
    CryptoDocumentEpochExporterSecretKeyLengthTooLong => "mls-crypto-document-epoch-exporter-secret-key-length-too-long",
    CryptoDocumentEpochKeyDeriveInvalidCoordinates => "mls-crypto-document-epoch-key-derive-invalid-coordinates",
    CryptoDocumentEpochKeyDeriveInvalidBody => "mls-crypto-document-epoch-key-derive-invalid-body",
    CryptoDocumentEpochKeyDeriveInvalidBodyUtf8InvalidSequence => "mls-crypto-document-epoch-key-derive-invalid-body-utf8-invalid-sequence",
    CryptoDocumentEpochKeyDeriveInvalidBodyUtf8IncompleteSequence => "mls-crypto-document-epoch-key-derive-invalid-body-utf8-incomplete-sequence",
    CryptoDocumentEpochKeyDeriveKeyDerivationFailed => "mls-crypto-document-epoch-key-derive-key-derivation-failed",
    CryptoDocumentEpochKeyDeriveEncryptionFailed => "mls-crypto-document-epoch-key-derive-encryption-failed",
    CryptoDocumentEpochKeyDeriveAuthenticationFailed => "mls-crypto-document-epoch-key-derive-authentication-failed",
    CryptoDocumentEpochKeyDeriveNonceMismatch => "mls-crypto-document-epoch-key-derive-nonce-mismatch",
    CryptoDocumentEpochKeyDeriveMalformedPadding => "mls-crypto-document-epoch-key-derive-malformed-padding",
    CryptoPersistedStorageU64ReadNotFound => "mls-crypto-persisted-storage-u64-read-not-found",
    CryptoPersistedStorageU64ReadPermissionDenied => "mls-crypto-persisted-storage-u64-read-permission-denied",
    CryptoPersistedStorageU64ReadConnectionRefused => "mls-crypto-persisted-storage-u64-read-connection-refused",
    CryptoPersistedStorageU64ReadConnectionReset => "mls-crypto-persisted-storage-u64-read-connection-reset",
    CryptoPersistedStorageU64ReadHostUnreachable => "mls-crypto-persisted-storage-u64-read-host-unreachable",
    CryptoPersistedStorageU64ReadNetworkUnreachable => "mls-crypto-persisted-storage-u64-read-network-unreachable",
    CryptoPersistedStorageU64ReadConnectionAborted => "mls-crypto-persisted-storage-u64-read-connection-aborted",
    CryptoPersistedStorageU64ReadNotConnected => "mls-crypto-persisted-storage-u64-read-not-connected",
    CryptoPersistedStorageU64ReadAddrInUse => "mls-crypto-persisted-storage-u64-read-addr-in-use",
    CryptoPersistedStorageU64ReadAddrNotAvailable => "mls-crypto-persisted-storage-u64-read-addr-not-available",
    CryptoPersistedStorageU64ReadNetworkDown => "mls-crypto-persisted-storage-u64-read-network-down",
    CryptoPersistedStorageU64ReadBrokenPipe => "mls-crypto-persisted-storage-u64-read-broken-pipe",
    CryptoPersistedStorageU64ReadAlreadyExists => "mls-crypto-persisted-storage-u64-read-already-exists",
    CryptoPersistedStorageU64ReadWouldBlock => "mls-crypto-persisted-storage-u64-read-would-block",
    CryptoPersistedStorageU64ReadNotADirectory => "mls-crypto-persisted-storage-u64-read-not-a-directory",
    CryptoPersistedStorageU64ReadIsADirectory => "mls-crypto-persisted-storage-u64-read-is-a-directory",
    CryptoPersistedStorageU64ReadDirectoryNotEmpty => "mls-crypto-persisted-storage-u64-read-directory-not-empty",
    CryptoPersistedStorageU64ReadReadOnlyFilesystem => "mls-crypto-persisted-storage-u64-read-read-only-filesystem",
    CryptoPersistedStorageU64ReadStaleNetworkFileHandle => "mls-crypto-persisted-storage-u64-read-stale-network-file-handle",
    CryptoPersistedStorageU64ReadInvalidInput => "mls-crypto-persisted-storage-u64-read-invalid-input",
    CryptoPersistedStorageU64ReadInvalidData => "mls-crypto-persisted-storage-u64-read-invalid-data",
    CryptoPersistedStorageU64ReadTimedOut => "mls-crypto-persisted-storage-u64-read-timed-out",
    CryptoPersistedStorageU64ReadWriteZero => "mls-crypto-persisted-storage-u64-read-write-zero",
    CryptoPersistedStorageU64ReadStorageFull => "mls-crypto-persisted-storage-u64-read-storage-full",
    CryptoPersistedStorageU64ReadNotSeekable => "mls-crypto-persisted-storage-u64-read-not-seekable",
    CryptoPersistedStorageU64ReadQuotaExceeded => "mls-crypto-persisted-storage-u64-read-quota-exceeded",
    CryptoPersistedStorageU64ReadFileTooLarge => "mls-crypto-persisted-storage-u64-read-file-too-large",
    CryptoPersistedStorageU64ReadResourceBusy => "mls-crypto-persisted-storage-u64-read-resource-busy",
    CryptoPersistedStorageU64ReadExecutableFileBusy => "mls-crypto-persisted-storage-u64-read-executable-file-busy",
    CryptoPersistedStorageU64ReadDeadlock => "mls-crypto-persisted-storage-u64-read-deadlock",
    CryptoPersistedStorageU64ReadCrossesDevices => "mls-crypto-persisted-storage-u64-read-crosses-devices",
    CryptoPersistedStorageU64ReadTooManyLinks => "mls-crypto-persisted-storage-u64-read-too-many-links",
    CryptoPersistedStorageU64ReadInvalidFilename => "mls-crypto-persisted-storage-u64-read-invalid-filename",
    CryptoPersistedStorageU64ReadArgumentListTooLong => "mls-crypto-persisted-storage-u64-read-argument-list-too-long",
    CryptoPersistedStorageU64ReadInterrupted => "mls-crypto-persisted-storage-u64-read-interrupted",
    CryptoPersistedStorageU64ReadUnsupported => "mls-crypto-persisted-storage-u64-read-unsupported",
    CryptoPersistedStorageU64ReadUnexpectedEof => "mls-crypto-persisted-storage-u64-read-unexpected-eof",
    CryptoPersistedStorageU64ReadOutOfMemory => "mls-crypto-persisted-storage-u64-read-out-of-memory",
    CryptoPersistedStorageU64ReadOther => "mls-crypto-persisted-storage-u64-read-other",
    CryptoPersistedStorageU64ReadNonExhaustiveUnknown => "mls-crypto-persisted-storage-u64-read-non-exhaustive-unknown",
    CryptoPersistedStorageValueReadNotFound => "mls-crypto-persisted-storage-value-read-not-found",
    CryptoPersistedStorageValueReadPermissionDenied => "mls-crypto-persisted-storage-value-read-permission-denied",
    CryptoPersistedStorageValueReadConnectionRefused => "mls-crypto-persisted-storage-value-read-connection-refused",
    CryptoPersistedStorageValueReadConnectionReset => "mls-crypto-persisted-storage-value-read-connection-reset",
    CryptoPersistedStorageValueReadHostUnreachable => "mls-crypto-persisted-storage-value-read-host-unreachable",
    CryptoPersistedStorageValueReadNetworkUnreachable => "mls-crypto-persisted-storage-value-read-network-unreachable",
    CryptoPersistedStorageValueReadConnectionAborted => "mls-crypto-persisted-storage-value-read-connection-aborted",
    CryptoPersistedStorageValueReadNotConnected => "mls-crypto-persisted-storage-value-read-not-connected",
    CryptoPersistedStorageValueReadAddrInUse => "mls-crypto-persisted-storage-value-read-addr-in-use",
    CryptoPersistedStorageValueReadAddrNotAvailable => "mls-crypto-persisted-storage-value-read-addr-not-available",
    CryptoPersistedStorageValueReadNetworkDown => "mls-crypto-persisted-storage-value-read-network-down",
    CryptoPersistedStorageValueReadBrokenPipe => "mls-crypto-persisted-storage-value-read-broken-pipe",
    CryptoPersistedStorageValueReadAlreadyExists => "mls-crypto-persisted-storage-value-read-already-exists",
    CryptoPersistedStorageValueReadWouldBlock => "mls-crypto-persisted-storage-value-read-would-block",
    CryptoPersistedStorageValueReadNotADirectory => "mls-crypto-persisted-storage-value-read-not-a-directory",
    CryptoPersistedStorageValueReadIsADirectory => "mls-crypto-persisted-storage-value-read-is-a-directory",
    CryptoPersistedStorageValueReadDirectoryNotEmpty => "mls-crypto-persisted-storage-value-read-directory-not-empty",
    CryptoPersistedStorageValueReadReadOnlyFilesystem => "mls-crypto-persisted-storage-value-read-read-only-filesystem",
    CryptoPersistedStorageValueReadStaleNetworkFileHandle => "mls-crypto-persisted-storage-value-read-stale-network-file-handle",
    CryptoPersistedStorageValueReadInvalidInput => "mls-crypto-persisted-storage-value-read-invalid-input",
    CryptoPersistedStorageValueReadInvalidData => "mls-crypto-persisted-storage-value-read-invalid-data",
    CryptoPersistedStorageValueReadTimedOut => "mls-crypto-persisted-storage-value-read-timed-out",
    CryptoPersistedStorageValueReadWriteZero => "mls-crypto-persisted-storage-value-read-write-zero",
    CryptoPersistedStorageValueReadStorageFull => "mls-crypto-persisted-storage-value-read-storage-full",
    CryptoPersistedStorageValueReadNotSeekable => "mls-crypto-persisted-storage-value-read-not-seekable",
    CryptoPersistedStorageValueReadQuotaExceeded => "mls-crypto-persisted-storage-value-read-quota-exceeded",
    CryptoPersistedStorageValueReadFileTooLarge => "mls-crypto-persisted-storage-value-read-file-too-large",
    CryptoPersistedStorageValueReadResourceBusy => "mls-crypto-persisted-storage-value-read-resource-busy",
    CryptoPersistedStorageValueReadExecutableFileBusy => "mls-crypto-persisted-storage-value-read-executable-file-busy",
    CryptoPersistedStorageValueReadDeadlock => "mls-crypto-persisted-storage-value-read-deadlock",
    CryptoPersistedStorageValueReadCrossesDevices => "mls-crypto-persisted-storage-value-read-crosses-devices",
    CryptoPersistedStorageValueReadTooManyLinks => "mls-crypto-persisted-storage-value-read-too-many-links",
    CryptoPersistedStorageValueReadInvalidFilename => "mls-crypto-persisted-storage-value-read-invalid-filename",
    CryptoPersistedStorageValueReadArgumentListTooLong => "mls-crypto-persisted-storage-value-read-argument-list-too-long",
    CryptoPersistedStorageValueReadInterrupted => "mls-crypto-persisted-storage-value-read-interrupted",
    CryptoPersistedStorageValueReadUnsupported => "mls-crypto-persisted-storage-value-read-unsupported",
    CryptoPersistedStorageValueReadUnexpectedEof => "mls-crypto-persisted-storage-value-read-unexpected-eof",
    CryptoPersistedStorageValueReadOutOfMemory => "mls-crypto-persisted-storage-value-read-out-of-memory",
    CryptoPersistedStorageValueReadOther => "mls-crypto-persisted-storage-value-read-other",
    CryptoPersistedStorageValueReadNonExhaustiveUnknown => "mls-crypto-persisted-storage-value-read-non-exhaustive-unknown",
    CredentialCertificateUtf8Invalid => "mls-credential-certificate-utf8-invalid",
    CredentialCertificateUtf8Incomplete => "mls-credential-certificate-utf8-incomplete",
    CredentialCertificateMalformedEncoding => "mls-credential-certificate-malformed-encoding",
    CredentialCertificateAuthorityGenerationRejected => "mls-credential-certificate-authority-generation-rejected",
    CredentialCertificateFieldInconsistency => "mls-credential-certificate-field-inconsistency",
    CredentialCertificateEmptyField => "mls-credential-certificate-empty-field",
    CredentialCertificateDeviceSignatureVerificationInvalidEncoding => "mls-credential-certificate-device-signature-verification-invalid-encoding",
    CredentialCertificateDeviceSignatureVerificationInvalidSignature => "mls-credential-certificate-device-signature-verification-invalid-signature",
    CredentialCertificateDeviceSignatureVerificationPublicKeyLengthInvalid => "mls-credential-certificate-device-signature-verification-public-key-length-invalid",
    CredentialCertificateDeviceSignatureVerificationPublicKeyPointInvalid => "mls-credential-certificate-device-signature-verification-public-key-point-invalid",
    CredentialCertificateDeviceSignatureVerificationSignatureLengthInvalid => "mls-credential-certificate-device-signature-verification-signature-length-invalid",
    CredentialCertificateDeviceSignatureVerificationSignatureVerificationFailed => "mls-credential-certificate-device-signature-verification-signature-verification-failed",
}, sites {
    TlsCodec(TlsCodecFailureSite, TlsCodecFailure),
    Lifetime(OpenMlsLifetimeFailureSite, OpenMlsLifetimeFailure),
    MemoryStorage(OpenMlsMemoryStorageFailureSite, OpenMlsMemoryStorageFailure),
    MlsGroupState(OpenMlsGroupStateFailureSite, OpenMlsGroupStateFailure),
    Crypto(OpenMlsCryptoFailureSite, OpenMlsCryptoFailure),
    Signature(OpenMlsSignatureFailureSite, OpenMlsSignatureFailure),
    Psk(OpenMlsPskFailureSite, OpenMlsPskFailure),
    InvalidExtension(OpenMlsInvalidExtensionFailureSite, OpenMlsInvalidExtensionFailure),
    ExternalCommitValidation(OpenMlsExternalCommitValidationFailureSite, OpenMlsExternalCommitValidationFailure),
    GroupContextExtensionsProposalValidation(OpenMlsGroupContextExtensionsProposalValidationFailureSite, OpenMlsGroupContextExtensionsProposalValidationFailure),
    TreeSyncAddLeaf(OpenMlsTreeSyncAddLeafFailureSite, OpenMlsTreeSyncAddLeafFailure),
    EnvelopeShape(EnvelopeShapeFailureSite, EnvelopeShapeError),
    Json(JsonFailureSite, serde_json::error::Category),
    LeafNodeValidation(OpenMlsLeafNodeValidationFailureSite, OpenMlsLeafNodeValidationFailure),
    PublicTree(OpenMlsPublicTreeFailureSite, OpenMlsPublicTreeFailure),
    ProposalValidation(OpenMlsProposalValidationFailureSite, OpenMlsProposalValidationFailure),
    CreateCommit(OpenMlsCreateCommitFailureSite, OpenMlsCreateCommitFailure),
});

failure_sites!(TlsCodecFailureSite, TlsCodecFailure, {
    TlsCodecFailure::EncodingError => "encoding-error",
    TlsCodecFailure::InvalidVectorLength => "invalid-vector-length",
    TlsCodecFailure::InvalidWriteLength => "invalid-write-length",
    TlsCodecFailure::InvalidInput => "invalid-input",
    TlsCodecFailure::DecodingError => "decoding-error",
    TlsCodecFailure::EndOfStream => "end-of-stream",
    TlsCodecFailure::TrailingData => "trailing-data",
    TlsCodecFailure::UnknownValue => "unknown-value",
    TlsCodecFailure::LibraryError => "library-error",
}, {
    CryptoAddMemberWelcomeEncode => "mls-crypto-add-member-welcome-encode" => OpenmlsLibrary,
    CryptoAddMemberCommitEncode => "mls-crypto-add-member-commit-encode" => OpenmlsLibrary,
    CryptoWelcomeMessageDecode => "mls-crypto-welcome-message-decode" => OpenmlsLibrary,
    CryptoWelcomeReferenceMessageDecode => "mls-crypto-welcome-reference-message-decode" => OpenmlsLibrary,
    CryptoReceivedCommitMessageDecode => "mls-crypto-received-commit-message-decode" => OpenmlsLibrary,
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorCodecError => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-codec-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitEncode => "mls-crypto-test-terminal-commit-encode" => OpenmlsLibrary,
    CryptoMemberLeafHpkeKeyEncode => "mls-crypto-member-leaf-hpke-key-encode" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCommitEncode => "mls-crypto-closure-self-update-commit-encode" => OpenmlsLibrary,
    CryptoClosureRemovalCommitEncode => "mls-crypto-closure-removal-commit-encode" => OpenmlsLibrary,
    CryptoMemberRemovalCommitEncode => "mls-crypto-member-removal-commit-encode" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCommitEncode => "mls-crypto-member-self-update-commit-encode" => OpenmlsLibrary,
    CryptoKeyPackageMaterialEncode => "mls-crypto-key-package-material-encode" => OpenmlsLibrary,
    CryptoDeviceKeyPackageMaterialEncode => "mls-crypto-device-key-package-material-encode" => OpenmlsLibrary,
    CryptoCertifiedKeyPackageMaterialEncode => "mls-crypto-certified-key-package-material-encode" => OpenmlsLibrary,
    CryptoKeyPackageLeafHpkeKeyEncode => "mls-crypto-key-package-leaf-hpke-key-encode" => OpenmlsLibrary,
    CryptoKeyPackageDecode => "mls-crypto-key-package-decode" => OpenmlsLibrary,
    CryptoMemberHpkeKeyEncode => "mls-crypto-member-hpke-key-encode" => OpenmlsLibrary,
    CryptoOwnHpkeKeyEncode => "mls-crypto-own-hpke-key-encode" => OpenmlsLibrary,
    CryptoPreviewMemberCredentialEncode => "mls-crypto-preview-member-credential-encode" => OpenmlsLibrary,
    CredentialCertificateDevicePayloadEncoding => "mls-credential-certificate-device-payload-encoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateDeviceCertificateEncoding => "mls-credential-certificate-device-certificate-encoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateLeafPayloadEncoding => "mls-credential-certificate-leaf-payload-encoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateLeafCertificateEncoding => "mls-credential-certificate-leaf-certificate-encoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateCredentialChainEncoding => "mls-credential-certificate-credential-chain-encoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateCredentialChainDecoding => "mls-credential-certificate-credential-chain-decoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateUnverifiedDeviceCertificateDecoding => "mls-credential-certificate-unverified-device-certificate-decoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateUnverifiedLeafCertificateDecoding => "mls-credential-certificate-unverified-leaf-certificate-decoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateDeviceCertificateDecoding => "mls-credential-certificate-device-certificate-decoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateDeviceVerifiedPayloadEncoding => "mls-credential-certificate-device-verified-payload-encoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateLeafCertificateDecoding => "mls-credential-certificate-leaf-certificate-decoding" => AuthenticatedCredentialInvalid,
    CredentialCertificateLeafVerifiedPayloadEncoding => "mls-credential-certificate-leaf-verified-payload-encoding" => AuthenticatedCredentialInvalid,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsLifetimeFailure {
    Expired,
    NotValidYet,
    SystemTimeBeforeUnixEpoch,
}

impl From<openmls::treesync::errors::LifetimeError> for OpenMlsLifetimeFailure {
    fn from(error: openmls::treesync::errors::LifetimeError) -> Self {
        match error {
            openmls::treesync::errors::LifetimeError::Expired { .. } => Self::Expired,
            openmls::treesync::errors::LifetimeError::NotValidYet { .. } => Self::NotValidYet,
            openmls::treesync::errors::LifetimeError::SystemTimeBeforeUnixEpoch => {
                Self::SystemTimeBeforeUnixEpoch
            }
        }
    }
}

failure_sites!(OpenMlsLifetimeFailureSite, OpenMlsLifetimeFailure, {
    OpenMlsLifetimeFailure::Expired => "expired",
    OpenMlsLifetimeFailure::NotValidYet => "not-valid-yet",
    OpenMlsLifetimeFailure::SystemTimeBeforeUnixEpoch => "system-time-before-unix-epoch",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-initial-group-self-update-create-commit-error-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoInitialGroupSelfUpdateCreateCommitErrorLeafNodeValidationLifetime => "mls-crypto-initial-group-self-update-create-commit-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-add-member-commit-create-create-commit-error-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorLeafNodeValidationLifetime => "mls-crypto-add-member-commit-create-create-commit-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePublicGroupErrorLeafNodeValidationLifetime => "mls-crypto-welcome-group-create-public-group-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoWelcomeGroupCreateLeafNodeValidationLifetime => "mls-crypto-welcome-group-create-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-received-commit-process-invalid-commit-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitLeafNodeValidationLifetime => "mls-crypto-received-commit-process-invalid-commit-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-test-terminal-commit-psk-load-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadLeafNodeValidationLifetime => "mls-crypto-test-terminal-commit-psk-load-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-test-terminal-commit-build-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildLeafNodeValidationLifetime => "mls-crypto-test-terminal-commit-build-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-closure-self-update-create-create-commit-error-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorLeafNodeValidationLifetime => "mls-crypto-closure-self-update-create-create-commit-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-closure-removal-create-create-commit-error-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorLeafNodeValidationLifetime => "mls-crypto-closure-removal-create-create-commit-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-member-removal-create-create-commit-error-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorLeafNodeValidationLifetime => "mls-crypto-member-removal-create-create-commit-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidationLifetime => "mls-crypto-member-self-update-create-create-commit-error-proposal-validation-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorLeafNodeValidationLifetime => "mls-crypto-member-self-update-create-create-commit-error-leaf-node-validation-lifetime" => OpenmlsLibrary,
    CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorLifetimeError => "mls-crypto-received-commit-process-validation-error-key-package-verify-error-lifetime-error" => OpenmlsLibrary,
    CryptoKeyPackageVerifyLifetimeError => "mls-crypto-key-package-verify-lifetime-error" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsMemoryStorageFailure {
    UnsupportedValueTypeBytes,
    UnsupportedMethod,
    SerializationError,
}

impl From<openmls_memory_storage::MemoryStorageError> for OpenMlsMemoryStorageFailure {
    fn from(error: openmls_memory_storage::MemoryStorageError) -> Self {
        match error {
            openmls_memory_storage::MemoryStorageError::UnsupportedValueTypeBytes => {
                Self::UnsupportedValueTypeBytes
            }
            openmls_memory_storage::MemoryStorageError::UnsupportedMethod => {
                Self::UnsupportedMethod
            }
            openmls_memory_storage::MemoryStorageError::SerializationError => {
                Self::SerializationError
            }
        }
    }
}

failure_sites!(OpenMlsMemoryStorageFailureSite, OpenMlsMemoryStorageFailure, {
    OpenMlsMemoryStorageFailure::UnsupportedValueTypeBytes => "unsupported-value-type-bytes",
    OpenMlsMemoryStorageFailure::UnsupportedMethod => "unsupported-method",
    OpenMlsMemoryStorageFailure::SerializationError => "serialization-error",
}, {
    CryptoInitialSignerStore => "mls-crypto-initial-signer-store" => OpenmlsLibrary,
    CryptoInitialGroupCreateStorageError => "mls-crypto-initial-group-create-storage-error" => OpenmlsLibrary,
    CryptoInitialGroupSelfUpdateCommitBuilderStageErrorKeyStoreError => "mls-crypto-initial-group-self-update-commit-builder-stage-error-key-store-error" => OpenmlsLibrary,
    CryptoInitialGroupSelfUpdateStorageError => "mls-crypto-initial-group-self-update-storage-error" => OpenmlsLibrary,
    CryptoInitialPendingCommitMergeMergeCommitErrorStorageError => "mls-crypto-initial-pending-commit-merge-merge-commit-error-storage-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCommitBuilderStageErrorKeyStoreError => "mls-crypto-add-member-commit-create-commit-builder-stage-error-key-store-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateStorageError => "mls-crypto-add-member-commit-create-storage-error" => OpenmlsLibrary,
    CryptoAddMemberPendingCommitMergeMergeCommitErrorStorageError => "mls-crypto-add-member-pending-commit-merge-merge-commit-error-storage-error" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePublicGroupErrorWriteToStorageError => "mls-crypto-welcome-group-create-public-group-error-write-to-storage-error" => OpenmlsLibrary,
    CryptoWelcomeGroupCreateStorageError => "mls-crypto-welcome-group-create-storage-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessStorageError => "mls-crypto-received-commit-process-storage-error" => OpenmlsLibrary,
    CryptoReceivedCommitMergeStorageError => "mls-crypto-received-commit-merge-storage-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitStageKeyStoreError => "mls-crypto-test-terminal-commit-stage-key-store-error" => OpenmlsLibrary,
    CryptoMembershipPendingCommitMergeMergeCommitErrorStorageError => "mls-crypto-membership-pending-commit-merge-merge-commit-error-storage-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCommitBuilderStageErrorKeyStoreError => "mls-crypto-closure-self-update-create-commit-builder-stage-error-key-store-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateStorageError => "mls-crypto-closure-self-update-create-storage-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCommitBuilderStageErrorKeyStoreError => "mls-crypto-closure-removal-create-commit-builder-stage-error-key-store-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateStorageError => "mls-crypto-closure-removal-create-storage-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCommitBuilderStageErrorKeyStoreError => "mls-crypto-member-removal-create-commit-builder-stage-error-key-store-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateStorageError => "mls-crypto-member-removal-create-storage-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCommitBuilderStageErrorKeyStoreError => "mls-crypto-member-self-update-create-commit-builder-stage-error-key-store-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateStorageError => "mls-crypto-member-self-update-create-storage-error" => OpenmlsLibrary,
    CryptoDeviceKeyPackageSignerStore => "mls-crypto-device-key-package-signer-store" => OpenmlsLibrary,
    CryptoCertifiedKeyPackageSignerStore => "mls-crypto-certified-key-package-signer-store" => OpenmlsLibrary,
    CryptoCredentialSignerStore => "mls-crypto-credential-signer-store" => OpenmlsLibrary,
    CryptoPersistedMlsGroupLoad => "mls-crypto-persisted-mls-group-load" => GroupStateLoad,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsGroupStateFailure {
    LibraryError,
    UseAfterEviction,
    PendingProposal,
    PendingCommit,
    NoPendingCommit,
    PendingProposalNotFound,
}

impl From<openmls::prelude::MlsGroupStateError> for OpenMlsGroupStateFailure {
    fn from(error: openmls::prelude::MlsGroupStateError) -> Self {
        match error {
            openmls::prelude::MlsGroupStateError::LibraryError(..) => Self::LibraryError,
            openmls::prelude::MlsGroupStateError::UseAfterEviction => Self::UseAfterEviction,
            openmls::prelude::MlsGroupStateError::PendingProposal => Self::PendingProposal,
            openmls::prelude::MlsGroupStateError::PendingCommit => Self::PendingCommit,
            openmls::prelude::MlsGroupStateError::NoPendingCommit => Self::NoPendingCommit,
            openmls::prelude::MlsGroupStateError::PendingProposalNotFound => {
                Self::PendingProposalNotFound
            }
        }
    }
}

failure_sites!(OpenMlsGroupStateFailureSite, OpenMlsGroupStateFailure, {
    OpenMlsGroupStateFailure::LibraryError => "library-error",
    OpenMlsGroupStateFailure::UseAfterEviction => "use-after-eviction",
    OpenMlsGroupStateFailure::PendingProposal => "pending-proposal",
    OpenMlsGroupStateFailure::PendingCommit => "pending-commit",
    OpenMlsGroupStateFailure::NoPendingCommit => "no-pending-commit",
    OpenMlsGroupStateFailure::PendingProposalNotFound => "pending-proposal-not-found",
}, {
    CryptoInitialGroupSelfUpdateGroupStateError => "mls-crypto-initial-group-self-update-group-state-error" => OpenmlsLibrary,
    CryptoInitialPendingCommitMergeMlsGroupStateError => "mls-crypto-initial-pending-commit-merge-mls-group-state-error" => OpenmlsLibrary,
    CryptoInitialExporterSecretGroupStateError => "mls-crypto-initial-exporter-secret-group-state-error" => OpenmlsLibrary,
    CryptoApplicationMessageCreateGroupStateError => "mls-crypto-application-message-create-group-state-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateGroupStateError => "mls-crypto-add-member-commit-create-group-state-error" => OpenmlsLibrary,
    CryptoAddMemberPendingCommitMergeMlsGroupStateError => "mls-crypto-add-member-pending-commit-merge-mls-group-state-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessGroupStateError => "mls-crypto-received-commit-process-group-state-error" => OpenmlsLibrary,
    CryptoMembershipPendingCommitMergeMlsGroupStateError => "mls-crypto-membership-pending-commit-merge-mls-group-state-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateGroupStateError => "mls-crypto-closure-self-update-create-group-state-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateGroupStateError => "mls-crypto-closure-removal-create-group-state-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateGroupStateError => "mls-crypto-member-removal-create-group-state-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateGroupStateError => "mls-crypto-member-self-update-create-group-state-error" => OpenmlsLibrary,
    CryptoStreamExporterSecretGroupStateError => "mls-crypto-stream-exporter-secret-group-state-error" => ExporterSecret,
    CryptoDocumentEpochExporterSecretGroupStateError => "mls-crypto-document-epoch-exporter-secret-group-state-error" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsCryptoFailure {
    CryptoLibraryError,
    AeadDecryptionError,
    HpkeDecryptionError,
    HpkeEncryptionError,
    UnsupportedSignatureScheme,
    KdfLabelTooLarge,
    KdfSerializationError,
    HkdfOutputLengthInvalid,
    InsufficientRandomness,
    InvalidSignature,
    UnsupportedAeadAlgorithm,
    UnsupportedKdf,
    InvalidLength,
    UnsupportedHashAlgorithm,
    SignatureEncodingError,
    SignatureDecodingError,
    SenderSetupError,
    ReceiverSetupError,
    ExporterError,
    UnsupportedCiphersuite,
    TlsSerializationError,
    TooMuchData,
    SigningError,
    InvalidPublicKey,
}

impl From<openmls_traits::types::CryptoError> for OpenMlsCryptoFailure {
    fn from(error: openmls_traits::types::CryptoError) -> Self {
        match error {
            openmls_traits::types::CryptoError::CryptoLibraryError => Self::CryptoLibraryError,
            openmls_traits::types::CryptoError::AeadDecryptionError => Self::AeadDecryptionError,
            openmls_traits::types::CryptoError::HpkeDecryptionError => Self::HpkeDecryptionError,
            openmls_traits::types::CryptoError::HpkeEncryptionError => Self::HpkeEncryptionError,
            openmls_traits::types::CryptoError::UnsupportedSignatureScheme => {
                Self::UnsupportedSignatureScheme
            }
            openmls_traits::types::CryptoError::KdfLabelTooLarge => Self::KdfLabelTooLarge,
            openmls_traits::types::CryptoError::KdfSerializationError => {
                Self::KdfSerializationError
            }
            openmls_traits::types::CryptoError::HkdfOutputLengthInvalid => {
                Self::HkdfOutputLengthInvalid
            }
            openmls_traits::types::CryptoError::InsufficientRandomness => {
                Self::InsufficientRandomness
            }
            openmls_traits::types::CryptoError::InvalidSignature => Self::InvalidSignature,
            openmls_traits::types::CryptoError::UnsupportedAeadAlgorithm => {
                Self::UnsupportedAeadAlgorithm
            }
            openmls_traits::types::CryptoError::UnsupportedKdf => Self::UnsupportedKdf,
            openmls_traits::types::CryptoError::InvalidLength => Self::InvalidLength,
            openmls_traits::types::CryptoError::UnsupportedHashAlgorithm => {
                Self::UnsupportedHashAlgorithm
            }
            openmls_traits::types::CryptoError::SignatureEncodingError => {
                Self::SignatureEncodingError
            }
            openmls_traits::types::CryptoError::SignatureDecodingError => {
                Self::SignatureDecodingError
            }
            openmls_traits::types::CryptoError::SenderSetupError => Self::SenderSetupError,
            openmls_traits::types::CryptoError::ReceiverSetupError => Self::ReceiverSetupError,
            openmls_traits::types::CryptoError::ExporterError => Self::ExporterError,
            openmls_traits::types::CryptoError::UnsupportedCiphersuite => {
                Self::UnsupportedCiphersuite
            }
            openmls_traits::types::CryptoError::TlsSerializationError => {
                Self::TlsSerializationError
            }
            openmls_traits::types::CryptoError::TooMuchData => Self::TooMuchData,
            openmls_traits::types::CryptoError::SigningError => Self::SigningError,
            openmls_traits::types::CryptoError::InvalidPublicKey => Self::InvalidPublicKey,
        }
    }
}

failure_sites!(OpenMlsCryptoFailureSite, OpenMlsCryptoFailure, {
    OpenMlsCryptoFailure::CryptoLibraryError => "crypto-library-error",
    OpenMlsCryptoFailure::AeadDecryptionError => "aead-decryption-error",
    OpenMlsCryptoFailure::HpkeDecryptionError => "hpke-decryption-error",
    OpenMlsCryptoFailure::HpkeEncryptionError => "hpke-encryption-error",
    OpenMlsCryptoFailure::UnsupportedSignatureScheme => "unsupported-signature-scheme",
    OpenMlsCryptoFailure::KdfLabelTooLarge => "kdf-label-too-large",
    OpenMlsCryptoFailure::KdfSerializationError => "kdf-serialization-error",
    OpenMlsCryptoFailure::HkdfOutputLengthInvalid => "hkdf-output-length-invalid",
    OpenMlsCryptoFailure::InsufficientRandomness => "insufficient-randomness",
    OpenMlsCryptoFailure::InvalidSignature => "invalid-signature",
    OpenMlsCryptoFailure::UnsupportedAeadAlgorithm => "unsupported-aead-algorithm",
    OpenMlsCryptoFailure::UnsupportedKdf => "unsupported-kdf",
    OpenMlsCryptoFailure::InvalidLength => "invalid-length",
    OpenMlsCryptoFailure::UnsupportedHashAlgorithm => "unsupported-hash-algorithm",
    OpenMlsCryptoFailure::SignatureEncodingError => "signature-encoding-error",
    OpenMlsCryptoFailure::SignatureDecodingError => "signature-decoding-error",
    OpenMlsCryptoFailure::SenderSetupError => "sender-setup-error",
    OpenMlsCryptoFailure::ReceiverSetupError => "receiver-setup-error",
    OpenMlsCryptoFailure::ExporterError => "exporter-error",
    OpenMlsCryptoFailure::UnsupportedCiphersuite => "unsupported-ciphersuite",
    OpenMlsCryptoFailure::TlsSerializationError => "tls-serialization-error",
    OpenMlsCryptoFailure::TooMuchData => "too-much-data",
    OpenMlsCryptoFailure::SigningError => "signing-error",
    OpenMlsCryptoFailure::InvalidPublicKey => "invalid-public-key",
}, {
    CryptoWelcomeGroupCreateKeyScheduleCryptoError => "mls-crypto-welcome-group-create-key-schedule-crypto-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorCryptoError => "mls-crypto-received-commit-process-validation-error-unable-to-decrypt-secret-tree-error-crypto-error" => OpenmlsLibrary,
    CryptoCredentialSignerGenerate => "mls-crypto-credential-signer-generate" => OpenmlsLibrary,
    CryptoProviderSeed => "mls-crypto-provider-seed" => OpenmlsLibrary,
    CryptoDeviceSigningGenerate => "mls-crypto-device-signing-generate" => OpenmlsLibrary,
    CryptoDeviceSigningSign => "mls-crypto-device-signing-sign" => OpenmlsLibrary,
    CryptoDeviceSigningVerify => "mls-crypto-device-signing-verify" => AuthenticatedCredentialInvalid,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsSignatureFailure {
    VerificationError,
    SigningError,
}

impl From<openmls::prelude::SignatureError> for OpenMlsSignatureFailure {
    fn from(error: openmls::prelude::SignatureError) -> Self {
        match error {
            openmls::prelude::SignatureError::VerificationError => Self::VerificationError,
            openmls::prelude::SignatureError::SigningError => Self::SigningError,
        }
    }
}

failure_sites!(OpenMlsSignatureFailureSite, OpenMlsSignatureFailure, {
    OpenMlsSignatureFailure::VerificationError => "verification-error",
    OpenMlsSignatureFailure::SigningError => "signing-error",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorSignatureError => "mls-crypto-initial-group-self-update-create-commit-error-signature-error" => OpenmlsLibrary,
    CryptoInitialGroupSelfUpdateCreateCommitErrorPublicTreeErrorSignatureError => "mls-crypto-initial-group-self-update-create-commit-error-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorSignatureError => "mls-crypto-add-member-commit-create-create-commit-error-signature-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorPublicTreeErrorSignatureError => "mls-crypto-add-member-commit-create-create-commit-error-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePublicTreeErrorSignatureError => "mls-crypto-welcome-group-create-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorPublicTreeErrorSignatureError => "mls-crypto-welcome-group-create-public-group-error-tree-sync-error-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessValidationErrorUpdatePathErrorSignatureError => "mls-crypto-received-commit-process-validation-error-update-path-error-signature-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitVerifiedUpdatePathErrorSignatureError => "mls-crypto-received-commit-process-invalid-commit-verified-update-path-error-signature-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadSignatureError => "mls-crypto-test-terminal-commit-psk-load-signature-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadPublicTreeErrorSignatureError => "mls-crypto-test-terminal-commit-psk-load-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildSignatureError => "mls-crypto-test-terminal-commit-build-signature-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildPublicTreeErrorSignatureError => "mls-crypto-test-terminal-commit-build-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorSignatureError => "mls-crypto-closure-self-update-create-create-commit-error-signature-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorPublicTreeErrorSignatureError => "mls-crypto-closure-self-update-create-create-commit-error-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorSignatureError => "mls-crypto-closure-removal-create-create-commit-error-signature-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorPublicTreeErrorSignatureError => "mls-crypto-closure-removal-create-create-commit-error-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorSignatureError => "mls-crypto-member-removal-create-create-commit-error-signature-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorPublicTreeErrorSignatureError => "mls-crypto-member-removal-create-create-commit-error-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorSignatureError => "mls-crypto-member-self-update-create-create-commit-error-signature-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorPublicTreeErrorSignatureError => "mls-crypto-member-self-update-create-create-commit-error-public-tree-error-signature-error" => OpenmlsLibrary,
    CryptoKeyPackageGenerateSignatureError => "mls-crypto-key-package-generate-signature-error" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsPskFailure {
    LibraryError,
    TooManyKeys,
    KeyNotFound,
    Storage,
    TypeMismatch,
    UsageMismatch,
    UsageConflict,
    UsageDuplicate,
    NonceLengthMismatch,
}

impl From<openmls::schedule::errors::PskError> for OpenMlsPskFailure {
    fn from(error: openmls::schedule::errors::PskError) -> Self {
        match error {
            openmls::schedule::errors::PskError::LibraryError(..) => Self::LibraryError,
            openmls::schedule::errors::PskError::TooManyKeys => Self::TooManyKeys,
            openmls::schedule::errors::PskError::KeyNotFound => Self::KeyNotFound,
            openmls::schedule::errors::PskError::Storage => Self::Storage,
            openmls::schedule::errors::PskError::TypeMismatch { .. } => Self::TypeMismatch,
            openmls::schedule::errors::PskError::UsageMismatch { .. } => Self::UsageMismatch,
            openmls::schedule::errors::PskError::UsageConflict { .. } => Self::UsageConflict,
            openmls::schedule::errors::PskError::UsageDuplicate { .. } => Self::UsageDuplicate,
            openmls::schedule::errors::PskError::NonceLengthMismatch { .. } => {
                Self::NonceLengthMismatch
            }
        }
    }
}

failure_sites!(OpenMlsPskFailureSite, OpenMlsPskFailure, {
    OpenMlsPskFailure::LibraryError => "library-error",
    OpenMlsPskFailure::TooManyKeys => "too-many-keys",
    OpenMlsPskFailure::KeyNotFound => "key-not-found",
    OpenMlsPskFailure::Storage => "storage",
    OpenMlsPskFailure::TypeMismatch => "type-mismatch",
    OpenMlsPskFailure::UsageMismatch => "usage-mismatch",
    OpenMlsPskFailure::UsageConflict => "usage-conflict",
    OpenMlsPskFailure::UsageDuplicate => "usage-duplicate",
    OpenMlsPskFailure::NonceLengthMismatch => "nonce-length-mismatch",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorPskError => "mls-crypto-initial-group-self-update-create-commit-error-psk-error" => OpenmlsLibrary,
    CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationErrorPsk => "mls-crypto-initial-group-self-update-create-commit-error-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorPskError => "mls-crypto-add-member-commit-create-create-commit-error-psk-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationErrorPsk => "mls-crypto-add-member-commit-create-create-commit-error-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePsk => "mls-crypto-welcome-group-create-psk" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitProposalValidationErrorPsk => "mls-crypto-received-commit-process-invalid-commit-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitPskError => "mls-crypto-received-commit-process-invalid-commit-psk-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadPskError => "mls-crypto-test-terminal-commit-psk-load-psk-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadProposalValidationErrorPsk => "mls-crypto-test-terminal-commit-psk-load-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildPskError => "mls-crypto-test-terminal-commit-build-psk-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildProposalValidationErrorPsk => "mls-crypto-test-terminal-commit-build-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorPskError => "mls-crypto-closure-self-update-create-create-commit-error-psk-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationErrorPsk => "mls-crypto-closure-self-update-create-create-commit-error-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorPskError => "mls-crypto-closure-removal-create-create-commit-error-psk-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorProposalValidationErrorPsk => "mls-crypto-closure-removal-create-create-commit-error-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorPskError => "mls-crypto-member-removal-create-create-commit-error-psk-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorProposalValidationErrorPsk => "mls-crypto-member-removal-create-create-commit-error-proposal-validation-error-psk" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorPskError => "mls-crypto-member-self-update-create-create-commit-error-psk-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationErrorPsk => "mls-crypto-member-self-update-create-create-commit-error-proposal-validation-error-psk" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsInvalidExtensionFailure {
    Duplicate,
    NotFound,
    ExtensionTypeNotValidInLeafNode,
    ExtensionTypeNotValidInGroupContext,
    ExtensionTypeNotValidInKeyPackage,
    ExtensionTypeNotValidInGroupInfo,
    CannotAddDirectlyToGroupInfo,
}

impl From<openmls::prelude::InvalidExtensionError> for OpenMlsInvalidExtensionFailure {
    fn from(error: openmls::prelude::InvalidExtensionError) -> Self {
        match error {
            openmls::prelude::InvalidExtensionError::Duplicate => Self::Duplicate,
            openmls::prelude::InvalidExtensionError::NotFound => Self::NotFound,
            openmls::prelude::InvalidExtensionError::ExtensionTypeNotValidInLeafNode(..) => {
                Self::ExtensionTypeNotValidInLeafNode
            }
            openmls::prelude::InvalidExtensionError::ExtensionTypeNotValidInGroupContext(..) => {
                Self::ExtensionTypeNotValidInGroupContext
            }
            openmls::prelude::InvalidExtensionError::ExtensionTypeNotValidInKeyPackage(..) => {
                Self::ExtensionTypeNotValidInKeyPackage
            }
            openmls::prelude::InvalidExtensionError::ExtensionTypeNotValidInGroupInfo(..) => {
                Self::ExtensionTypeNotValidInGroupInfo
            }
            openmls::prelude::InvalidExtensionError::CannotAddDirectlyToGroupInfo => {
                Self::CannotAddDirectlyToGroupInfo
            }
        }
    }
}

failure_sites!(OpenMlsInvalidExtensionFailureSite, OpenMlsInvalidExtensionFailure, {
    OpenMlsInvalidExtensionFailure::Duplicate => "duplicate",
    OpenMlsInvalidExtensionFailure::NotFound => "not-found",
    OpenMlsInvalidExtensionFailure::ExtensionTypeNotValidInLeafNode => "extension-type-not-valid-in-leaf-node",
    OpenMlsInvalidExtensionFailure::ExtensionTypeNotValidInGroupContext => "extension-type-not-valid-in-group-context",
    OpenMlsInvalidExtensionFailure::ExtensionTypeNotValidInKeyPackage => "extension-type-not-valid-in-key-package",
    OpenMlsInvalidExtensionFailure::ExtensionTypeNotValidInGroupInfo => "extension-type-not-valid-in-group-info",
    OpenMlsInvalidExtensionFailure::CannotAddDirectlyToGroupInfo => "cannot-add-directly-to-group-info",
}, {
    CryptoInitialGroupCreateInvalidExtensions => "mls-crypto-initial-group-create-invalid-extensions" => OpenmlsLibrary,
    CryptoInitialGroupSelfUpdateCreateCommitErrorInvalidExtensionError => "mls-crypto-initial-group-self-update-create-commit-error-invalid-extension-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorInvalidExtensionError => "mls-crypto-add-member-commit-create-create-commit-error-invalid-extension-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessValidationErrorInvalidExtension => "mls-crypto-received-commit-process-validation-error-invalid-extension" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadInvalidExtensionError => "mls-crypto-test-terminal-commit-psk-load-invalid-extension-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildInvalidExtensionError => "mls-crypto-test-terminal-commit-build-invalid-extension-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorInvalidExtensionError => "mls-crypto-closure-self-update-create-create-commit-error-invalid-extension-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorInvalidExtensionError => "mls-crypto-closure-removal-create-create-commit-error-invalid-extension-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorInvalidExtensionError => "mls-crypto-member-removal-create-create-commit-error-invalid-extension-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorInvalidExtensionError => "mls-crypto-member-self-update-create-create-commit-error-invalid-extension-error" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsExternalCommitValidationFailure {
    LibraryError,
    NoExternalInitProposals,
    MultipleExternalInitProposals,
    InvalidInlineProposals,
    MultipleRemoveProposals,
    InvalidRemoveProposal,
    NoPath,
    ReferencedProposal,
    UnsupportedGroupContextExtensions,
}

impl From<openmls::prelude::ExternalCommitValidationError>
    for OpenMlsExternalCommitValidationFailure
{
    fn from(error: openmls::prelude::ExternalCommitValidationError) -> Self {
        match error {
            openmls::prelude::ExternalCommitValidationError::LibraryError(..) => Self::LibraryError,
            openmls::prelude::ExternalCommitValidationError::NoExternalInitProposals => {
                Self::NoExternalInitProposals
            }
            openmls::prelude::ExternalCommitValidationError::MultipleExternalInitProposals => {
                Self::MultipleExternalInitProposals
            }
            openmls::prelude::ExternalCommitValidationError::InvalidInlineProposals => {
                Self::InvalidInlineProposals
            }
            openmls::prelude::ExternalCommitValidationError::MultipleRemoveProposals => {
                Self::MultipleRemoveProposals
            }
            openmls::prelude::ExternalCommitValidationError::InvalidRemoveProposal => {
                Self::InvalidRemoveProposal
            }
            openmls::prelude::ExternalCommitValidationError::NoPath => Self::NoPath,
            openmls::prelude::ExternalCommitValidationError::ReferencedProposal => {
                Self::ReferencedProposal
            }
            openmls::prelude::ExternalCommitValidationError::UnsupportedGroupContextExtensions => {
                Self::UnsupportedGroupContextExtensions
            }
        }
    }
}

failure_sites!(OpenMlsExternalCommitValidationFailureSite, OpenMlsExternalCommitValidationFailure, {
    OpenMlsExternalCommitValidationFailure::LibraryError => "library-error",
    OpenMlsExternalCommitValidationFailure::NoExternalInitProposals => "no-external-init-proposals",
    OpenMlsExternalCommitValidationFailure::MultipleExternalInitProposals => "multiple-external-init-proposals",
    OpenMlsExternalCommitValidationFailure::InvalidInlineProposals => "invalid-inline-proposals",
    OpenMlsExternalCommitValidationFailure::MultipleRemoveProposals => "multiple-remove-proposals",
    OpenMlsExternalCommitValidationFailure::InvalidRemoveProposal => "invalid-remove-proposal",
    OpenMlsExternalCommitValidationFailure::NoPath => "no-path",
    OpenMlsExternalCommitValidationFailure::ReferencedProposal => "referenced-proposal",
    OpenMlsExternalCommitValidationFailure::UnsupportedGroupContextExtensions => "unsupported-group-context-extensions",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorInvalidExternalCommit => "mls-crypto-initial-group-self-update-create-commit-error-invalid-external-commit" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorInvalidExternalCommit => "mls-crypto-add-member-commit-create-create-commit-error-invalid-external-commit" => OpenmlsLibrary,
    CryptoReceivedCommitProcessValidationErrorExternalCommitValidation => "mls-crypto-received-commit-process-validation-error-external-commit-validation" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitExternalCommitValidation => "mls-crypto-received-commit-process-invalid-commit-external-commit-validation" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadInvalidExternalCommit => "mls-crypto-test-terminal-commit-psk-load-invalid-external-commit" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildInvalidExternalCommit => "mls-crypto-test-terminal-commit-build-invalid-external-commit" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorInvalidExternalCommit => "mls-crypto-closure-self-update-create-create-commit-error-invalid-external-commit" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorInvalidExternalCommit => "mls-crypto-closure-removal-create-create-commit-error-invalid-external-commit" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorInvalidExternalCommit => "mls-crypto-member-removal-create-create-commit-error-invalid-external-commit" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorInvalidExternalCommit => "mls-crypto-member-self-update-create-create-commit-error-invalid-external-commit" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsGroupContextExtensionsProposalValidationFailure {
    TooManyGCEProposals,
    LibraryError,
    ExtensionNotSupportedByAllMembers,
    ChangedImmutableMetadata,
    RequiredExtensionNotSupportedByAllMembers,
    ExtensionNotInRequiredCapabilities,
    InvalidExtensionTypeError,
}

impl From<openmls::prelude::GroupContextExtensionsProposalValidationError>
    for OpenMlsGroupContextExtensionsProposalValidationFailure
{
    fn from(error: openmls::prelude::GroupContextExtensionsProposalValidationError) -> Self {
        match error {
            openmls::prelude::GroupContextExtensionsProposalValidationError::TooManyGCEProposals => Self::TooManyGCEProposals,
            openmls::prelude::GroupContextExtensionsProposalValidationError::LibraryError(..) => Self::LibraryError,
            openmls::prelude::GroupContextExtensionsProposalValidationError::ExtensionNotSupportedByAllMembers => Self::ExtensionNotSupportedByAllMembers,
            openmls::prelude::GroupContextExtensionsProposalValidationError::ChangedImmutableMetadata => Self::ChangedImmutableMetadata,
            openmls::prelude::GroupContextExtensionsProposalValidationError::RequiredExtensionNotSupportedByAllMembers => Self::RequiredExtensionNotSupportedByAllMembers,
            openmls::prelude::GroupContextExtensionsProposalValidationError::ExtensionNotInRequiredCapabilities => Self::ExtensionNotInRequiredCapabilities,
            openmls::prelude::GroupContextExtensionsProposalValidationError::InvalidExtensionTypeError { .. } => Self::InvalidExtensionTypeError,
        }
    }
}

failure_sites!(OpenMlsGroupContextExtensionsProposalValidationFailureSite, OpenMlsGroupContextExtensionsProposalValidationFailure, {
    OpenMlsGroupContextExtensionsProposalValidationFailure::TooManyGCEProposals => "too-many-g-c-e-proposals",
    OpenMlsGroupContextExtensionsProposalValidationFailure::LibraryError => "library-error",
    OpenMlsGroupContextExtensionsProposalValidationFailure::ExtensionNotSupportedByAllMembers => "extension-not-supported-by-all-members",
    OpenMlsGroupContextExtensionsProposalValidationFailure::ChangedImmutableMetadata => "changed-immutable-metadata",
    OpenMlsGroupContextExtensionsProposalValidationFailure::RequiredExtensionNotSupportedByAllMembers => "required-extension-not-supported-by-all-members",
    OpenMlsGroupContextExtensionsProposalValidationFailure::ExtensionNotInRequiredCapabilities => "extension-not-in-required-capabilities",
    OpenMlsGroupContextExtensionsProposalValidationFailure::InvalidExtensionTypeError => "invalid-extension-type-error",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorGroupContextExtensionsProposalValidationError => "mls-crypto-initial-group-self-update-create-commit-error-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorGroupContextExtensionsProposalValidationError => "mls-crypto-add-member-commit-create-create-commit-error-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitGroupContextExtensionsProposalValidationError => "mls-crypto-received-commit-process-invalid-commit-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadGroupContextExtensionsProposalValidationError => "mls-crypto-test-terminal-commit-psk-load-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildGroupContextExtensionsProposalValidationError => "mls-crypto-test-terminal-commit-build-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorGroupContextExtensionsProposalValidationError => "mls-crypto-closure-self-update-create-create-commit-error-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorGroupContextExtensionsProposalValidationError => "mls-crypto-closure-removal-create-create-commit-error-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorGroupContextExtensionsProposalValidationError => "mls-crypto-member-removal-create-create-commit-error-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorGroupContextExtensionsProposalValidationError => "mls-crypto-member-self-update-create-create-commit-error-group-context-extensions-proposal-validation-error" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsTreeSyncAddLeafFailure {
    LibraryError,
    TreeFull,
}

impl From<openmls::treesync::errors::TreeSyncAddLeaf> for OpenMlsTreeSyncAddLeafFailure {
    fn from(error: openmls::treesync::errors::TreeSyncAddLeaf) -> Self {
        match error {
            openmls::treesync::errors::TreeSyncAddLeaf::LibraryError(..) => Self::LibraryError,
            openmls::treesync::errors::TreeSyncAddLeaf::TreeFull => Self::TreeFull,
        }
    }
}

failure_sites!(OpenMlsTreeSyncAddLeafFailureSite, OpenMlsTreeSyncAddLeafFailure, {
    OpenMlsTreeSyncAddLeafFailure::LibraryError => "library-error",
    OpenMlsTreeSyncAddLeafFailure::TreeFull => "tree-full",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorTreeSyncAddLeaf => "mls-crypto-initial-group-self-update-create-commit-error-tree-sync-add-leaf" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorTreeSyncAddLeaf => "mls-crypto-add-member-commit-create-create-commit-error-tree-sync-add-leaf" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadTreeSyncAddLeaf => "mls-crypto-test-terminal-commit-psk-load-tree-sync-add-leaf" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildTreeSyncAddLeaf => "mls-crypto-test-terminal-commit-build-tree-sync-add-leaf" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorTreeSyncAddLeaf => "mls-crypto-closure-self-update-create-create-commit-error-tree-sync-add-leaf" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorTreeSyncAddLeaf => "mls-crypto-closure-removal-create-create-commit-error-tree-sync-add-leaf" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorTreeSyncAddLeaf => "mls-crypto-member-removal-create-create-commit-error-tree-sync-add-leaf" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorTreeSyncAddLeaf => "mls-crypto-member-self-update-create-create-commit-error-tree-sync-add-leaf" => OpenmlsLibrary,
});

failure_sites!(EnvelopeShapeFailureSite, EnvelopeShapeError, {
    EnvelopeShapeError::EmptyScopeId => "empty-scope-id",
    EnvelopeShapeError::EmptyStreamId => "empty-stream-id",
    EnvelopeShapeError::EmptyFileId => "empty-file-id",
    EnvelopeShapeError::EmptyRevisionId => "empty-revision-id",
    EnvelopeShapeError::ScopeIdTooLong => "scope-id-too-long",
    EnvelopeShapeError::StreamIdTooLong => "stream-id-too-long",
    EnvelopeShapeError::InvalidScopeId => "invalid-scope-id",
    EnvelopeShapeError::InvalidStreamId => "invalid-stream-id",
    EnvelopeShapeError::InvalidEpoch => "invalid-epoch",
    EnvelopeShapeError::InvalidSequence => "invalid-sequence",
    EnvelopeShapeError::EmptyProtectedBody => "empty-protected-body",
    EnvelopeShapeError::ProtectedBodyTooLong => "protected-body-too-long",
    EnvelopeShapeError::EmptyPublicData => "empty-public-data",
    EnvelopeShapeError::PublicDataTooLong => "public-data-too-long",
}, {
    CryptoClosureSpaceIdValidate => "mls-crypto-closure-space-id-validate" => OpenmlsLibrary,
    CryptoClosureScopeIdValidate => "mls-crypto-closure-scope-id-validate" => OpenmlsLibrary,
    CryptoDocumentEpochScopeValidate => "mls-crypto-document-epoch-scope-validate" => OpenmlsLibrary,
    CryptoPersistScopeValidate => "mls-crypto-persist-scope-validate" => GroupStateCoordinates,
});

failure_sites!(JsonFailureSite, serde_json::error::Category, {
    serde_json::error::Category::Io => "io",
    serde_json::error::Category::Syntax => "syntax",
    serde_json::error::Category::Data => "data",
    serde_json::error::Category::Eof => "eof",
}, {
    CryptoClosureMarkerJsonEncode => "mls-crypto-closure-marker-json-encode" => OpenmlsLibrary,
    CryptoClosureMarkerJsonDecode => "mls-crypto-closure-marker-json-decode" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsLeafNodeValidationFailure {
    UnsupportedExtensions,
    UnsupportedProposals,
    UnsupportedCredentials,
    CredentialNotInCapabilities,
    ExtensionsNotInCapabilities,
    CiphersuiteNotInCapabilities,
    SignatureKeyAlreadyInUse,
    EncryptionKeyAlreadyInUse,
    InvalidLeafNodeSource,
    LeafNodeCredentialNotSupportedByMember,
    MemberCredentialNotSupportedByLeafNode,
}

failure_sites!(OpenMlsLeafNodeValidationFailureSite, OpenMlsLeafNodeValidationFailure, {
    OpenMlsLeafNodeValidationFailure::UnsupportedExtensions => "unsupported-extensions",
    OpenMlsLeafNodeValidationFailure::UnsupportedProposals => "unsupported-proposals",
    OpenMlsLeafNodeValidationFailure::UnsupportedCredentials => "unsupported-credentials",
    OpenMlsLeafNodeValidationFailure::CredentialNotInCapabilities => "credential-not-in-capabilities",
    OpenMlsLeafNodeValidationFailure::ExtensionsNotInCapabilities => "extensions-not-in-capabilities",
    OpenMlsLeafNodeValidationFailure::CiphersuiteNotInCapabilities => "ciphersuite-not-in-capabilities",
    OpenMlsLeafNodeValidationFailure::SignatureKeyAlreadyInUse => "signature-key-already-in-use",
    OpenMlsLeafNodeValidationFailure::EncryptionKeyAlreadyInUse => "encryption-key-already-in-use",
    OpenMlsLeafNodeValidationFailure::InvalidLeafNodeSource => "invalid-leaf-node-source",
    OpenMlsLeafNodeValidationFailure::LeafNodeCredentialNotSupportedByMember => "leaf-node-credential-not-supported-by-member",
    OpenMlsLeafNodeValidationFailure::MemberCredentialNotSupportedByLeafNode => "member-credential-not-supported-by-leaf-node",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationErrorLeafNodeValidation => "mls-crypto-initial-group-self-update-create-commit-error-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoInitialGroupSelfUpdateCreateCommitErrorLeafNodeValidation => "mls-crypto-initial-group-self-update-create-commit-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation => "mls-crypto-add-member-commit-create-create-commit-error-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorLeafNodeValidation => "mls-crypto-add-member-commit-create-create-commit-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePublicGroupErrorLeafNodeValidation => "mls-crypto-welcome-group-create-public-group-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoWelcomeGroupCreateLeafNodeValidation => "mls-crypto-welcome-group-create-leaf-node-validation" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitProposalValidationErrorLeafNodeValidation => "mls-crypto-received-commit-process-invalid-commit-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitLeafNodeValidation => "mls-crypto-received-commit-process-invalid-commit-leaf-node-validation" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadProposalValidationErrorLeafNodeValidation => "mls-crypto-test-terminal-commit-psk-load-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadLeafNodeValidation => "mls-crypto-test-terminal-commit-psk-load-leaf-node-validation" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildProposalValidationErrorLeafNodeValidation => "mls-crypto-test-terminal-commit-build-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildLeafNodeValidation => "mls-crypto-test-terminal-commit-build-leaf-node-validation" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation => "mls-crypto-closure-self-update-create-create-commit-error-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorLeafNodeValidation => "mls-crypto-closure-self-update-create-create-commit-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation => "mls-crypto-closure-removal-create-create-commit-error-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorLeafNodeValidation => "mls-crypto-closure-removal-create-create-commit-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation => "mls-crypto-member-removal-create-create-commit-error-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorLeafNodeValidation => "mls-crypto-member-removal-create-create-commit-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationErrorLeafNodeValidation => "mls-crypto-member-self-update-create-create-commit-error-proposal-validation-error-leaf-node-validation" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorLeafNodeValidation => "mls-crypto-member-self-update-create-create-commit-error-leaf-node-validation" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsPublicTreeFailure {
    LibraryError,
    PublicKeyMismatch,
    DuplicateKeyPackage,
    MissingKeyPackage,
    MalformedTree,
    InvalidParentHash,
    IdentityMismatch,
}

failure_sites!(OpenMlsPublicTreeFailureSite, OpenMlsPublicTreeFailure, {
    OpenMlsPublicTreeFailure::LibraryError => "library-error",
    OpenMlsPublicTreeFailure::PublicKeyMismatch => "public-key-mismatch",
    OpenMlsPublicTreeFailure::DuplicateKeyPackage => "duplicate-key-package",
    OpenMlsPublicTreeFailure::MissingKeyPackage => "missing-key-package",
    OpenMlsPublicTreeFailure::MalformedTree => "malformed-tree",
    OpenMlsPublicTreeFailure::InvalidParentHash => "invalid-parent-hash",
    OpenMlsPublicTreeFailure::IdentityMismatch => "identity-mismatch",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorPublicTreeError => "mls-crypto-initial-group-self-update-create-commit-error-public-tree-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorPublicTreeError => "mls-crypto-add-member-commit-create-create-commit-error-public-tree-error" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePublicTreeError => "mls-crypto-welcome-group-create-public-tree-error" => OpenmlsLibrary,
    CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorPublicTreeError => "mls-crypto-welcome-group-create-public-group-error-tree-sync-error-public-tree-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadPublicTreeError => "mls-crypto-test-terminal-commit-psk-load-public-tree-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildPublicTreeError => "mls-crypto-test-terminal-commit-build-public-tree-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorPublicTreeError => "mls-crypto-closure-self-update-create-create-commit-error-public-tree-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorPublicTreeError => "mls-crypto-closure-removal-create-create-commit-error-public-tree-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorPublicTreeError => "mls-crypto-member-removal-create-create-commit-error-public-tree-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorPublicTreeError => "mls-crypto-member-self-update-create-create-commit-error-public-tree-error" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsProposalValidationFailure {
    LibraryError,
    UnknownMember,
    DuplicateSignatureKey,
    DuplicateEncryptionKey,
    DuplicateInitKey,
    InitEncryptionKeyCollision,
    DuplicateMemberRemoval,
    UnknownMemberRemoval,
    UpdateFromNonMember,
    CommitterIncludedOwnUpdate,
    InsufficientCapabilities,
    InvalidAddProposalCiphersuiteOrVersion,
    UnsupportedProposalType,
    ExternalInitProposalInRegularCommit,
}

failure_sites!(OpenMlsProposalValidationFailureSite, OpenMlsProposalValidationFailure, {
    OpenMlsProposalValidationFailure::LibraryError => "library-error",
    OpenMlsProposalValidationFailure::UnknownMember => "unknown-member",
    OpenMlsProposalValidationFailure::DuplicateSignatureKey => "duplicate-signature-key",
    OpenMlsProposalValidationFailure::DuplicateEncryptionKey => "duplicate-encryption-key",
    OpenMlsProposalValidationFailure::DuplicateInitKey => "duplicate-init-key",
    OpenMlsProposalValidationFailure::InitEncryptionKeyCollision => "init-encryption-key-collision",
    OpenMlsProposalValidationFailure::DuplicateMemberRemoval => "duplicate-member-removal",
    OpenMlsProposalValidationFailure::UnknownMemberRemoval => "unknown-member-removal",
    OpenMlsProposalValidationFailure::UpdateFromNonMember => "update-from-non-member",
    OpenMlsProposalValidationFailure::CommitterIncludedOwnUpdate => "committer-included-own-update",
    OpenMlsProposalValidationFailure::InsufficientCapabilities => "insufficient-capabilities",
    OpenMlsProposalValidationFailure::InvalidAddProposalCiphersuiteOrVersion => "invalid-add-proposal-ciphersuite-or-version",
    OpenMlsProposalValidationFailure::UnsupportedProposalType => "unsupported-proposal-type",
    OpenMlsProposalValidationFailure::ExternalInitProposalInRegularCommit => "external-init-proposal-in-regular-commit",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitErrorProposalValidationError => "mls-crypto-initial-group-self-update-create-commit-error-proposal-validation-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitErrorProposalValidationError => "mls-crypto-add-member-commit-create-create-commit-error-proposal-validation-error" => OpenmlsLibrary,
    CryptoReceivedCommitProcessInvalidCommitProposalValidationError => "mls-crypto-received-commit-process-invalid-commit-proposal-validation-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoadProposalValidationError => "mls-crypto-test-terminal-commit-psk-load-proposal-validation-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuildProposalValidationError => "mls-crypto-test-terminal-commit-build-proposal-validation-error" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitErrorProposalValidationError => "mls-crypto-closure-self-update-create-create-commit-error-proposal-validation-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitErrorProposalValidationError => "mls-crypto-closure-removal-create-create-commit-error-proposal-validation-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitErrorProposalValidationError => "mls-crypto-member-removal-create-create-commit-error-proposal-validation-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitErrorProposalValidationError => "mls-crypto-member-self-update-create-create-commit-error-proposal-validation-error" => OpenmlsLibrary,
});

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenMlsCreateCommitFailure {
    LibraryError,
    OwnKeyNotFound,
    InvalidSignerCiphersuite,
    ExternalCommitWithNewSigner,
    ExternalCommitCredentialMismatch,
    CannotRemoveSelf,
    MissingProposal,
    WrongProposalSenderType,
    MissingCredential,
    InvalidLeafNodeParameters,
}

failure_sites!(OpenMlsCreateCommitFailureSite, OpenMlsCreateCommitFailure, {
    OpenMlsCreateCommitFailure::LibraryError => "library-error",
    OpenMlsCreateCommitFailure::OwnKeyNotFound => "own-key-not-found",
    OpenMlsCreateCommitFailure::InvalidSignerCiphersuite => "invalid-signer-ciphersuite",
    OpenMlsCreateCommitFailure::ExternalCommitWithNewSigner => "external-commit-with-new-signer",
    OpenMlsCreateCommitFailure::ExternalCommitCredentialMismatch => "external-commit-credential-mismatch",
    OpenMlsCreateCommitFailure::CannotRemoveSelf => "cannot-remove-self",
    OpenMlsCreateCommitFailure::MissingProposal => "missing-proposal",
    OpenMlsCreateCommitFailure::WrongProposalSenderType => "wrong-proposal-sender-type",
    OpenMlsCreateCommitFailure::MissingCredential => "missing-credential",
    OpenMlsCreateCommitFailure::InvalidLeafNodeParameters => "invalid-leaf-node-parameters",
}, {
    CryptoInitialGroupSelfUpdateCreateCommitError => "mls-crypto-initial-group-self-update-create-commit-error" => OpenmlsLibrary,
    CryptoAddMemberCommitCreateCreateCommitError => "mls-crypto-add-member-commit-create-create-commit-error" => OpenmlsLibrary,
    CryptoTestTerminalCommitPskLoad => "mls-crypto-test-terminal-commit-psk-load" => OpenmlsLibrary,
    CryptoTestTerminalCommitBuild => "mls-crypto-test-terminal-commit-build" => OpenmlsLibrary,
    CryptoClosureSelfUpdateCreateCreateCommitError => "mls-crypto-closure-self-update-create-create-commit-error" => OpenmlsLibrary,
    CryptoClosureRemovalCreateCreateCommitError => "mls-crypto-closure-removal-create-create-commit-error" => OpenmlsLibrary,
    CryptoMemberRemovalCreateCreateCommitError => "mls-crypto-member-removal-create-create-commit-error" => OpenmlsLibrary,
    CryptoMemberSelfUpdateCreateCreateCommitError => "mls-crypto-member-self-update-create-create-commit-error" => OpenmlsLibrary,
});

impl OpenMlsApplicationRejectionCode {
    pub fn public_projection(self) -> Self {
        match self {
            Self::TlsCodec(site, _) => site.public_projection(),
            Self::Lifetime(site, _) => site.public_projection(),
            Self::MemoryStorage(site, _) => site.public_projection(),
            Self::MlsGroupState(site, _) => site.public_projection(),
            Self::Crypto(site, _) => site.public_projection(),
            Self::Signature(site, _) => site.public_projection(),
            Self::Psk(site, _) => site.public_projection(),
            Self::InvalidExtension(site, _) => site.public_projection(),
            Self::ExternalCommitValidation(site, _) => site.public_projection(),
            Self::GroupContextExtensionsProposalValidation(site, _) => site.public_projection(),
            Self::TreeSyncAddLeaf(site, _) => site.public_projection(),
            Self::EnvelopeShape(site, _) => site.public_projection(),
            Self::Json(site, _) => site.public_projection(),
            Self::LeafNodeValidation(site, _) => site.public_projection(),
            Self::PublicTree(site, _) => site.public_projection(),
            Self::ProposalValidation(site, _) => site.public_projection(),
            Self::CreateCommit(site, _) => site.public_projection(),
Self::EmptyMessage | Self::GroupStateLoad | Self::OpenmlsLibrary | Self::SenderNotMember | Self::CredentialTypeInvalid | Self::AuthenticatedSenderMissing | Self::CredentialLeafKeyMismatch | Self::ContentNotApplication | Self::EmptyApplication | Self::OwnLeafChanged | Self::ExporterSecret | Self::GroupStatePersist | Self::GroupStateCoordinates | Self::MessageTruncated | Self::MessageTrailingData | Self::MessageDecoding | Self::ProtocolMessageConversion | Self::AuthenticatedCredentialUnsupported | Self::AuthenticatedCredentialInvalid | Self::ValidationWrongGroup | Self::ValidationWrongEpoch | Self::ValidationUnknownMember | Self::DecryptGenerationUnavailable | Self::DecryptGenerationTooDistantPast | Self::DecryptGenerationTooDistantFuture | Self::DecryptAuthentication | Self::DecryptWireFormat | Self::DecryptMalformedContent | Self::DecryptSecretTree | Self::ValidationSignature | Self::DecryptOwnMessage | Self::DecryptPastEpochUnavailable | Self::ValidationWireFormat | Self::ValidationUnencryptedApplication | Self::ValidationNonMemberApplication | Self::ValidationOther | Self::WireFormatPolicy | Self::GroupState | Self::ProviderStorage | Self::InvalidCommit | Self::UnauthorizedExternalApplication | Self::UnauthorizedExternalCommit | Self::UnsupportedProposal => self,
Self::CryptoInitialGroupCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoInitialGroupCreateNoMatchingKeyPackage => Self::OpenmlsLibrary,
Self::CryptoInitialGroupCreateUnsupportedProposalType => Self::OpenmlsLibrary,
Self::CryptoInitialGroupCreateUnsupportedExtensionType => Self::OpenmlsLibrary,
Self::CryptoInitialGroupCreateGroupAlreadyExists => Self::OpenmlsLibrary,
Self::CryptoInitialGroupCreateUnsupportedCiphersuite => Self::OpenmlsLibrary,
Self::CryptoInitialGroupSelfUpdateLibraryError => Self::OpenmlsLibrary,
Self::CryptoInitialGroupSelfUpdateCommitBuilderStageErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoInitialPendingCommitMergeMergeCommitErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoInitialExporterSecretLibraryError => Self::OpenmlsLibrary,
Self::CryptoInitialExporterSecretKeyLengthTooLong => Self::OpenmlsLibrary,
Self::CryptoApplicationMessageCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoApplicationMessageEncodeUnableToDecode => Self::OpenmlsLibrary,
Self::CryptoApplicationMessageEncodeUnableToEncode => Self::OpenmlsLibrary,
Self::CryptoAddMemberCommitCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoAddMemberCommitCreateEmptyInputAddMembers => Self::OpenmlsLibrary,
Self::CryptoAddMemberCommitCreateEmptyInputRemoveMembers => Self::OpenmlsLibrary,
Self::CryptoAddMemberCommitCreateCommitBuilderStageErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoAddMemberPendingCommitMergeMergeCommitErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateGroupSecretsDecryptionFailed => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateGroupSecretsMalformed => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePrivateInitKeyNotFound => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateCiphersuiteMismatch => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateUnsupportedCiphersuite => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateKeyScheduleLibraryError => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateKeyScheduleInvalidStateInit => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateKeyScheduleInvalidStateContext => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateGroupInfoDecryptionFailed => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateGroupInfoMalformed => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateJoinerSecretNotFound => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateMissingRatchetTree => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateConfirmationTagMismatch => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateInvalidGroupInfoSignature => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateUnsupportedMlsVersion => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateUnsupportedCapability => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateUnknownSender => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateNotAWelcomeMessage => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateMalformedWelcomeMessage => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateUnableToDecrypt => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateUnsupportedExtensions => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateNoMatchingEncryptionKey => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateNoMatchingKeyPackage => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorUnsupportedCiphersuite => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorMissingNodes => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorTrailingBlankNodes => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorInvalidNodeSignature => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeSyncErrorRatchetTreeErrorWrongNodeType => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorUnknownSender => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorInvalidGroupInfoSignature => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorTreeHashMismatch => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorUnsupportedMlsVersion => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorUnmergedLeafNotADescendant => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorIntermediateNodeMissingUnmergedLeaf => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorDuplicateEncryptionKey => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreatePublicGroupErrorDuplicateSignatureKey => Self::OpenmlsLibrary,
Self::CryptoWelcomeGroupCreateGroupAlreadyExists => Self::OpenmlsLibrary,
Self::CryptoWelcomeKeyPackageHashLibraryOpaque => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProtocolConvertWrongWireFormat => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessLibraryError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessIncompatibleWireFormat => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorWrongGroupId => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorWrongEpoch => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorNotACommit => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorNotAnExternalAddProposal => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorNoPath => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnencryptedApplicationMessage => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnknownMember => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorMissingMembershipTag => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorInvalidMembershipTag => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorMissingConfirmationTag => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorWrongWireFormat => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorInvalidSignature => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorNonMemberApplicationMessage => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptLibraryError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptGenerationOutOfBound => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptAeadError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptWrongWireFormat => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptMalformedContent => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorTooDistantInThePast => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorTooDistantInTheFuture => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorIndexOutOfBounds => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorSecretReuseError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorRatchetTypeError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorRatchetTooLong => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnableToDecryptSecretTreeErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorNoPastEpochData => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUnauthorizedExternalSender => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorNoExternalSendersExtension => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorMissingLifetime => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorUnsupportedExtension => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidSignature => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidLeafNodeSignature => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidLeafNodeSourceType => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInitKeyEqualsEncryptionKey => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorInvalidProtocolVersion => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorKeyPackageVerifyErrorExtensionTypeNotValidInKeyPackage => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorUpdatePathErrorInvalidType => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorInvalidLeafNodeSignature => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorInvalidLeafNodeSourceType => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorInvalidSenderType => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorCommitterIncludedOwnUpdate => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessValidationErrorInvalidAddProposalCiphersuite => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitLibraryError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitEpochMismatch => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitOwnCommit => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitOwnCommitMismatch => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitWrongPlaintextContentType => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitPathLeafNodeVerificationFailure => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitRequiredPathNotFound => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitConfirmationTagMissing => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitConfirmationTagMismatch => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitAttemptedSelfRemoval => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitMissingProposal => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitOwnKeyNotFound => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitInconsistentSenderIndex => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitSenderTypeExternal => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitSenderTypeNewMemberProposal => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitTooManyNewMembers => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorPathLengthMismatch => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorPathMismatch => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorParentHashMismatch => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingParentHash => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorUnableToDecrypt => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingSender => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorTreeFull => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorInconsistentSenderIndex => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingOwnLeaf => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitUpdatePathErrorMissingCiphertext => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitMissingDecryptionKey => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitVerifiedUpdatePathErrorInvalidType => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessInvalidCommitDuplicatePskId => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessUnauthorizedExternalApplicationMessage => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessUnauthorizedExternalCommitMessage => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitProcessUnsupportedProposalType => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitPanicPanicPayload => Self::OpenmlsLibrary,
Self::CryptoReceivedCommitMergeLibraryError => Self::OpenmlsLibrary,
Self::CryptoTestTerminalCommitStageLibraryError => Self::OpenmlsLibrary,
Self::CryptoMembershipPendingCommitMergeMergeCommitErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoClosureSelfUpdateCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoClosureSelfUpdateCreateCommitBuilderStageErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoClosureRemovalCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoClosureRemovalCreateEmptyInputAddMembers => Self::OpenmlsLibrary,
Self::CryptoClosureRemovalCreateEmptyInputRemoveMembers => Self::OpenmlsLibrary,
Self::CryptoClosureRemovalCreateCommitBuilderStageErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoClosureRemovalCreateUnknownMember => Self::OpenmlsLibrary,
Self::CryptoMemberRemovalCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoMemberRemovalCreateEmptyInputAddMembers => Self::OpenmlsLibrary,
Self::CryptoMemberRemovalCreateEmptyInputRemoveMembers => Self::OpenmlsLibrary,
Self::CryptoMemberRemovalCreateCommitBuilderStageErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoMemberRemovalCreateUnknownMember => Self::OpenmlsLibrary,
Self::CryptoMemberSelfUpdateCreateLibraryError => Self::OpenmlsLibrary,
Self::CryptoMemberSelfUpdateCreateCommitBuilderStageErrorLibraryError => Self::OpenmlsLibrary,
Self::CryptoKeyPackageGenerateLibraryError => Self::OpenmlsLibrary,
Self::CryptoKeyPackageGenerateCiphersuiteSignatureSchemeMismatch => Self::OpenmlsLibrary,
Self::CryptoKeyPackageGenerateUnsupportedCiphersuite => Self::OpenmlsLibrary,
Self::CryptoKeyPackageGenerateStorageError => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyLibraryError => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyMissingLifetime => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyUnsupportedExtension => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyInvalidSignature => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyInvalidLeafNodeSignature => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyInvalidLeafNodeSourceType => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyInitKeyEqualsEncryptionKey => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyInvalidProtocolVersion => Self::OpenmlsLibrary,
Self::CryptoKeyPackageVerifyExtensionTypeNotValidInKeyPackage => Self::OpenmlsLibrary,
Self::CryptoStreamExporterSecretLibraryError => Self::ExporterSecret,
Self::CryptoStreamExporterSecretKeyLengthTooLong => Self::ExporterSecret,
Self::CryptoDocumentEpochExporterSecretLibraryError => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochExporterSecretKeyLengthTooLong => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveInvalidCoordinates => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveInvalidBody => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveInvalidBodyUtf8InvalidSequence => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveInvalidBodyUtf8IncompleteSequence => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveKeyDerivationFailed => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveEncryptionFailed => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveAuthenticationFailed => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveNonceMismatch => Self::OpenmlsLibrary,
Self::CryptoDocumentEpochKeyDeriveMalformedPadding => Self::OpenmlsLibrary,
Self::CryptoPersistedStorageU64ReadNotFound => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadPermissionDenied => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadConnectionRefused => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadConnectionReset => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadHostUnreachable => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadNetworkUnreachable => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadConnectionAborted => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadNotConnected => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadAddrInUse => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadAddrNotAvailable => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadNetworkDown => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadBrokenPipe => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadAlreadyExists => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadWouldBlock => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadNotADirectory => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadIsADirectory => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadDirectoryNotEmpty => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadReadOnlyFilesystem => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadStaleNetworkFileHandle => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadInvalidInput => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadInvalidData => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadTimedOut => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadWriteZero => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadStorageFull => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadNotSeekable => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadQuotaExceeded => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadFileTooLarge => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadResourceBusy => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadExecutableFileBusy => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadDeadlock => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadCrossesDevices => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadTooManyLinks => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadInvalidFilename => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadArgumentListTooLong => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadInterrupted => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadUnsupported => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadUnexpectedEof => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadOutOfMemory => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadOther => Self::GroupStateLoad,
Self::CryptoPersistedStorageU64ReadNonExhaustiveUnknown => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadNotFound => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadPermissionDenied => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadConnectionRefused => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadConnectionReset => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadHostUnreachable => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadNetworkUnreachable => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadConnectionAborted => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadNotConnected => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadAddrInUse => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadAddrNotAvailable => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadNetworkDown => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadBrokenPipe => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadAlreadyExists => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadWouldBlock => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadNotADirectory => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadIsADirectory => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadDirectoryNotEmpty => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadReadOnlyFilesystem => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadStaleNetworkFileHandle => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadInvalidInput => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadInvalidData => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadTimedOut => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadWriteZero => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadStorageFull => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadNotSeekable => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadQuotaExceeded => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadFileTooLarge => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadResourceBusy => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadExecutableFileBusy => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadDeadlock => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadCrossesDevices => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadTooManyLinks => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadInvalidFilename => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadArgumentListTooLong => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadInterrupted => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadUnsupported => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadUnexpectedEof => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadOutOfMemory => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadOther => Self::GroupStateLoad,
Self::CryptoPersistedStorageValueReadNonExhaustiveUnknown => Self::GroupStateLoad,
Self::CredentialCertificateUtf8Invalid => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateUtf8Incomplete => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateMalformedEncoding => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateAuthorityGenerationRejected => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateFieldInconsistency => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateEmptyField => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateDeviceSignatureVerificationInvalidEncoding => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateDeviceSignatureVerificationInvalidSignature => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateDeviceSignatureVerificationPublicKeyLengthInvalid => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateDeviceSignatureVerificationPublicKeyPointInvalid => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateDeviceSignatureVerificationSignatureLengthInvalid => Self::AuthenticatedCredentialInvalid,
Self::CredentialCertificateDeviceSignatureVerificationSignatureVerificationFailed => Self::AuthenticatedCredentialInvalid,
}
    }
}

impl std::fmt::Debug for OpenMlsApplicationRejectionCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.as_str(), formatter)
    }
}
