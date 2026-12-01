use facets_store::StoreError;

use crate::SecurityFailureCode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncGateRefusal {
    AccountBootstrapRequired,
    AccountFrozen,
    AccountLinkRequired,
    AccountSessionExpired,
    AccountSessionInvalid,
    AccountVerificationRequired,
    AccountVerificationUnavailable,
    BindingStatementRequired,
    CaptureDefaultSpaceUnavailable,
    CaptureThoughtIsNotSpaceScoped,
    CliGrantStale,
    CloudSessionDenied,
    CloudSessionExpired,
    CloudSessionInvalid,
    CloudSessionRequired,
    CloudSessionUnavailable,
    DeviceRevoked,
    DeviceSigningKeyUnavailable,
    DocumentLaneBaselineAlreadySettled,
    DocumentLaneBaselineAuthorityChanged,
    DocumentLaneBaselineAuthorityUnavailable,
    DocumentLaneBaselinePartInvalid,
    DocumentLaneBodyAuthenticationFailed,
    DocumentLaneBodyCanonicalizationInvalid,
    DocumentLaneBodyKindUnsupported,
    DocumentLaneBodyRequiresDocumentRoute,
    DocumentLaneBodySealFailed,
    DocumentLaneContentIdentityInvalid,
    DocumentLaneCoordinateRequired,
    DocumentLaneEnvelopeOversized,
    DocumentLaneEnvelopeShapeInvalid,
    DocumentLaneEpochKeyDerivationFailed,
    DocumentLaneEpochMismatch,
    DocumentLaneEpochSuperseded,
    DocumentLaneIneligibleBody,
    DocumentLaneProfileRequired,
    DocumentLaneRelayPositionRequired,
    DocumentLaneRemovedAuthorRow,
    DocumentLaneUnboundDocument,
    DocumentLaneUpdatePartCountInvalid,
    DocumentLaneUpdatePartInvalid,
    FileUploadCancelled,
    FileUploadUnfinished,
    GrantRevoked,
    InvalidAccountBinding,
    InvalidRole,
    InvalidSyncLocator,
    LocalStoreNotOpen,
    Locked,
    MemberLimitExceeded,
    MemberRevoked,
    MembershipTransitionStale,
    NativeReplayContentIdentityInvalid,
    OnboardingSessionUnavailable,
    OpenmlsRemoveMemberFailed,
    OpenmlsRoleUpdateFailed,
    OwnerTransferUnavailable,
    RecoveryPhraseDisplaySessionUnavailable,
    RelayConfigInvalid,
    RelayUnavailable,
    RemovalFreezeBoundaryInvalid,
    RemovalManifestSigningFailed,
    ReplaySpaceCapabilityAuthorizationFailed,
    RestorePendingRevalidation,
    RuntimeAccountBindingUnavailable,
    RuntimeBusy,
    RuntimeError,
    RuntimeMaterialMismatch,
    RuntimeMaterialRequired,
    RuntimePaused,
    RuntimeRecoveryProofUnavailable,
    RuntimeStateUnavailable,
    SpaceAuthorityRequired,
    SpaceClosureAuthorityCatchupPending,
    SpaceRelayHistoryStopped,
    SpaceClosureEvidenceMissing,
    SpaceMemberNotFound,
    SpacesReadModelUnavailable,
    StaleFileUploadJob,
    StoreFailed(GateFilesFailure),
    StructureUpdateEncodeFailed,
    SurfaceAcceptedEpochStale,
    SyncAcceptedEpochMismatch,
    SyncAuthorityInvalid,
    SyncAuthorityMismatch,
    SyncControlEnvelopeInvalid,
    SyncDeviceSigningKeyMismatch,
    SyncEnvelopeAuthoringFailed,
    SyncEnvelopeNotAuthorized,
    SyncKeyingStateMismatch,
    SyncOpenmlsOwnLeafSigningKeyMismatch,
    SyncOutboxReservedAuthorMismatch,
    SyncOutboxSpaceGrantAuthorizationFailed,
    SyncScopeBusy,
    SyncServiceUnavailable,
    Unavailable,
    UnknownSyncGate,
    SpaceGrantMismatch,
    SpaceGrantRequired,
    SpaceGrantUnavailable,
    Security(SecurityFailureCode),
    Store(
        facets_store::SyncGateReason,
        facets_store::StoreSyncGateCause,
    ),
    SyncAuthority(facets_sync::SyncAuthorityError),
    StoreFailure(GateStoreFailure),
    Files(GateFilesFailure),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateStoreFailure(StoreError);

impl GateStoreFailure {
    pub fn error(&self) -> &StoreError {
        &self.0
    }
}

impl SyncGateRefusal {
    pub fn public_parent(&self) -> Self {
        match self {
            Self::Store(reason, ..) => {
                Self::Store(*reason, facets_store::StoreSyncGateCause::Direct)
            }
            Self::StoreFailure(failure) => {
                Self::StoreFailure(GateStoreFailure(failure.error().public_parent()))
            }
            refusal => refusal.clone(),
        }
    }

    pub fn files_legacy_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        if let Self::Files(failure) | Self::StoreFailed(failure) = self {
            failure.public_class()
        } else if let Self::StoreFailure(failure) = self {
            super::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                &failure.error().public_parent(),
            )
        } else {
            self.diagnostic_class()
        }
    }

    pub fn as_str(&self) -> &'static str {
        self.public_class().as_str()
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        if let Self::Security(code) = self {
            code.security_failure_code_public_class()
        } else if let Self::Files(failure) | Self::StoreFailed(failure) = self {
            failure.public_class()
        } else if let Self::StoreFailure(failure) = self {
            super::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                &failure.error().public_parent(),
            )
        } else {
            self.diagnostic_class()
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::AccountBootstrapRequired => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BOOTSTRAP_REQUIRED
            }
            Self::AccountFrozen => crate::RuntimeDiagnosticErrorClass::ACCOUNT_FROZEN,
            Self::AccountLinkRequired => crate::RuntimeDiagnosticErrorClass::ACCOUNT_LINK_REQUIRED,
            Self::AccountSessionExpired => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_SESSION_EXPIRED
            }
            Self::AccountSessionInvalid => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_SESSION_INVALID
            }
            Self::AccountVerificationRequired => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_REQUIRED
            }
            Self::AccountVerificationUnavailable => {
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_UNAVAILABLE
            }
            Self::BindingStatementRequired => {
                crate::RuntimeDiagnosticErrorClass::BINDING_STATEMENT_REQUIRED
            }
            Self::CaptureDefaultSpaceUnavailable => {
                crate::RuntimeDiagnosticErrorClass::CAPTURE_DEFAULT_SPACE_UNAVAILABLE
            }
            Self::CaptureThoughtIsNotSpaceScoped => {
                crate::RuntimeDiagnosticErrorClass::CAPTURE_THOUGHT_IS_NOT_SPACE_SCOPED
            }
            Self::CliGrantStale => crate::RuntimeDiagnosticErrorClass::CLI_GRANT_STALE,
            Self::CloudSessionDenied => crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_DENIED,
            Self::CloudSessionExpired => crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_EXPIRED,
            Self::CloudSessionInvalid => crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_INVALID,
            Self::CloudSessionRequired => {
                crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_REQUIRED
            }
            Self::CloudSessionUnavailable => {
                crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_UNAVAILABLE
            }
            Self::DeviceRevoked => crate::RuntimeDiagnosticErrorClass::DEVICE_REVOKED,
            Self::DeviceSigningKeyUnavailable => {
                crate::RuntimeDiagnosticErrorClass::DEVICE_SIGNING_KEY_UNAVAILABLE
            }
            Self::DocumentLaneBaselineAlreadySettled => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BASELINE_ALREADY_SETTLED
            }
            Self::DocumentLaneBaselineAuthorityChanged => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BASELINE_AUTHORITY_CHANGED
            }
            Self::DocumentLaneBaselineAuthorityUnavailable => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BASELINE_AUTHORITY_UNAVAILABLE
            }
            Self::DocumentLaneBaselinePartInvalid => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BASELINE_PART_INVALID
            }
            Self::DocumentLaneBodyAuthenticationFailed => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BODY_AUTHENTICATION_FAILED
            }
            Self::DocumentLaneBodyCanonicalizationInvalid => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BODY_CANONICALIZATION_INVALID
            }
            Self::DocumentLaneBodyKindUnsupported => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BODY_KIND_UNSUPPORTED
            }
            Self::DocumentLaneBodyRequiresDocumentRoute => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BODY_REQUIRES_DOCUMENT_ROUTE
            }
            Self::DocumentLaneBodySealFailed => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_BODY_SEAL_FAILED
            }
            Self::DocumentLaneContentIdentityInvalid => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_CONTENT_IDENTITY_INVALID
            }
            Self::DocumentLaneCoordinateRequired => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_COORDINATE_REQUIRED
            }
            Self::DocumentLaneEnvelopeOversized => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_ENVELOPE_OVERSIZED
            }
            Self::DocumentLaneEnvelopeShapeInvalid => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_ENVELOPE_SHAPE_INVALID
            }
            Self::DocumentLaneEpochKeyDerivationFailed => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_EPOCH_KEY_DERIVATION_FAILED
            }
            Self::DocumentLaneEpochMismatch => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_EPOCH_MISMATCH
            }
            Self::DocumentLaneEpochSuperseded => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_EPOCH_SUPERSEDED
            }
            Self::DocumentLaneIneligibleBody => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_INELIGIBLE_BODY
            }
            Self::DocumentLaneProfileRequired => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_PROFILE_REQUIRED
            }
            Self::DocumentLaneRelayPositionRequired => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_RELAY_POSITION_REQUIRED
            }
            Self::DocumentLaneRemovedAuthorRow => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_REMOVED_AUTHOR_ROW
            }
            Self::DocumentLaneUnboundDocument => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_UNBOUND_DOCUMENT
            }
            Self::DocumentLaneUpdatePartCountInvalid => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_UPDATE_PART_COUNT_INVALID
            }
            Self::DocumentLaneUpdatePartInvalid => {
                crate::RuntimeDiagnosticErrorClass::DOCUMENT_LANE_UPDATE_PART_INVALID
            }
            Self::FileUploadCancelled => crate::RuntimeDiagnosticErrorClass::FILE_UPLOAD_CANCELLED,
            Self::FileUploadUnfinished => {
                crate::RuntimeDiagnosticErrorClass::FILE_UPLOAD_UNFINISHED
            }
            Self::GrantRevoked => crate::RuntimeDiagnosticErrorClass::GRANT_REVOKED,
            Self::InvalidAccountBinding => {
                crate::RuntimeDiagnosticErrorClass::INVALID_ACCOUNT_BINDING
            }
            Self::InvalidRole => crate::RuntimeDiagnosticErrorClass::INVALID_ROLE,
            Self::InvalidSyncLocator => crate::RuntimeDiagnosticErrorClass::INVALID_SYNC_LOCATOR,
            Self::LocalStoreNotOpen => crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN,
            Self::Locked => crate::RuntimeDiagnosticErrorClass::LOCKED,
            Self::MemberLimitExceeded => crate::RuntimeDiagnosticErrorClass::MEMBER_LIMIT_EXCEEDED,
            Self::MemberRevoked => crate::RuntimeDiagnosticErrorClass::MEMBER_REVOKED,
            Self::MembershipTransitionStale => {
                crate::RuntimeDiagnosticErrorClass::MEMBERSHIP_TRANSITION_STALE
            }
            Self::NativeReplayContentIdentityInvalid => {
                crate::RuntimeDiagnosticErrorClass::NATIVE_REPLAY_CONTENT_IDENTITY_INVALID
            }
            Self::OnboardingSessionUnavailable => {
                crate::RuntimeDiagnosticErrorClass::ONBOARDING_SESSION_UNAVAILABLE
            }
            Self::OpenmlsRemoveMemberFailed => {
                crate::RuntimeDiagnosticErrorClass::OPENMLS_REMOVE_MEMBER_FAILED
            }
            Self::OpenmlsRoleUpdateFailed => {
                crate::RuntimeDiagnosticErrorClass::OPENMLS_ROLE_UPDATE_FAILED
            }
            Self::OwnerTransferUnavailable => {
                crate::RuntimeDiagnosticErrorClass::OWNER_TRANSFER_UNAVAILABLE
            }
            Self::RecoveryPhraseDisplaySessionUnavailable => {
                crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_DISPLAY_SESSION_UNAVAILABLE
            }
            Self::RelayConfigInvalid => crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_INVALID,
            Self::RelayUnavailable => crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
            Self::RemovalFreezeBoundaryInvalid => {
                crate::RuntimeDiagnosticErrorClass::REMOVAL_FREEZE_BOUNDARY_INVALID
            }
            Self::RemovalManifestSigningFailed => {
                crate::RuntimeDiagnosticErrorClass::REMOVAL_MANIFEST_SIGNING_FAILED
            }
            Self::ReplaySpaceCapabilityAuthorizationFailed => {
                crate::RuntimeDiagnosticErrorClass::REPLAY_SPACE_CAPABILITY_AUTHORIZATION_FAILED
            }
            Self::RestorePendingRevalidation => {
                crate::RuntimeDiagnosticErrorClass::RESTORE_PENDING_REVALIDATION
            }
            Self::RuntimeAccountBindingUnavailable => {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_ACCOUNT_BINDING_UNAVAILABLE
            }
            Self::RuntimeBusy => crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
            Self::RuntimeError => crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR,
            Self::RuntimeMaterialMismatch => {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_MATERIAL_MISMATCH
            }
            Self::RuntimeMaterialRequired => {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_MATERIAL_REQUIRED
            }
            Self::RuntimePaused => crate::RuntimeDiagnosticErrorClass::RUNTIME_PAUSED,
            Self::RuntimeRecoveryProofUnavailable => {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_RECOVERY_PROOF_UNAVAILABLE
            }
            Self::RuntimeStateUnavailable => {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE
            }
            Self::SpaceAuthorityRequired => {
                crate::RuntimeDiagnosticErrorClass::SPACE_AUTHORITY_REQUIRED
            }
            Self::SpaceClosureAuthorityCatchupPending => {
                crate::RuntimeDiagnosticErrorClass::SPACE_CLOSURE_AUTHORITY_CATCHUP_PENDING
            }
            Self::SpaceRelayHistoryStopped => {
                crate::RuntimeDiagnosticErrorClass::SPACE_RELAY_HISTORY_STOPPED
            }
            Self::SpaceClosureEvidenceMissing => {
                crate::RuntimeDiagnosticErrorClass::SPACE_CLOSURE_EVIDENCE_MISSING
            }
            Self::SpaceMemberNotFound => crate::RuntimeDiagnosticErrorClass::SPACE_MEMBER_NOT_FOUND,
            Self::SpacesReadModelUnavailable => {
                crate::RuntimeDiagnosticErrorClass::SPACES_READ_MODEL_UNAVAILABLE
            }
            Self::StaleFileUploadJob => crate::RuntimeDiagnosticErrorClass::STALE_FILE_UPLOAD_JOB,
            Self::StoreFailed(failure) => failure.diagnostic_class(),
            Self::StructureUpdateEncodeFailed => {
                crate::RuntimeDiagnosticErrorClass::STRUCTURE_UPDATE_ENCODE_FAILED
            }
            Self::SurfaceAcceptedEpochStale => {
                crate::RuntimeDiagnosticErrorClass::SURFACE_ACCEPTED_EPOCH_STALE
            }
            Self::SyncAcceptedEpochMismatch => {
                crate::RuntimeDiagnosticErrorClass::SYNC_ACCEPTED_EPOCH_MISMATCH
            }
            Self::SyncAuthorityInvalid => {
                crate::RuntimeDiagnosticErrorClass::SYNC_AUTHORITY_INVALID
            }
            Self::SyncAuthorityMismatch => {
                crate::RuntimeDiagnosticErrorClass::SYNC_AUTHORITY_MISMATCH
            }
            Self::SyncControlEnvelopeInvalid => {
                crate::RuntimeDiagnosticErrorClass::SYNC_CONTROL_ENVELOPE_INVALID
            }
            Self::SyncDeviceSigningKeyMismatch => {
                crate::RuntimeDiagnosticErrorClass::SYNC_DEVICE_SIGNING_KEY_MISMATCH
            }
            Self::SyncEnvelopeAuthoringFailed => {
                crate::RuntimeDiagnosticErrorClass::SYNC_ENVELOPE_AUTHORING_FAILED
            }
            Self::SyncEnvelopeNotAuthorized => {
                crate::RuntimeDiagnosticErrorClass::SYNC_ENVELOPE_NOT_AUTHORIZED
            }
            Self::SyncKeyingStateMismatch => {
                crate::RuntimeDiagnosticErrorClass::SYNC_KEYING_STATE_MISMATCH
            }
            Self::SyncOpenmlsOwnLeafSigningKeyMismatch => {
                crate::RuntimeDiagnosticErrorClass::SYNC_OPENMLS_OWN_LEAF_SIGNING_KEY_MISMATCH
            }
            Self::SyncOutboxReservedAuthorMismatch => {
                crate::RuntimeDiagnosticErrorClass::SYNC_OUTBOX_RESERVED_AUTHOR_MISMATCH
            }
            Self::SyncOutboxSpaceGrantAuthorizationFailed => {
                crate::RuntimeDiagnosticErrorClass::SYNC_OUTBOX_WORKSPACE_GRANT_AUTHORIZATION_FAILED
            }
            Self::SyncScopeBusy => crate::RuntimeDiagnosticErrorClass::SYNC_SCOPE_BUSY,
            Self::SyncServiceUnavailable => {
                crate::RuntimeDiagnosticErrorClass::SYNC_SERVICE_UNAVAILABLE
            }
            Self::Unavailable => crate::RuntimeDiagnosticErrorClass::UNAVAILABLE,
            Self::UnknownSyncGate => crate::RuntimeDiagnosticErrorClass::UNKNOWN_SYNC_GATE,
            Self::SpaceGrantMismatch => {
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH
            }
            Self::SpaceGrantRequired => {
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_REQUIRED
            }
            Self::SpaceGrantUnavailable => {
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_UNAVAILABLE
            }
            Self::Security(code) => code.diagnostic_class(),
            Self::Store(reason, ..) => {
                crate::diagnostics::runtime_store_gate_diagnostic_class(*reason)
            }
            Self::SyncAuthority(error) => {
                crate::diagnostics::runtime_sync_authority_diagnostic_class(error)
            }
            Self::StoreFailure(failure) => {
                super::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                    failure.error(),
                )
            }
            Self::Files(failure) => failure.diagnostic_class(),
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::RuntimeBusy | Self::SyncServiceUnavailable)
    }
}

impl From<SecurityFailureCode> for SyncGateRefusal {
    fn from(code: SecurityFailureCode) -> Self {
        match code {
            SecurityFailureCode::StoreGate(reason) => {
                Self::Store(reason, facets_store::StoreSyncGateCause::Direct)
            }
            SecurityFailureCode::StoreAccess(error) => Self::from(*error),
            SecurityFailureCode::IdentityAssertionPublication(failure) => failure.into_refusal(),
            code => Self::Security(code),
        }
    }
}

impl From<crate::RuntimeStoreAccessError> for SyncGateRefusal {
    fn from(error: crate::RuntimeStoreAccessError) -> Self {
        match error {
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. } => Self::LocalStoreNotOpen,
            crate::RuntimeStoreAccessError::SyncGateFailed { reason, .. } => reason,
            crate::RuntimeStoreAccessError::Store(error) => Self::from_store_error(error),
        }
    }
}

impl SyncGateRefusal {
    fn from_store_error(error: StoreError) -> Self {
        match error {
            StoreError::SyncGateFailed { reason, cause } => Self::Store(reason, cause),
            StoreError::StoreUnavailable { .. } => {
                Self::Security(SecurityFailureCode::StoreUnavailable)
            }
            StoreError::InvalidAuthorityState { .. } => {
                Self::Security(SecurityFailureCode::InvalidSyncAuthority)
            }
            StoreError::SchemaRebaselineRequired => {
                Self::Security(SecurityFailureCode::SchemaRebaselineRequired)
            }
            StoreError::SchemaMigrationManifestInvalid => {
                Self::Security(SecurityFailureCode::SchemaMigrationManifestInvalid)
            }
            StoreError::SchemaMigrationHistoryInvalid { .. } => {
                Self::Security(SecurityFailureCode::SchemaMigrationHistoryInvalid)
            }
            StoreError::SchemaMigrationVersionTooNew => {
                Self::Security(SecurityFailureCode::SchemaMigrationVersionTooNew)
            }
            error @ (StoreError::Validation(_)
            | StoreError::Serialization(_)
            | StoreError::Filesystem { .. }
            | StoreError::TimeFormat
            | StoreError::InvariantViolation(_)) => Self::StoreFailed(
                super::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error)
                    .into(),
            ),
            error => Self::StoreFailure(GateStoreFailure(error)),
        }
    }
}

impl From<facets_sync::SyncAuthorityError> for SyncGateRefusal {
    fn from(error: facets_sync::SyncAuthorityError) -> Self {
        Self::SyncAuthority(error)
    }
}

#[cfg(any(test, feature = "test-support"))]
impl SyncGateRefusal {
    pub fn every_unit_for_tests() -> Vec<Self> {
        let units = vec![
            Self::AccountBootstrapRequired,
            Self::AccountFrozen,
            Self::AccountLinkRequired,
            Self::AccountSessionExpired,
            Self::AccountSessionInvalid,
            Self::AccountVerificationRequired,
            Self::AccountVerificationUnavailable,
            Self::BindingStatementRequired,
            Self::CaptureDefaultSpaceUnavailable,
            Self::CaptureThoughtIsNotSpaceScoped,
            Self::CliGrantStale,
            Self::CloudSessionDenied,
            Self::CloudSessionExpired,
            Self::CloudSessionInvalid,
            Self::CloudSessionRequired,
            Self::CloudSessionUnavailable,
            Self::DeviceRevoked,
            Self::DeviceSigningKeyUnavailable,
            Self::DocumentLaneBaselineAlreadySettled,
            Self::DocumentLaneBaselineAuthorityChanged,
            Self::DocumentLaneBaselineAuthorityUnavailable,
            Self::DocumentLaneBaselinePartInvalid,
            Self::DocumentLaneBodyAuthenticationFailed,
            Self::DocumentLaneBodyCanonicalizationInvalid,
            Self::DocumentLaneBodyKindUnsupported,
            Self::DocumentLaneBodyRequiresDocumentRoute,
            Self::DocumentLaneBodySealFailed,
            Self::DocumentLaneContentIdentityInvalid,
            Self::DocumentLaneCoordinateRequired,
            Self::DocumentLaneEnvelopeOversized,
            Self::DocumentLaneEnvelopeShapeInvalid,
            Self::DocumentLaneEpochKeyDerivationFailed,
            Self::DocumentLaneEpochMismatch,
            Self::DocumentLaneEpochSuperseded,
            Self::DocumentLaneIneligibleBody,
            Self::DocumentLaneProfileRequired,
            Self::DocumentLaneRelayPositionRequired,
            Self::DocumentLaneRemovedAuthorRow,
            Self::DocumentLaneUnboundDocument,
            Self::DocumentLaneUpdatePartCountInvalid,
            Self::DocumentLaneUpdatePartInvalid,
            Self::FileUploadCancelled,
            Self::FileUploadUnfinished,
            Self::GrantRevoked,
            Self::InvalidAccountBinding,
            Self::InvalidRole,
            Self::InvalidSyncLocator,
            Self::LocalStoreNotOpen,
            Self::Locked,
            Self::MemberLimitExceeded,
            Self::MemberRevoked,
            Self::MembershipTransitionStale,
            Self::NativeReplayContentIdentityInvalid,
            Self::OnboardingSessionUnavailable,
            Self::OpenmlsRemoveMemberFailed,
            Self::OpenmlsRoleUpdateFailed,
            Self::OwnerTransferUnavailable,
            Self::RecoveryPhraseDisplaySessionUnavailable,
            Self::RelayConfigInvalid,
            Self::RelayUnavailable,
            Self::RemovalFreezeBoundaryInvalid,
            Self::RemovalManifestSigningFailed,
            Self::ReplaySpaceCapabilityAuthorizationFailed,
            Self::RestorePendingRevalidation,
            Self::RuntimeAccountBindingUnavailable,
            Self::RuntimeBusy,
            Self::RuntimeError,
            Self::RuntimeMaterialMismatch,
            Self::RuntimeMaterialRequired,
            Self::RuntimePaused,
            Self::RuntimeRecoveryProofUnavailable,
            Self::RuntimeStateUnavailable,
            Self::SpaceAuthorityRequired,
            Self::SpaceClosureAuthorityCatchupPending,
            Self::SpaceRelayHistoryStopped,
            Self::SpaceClosureEvidenceMissing,
            Self::SpaceMemberNotFound,
            Self::SpacesReadModelUnavailable,
            Self::StaleFileUploadJob,
            Self::StructureUpdateEncodeFailed,
            Self::SurfaceAcceptedEpochStale,
            Self::SyncAcceptedEpochMismatch,
            Self::SyncAuthorityInvalid,
            Self::SyncAuthorityMismatch,
            Self::SyncControlEnvelopeInvalid,
            Self::SyncDeviceSigningKeyMismatch,
            Self::SyncEnvelopeAuthoringFailed,
            Self::SyncEnvelopeNotAuthorized,
            Self::SyncKeyingStateMismatch,
            Self::SyncOpenmlsOwnLeafSigningKeyMismatch,
            Self::SyncOutboxReservedAuthorMismatch,
            Self::SyncOutboxSpaceGrantAuthorizationFailed,
            Self::SyncScopeBusy,
            Self::SyncServiceUnavailable,
            Self::Unavailable,
            Self::UnknownSyncGate,
            Self::SpaceGrantMismatch,
            Self::SpaceGrantRequired,
            Self::SpaceGrantUnavailable,
        ];
        for unit in &units {
            match unit {
                Self::StoreFailed(_)
                | Self::Security(_)
                | Self::Store(..)
                | Self::SyncAuthority(_)
                | Self::StoreFailure(_)
                | Self::Files(_) => unreachable!("the listing holds unit refusals only"),
                Self::AccountBootstrapRequired => {}
                Self::AccountFrozen => {}
                Self::AccountLinkRequired => {}
                Self::AccountSessionExpired => {}
                Self::AccountSessionInvalid => {}
                Self::AccountVerificationRequired => {}
                Self::AccountVerificationUnavailable => {}
                Self::BindingStatementRequired => {}
                Self::CaptureDefaultSpaceUnavailable => {}
                Self::CaptureThoughtIsNotSpaceScoped => {}
                Self::CliGrantStale => {}
                Self::CloudSessionDenied => {}
                Self::CloudSessionExpired => {}
                Self::CloudSessionInvalid => {}
                Self::CloudSessionRequired => {}
                Self::CloudSessionUnavailable => {}
                Self::DeviceRevoked => {}
                Self::DeviceSigningKeyUnavailable => {}
                Self::DocumentLaneBaselineAlreadySettled => {}
                Self::DocumentLaneBaselineAuthorityChanged => {}
                Self::DocumentLaneBaselineAuthorityUnavailable => {}
                Self::DocumentLaneBaselinePartInvalid => {}
                Self::DocumentLaneBodyAuthenticationFailed => {}
                Self::DocumentLaneBodyCanonicalizationInvalid => {}
                Self::DocumentLaneBodyKindUnsupported => {}
                Self::DocumentLaneBodyRequiresDocumentRoute => {}
                Self::DocumentLaneBodySealFailed => {}
                Self::DocumentLaneContentIdentityInvalid => {}
                Self::DocumentLaneCoordinateRequired => {}
                Self::DocumentLaneEnvelopeOversized => {}
                Self::DocumentLaneEnvelopeShapeInvalid => {}
                Self::DocumentLaneEpochKeyDerivationFailed => {}
                Self::DocumentLaneEpochMismatch => {}
                Self::DocumentLaneEpochSuperseded => {}
                Self::DocumentLaneIneligibleBody => {}
                Self::DocumentLaneProfileRequired => {}
                Self::DocumentLaneRelayPositionRequired => {}
                Self::DocumentLaneRemovedAuthorRow => {}
                Self::DocumentLaneUnboundDocument => {}
                Self::DocumentLaneUpdatePartCountInvalid => {}
                Self::DocumentLaneUpdatePartInvalid => {}
                Self::FileUploadCancelled => {}
                Self::FileUploadUnfinished => {}
                Self::GrantRevoked => {}
                Self::InvalidAccountBinding => {}
                Self::InvalidRole => {}
                Self::InvalidSyncLocator => {}
                Self::LocalStoreNotOpen => {}
                Self::Locked => {}
                Self::MemberLimitExceeded => {}
                Self::MemberRevoked => {}
                Self::MembershipTransitionStale => {}
                Self::NativeReplayContentIdentityInvalid => {}
                Self::OnboardingSessionUnavailable => {}
                Self::OpenmlsRemoveMemberFailed => {}
                Self::OpenmlsRoleUpdateFailed => {}
                Self::OwnerTransferUnavailable => {}
                Self::RecoveryPhraseDisplaySessionUnavailable => {}
                Self::RelayConfigInvalid => {}
                Self::RelayUnavailable => {}
                Self::RemovalFreezeBoundaryInvalid => {}
                Self::RemovalManifestSigningFailed => {}
                Self::ReplaySpaceCapabilityAuthorizationFailed => {}
                Self::RestorePendingRevalidation => {}
                Self::RuntimeAccountBindingUnavailable => {}
                Self::RuntimeBusy => {}
                Self::RuntimeError => {}
                Self::RuntimeMaterialMismatch => {}
                Self::RuntimeMaterialRequired => {}
                Self::RuntimePaused => {}
                Self::RuntimeRecoveryProofUnavailable => {}
                Self::RuntimeStateUnavailable => {}
                Self::SpaceAuthorityRequired => {}
                Self::SpaceClosureAuthorityCatchupPending => {}
                Self::SpaceRelayHistoryStopped => {}
                Self::SpaceClosureEvidenceMissing => {}
                Self::SpaceMemberNotFound => {}
                Self::SpacesReadModelUnavailable => {}
                Self::StaleFileUploadJob => {}
                Self::StructureUpdateEncodeFailed => {}
                Self::SurfaceAcceptedEpochStale => {}
                Self::SyncAcceptedEpochMismatch => {}
                Self::SyncAuthorityInvalid => {}
                Self::SyncAuthorityMismatch => {}
                Self::SyncControlEnvelopeInvalid => {}
                Self::SyncDeviceSigningKeyMismatch => {}
                Self::SyncEnvelopeAuthoringFailed => {}
                Self::SyncEnvelopeNotAuthorized => {}
                Self::SyncKeyingStateMismatch => {}
                Self::SyncOpenmlsOwnLeafSigningKeyMismatch => {}
                Self::SyncOutboxReservedAuthorMismatch => {}
                Self::SyncOutboxSpaceGrantAuthorizationFailed => {}
                Self::SyncScopeBusy => {}
                Self::SyncServiceUnavailable => {}
                Self::Unavailable => {}
                Self::UnknownSyncGate => {}
                Self::SpaceGrantMismatch => {}
                Self::SpaceGrantRequired => {}
                Self::SpaceGrantUnavailable => {}
            }
        }
        units
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateFilesFailure {
    diagnostic_class: crate::RuntimeDiagnosticErrorClass,
    public_class: crate::RuntimeDiagnosticErrorClass,
}

impl GateFilesFailure {
    pub fn new(
        diagnostic_class: crate::RuntimeDiagnosticErrorClass,
        public_class: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            diagnostic_class,
            public_class,
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        self.diagnostic_class
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        self.public_class
    }
}

impl From<crate::RuntimeDiagnosticErrorClass> for GateFilesFailure {
    fn from(class: crate::RuntimeDiagnosticErrorClass) -> Self {
        Self::new(class, class)
    }
}
