use crate::RuntimeStoreAccessError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityFailureCode {
    AccountBindingMismatch,
    AccountBindingRequired,
    AccountMismatch,
    AuthorityEventConflict,
    DeliveredInviteStoreInvalid,
    DeliveredInviteStoreUnavailable,
    DeviceAdmissionAccountMismatch,
    DeviceAdmissionDenied,
    DeviceAdmissionDeviceMismatch,
    DeviceAdmissionExpired,
    DeviceAdmissionRequired,
    DeviceAdmissionRevoked,
    DeviceAdmissionSpaceMismatch,
    DeviceAuthorityRequired,
    DeviceMismatch,
    GrantMissing,
    IdentityAssertionInvalid,
    IdentityAssertionRequired,
    InvalidFileAuthority,
    InvalidSyncAuthority,
    InvalidVaultAuthority,
    ProvisionedWrapProviderMismatch,
    ProvisionedWrapPortabilityMismatch,
    ProvisionedWrapVaultMismatch,
    ProvisionedWrapAccountMismatch,
    ProvisionedWrapMetadataInvalid,
    ProvisionedWrapDeviceMismatch,
    WrapBindingProviderMismatch,
    WrapBindingPortabilityMismatch,
    WrapBindingMetadataInvalid,
    WrapBindingVaultMismatch,
    BootstrapWrapMetadataVaultMismatch,
    BootstrapWrapManifestVaultMismatch,
    BootstrapWrapAccountMismatch,
    BootstrapWrapMetadataAccountMismatch,
    BootstrapWrapDeviceMismatch,
    BootstrapWrapLineageMismatch,
    BootstrapWrapManifestEntryMissing,
    BootstrapWrapMetadataInvalid,
    RecoveryBootstrapWrapProviderMismatch,
    RecoveryBootstrapWrapPortabilityMismatch,
    RecoveryBootstrapWrapMetadataVaultMismatch,
    RecoveryBootstrapWrapManifestVaultMismatch,
    RecoveryBootstrapWrapAccountMismatch,
    RecoveryBootstrapWrapMetadataAccountMismatch,
    RecoveryBootstrapWrapLineageMismatch,
    RecoveryBootstrapWrapManifestEntryMissing,
    RecoveryBootstrapWrapMetadataInvalid,
    DeviceBootstrapVaultMismatch,
    DeviceBootstrapDeviceMismatch,
    DeviceBootstrapWrapMissing,
    MainStoreBootstrapMetadataVaultMismatch,
    MainStoreBootstrapAccountVaultMismatch,
    MainStoreBootstrapDeviceVaultMismatch,
    MainStoreBootstrapStateVaultMismatch,
    MainStoreBootstrapAccountMismatch,
    MainStoreBootstrapDeviceMismatch,
    MainStoreBootstrapGenerationMismatch,
    MainStoreBootstrapLineageMismatch,
    TransferredMainStoreBootstrapMetadataVaultMismatch,
    TransferredMainStoreBootstrapAccountVaultMismatch,
    TransferredMainStoreBootstrapDeviceVaultMismatch,
    TransferredMainStoreBootstrapStateVaultMismatch,
    TransferredMainStoreBootstrapAccountMismatch,
    TransferredMainStoreBootstrapLineageMismatch,
    RecoveryGenerationManifestMissing,
    RecoveryBindingLineageMissing,
    UnlockPendingManifestRequiresCheckpoint,
    UnlockManifestRevoked,
    UnlockManifestWrapsMissing,
    UnlockRootLineageMismatch,
    UnlockMainStoreMetadataMissing,
    UnlockMainStoreAccountBindingMissing,
    UnlockMainStoreDeviceBindingMissing,
    UnlockMainStoreManifestStateMissing,
    RecoverySnapshotAccountMismatch,
    RecoverySnapshotVaultMismatch,
    RecoverySnapshotDeviceMismatch,
    RecoverySnapshotManifestMissing,
    PhraseVerificationManifestMissing,
    PhraseVerificationManifestRevoked,
    PhraseVerificationRootLineageMismatch,
    FreshRecoveryAccountMismatch,
    FreshRecoveryDeviceMismatch,
    RecoveredGenerationRefused(facets_crypto::RecoveredAuthorityGenerationRefusal),
    VerifiedPhraseRecoveryAuthority(crate::RuntimeDiagnosticErrorClass),
    RecoveryPersistenceManifestMissing,
    RecoveryPersistenceVaultMismatch,
    RecoveryTransferManifestStateMissing,
    ProvisionedVaultMismatch,
    ProvisionedVaultMetadataInvalid,
    ProvisionedVaultRootLineageMismatch,
    GrantPersistenceDeviceBindingMissing,
    GrantRevocationDeviceBindingMissing,
    StoredGrantSpaceMissing,
    GrantMutationAccountBindingMissing,
    GrantMutationAccountMismatch,
    RecoveryBindingSerializationIo,
    RecoveryBindingSerializationSyntax,
    RecoveryBindingSerializationData,
    RecoveryBindingSerializationEof,
    RecoveryBindingPublicKeyBase64(crate::Base64Failure),
    InviteAlreadyPreAdmitted,
    InviteCapsuleOpenFailed,
    InviteConsumed,
    InviteDenied,
    InviteEmailMismatch,
    InviteExpired,
    InviteInvalid,
    InviteOriginConflict,
    InviteRecipientMismatch,
    InviteRequired,
    InviteRevoked,
    InviteSuperseded,
    InviterIdentityAssertionStoreUnavailable,
    MainStoreMissing,
    OnboardingCompleteRequired,
    OpenmlsAddMemberFailed,
    OpenmlsMembershipObservationFailed,
    OwnerAuthorityRequired,
    PlatformUnlockRequired,
    FreshProofRequired,
    PortableRecoveryRequired,
    ProviderUnavailable,
    RecoveryPhraseConfirmationRequired,
    RecoveryPhraseMismatch,
    RecoveryPhraseUnavailable,
    RecoveryWrapBindingInvalid,
    RecoveryWrapBindingMismatch,
    ReplacementUnlockKeyUnavailable,
    SchemaMigrationHistoryInvalid,
    SchemaMigrationManifestInvalid,
    SchemaMigrationVersionTooNew,
    SchemaRebaselineRequired,
    SpaceCapabilityMismatch,
    SpaceCapabilityRequired,
    SpaceDisplayNameRequired,
    SpacePublishDenied,
    VaultBootstrapProvisionStagePoisoned,
    VaultBootstrapProvisionCommitPoisoned,
    VaultBootstrapRecoveryGenerationReadPoisoned,
    VaultBootstrapUnlockManifestReadPoisoned,
    VaultBootstrapUnlockGenerationCommitPoisoned,
    VaultBootstrapUnlockPendingDiscardPoisoned,
    VaultBootstrapBackgroundWrapPoisoned,
    BackgroundOpenKeyringUnavailable,
    VaultBootstrapRecoverySnapshotReadPoisoned,
    VaultBootstrapPhraseVerificationReadPoisoned,
    VaultBootstrapFreshRecoveryGenerationReadPoisoned,
    VaultBootstrapFreshRecoveryCommitPoisoned,
    DeviceRetired(facets_store::DeviceRetirementReason),
    StoreUnavailable,
    SyncAuthorityRequired,
    SyncEpochMismatch,
    SyncHistoryReplaced,
    SyncKeyingRequired,
    SystemTimeUnavailable,
    TrustPinQuarantined,
    TrustPinStoreInvalid,
    TrustPinStoreUnavailable,
    VaultBackupRequired,
    HostLocalRoot(crate::runtime_foundation::local_authority_contracts::HostLocalRootReason),
    IdentityAssertionPublication(crate::IdentityPublicationFailureProjection),
    StoreGate(facets_store::SyncGateReason),
    StoreAccess(Box<RuntimeStoreAccessError>),
}

impl SecurityFailureCode {
    pub fn as_str(&self) -> &'static str {
        self.security_failure_code_public_class().as_str()
    }

    pub fn security_failure_code_public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        if matches!(
            self,
            Self::WrapBindingMetadataInvalid
                | Self::WrapBindingVaultMismatch
                | Self::BootstrapWrapMetadataVaultMismatch
                | Self::BootstrapWrapManifestVaultMismatch
                | Self::BootstrapWrapAccountMismatch
                | Self::BootstrapWrapMetadataAccountMismatch
                | Self::BootstrapWrapDeviceMismatch
                | Self::BootstrapWrapLineageMismatch
                | Self::BootstrapWrapManifestEntryMissing
                | Self::BootstrapWrapMetadataInvalid
                | Self::RecoveryBootstrapWrapProviderMismatch
                | Self::RecoveryBootstrapWrapPortabilityMismatch
                | Self::RecoveryBootstrapWrapMetadataVaultMismatch
                | Self::RecoveryBootstrapWrapManifestVaultMismatch
                | Self::RecoveryBootstrapWrapAccountMismatch
                | Self::RecoveryBootstrapWrapMetadataAccountMismatch
                | Self::RecoveryBootstrapWrapLineageMismatch
                | Self::RecoveryBootstrapWrapManifestEntryMissing
                | Self::RecoveryBootstrapWrapMetadataInvalid
                | Self::DeviceBootstrapVaultMismatch
                | Self::DeviceBootstrapDeviceMismatch
                | Self::DeviceBootstrapWrapMissing
                | Self::MainStoreBootstrapMetadataVaultMismatch
                | Self::MainStoreBootstrapAccountVaultMismatch
                | Self::MainStoreBootstrapDeviceVaultMismatch
                | Self::MainStoreBootstrapStateVaultMismatch
                | Self::MainStoreBootstrapAccountMismatch
                | Self::MainStoreBootstrapDeviceMismatch
                | Self::MainStoreBootstrapGenerationMismatch
                | Self::MainStoreBootstrapLineageMismatch
                | Self::TransferredMainStoreBootstrapMetadataVaultMismatch
                | Self::TransferredMainStoreBootstrapAccountVaultMismatch
                | Self::TransferredMainStoreBootstrapDeviceVaultMismatch
                | Self::TransferredMainStoreBootstrapStateVaultMismatch
                | Self::TransferredMainStoreBootstrapAccountMismatch
                | Self::TransferredMainStoreBootstrapLineageMismatch
                | Self::RecoveryGenerationManifestMissing
                | Self::RecoveryBindingLineageMissing
                | Self::UnlockPendingManifestRequiresCheckpoint
                | Self::UnlockManifestRevoked
                | Self::UnlockManifestWrapsMissing
                | Self::UnlockRootLineageMismatch
                | Self::UnlockMainStoreMetadataMissing
                | Self::UnlockMainStoreAccountBindingMissing
                | Self::UnlockMainStoreDeviceBindingMissing
                | Self::UnlockMainStoreManifestStateMissing
                | Self::RecoverySnapshotAccountMismatch
                | Self::RecoverySnapshotVaultMismatch
                | Self::RecoverySnapshotDeviceMismatch
                | Self::RecoverySnapshotManifestMissing
                | Self::PhraseVerificationManifestMissing
                | Self::PhraseVerificationManifestRevoked
                | Self::PhraseVerificationRootLineageMismatch
                | Self::FreshRecoveryAccountMismatch
                | Self::FreshRecoveryDeviceMismatch
                | Self::RecoveredGenerationRefused(_)
                | Self::VerifiedPhraseRecoveryAuthority(_)
                | Self::RecoveryPersistenceManifestMissing
                | Self::RecoveryPersistenceVaultMismatch
                | Self::RecoveryTransferManifestStateMissing
                | Self::ProvisionedVaultMismatch
                | Self::GrantPersistenceDeviceBindingMissing
                | Self::GrantRevocationDeviceBindingMissing
                | Self::StoredGrantSpaceMissing
                | Self::GrantMutationAccountBindingMissing
                | Self::GrantMutationAccountMismatch
                | Self::RecoveryBindingPublicKeyBase64(_)
        ) {
            crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY
        } else if matches!(
            self,
            Self::ProvisionedWrapProviderMismatch
                | Self::ProvisionedWrapPortabilityMismatch
                | Self::ProvisionedWrapVaultMismatch
                | Self::ProvisionedWrapAccountMismatch
                | Self::ProvisionedWrapMetadataInvalid
                | Self::ProvisionedWrapDeviceMismatch
                | Self::WrapBindingProviderMismatch
                | Self::WrapBindingPortabilityMismatch
                | Self::ProvisionedVaultMetadataInvalid
                | Self::ProvisionedVaultRootLineageMismatch
                | Self::RecoveryBindingSerializationIo
                | Self::RecoveryBindingSerializationSyntax
                | Self::RecoveryBindingSerializationData
                | Self::RecoveryBindingSerializationEof
        ) {
            crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE
        } else if matches!(
            self,
            Self::VaultBootstrapProvisionStagePoisoned
                | Self::VaultBootstrapProvisionCommitPoisoned
                | Self::VaultBootstrapRecoveryGenerationReadPoisoned
                | Self::VaultBootstrapUnlockManifestReadPoisoned
                | Self::VaultBootstrapUnlockGenerationCommitPoisoned
                | Self::VaultBootstrapUnlockPendingDiscardPoisoned
                | Self::VaultBootstrapBackgroundWrapPoisoned
                | Self::BackgroundOpenKeyringUnavailable
                | Self::VaultBootstrapRecoverySnapshotReadPoisoned
                | Self::VaultBootstrapPhraseVerificationReadPoisoned
                | Self::VaultBootstrapFreshRecoveryGenerationReadPoisoned
                | Self::VaultBootstrapFreshRecoveryCommitPoisoned
        ) {
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
        } else if let Self::IdentityAssertionPublication(failure) = self {
            failure.public_class()
        } else if let Self::StoreAccess(error) = self {
            error.public_class()
        } else {
            self.diagnostic_class()
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::AccountBindingMismatch => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_MISMATCH
            }
            Self::AccountBindingRequired => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED
            }
            Self::AccountMismatch => crate::RuntimeDiagnosticErrorClass::ACCOUNT_MISMATCH,
            Self::AuthorityEventConflict => {
                crate::RuntimeDiagnosticErrorClass::AUTHORITY_EVENT_CONFLICT
            }
            Self::DeliveredInviteStoreInvalid => {
                crate::RuntimeDiagnosticErrorClass::DELIVERED_INVITE_STORE_INVALID
            }
            Self::DeliveredInviteStoreUnavailable => {
                crate::RuntimeDiagnosticErrorClass::DELIVERED_INVITE_STORE_UNAVAILABLE
            }
            Self::DeviceAdmissionAccountMismatch => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_ACCOUNT_MISMATCH
            }
            Self::DeviceAdmissionDenied => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED
            }
            Self::DeviceAdmissionDeviceMismatch => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DEVICE_MISMATCH
            }
            Self::DeviceAdmissionExpired => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_EXPIRED
            }
            Self::DeviceAdmissionRequired => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REQUIRED
            }
            Self::DeviceAdmissionRevoked => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REVOKED
            }
            Self::DeviceAdmissionSpaceMismatch => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_SPACE_MISMATCH
            }
            Self::DeviceAuthorityRequired => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_AUTHORITY_REQUIRED
            }
            Self::DeviceMismatch => crate::RuntimeDiagnosticErrorClass::DEVICE_MISMATCH,
            Self::GrantMissing => crate::RuntimeDiagnosticErrorClass::GRANT_MISSING,
            Self::IdentityAssertionInvalid => {
                crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID
            }
            Self::IdentityAssertionRequired => {
                crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_REQUIRED
            }
            Self::InvalidFileAuthority => {
                crate::RuntimeDiagnosticErrorClass::INVALID_FILE_AUTHORITY
            }
            Self::InvalidSyncAuthority => {
                crate::RuntimeDiagnosticErrorClass::INVALID_SYNC_AUTHORITY
            }
            Self::ProvisionedWrapProviderMismatch => crate::RuntimeDiagnosticErrorClass::PROVISIONED_WRAP_PROVIDER_MISMATCH,
            Self::ProvisionedWrapPortabilityMismatch => crate::RuntimeDiagnosticErrorClass::PROVISIONED_WRAP_PORTABILITY_MISMATCH,
            Self::ProvisionedWrapVaultMismatch => crate::RuntimeDiagnosticErrorClass::PROVISIONED_WRAP_VAULT_MISMATCH,
            Self::ProvisionedWrapAccountMismatch => crate::RuntimeDiagnosticErrorClass::PROVISIONED_WRAP_ACCOUNT_MISMATCH,
            Self::ProvisionedWrapMetadataInvalid => crate::RuntimeDiagnosticErrorClass::PROVISIONED_WRAP_METADATA_INVALID,
            Self::ProvisionedWrapDeviceMismatch => crate::RuntimeDiagnosticErrorClass::PROVISIONED_WRAP_DEVICE_MISMATCH,
            Self::WrapBindingProviderMismatch => crate::RuntimeDiagnosticErrorClass::WRAP_BINDING_PROVIDER_MISMATCH,
            Self::WrapBindingPortabilityMismatch => crate::RuntimeDiagnosticErrorClass::WRAP_BINDING_PORTABILITY_MISMATCH,
            Self::WrapBindingMetadataInvalid => crate::RuntimeDiagnosticErrorClass::WRAP_BINDING_METADATA_INVALID,
            Self::WrapBindingVaultMismatch => crate::RuntimeDiagnosticErrorClass::WRAP_BINDING_VAULT_MISMATCH,
            Self::BootstrapWrapMetadataVaultMismatch => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_METADATA_VAULT_MISMATCH,
            Self::BootstrapWrapManifestVaultMismatch => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_MANIFEST_VAULT_MISMATCH,
            Self::BootstrapWrapAccountMismatch => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_ACCOUNT_MISMATCH,
            Self::BootstrapWrapMetadataAccountMismatch => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_METADATA_ACCOUNT_MISMATCH,
            Self::BootstrapWrapDeviceMismatch => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_DEVICE_MISMATCH,
            Self::BootstrapWrapLineageMismatch => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_LINEAGE_MISMATCH,
            Self::BootstrapWrapManifestEntryMissing => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_MANIFEST_ENTRY_MISSING,
            Self::BootstrapWrapMetadataInvalid => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_WRAP_METADATA_INVALID,
            Self::RecoveryBootstrapWrapProviderMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_PROVIDER_MISMATCH,
            Self::RecoveryBootstrapWrapPortabilityMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_PORTABILITY_MISMATCH,
            Self::RecoveryBootstrapWrapMetadataVaultMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_METADATA_VAULT_MISMATCH,
            Self::RecoveryBootstrapWrapManifestVaultMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_MANIFEST_VAULT_MISMATCH,
            Self::RecoveryBootstrapWrapAccountMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_ACCOUNT_MISMATCH,
            Self::RecoveryBootstrapWrapMetadataAccountMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_METADATA_ACCOUNT_MISMATCH,
            Self::RecoveryBootstrapWrapLineageMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_LINEAGE_MISMATCH,
            Self::RecoveryBootstrapWrapManifestEntryMissing => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_MANIFEST_ENTRY_MISSING,
            Self::RecoveryBootstrapWrapMetadataInvalid => crate::RuntimeDiagnosticErrorClass::RECOVERY_BOOTSTRAP_WRAP_METADATA_INVALID,
            Self::DeviceBootstrapVaultMismatch => crate::RuntimeDiagnosticErrorClass::DEVICE_BOOTSTRAP_VAULT_MISMATCH,
            Self::DeviceBootstrapDeviceMismatch => crate::RuntimeDiagnosticErrorClass::DEVICE_BOOTSTRAP_DEVICE_MISMATCH,
            Self::DeviceBootstrapWrapMissing => crate::RuntimeDiagnosticErrorClass::DEVICE_BOOTSTRAP_WRAP_MISSING,
            Self::MainStoreBootstrapMetadataVaultMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_METADATA_VAULT_MISMATCH,
            Self::MainStoreBootstrapAccountVaultMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_ACCOUNT_VAULT_MISMATCH,
            Self::MainStoreBootstrapDeviceVaultMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_DEVICE_VAULT_MISMATCH,
            Self::MainStoreBootstrapStateVaultMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_STATE_VAULT_MISMATCH,
            Self::MainStoreBootstrapAccountMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_ACCOUNT_MISMATCH,
            Self::MainStoreBootstrapDeviceMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_DEVICE_MISMATCH,
            Self::MainStoreBootstrapGenerationMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_GENERATION_MISMATCH,
            Self::MainStoreBootstrapLineageMismatch => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_BOOTSTRAP_LINEAGE_MISMATCH,
            Self::TransferredMainStoreBootstrapMetadataVaultMismatch => crate::RuntimeDiagnosticErrorClass::TRANSFERRED_MAIN_STORE_BOOTSTRAP_METADATA_VAULT_MISMATCH,
            Self::TransferredMainStoreBootstrapAccountVaultMismatch => crate::RuntimeDiagnosticErrorClass::TRANSFERRED_MAIN_STORE_BOOTSTRAP_ACCOUNT_VAULT_MISMATCH,
            Self::TransferredMainStoreBootstrapDeviceVaultMismatch => crate::RuntimeDiagnosticErrorClass::TRANSFERRED_MAIN_STORE_BOOTSTRAP_DEVICE_VAULT_MISMATCH,
            Self::TransferredMainStoreBootstrapStateVaultMismatch => crate::RuntimeDiagnosticErrorClass::TRANSFERRED_MAIN_STORE_BOOTSTRAP_STATE_VAULT_MISMATCH,
            Self::TransferredMainStoreBootstrapAccountMismatch => crate::RuntimeDiagnosticErrorClass::TRANSFERRED_MAIN_STORE_BOOTSTRAP_ACCOUNT_MISMATCH,
            Self::TransferredMainStoreBootstrapLineageMismatch => crate::RuntimeDiagnosticErrorClass::TRANSFERRED_MAIN_STORE_BOOTSTRAP_LINEAGE_MISMATCH,
            Self::RecoveryGenerationManifestMissing => crate::RuntimeDiagnosticErrorClass::RECOVERY_GENERATION_MANIFEST_MISSING,
            Self::RecoveryBindingLineageMissing => crate::RuntimeDiagnosticErrorClass::RECOVERY_BINDING_LINEAGE_MISSING,
            Self::UnlockPendingManifestRequiresCheckpoint => crate::RuntimeDiagnosticErrorClass::UNLOCK_PENDING_MANIFEST_REQUIRES_CHECKPOINT,
            Self::UnlockManifestRevoked => crate::RuntimeDiagnosticErrorClass::UNLOCK_MANIFEST_REVOKED,
            Self::UnlockManifestWrapsMissing => crate::RuntimeDiagnosticErrorClass::UNLOCK_MANIFEST_WRAPS_MISSING,
            Self::UnlockRootLineageMismatch => crate::RuntimeDiagnosticErrorClass::UNLOCK_ROOT_LINEAGE_MISMATCH,
            Self::UnlockMainStoreMetadataMissing => crate::RuntimeDiagnosticErrorClass::UNLOCK_MAIN_STORE_METADATA_MISSING,
            Self::UnlockMainStoreAccountBindingMissing => crate::RuntimeDiagnosticErrorClass::UNLOCK_MAIN_STORE_ACCOUNT_BINDING_MISSING,
            Self::UnlockMainStoreDeviceBindingMissing => crate::RuntimeDiagnosticErrorClass::UNLOCK_MAIN_STORE_DEVICE_BINDING_MISSING,
            Self::UnlockMainStoreManifestStateMissing => crate::RuntimeDiagnosticErrorClass::UNLOCK_MAIN_STORE_MANIFEST_STATE_MISSING,
            Self::RecoverySnapshotAccountMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_SNAPSHOT_ACCOUNT_MISMATCH,
            Self::RecoverySnapshotVaultMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_SNAPSHOT_VAULT_MISMATCH,
            Self::RecoverySnapshotDeviceMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_SNAPSHOT_DEVICE_MISMATCH,
            Self::RecoverySnapshotManifestMissing => crate::RuntimeDiagnosticErrorClass::RECOVERY_SNAPSHOT_MANIFEST_MISSING,
            Self::PhraseVerificationManifestMissing => crate::RuntimeDiagnosticErrorClass::PHRASE_VERIFICATION_MANIFEST_MISSING,
            Self::PhraseVerificationManifestRevoked => crate::RuntimeDiagnosticErrorClass::PHRASE_VERIFICATION_MANIFEST_REVOKED,
            Self::PhraseVerificationRootLineageMismatch => crate::RuntimeDiagnosticErrorClass::PHRASE_VERIFICATION_ROOT_LINEAGE_MISMATCH,
            Self::FreshRecoveryAccountMismatch => crate::RuntimeDiagnosticErrorClass::FRESH_RECOVERY_ACCOUNT_MISMATCH,
            Self::FreshRecoveryDeviceMismatch => crate::RuntimeDiagnosticErrorClass::FRESH_RECOVERY_DEVICE_MISMATCH,
            Self::RecoveredGenerationRefused(refusal) => match refusal {
                facets_crypto::RecoveredAuthorityGenerationRefusal::Unverifiable(_) => crate::RuntimeDiagnosticErrorClass::RECOVERED_GENERATION_UNVERIFIABLE,
                facets_crypto::RecoveredAuthorityGenerationRefusal::AnotherAccount => crate::RuntimeDiagnosticErrorClass::RECOVERED_GENERATION_ANOTHER_ACCOUNT,
                facets_crypto::RecoveredAuthorityGenerationRefusal::AnotherAccountKey => crate::RuntimeDiagnosticErrorClass::RECOVERED_GENERATION_ANOTHER_ACCOUNT_KEY,
                facets_crypto::RecoveredAuthorityGenerationRefusal::Exhausted => crate::RuntimeDiagnosticErrorClass::RECOVERED_GENERATION_EXHAUSTED,
            },
            Self::VerifiedPhraseRecoveryAuthority(class) => *class,
            Self::RecoveryPersistenceManifestMissing => crate::RuntimeDiagnosticErrorClass::RECOVERY_PERSISTENCE_MANIFEST_MISSING,
            Self::RecoveryPersistenceVaultMismatch => crate::RuntimeDiagnosticErrorClass::RECOVERY_PERSISTENCE_VAULT_MISMATCH,
            Self::RecoveryTransferManifestStateMissing => crate::RuntimeDiagnosticErrorClass::RECOVERY_TRANSFER_MANIFEST_STATE_MISSING,
            Self::ProvisionedVaultMismatch => crate::RuntimeDiagnosticErrorClass::PROVISIONED_VAULT_MISMATCH,
            Self::ProvisionedVaultMetadataInvalid => crate::RuntimeDiagnosticErrorClass::PROVISIONED_VAULT_METADATA_INVALID,
            Self::ProvisionedVaultRootLineageMismatch => crate::RuntimeDiagnosticErrorClass::PROVISIONED_VAULT_ROOT_LINEAGE_MISMATCH,
            Self::GrantPersistenceDeviceBindingMissing => crate::RuntimeDiagnosticErrorClass::GRANT_PERSISTENCE_DEVICE_BINDING_MISSING,
            Self::GrantRevocationDeviceBindingMissing => crate::RuntimeDiagnosticErrorClass::GRANT_REVOCATION_DEVICE_BINDING_MISSING,
            Self::StoredGrantSpaceMissing => crate::RuntimeDiagnosticErrorClass::STORED_GRANT_SPACE_MISSING,
            Self::GrantMutationAccountBindingMissing => crate::RuntimeDiagnosticErrorClass::GRANT_MUTATION_ACCOUNT_BINDING_MISSING,
            Self::GrantMutationAccountMismatch => crate::RuntimeDiagnosticErrorClass::GRANT_MUTATION_ACCOUNT_MISMATCH,
            Self::RecoveryBindingSerializationIo => crate::RuntimeDiagnosticErrorClass::RECOVERY_BINDING_SERIALIZATION_IO,
            Self::RecoveryBindingSerializationSyntax => crate::RuntimeDiagnosticErrorClass::RECOVERY_BINDING_SERIALIZATION_SYNTAX,
            Self::RecoveryBindingSerializationData => crate::RuntimeDiagnosticErrorClass::RECOVERY_BINDING_SERIALIZATION_DATA,
            Self::RecoveryBindingSerializationEof => crate::RuntimeDiagnosticErrorClass::RECOVERY_BINDING_SERIALIZATION_EOF,
            Self::RecoveryBindingPublicKeyBase64(failure) => crate::Base64FailureSite::RecoveryBindingPublicKeyBase64.class(*failure),
            Self::InvalidVaultAuthority => {
                crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY
            }
            Self::InviteAlreadyPreAdmitted => {
                crate::RuntimeDiagnosticErrorClass::INVITE_ALREADY_PRE_ADMITTED
            }
            Self::InviteCapsuleOpenFailed => {
                crate::RuntimeDiagnosticErrorClass::INVITE_CAPSULE_OPEN_FAILED
            }
            Self::InviteConsumed => crate::RuntimeDiagnosticErrorClass::INVITE_CONSUMED,
            Self::InviteDenied => crate::RuntimeDiagnosticErrorClass::INVITE_DENIED,
            Self::InviteEmailMismatch => crate::RuntimeDiagnosticErrorClass::INVITE_EMAIL_MISMATCH,
            Self::InviteExpired => crate::RuntimeDiagnosticErrorClass::INVITE_EXPIRED,
            Self::InviteInvalid => crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
            Self::InviteOriginConflict => {
                crate::RuntimeDiagnosticErrorClass::INVITE_ORIGIN_CONFLICT
            }
            Self::InviteRecipientMismatch => {
                crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_MISMATCH
            }
            Self::InviteRequired => crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED,
            Self::InviteRevoked => crate::RuntimeDiagnosticErrorClass::INVITE_REVOKED,
            Self::InviteSuperseded => crate::RuntimeDiagnosticErrorClass::INVITE_SUPERSEDED,
            Self::InviterIdentityAssertionStoreUnavailable => {
                crate::RuntimeDiagnosticErrorClass::INVITER_IDENTITY_ASSERTION_STORE_UNAVAILABLE
            }
            Self::MainStoreMissing => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_MISSING,
            Self::OnboardingCompleteRequired => {
                crate::RuntimeDiagnosticErrorClass::ONBOARDING_COMPLETE_REQUIRED
            }
            Self::OpenmlsAddMemberFailed => {
                crate::RuntimeDiagnosticErrorClass::OPENMLS_ADD_MEMBER_FAILED
            }
            Self::OpenmlsMembershipObservationFailed => {
                crate::RuntimeDiagnosticErrorClass::OPENMLS_MEMBERSHIP_OBSERVATION_FAILED
            }
            Self::OwnerAuthorityRequired => {
                crate::RuntimeDiagnosticErrorClass::OWNER_AUTHORITY_REQUIRED
            }
            Self::PlatformUnlockRequired => {
                crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_REQUIRED
            }
            Self::FreshProofRequired => crate::RuntimeDiagnosticErrorClass::FRESH_PROOF_REQUIRED,
            Self::PortableRecoveryRequired => {
                crate::RuntimeDiagnosticErrorClass::PORTABLE_RECOVERY_REQUIRED
            }
            Self::ProviderUnavailable => crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE,
            Self::RecoveryPhraseConfirmationRequired => {
                crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_CONFIRMATION_REQUIRED
            }
            Self::RecoveryPhraseMismatch => {
                crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_MISMATCH
            }
            Self::RecoveryPhraseUnavailable => {
                crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_UNAVAILABLE
            }
            Self::RecoveryWrapBindingInvalid => {
                crate::RuntimeDiagnosticErrorClass::RECOVERY_WRAP_BINDING_INVALID
            }
            Self::RecoveryWrapBindingMismatch => {
                crate::RuntimeDiagnosticErrorClass::RECOVERY_WRAP_BINDING_MISMATCH
            }
            Self::ReplacementUnlockKeyUnavailable => {
                crate::RuntimeDiagnosticErrorClass::REPLACEMENT_UNLOCK_KEY_UNAVAILABLE
            }
            Self::SchemaMigrationHistoryInvalid => {
                crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_HISTORY_INVALID
            }
            Self::SchemaMigrationManifestInvalid => {
                crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_MANIFEST_INVALID
            }
            Self::SchemaMigrationVersionTooNew => {
                crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_VERSION_TOO_NEW
            }
            Self::SchemaRebaselineRequired => {
                crate::RuntimeDiagnosticErrorClass::SCHEMA_REBASELINE_REQUIRED
            }
            Self::SpaceCapabilityMismatch => {
                crate::RuntimeDiagnosticErrorClass::SPACE_CAPABILITY_MISMATCH
            }
            Self::SpaceCapabilityRequired => {
                crate::RuntimeDiagnosticErrorClass::SPACE_CAPABILITY_REQUIRED
            }
            Self::SpaceDisplayNameRequired => {
                crate::RuntimeDiagnosticErrorClass::SPACE_DISPLAY_NAME_REQUIRED
            }
            Self::SpacePublishDenied => crate::RuntimeDiagnosticErrorClass::SPACE_PUBLISH_DENIED,
            Self::VaultBootstrapProvisionStagePoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_PROVISION_STAGE_POISONED,
            Self::VaultBootstrapProvisionCommitPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_PROVISION_COMMIT_POISONED,
            Self::VaultBootstrapRecoveryGenerationReadPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_RECOVERY_GENERATION_READ_POISONED,
            Self::VaultBootstrapUnlockManifestReadPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_UNLOCK_MANIFEST_READ_POISONED,
            Self::VaultBootstrapUnlockGenerationCommitPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_UNLOCK_GENERATION_COMMIT_POISONED,
            Self::VaultBootstrapUnlockPendingDiscardPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_UNLOCK_PENDING_DISCARD_POISONED,
            Self::VaultBootstrapBackgroundWrapPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_BACKGROUND_WRAP_POISONED,
            Self::BackgroundOpenKeyringUnavailable => crate::RuntimeDiagnosticErrorClass::BACKGROUND_OPEN_KEYRING_UNAVAILABLE,
            Self::VaultBootstrapRecoverySnapshotReadPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_RECOVERY_SNAPSHOT_READ_POISONED,
            Self::VaultBootstrapPhraseVerificationReadPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_PHRASE_VERIFICATION_READ_POISONED,
            Self::VaultBootstrapFreshRecoveryGenerationReadPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_FRESH_RECOVERY_GENERATION_READ_POISONED,
            Self::VaultBootstrapFreshRecoveryCommitPoisoned => crate::RuntimeDiagnosticErrorClass::VAULT_BOOTSTRAP_FRESH_RECOVERY_COMMIT_POISONED,
            Self::DeviceRetired(reason) => {
                crate::runtime_foundation::runtime_store_failure_vocabulary::device_retirement_diagnostic_class(*reason)
            }
            Self::StoreUnavailable => crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            Self::SyncAuthorityRequired => {
                crate::RuntimeDiagnosticErrorClass::SYNC_AUTHORITY_REQUIRED
            }
            Self::SyncEpochMismatch => crate::RuntimeDiagnosticErrorClass::SYNC_EPOCH_MISMATCH,
            Self::SyncHistoryReplaced => crate::RuntimeDiagnosticErrorClass::SYNC_HISTORY_REPLACED,
            Self::SyncKeyingRequired => crate::RuntimeDiagnosticErrorClass::SYNC_KEYING_REQUIRED,
            Self::SystemTimeUnavailable => {
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE
            }
            Self::TrustPinQuarantined => crate::RuntimeDiagnosticErrorClass::TRUST_PIN_QUARANTINED,
            Self::TrustPinStoreInvalid => {
                crate::RuntimeDiagnosticErrorClass::TRUST_PIN_STORE_INVALID
            }
            Self::TrustPinStoreUnavailable => {
                crate::RuntimeDiagnosticErrorClass::TRUST_PIN_STORE_UNAVAILABLE
            }
            Self::VaultBackupRequired => crate::RuntimeDiagnosticErrorClass::VAULT_BACKUP_REQUIRED,
            Self::HostLocalRoot(reason) => reason.diagnostic_class(),
            Self::IdentityAssertionPublication(error) => {
                error.diagnostic_class()
            }
            Self::StoreGate(reason) => {
                crate::diagnostics::runtime_store_gate_diagnostic_class(*reason)
            }
            Self::StoreAccess(error) => error.diagnostic_class(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityFailure {
    code: SecurityFailureCode,
    diagnostic: SecurityFailureDiagnostic,
    store_cause: Option<Box<facets_store::StoreError>>,
    invite_cause: Option<Box<facets_store::InviteAdmissionError>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum SecurityFailureDiagnostic {
    Unrecorded,
    Recorded,
    Deferred(Box<crate::diagnostics::RuntimeOperationErrorDiagnostic>),
    DeferredCause {
        stage: crate::RuntimeDiagnosticStage,
        context: crate::RuntimeDiagnosticErrorClass,
        cause: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
        additional_diagnostic: Option<Box<crate::diagnostics::RuntimeOperationErrorDiagnostic>>,
    },
}

impl SecurityFailure {
    pub fn with_store_access_error_cause(self, error: crate::RuntimeStoreAccessError) -> Self {
        match error {
            crate::RuntimeStoreAccessError::Store(source) => self.with_store_error_cause(source),
            crate::RuntimeStoreAccessError::SyncGateFailed {
                reason: crate::SyncGateRefusal::Store(reason, cause),
                ..
            } => self
                .with_store_error_cause(facets_store::StoreError::SyncGateFailed { reason, cause }),
            crate::RuntimeStoreAccessError::SyncGateFailed {
                reason: crate::SyncGateRefusal::StoreFailure(failure),
                ..
            } => self.with_store_error_cause(failure.error().clone()),
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. }
            | crate::RuntimeStoreAccessError::SyncGateFailed { .. } => self,
        }
    }
    pub fn with_store_error_cause(mut self, error: facets_store::StoreError) -> Self {
        self.store_cause = Some(Box::new(error));
        self
    }
    pub fn with_invite_error_cause(mut self, error: facets_store::InviteAdmissionError) -> Self {
        self.invite_cause = Some(Box::new(error));
        self
    }
    pub fn new(code: SecurityFailureCode) -> Self {
        Self {
            store_cause: None,
            invite_cause: None,
            code,
            diagnostic: SecurityFailureDiagnostic::Unrecorded,
        }
    }

    pub fn after_diagnostic(code: SecurityFailureCode) -> Self {
        Self {
            store_cause: None,
            invite_cause: None,
            code,
            diagnostic: SecurityFailureDiagnostic::Recorded,
        }
    }

    pub fn with_deferred_diagnostic(
        code: SecurityFailureCode,
        diagnostic: crate::diagnostics::RuntimeOperationErrorDiagnostic,
    ) -> Self {
        Self {
            store_cause: None,
            invite_cause: None,
            code,
            diagnostic: SecurityFailureDiagnostic::Deferred(Box::new(diagnostic)),
        }
    }

    pub fn with_deferred_cause(
        code: SecurityFailureCode,
        stage: crate::RuntimeDiagnosticStage,
        context: crate::RuntimeDiagnosticErrorClass,
        cause: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) -> Self {
        Self::with_deferred_cause_and_diagnostic(code, stage, context, cause, retryable, None)
    }

    pub fn with_deferred_cause_and_diagnostic(
        code: SecurityFailureCode,
        stage: crate::RuntimeDiagnosticStage,
        context: crate::RuntimeDiagnosticErrorClass,
        cause: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
        additional_diagnostic: Option<crate::diagnostics::RuntimeOperationErrorDiagnostic>,
    ) -> Self {
        Self {
            store_cause: None,
            invite_cause: None,
            code,
            diagnostic: SecurityFailureDiagnostic::DeferredCause {
                stage,
                context,
                cause,
                retryable,
                additional_diagnostic: additional_diagnostic.map(Box::new),
            },
        }
    }
    pub fn record_deferred_diagnostic(
        mut self,
        diagnostics: Option<
            &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        >,
    ) -> Self {
        if let Some(source) = self.store_cause.take() {
            if let Some(diagnostics) = diagnostics {
                diagnostics
                    .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &source);
            }
        }
        if let Some(source) = self.invite_cause.take() {
            if let Some(diagnostics) = diagnostics {
                diagnostics.record_invite_error_causes(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    &source,
                );
            }
        }
        match self.diagnostic {
            SecurityFailureDiagnostic::Deferred(diagnostic) => {
                if let Some(diagnostics) = diagnostics {
                    diagnostics.record_runtime_operation_error(*diagnostic);
                }
                Self::after_diagnostic(self.code)
            }
            SecurityFailureDiagnostic::DeferredCause {
                stage,
                context,
                cause,
                retryable,
                additional_diagnostic,
            } => {
                if let Some(diagnostics) = diagnostics {
                    if let Some(diagnostic) = additional_diagnostic {
                        diagnostics.record_runtime_operation_error(*diagnostic);
                    }
                    diagnostics.record_runtime_local_cause(stage, context, cause, retryable);
                }
                Self::after_diagnostic(self.code)
            }
            SecurityFailureDiagnostic::Unrecorded | SecurityFailureDiagnostic::Recorded => self,
        }
    }

    pub fn reason(&self) -> &'static str {
        self.code.as_str()
    }

    pub fn security_failure_diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        self.code.diagnostic_class()
    }

    pub fn code(&self) -> &SecurityFailureCode {
        &self.code
    }

    pub fn diagnostic_already_recorded(&self) -> bool {
        self.diagnostic == SecurityFailureDiagnostic::Recorded
    }
}

impl From<crate::SecurityFailure> for crate::SyncGateRefusal {
    fn from(failure: crate::SecurityFailure) -> Self {
        Self::from(failure.code().clone())
    }
}

use crate::{
    runtime_foundation::account_contracts::RuntimeAccountBinding,
    runtime_foundation::space_grant_contracts::SpaceSyncGrant, HostVaultMaterial,
};
pub struct SecurityUnlockOutcome {
    pub binding: RuntimeAccountBinding,
    pub device_binding_id: String,
    pub restored_grant: Option<SpaceSyncGrant>,
    host_material: HostVaultMaterial,
    pub platform_unlock_key_id: Option<String>,
}

impl SecurityUnlockOutcome {
    pub fn from_security_provision(
        binding: RuntimeAccountBinding,
        device_binding_id: String,
        restored_grant: Option<SpaceSyncGrant>,
        host_material: HostVaultMaterial,
        platform_unlock_key_id: Option<String>,
    ) -> Self {
        Self {
            binding,
            device_binding_id,
            restored_grant,
            host_material,
            platform_unlock_key_id,
        }
    }
    pub fn into_unlock_parts(
        self,
    ) -> (
        RuntimeAccountBinding,
        String,
        Option<SpaceSyncGrant>,
        HostVaultMaterial,
        Option<String>,
    ) {
        (
            self.binding,
            self.device_binding_id,
            self.restored_grant,
            self.host_material,
            self.platform_unlock_key_id,
        )
    }
}
