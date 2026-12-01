use facets_store::StoreError;

use crate::runtime_foundation::command_status::LocalRuntimeState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeStoreAccessError {
    LocalStoreNotOpen {
        state: LocalRuntimeState,
    },
    SyncGateFailed {
        state: LocalRuntimeState,
        reason: crate::SyncGateRefusal,
    },
    Store(StoreError),
}

impl RuntimeStoreAccessError {
    pub fn public_parent(&self) -> Self {
        match self {
            Self::Store(error) => Self::Store(error.public_parent()),
            Self::SyncGateFailed { state, reason } => Self::SyncGateFailed {
                state: *state,
                reason: reason.public_parent(),
            },
            error => error.clone(),
        }
    }

    pub fn reason(&self) -> &'static str {
        self.public_class().as_str()
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalStoreNotOpen { .. } => {
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
            }
            Self::SyncGateFailed { reason, .. } => reason.public_class(),
            Self::Store(error) => store_error_diagnostic_class(&error.public_parent()),
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalStoreNotOpen { .. } => {
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
            }
            Self::SyncGateFailed { reason, .. } => reason.diagnostic_class(),
            Self::Store(error) => store_error_diagnostic_class(error),
        }
    }

    pub fn local_cause_class(&self) -> Option<crate::RuntimeDiagnosticErrorClass> {
        match self {
            Self::Store(error @ StoreError::InvalidVaultAuthorityState { cause })
                if *cause != facets_store::StoreVaultAuthorityCause::Direct =>
            {
                Some(crate::runtime_sync_store_error_class(error))
            }
            Self::LocalStoreNotOpen { .. } | Self::SyncGateFailed { .. } | Self::Store(_) => None,
        }
    }

    pub fn diagnostic_retryable(&self) -> bool {
        match self {
            Self::Store(StoreError::StoreUnavailable { .. }) => true,
            Self::SyncGateFailed { reason, .. } => reason.is_retryable(),
            Self::LocalStoreNotOpen { .. } | Self::Store(_) => false,
        }
    }

    pub fn with_store_error(&self, visit: impl FnOnce(&StoreError)) {
        match self {
            Self::Store(source) => visit(source),
            Self::SyncGateFailed {
                reason: crate::SyncGateRefusal::Store(reason, cause),
                ..
            } => visit(&StoreError::SyncGateFailed {
                reason: *reason,
                cause: cause.clone(),
            }),
            Self::SyncGateFailed {
                reason: crate::SyncGateRefusal::StoreFailure(failure),
                ..
            } => visit(failure.error()),
            Self::LocalStoreNotOpen { .. } | Self::SyncGateFailed { .. } => {}
        }
    }
}

pub fn device_retirement_diagnostic_class(
    reason: facets_store::DeviceRetirementReason,
) -> crate::RuntimeDiagnosticErrorClass {
    match reason {
        facets_store::DeviceRetirementReason::AccountDeleted => {
            crate::RuntimeDiagnosticErrorClass::ACCOUNT_DELETED
        }
        facets_store::DeviceRetirementReason::SignedOutOfAccount => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_SIGNED_OUT_OF_ACCOUNT
        }
    }
}

pub fn store_error_reason(error: &StoreError) -> &'static str {
    store_error_diagnostic_class(&error.public_parent()).as_str()
}

pub fn store_error_diagnostic_class(error: &StoreError) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        StoreError::InvalidKeyingStateCrypto(error)
        | StoreError::InvalidInviteAdmissionStateCrypto(error) => {
            crate::diagnostics::runtime_envelope_crypto_error_class(error)
        }
        StoreError::InvalidEnvelopeScopeClosedNotice(error)
        | StoreError::InvalidSpaceAuthorityStateScopeClosedNotice(error) => {
            crate::diagnostics::runtime_scope_closed_notice_error_class(error)
        }
        StoreError::InvalidFileMaterializationStateB2CleanupEnvelope(error) => {
            crate::diagnostics::runtime_b2_cleanup_envelope_error_class(error)
        }
        StoreError::InvalidFileMaterializationStateB2SpaceNamespace(error) => {
            crate::diagnostics::runtime_b2_space_namespace_error_class(error)
        }
        StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(error) => {
            crate::diagnostics::runtime_delivered_invite_material_error_class(error)
        }
        StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(error) => {
            crate::diagnostics::runtime_cross_account_claim_package_error_class(error)
        }
        StoreError::EmptyFileId => crate::RuntimeDiagnosticErrorClass::EMPTY_FILE_ID,
        StoreError::EmptyRevisionId => crate::RuntimeDiagnosticErrorClass::EMPTY_REVISION_ID,
        StoreError::EmptyVaultId => crate::RuntimeDiagnosticErrorClass::EMPTY_VAULT_ID,
        StoreError::EmptyAccountSubject => {
            crate::RuntimeDiagnosticErrorClass::EMPTY_ACCOUNT_SUBJECT
        }
        StoreError::InvalidAccountSubject => {
            crate::RuntimeDiagnosticErrorClass::INVALID_ACCOUNT_SUBJECT
        }
        StoreError::EmptyDeviceBindingId => {
            crate::RuntimeDiagnosticErrorClass::EMPTY_DEVICE_BINDING_ID
        }
        StoreError::EmptyWrapId => crate::RuntimeDiagnosticErrorClass::EMPTY_WRAP_ID,
        StoreError::EmptyWrappedRoot => crate::RuntimeDiagnosticErrorClass::EMPTY_WRAPPED_ROOT,
        StoreError::EmptySpaceId => crate::RuntimeDiagnosticErrorClass::EMPTY_SPACE_ID,
        StoreError::EmptyScopeId => crate::RuntimeDiagnosticErrorClass::EMPTY_SCOPE_ID,
        StoreError::EmptyStreamId => crate::RuntimeDiagnosticErrorClass::EMPTY_STREAM_ID,
        StoreError::ScopeIdTooLong => crate::RuntimeDiagnosticErrorClass::SCOPE_ID_TOO_LONG,
        StoreError::StreamIdTooLong => crate::RuntimeDiagnosticErrorClass::STREAM_ID_TOO_LONG,
        StoreError::EmptyParticipantId => crate::RuntimeDiagnosticErrorClass::EMPTY_PARTICIPANT_ID,
        StoreError::EmptyDeviceId => crate::RuntimeDiagnosticErrorClass::EMPTY_DEVICE_ID,
        StoreError::EmptyUpdate => crate::RuntimeDiagnosticErrorClass::EMPTY_UPDATE,
        StoreError::SyncPayloadTooLarge => {
            crate::RuntimeDiagnosticErrorClass::SYNC_PAYLOAD_TOO_LARGE
        }
        StoreError::EmptyClientMutationId => {
            crate::RuntimeDiagnosticErrorClass::EMPTY_CLIENT_MUTATION_ID
        }
        StoreError::ClientMutationConflict => {
            crate::RuntimeDiagnosticErrorClass::CLIENT_MUTATION_CONFLICT
        }
        StoreError::EmptyEncryptionKey => crate::RuntimeDiagnosticErrorClass::EMPTY_ENCRYPTION_KEY,
        StoreError::EncryptionUnavailable { .. } => {
            crate::RuntimeDiagnosticErrorClass::ENCRYPTION_UNAVAILABLE
        }
        StoreError::InvalidEncryptionKey => {
            crate::RuntimeDiagnosticErrorClass::INVALID_ENCRYPTION_KEY
        }
        StoreError::InvalidEnvelope { .. } => crate::RuntimeDiagnosticErrorClass::INVALID_ENVELOPE,
        StoreError::SyncGateFailed { reason, .. } => {
            crate::diagnostics::runtime_store_gate_diagnostic_class(*reason)
        }
        StoreError::RetainedPublicationMismatch => {
            crate::RuntimeDiagnosticErrorClass::RETAINED_PUBLICATION_MISMATCH
        }
        StoreError::DeletedSurfaceStream => {
            crate::RuntimeDiagnosticErrorClass::DELETED_SURFACE_STREAM
        }
        StoreError::SyncLaneWindowExhausted => {
            crate::RuntimeDiagnosticErrorClass::SYNC_LANE_WINDOW_EXHAUSTED
        }
        StoreError::SyncSparseReceiptLimitExceeded => {
            crate::RuntimeDiagnosticErrorClass::SYNC_SPARSE_RECEIPT_LIMIT_EXCEEDED
        }
        StoreError::HeadAttestationCoverageExceeded => {
            crate::RuntimeDiagnosticErrorClass::HEAD_ATTESTATION_COVERAGE_EXCEEDED
        }
        StoreError::JoinerBaselineCoverageInvalid => {
            crate::RuntimeDiagnosticErrorClass::JOINER_BASELINE_COVERAGE_INVALID
        }
        StoreError::InvalidKeyingState => crate::RuntimeDiagnosticErrorClass::INVALID_SYNC_KEYING,
        StoreError::InvalidAuthorityState { .. } => {
            crate::RuntimeDiagnosticErrorClass::INVALID_SYNC_AUTHORITY
        }
        StoreError::DocumentLaneAuthorityGap(gap) => {
            crate::diagnostics::runtime_document_lane_authority_gap_class(*gap)
        }
        StoreError::RelayHistoryReplaced => {
            crate::RuntimeDiagnosticErrorClass::RELAY_HISTORY_REPLACED
        }
        StoreError::InvalidFileMaterializationState { .. } => {
            crate::RuntimeDiagnosticErrorClass::INVALID_FILE_MATERIALIZATION_STATE
        }
        StoreError::InvalidFileAuthorityState => {
            crate::RuntimeDiagnosticErrorClass::INVALID_FILE_AUTHORITY_STATE
        }
        StoreError::InvalidSpaceAuthorityState { .. } => {
            crate::RuntimeDiagnosticErrorClass::INVALID_SPACE_AUTHORITY_STATE
        }
        StoreError::InvalidSpaceMembershipState => {
            crate::RuntimeDiagnosticErrorClass::INVALID_SPACE_MEMBERSHIP_STATE
        }
        StoreError::InvalidSpaceRole => crate::RuntimeDiagnosticErrorClass::INVALID_SPACE_ROLE,
        StoreError::InvalidSpaceBillingState => {
            crate::RuntimeDiagnosticErrorClass::INVALID_SPACE_BILLING_STATE
        }
        StoreError::InvalidSpaceDeviceState => {
            crate::RuntimeDiagnosticErrorClass::INVALID_SPACE_DEVICE_STATE
        }
        StoreError::InvalidInviteAdmissionState { .. } => {
            crate::RuntimeDiagnosticErrorClass::INVALID_INVITE_ADMISSION_STATE
        }
        StoreError::InvalidTrustPinState => {
            crate::RuntimeDiagnosticErrorClass::INVALID_TRUST_PIN_STATE
        }
        StoreError::InvalidClerkKeyHistoryState { .. } => {
            crate::RuntimeDiagnosticErrorClass::INVALID_CLERK_KEY_HISTORY_STATE
        }
        StoreError::InvalidLocalAccountState | StoreError::LocalAccountBootstrapConflict => {
            crate::RuntimeDiagnosticErrorClass::INVALID_LOCAL_ACCOUNT_STATE
        }
        StoreError::InvalidVaultAuthorityState { .. } => {
            crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY_STATE
        }
        StoreError::DeviceRetired(reason) => device_retirement_diagnostic_class(*reason),
        StoreError::SequenceConflict { .. } => {
            crate::RuntimeDiagnosticErrorClass::SEQUENCE_CONFLICT
        }
        StoreError::NumericRange { field, .. } => {
            crate::RuntimeDiagnosticErrorClass::StoreRange(*field)
        }
        StoreError::SchemaRebaselineRequired => {
            crate::RuntimeDiagnosticErrorClass::SCHEMA_REBASELINE_REQUIRED
        }
        StoreError::SchemaMigrationManifestInvalid => {
            crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_MANIFEST_INVALID
        }
        StoreError::SchemaMigrationHistoryInvalid { .. } => {
            crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_HISTORY_INVALID
        }
        StoreError::SchemaMigrationVersionTooNew => {
            crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_VERSION_TOO_NEW
        }
        StoreError::StoreAlreadyExists => crate::RuntimeDiagnosticErrorClass::STORE_ALREADY_EXISTS,
        StoreError::StoreMissing => crate::RuntimeDiagnosticErrorClass::STORE_MISSING,
        StoreError::StoreUnavailable { .. } => {
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
        }
        StoreError::ProjectOutsideSpace => {
            crate::RuntimeDiagnosticErrorClass::PROJECT_OUTSIDE_SPACE
        }
        StoreError::Sqlite(failure, ..) => crate::SqliteFailureSite::StoreSqlite.class(*failure),
        StoreError::Validation(failure) => {
            super::store_failure_diagnostic_classes::store_validation_failure_diagnostic_class(
                *failure,
            )
        }
        StoreError::Serialization(failure) => {
            crate::RuntimeDiagnosticErrorClass::StoreSerialization(*failure)
        }
        StoreError::InvariantViolation(failure) => {
            crate::RuntimeDiagnosticErrorClass::StoreInvariant(*failure)
        }
        StoreError::Filesystem { operation, failure } => {
            super::store_failure_diagnostic_classes::store_filesystem_failure_diagnostic_class(
                *operation, *failure,
            )
        }
        StoreError::TimeFormat => crate::RuntimeDiagnosticErrorClass::STORE_TIME_FORMAT_FAILED,
    }
}

impl From<StoreError> for RuntimeStoreAccessError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}
