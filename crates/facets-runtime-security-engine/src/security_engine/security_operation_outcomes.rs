use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use facets_crypto::{VaultDenialCategory, VaultProviderFailure};
use facets_store::StoreError;

use super::SecurityFailureCode;

pub use facets_runtime_foundation::runtime_foundation::security_contracts::SecurityUnlockOutcome;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityGrantOutcome {
    pub binding: RuntimeAccountBinding,
    pub device_binding_id: String,
}

pub use facets_runtime_foundation::SecurityFailure;

impl super::SecurityEngine {
    pub(crate) fn record_deferred_security_failure(
        &self,
        failure: SecurityFailure,
    ) -> SecurityFailure {
        failure.record_deferred_diagnostic(self.diagnostics_recorder_handle().as_deref())
    }
}

pub(super) fn is_recoverable_restored_grant_failure(error: &SecurityFailure) -> bool {
    matches!(
        error.code(),
        SecurityFailureCode::SpaceCapabilityRequired | SecurityFailureCode::SpaceCapabilityMismatch
    )
}

pub(crate) fn map_provider_failure(
    security: &super::SecurityEngine,
    error: VaultProviderFailure,
) -> SecurityFailure {
    security.record_runtime_local_failure(
        "native-account-ceremony",
        crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
        crate::diagnostics::runtime_vault_provider_diagnostic_class(error.diagnostic_class()),
        false,
    );
    SecurityFailure::after_diagnostic(match error.category() {
        VaultDenialCategory::AccountMismatch => SecurityFailureCode::AccountMismatch,
        VaultDenialCategory::DeviceMismatch => SecurityFailureCode::DeviceMismatch,
        VaultDenialCategory::ProviderUnavailable => SecurityFailureCode::ProviderUnavailable,
        VaultDenialCategory::PortableRecoveryRequired => {
            SecurityFailureCode::PortableRecoveryRequired
        }
        VaultDenialCategory::PlatformUnlockRequired => SecurityFailureCode::PlatformUnlockRequired,
    })
}

pub(super) fn map_store_failure(error: StoreError) -> SecurityFailure {
    let source = error.clone();
    let failure = (|| {
        if let facets_store::StoreError::InvalidAuthorityState { cause } = &error {
            if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                return SecurityFailure::with_deferred_diagnostic(
                    crate::SecurityFailureCode::StoreUnavailable,
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        facets_runtime_foundation::runtime_sync_store_error_class(&error),
                        false,
                    ),
                );
            }
        }
        match error {
        error @ (StoreError::InvalidEnvelopeScopeClosedNotice(_)
        | StoreError::InvalidKeyingStateCrypto(_)
        | StoreError::InvalidFileMaterializationStateB2CleanupEnvelope(_)
        | StoreError::InvalidFileMaterializationStateB2SpaceNamespace(_)
        | StoreError::InvalidInviteAdmissionStateCrypto(_)
        | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
        | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(_)) => {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::StoreUnavailable,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error),
                    crate::RuntimeStoreAccessError::Store(error).diagnostic_retryable(),
                ),
            )
        }
        error @ StoreError::InvalidSpaceAuthorityStateScopeClosedNotice(_) => {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::SpaceCapabilityRequired,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error),
                    crate::RuntimeStoreAccessError::Store(error).diagnostic_retryable(),
                ),
            )
        }
        StoreError::EmptyFileId
        | StoreError::EmptyRevisionId
        | StoreError::EmptyVaultId
        | StoreError::EmptyAccountSubject
        | StoreError::InvalidAccountSubject
        | StoreError::EmptyDeviceBindingId
        | StoreError::EmptyWrapId
        | StoreError::EmptyWrappedRoot
        | StoreError::EmptySpaceId
        | StoreError::EmptyScopeId
        | StoreError::EmptyStreamId
        | StoreError::ScopeIdTooLong
        | StoreError::StreamIdTooLong
        | StoreError::EmptyParticipantId
        | StoreError::EmptyDeviceId
        | StoreError::EmptyUpdate
        | StoreError::SyncPayloadTooLarge
        | StoreError::EmptyClientMutationId
        | StoreError::ClientMutationConflict
        | StoreError::EmptyEncryptionKey
        | StoreError::EncryptionUnavailable { .. }
        | StoreError::InvalidEncryptionKey
        | StoreError::InvalidEnvelope { .. }
        | StoreError::RetainedPublicationMismatch
        | StoreError::InvalidKeyingState
        | StoreError::InvalidAuthorityState { .. }
        | StoreError::DocumentLaneAuthorityGap(_)
        | StoreError::InvalidFileMaterializationState { .. }
        | StoreError::InvalidInviteAdmissionState { .. }
        | StoreError::InvalidLocalAccountState
        | StoreError::LocalAccountBootstrapConflict
        | StoreError::InvalidTrustPinState
        | StoreError::InvalidClerkKeyHistoryState { .. }
        | StoreError::DeletedSurfaceStream
        | StoreError::SyncLaneWindowExhausted
        | StoreError::SyncSparseReceiptLimitExceeded
        | StoreError::HeadAttestationCoverageExceeded
        | StoreError::JoinerBaselineCoverageInvalid
        | StoreError::SequenceConflict { .. }
        | StoreError::NumericRange { .. }
        | StoreError::SchemaRebaselineRequired
        | StoreError::SchemaMigrationManifestInvalid
        | StoreError::SchemaMigrationHistoryInvalid { .. }
        | StoreError::SchemaMigrationVersionTooNew
        | StoreError::StoreAlreadyExists
        | StoreError::ProjectOutsideSpace
        | StoreError::Sqlite(..)
        | StoreError::Validation(_)
        | StoreError::Serialization(_)
        | StoreError::Filesystem { .. }
        | StoreError::TimeFormat
        | StoreError::InvariantViolation(_) => {
            SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
        }
        StoreError::RelayHistoryReplaced => {
            SecurityFailure::new(crate::SecurityFailureCode::SyncHistoryReplaced)
        }
        StoreError::InvalidFileAuthorityState => {
            SecurityFailure::new(crate::SecurityFailureCode::InvalidFileAuthority)
        }
        StoreError::StoreUnavailable { .. } => {
            SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
        }
        StoreError::StoreMissing => {
            SecurityFailure::new(crate::SecurityFailureCode::MainStoreMissing)
        }
        StoreError::InvalidSpaceAuthorityState { .. }
        | StoreError::InvalidSpaceMembershipState
        | StoreError::InvalidSpaceRole
        | StoreError::InvalidSpaceBillingState
        | StoreError::InvalidSpaceDeviceState => SecurityFailure::new(
            crate::SecurityFailureCode::SpaceCapabilityRequired,
        ),
        error @ StoreError::InvalidVaultAuthorityState { .. } => {
            SecurityFailure::with_deferred_diagnostic(
                crate::SecurityFailureCode::InvalidVaultAuthority,
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    facets_runtime_foundation::runtime_sync_store_error_class(&error),
                    false,
                ),
            )
        }
        StoreError::DeviceRetired(reason) => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceRetired(reason))
        }
        StoreError::SyncGateFailed { reason, .. } => {
            SecurityFailure::new(SecurityFailureCode::StoreGate(reason))
        }
    }
    })();
    failure.with_store_error_cause(source)
}

pub(super) fn map_main_store_open_failure(
    error: crate::bootstrap::main_store_access::MainStoreAccessError,
) -> SecurityFailure {
    match error {
        crate::bootstrap::main_store_access::MainStoreAccessError::Missing => {
            SecurityFailure::new(crate::SecurityFailureCode::MainStoreMissing)
        }
        crate::bootstrap::main_store_access::MainStoreAccessError::SchemaRebaselineRequired => {
            SecurityFailure::new(crate::SecurityFailureCode::SchemaRebaselineRequired)
        }
        crate::bootstrap::main_store_access::MainStoreAccessError::SchemaMigrationManifestInvalid => {
            SecurityFailure::new(crate::SecurityFailureCode::SchemaMigrationManifestInvalid)
        }
        crate::bootstrap::main_store_access::MainStoreAccessError::SchemaMigrationHistoryInvalid { .. } => {
            SecurityFailure::new(crate::SecurityFailureCode::SchemaMigrationHistoryInvalid)
        }
        crate::bootstrap::main_store_access::MainStoreAccessError::SchemaMigrationVersionTooNew => {
            SecurityFailure::new(crate::SecurityFailureCode::SchemaMigrationVersionTooNew)
        }
        crate::bootstrap::main_store_access::MainStoreAccessError::Locked
        | crate::bootstrap::main_store_access::MainStoreAccessError::Unavailable
        | crate::bootstrap::main_store_access::MainStoreAccessError::Poisoned
        | crate::bootstrap::main_store_access::MainStoreAccessError::NotInstalled
        | crate::bootstrap::main_store_access::MainStoreAccessError::OpenFailed(_)
        | crate::bootstrap::main_store_access::MainStoreAccessError::PublishPoisoned
        | crate::bootstrap::main_store_access::MainStoreAccessError::PublishNotInstalled
        | crate::bootstrap::main_store_access::MainStoreAccessError::TransitionAlreadyUnlocked
        | crate::bootstrap::main_store_access::MainStoreAccessError::TransitionAlreadyActive
        | crate::bootstrap::main_store_access::MainStoreAccessError::TransitionPoisoned
        | crate::bootstrap::main_store_access::MainStoreAccessError::TransitionOpenerMissing
        | crate::bootstrap::main_store_access::MainStoreAccessError::TransitionGateBusy
        | crate::bootstrap::main_store_access::MainStoreAccessError::TransitionNotActive => {
            SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
        }
    }
}
