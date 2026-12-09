use crate::SpaceRefusalReasonDto;
use facets_runtime::{
    InviteAdmissionRefusal, RuntimeStoreAccessError, SecurityFailureCode, SpaceInviteMutationError,
    SpaceProjectMutationRefusal, SyncGateRefusal,
};
use facets_store::{StoreError, SyncGateReason};
use facets_sync::RelayErrorClass;
use serde::Serialize;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpaqueStoreErrorDto {
    pub reason: SpaceRefusalReasonDto,
    #[serde(skip)]
    #[cfg_attr(feature = "specta-types", specta(skip))]
    pub diagnostic: facets_runtime::RuntimeDiagnosticErrorClass,
}

pub fn error_from_runtime_store(
    runtime: &facets_runtime::FacetsRuntime,
    error: RuntimeStoreAccessError,
) -> OpaqueStoreErrorDto {
    OpaqueStoreErrorDto {
        reason: space_authority_refusal(runtime, &error).reason(),
        diagnostic: error.diagnostic_class(),
    }
}

pub(crate) fn opaque_store_host_fault(
    diagnostic: facets_runtime::RuntimeDiagnosticErrorClass,
) -> OpaqueStoreErrorDto {
    OpaqueStoreErrorDto {
        reason: SpaceRefusalReasonDto::Unavailable,
        diagnostic,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SpaceAuthorityRefusal {
    Denied(SpaceRefusalReasonDto),
    Unavailable(SpaceRefusalReasonDto),
}

impl SpaceAuthorityRefusal {
    pub(crate) fn reason(self) -> SpaceRefusalReasonDto {
        match self {
            Self::Denied(reason) | Self::Unavailable(reason) => reason,
        }
    }
}

pub(crate) fn space_authority_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    error: &RuntimeStoreAccessError,
) -> SpaceAuthorityRefusal {
    match error {
        RuntimeStoreAccessError::LocalStoreNotOpen {
            state: facets_runtime::LocalRuntimeState::Locked,
        } => SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::LocalStoreLocked),
        RuntimeStoreAccessError::LocalStoreNotOpen { .. } => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::LocalStoreNotOpen)
        }
        RuntimeStoreAccessError::SyncGateFailed { reason, .. } => {
            sync_gate_refusal_space_authority_refusal(runtime, reason)
        }
        RuntimeStoreAccessError::Store(store_error) => {
            store_error_space_authority_refusal(store_error)
        }
    }
}

pub(crate) fn space_invite_mutation_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    error: &SpaceInviteMutationError,
) -> SpaceAuthorityRefusal {
    match error {
        SpaceInviteMutationError::Access(error) => space_authority_refusal(runtime, error),
        SpaceInviteMutationError::Gate(refusal) => {
            sync_gate_refusal_space_authority_refusal(runtime, refusal)
        }
        SpaceInviteMutationError::Admission(refusal) => {
            invite_admission_space_authority_refusal(runtime, refusal)
        }
    }
}

pub(crate) fn space_project_mutation_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    refusal: &SpaceProjectMutationRefusal,
) -> SpaceAuthorityRefusal {
    match refusal {
        SpaceProjectMutationRefusal::Access(error) => space_authority_refusal(runtime, error),
        SpaceProjectMutationRefusal::Gate(refusal) => {
            sync_gate_refusal_space_authority_refusal(runtime, refusal)
        }
        SpaceProjectMutationRefusal::Store(error) => store_error_space_authority_refusal(error),
        SpaceProjectMutationRefusal::Busy(_) => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::AuthorityTransitionInProgress)
        }
        SpaceProjectMutationRefusal::AccessEvent(_)
        | SpaceProjectMutationRefusal::AuthorityBootstrapFailed
        | SpaceProjectMutationRefusal::ProjectOrderInvalid => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
        SpaceProjectMutationRefusal::DisplayNameRequired => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::DisplayNameRequired)
        }
        SpaceProjectMutationRefusal::ProjectOrderStale => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::ProjectOrderStale)
        }
        SpaceProjectMutationRefusal::ActiveMembershipForgetDenied => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::ActiveMembershipForgetDenied)
        }
        SpaceProjectMutationRefusal::SpaceCleanupInProgress => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::SpaceCleanupInProgress)
        }
        SpaceProjectMutationRefusal::AccountDeletionPending => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::AccountDeletionPending)
        }
    }
}

const fn device_retirement_space_refusal(
    reason: facets_store::DeviceRetirementReason,
) -> SpaceRefusalReasonDto {
    match reason {
        facets_store::DeviceRetirementReason::AccountDeleted => {
            SpaceRefusalReasonDto::AccountDeleted
        }
        facets_store::DeviceRetirementReason::SignedOutOfAccount => {
            SpaceRefusalReasonDto::DeviceSignedOutOfAccount
        }
    }
}

pub(crate) fn invite_admission_space_authority_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    refusal: &InviteAdmissionRefusal,
) -> SpaceAuthorityRefusal {
    match refusal {
        InviteAdmissionRefusal::Gate(refusal) => {
            sync_gate_refusal_space_authority_refusal(runtime, refusal)
        }
        InviteAdmissionRefusal::Relay(class) => relay_error_space_authority_refusal(*class),
        InviteAdmissionRefusal::AccountBindingMismatch
        | InviteAdmissionRefusal::AccountBindingRequired
        | InviteAdmissionRefusal::DeviceAdmissionDenied
        | InviteAdmissionRefusal::DeviceAuthorityRequired
        | InviteAdmissionRefusal::FacetsRelayConfigInvalid
        | InviteAdmissionRefusal::FacetsRelayUrlNotConfigured
        | InviteAdmissionRefusal::InvalidAuthorityState
        | InviteAdmissionRefusal::InvalidSpaceMembershipState
        | InviteAdmissionRefusal::IssuanceAdmissionSuperseded
        | InviteAdmissionRefusal::KeyPackageCredentialChainInvalid
        | InviteAdmissionRefusal::KeyPackageIdentityInvalid
        | InviteAdmissionRefusal::KeyPackageSigningKeyInvalid
        | InviteAdmissionRefusal::MembershipProofUnavailable
        | InviteAdmissionRefusal::NumericRange
        | InviteAdmissionRefusal::OpenmlsArtifactInvalid
        | InviteAdmissionRefusal::RecipientIdentityInvalid
        | InviteAdmissionRefusal::RecipientIdentityPinMismatch
        | InviteAdmissionRefusal::RecipientPinnedAccountAmbiguous
        | InviteAdmissionRefusal::RecipientPinnedAccountEvidenceUnverifiable
        | InviteAdmissionRefusal::RecipientPinnedAccountMismatch
        | InviteAdmissionRefusal::RecipientKeyPackagePoolEmpty
        | InviteAdmissionRefusal::RecipientMismatch
        | InviteAdmissionRefusal::RelayConfigInvalid
        | InviteAdmissionRefusal::RelaySettlementDenied
        | InviteAdmissionRefusal::RelaySettlementInvalid
        | InviteAdmissionRefusal::RuntimeError
        | InviteAdmissionRefusal::SpaceAuthorityRequired
        | InviteAdmissionRefusal::SyncAuthorityRequired
        | InviteAdmissionRefusal::SyncKeyingRequired
        | InviteAdmissionRefusal::SystemTimeUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
        InviteAdmissionRefusal::AdmissionCatchUpPending
        | InviteAdmissionRefusal::AdmissionLeaseCoolDown
        | InviteAdmissionRefusal::AdmissionLeaseDeadline
        | InviteAdmissionRefusal::AdmissionLeaseHeld
        | InviteAdmissionRefusal::AdmissionEpochHeldOnDevice
        | InviteAdmissionRefusal::IssuanceAdmissionPending
        | InviteAdmissionRefusal::JoinContentSendPending
        | InviteAdmissionRefusal::RelayScopeBootstrapPending => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::AuthorityTransitionInProgress)
        }
        InviteAdmissionRefusal::CloudSessionUnavailable
        | InviteAdmissionRefusal::RelayUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::ConnectionRequired)
        }
        InviteAdmissionRefusal::InviteInvalid | InviteAdmissionRefusal::InviteRequired => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::InviteNotOpen)
        }
        InviteAdmissionRefusal::LocalUnlockRequired => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::LocalStoreLocked)
        }
        InviteAdmissionRefusal::OwnerAuthorityRequired => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::OwnerAuthorityRequired)
        }
        InviteAdmissionRefusal::StoreUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::StoreUnavailable)
        }
    }
}

fn relay_error_space_authority_refusal(class: RelayErrorClass) -> SpaceAuthorityRefusal {
    match class {
        RelayErrorClass::RequestInvalid
        | RelayErrorClass::CloudSessionExpired
        | RelayErrorClass::DeviceRelinkRequired
        | RelayErrorClass::ScopeDenied
        | RelayErrorClass::ScopeClosed
        | RelayErrorClass::MemberRemoved
        | RelayErrorClass::EntitlementDenied
        | RelayErrorClass::SeatOverage
        | RelayErrorClass::StorageOverage
        | RelayErrorClass::RateLimited
        | RelayErrorClass::Conflict
        | RelayErrorClass::EpochReservationHeadMoved
        | RelayErrorClass::AdmissionFrozen
        | RelayErrorClass::SyncEpochSuperseded
        | RelayErrorClass::RelayBehind
        | RelayErrorClass::MembershipProofRequired
        | RelayErrorClass::AccountReconciliationRequired
        | RelayErrorClass::StaleQuotaReservation
        | RelayErrorClass::SyncLinkExpired
        | RelayErrorClass::NotFound
        | RelayErrorClass::ObjectNotDeleted
        | RelayErrorClass::ObjectUnavailable
        | RelayErrorClass::EntitlementUnavailable
        | RelayErrorClass::EntitlementPending
        | RelayErrorClass::LimitRejected
        | RelayErrorClass::UpdateRequired => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
        RelayErrorClass::AccountVerificationRequired => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::AccountVerificationRequired)
        }
        RelayErrorClass::Unavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::ConnectionRequired)
        }
        RelayErrorClass::SubscriptionLapsed | RelayErrorClass::EntitlementExpired => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::SubscriptionLapsed)
        }
        RelayErrorClass::MemberLimitExceeded => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::MemberLimitExceeded)
        }
    }
}

pub(crate) fn sync_gate_refusal_space_authority_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    refusal: &SyncGateRefusal,
) -> SpaceAuthorityRefusal {
    runtime
        .runtime_diagnostics_recorder()
        .record_runtime_local_failure(
            "local-bridge-dispatch",
            facets_runtime::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
            refusal.diagnostic_class(),
            refusal.is_retryable(),
        );
    match refusal {
        SyncGateRefusal::SpaceGrantRequired => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::GrantMissing)
        }
        SyncGateRefusal::SpaceGrantMismatch | SyncGateRefusal::GrantRevoked => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::GrantRevoked)
        }
        SyncGateRefusal::DeviceRevoked => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::DeviceRevoked)
        }
        SyncGateRefusal::MemberRevoked => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::MemberRevoked)
        }
        SyncGateRefusal::DocumentLaneEnvelopeOversized
        | SyncGateRefusal::DocumentLaneUpdatePartCountInvalid => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::DocumentTooLarge)
        }
        SyncGateRefusal::DocumentLaneIneligibleBody => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
        SyncGateRefusal::SurfaceAcceptedEpochStale => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::StaleAuthority)
        }
        SyncGateRefusal::Security(code) => security_failure_space_authority_refusal(runtime, code),
        SyncGateRefusal::Store(reason, ..) => store_gate_space_authority_refusal(*reason),
        SyncGateRefusal::SyncAuthority(error) => match error {
            facets_sync::SyncAuthorityError::ParticipantPublishDenied => {
                SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::SpacePublishDenied)
            }
            facets_sync::SyncAuthorityError::ParticipantRemoved => {
                SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::MemberRevoked)
            }
            facets_sync::SyncAuthorityError::DeviceRevoked => {
                SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::DeviceRevoked)
            }
            facets_sync::SyncAuthorityError::InvalidPublicData
            | facets_sync::SyncAuthorityError::PublicDataJsonIo
            | facets_sync::SyncAuthorityError::PublicDataJsonSyntax
            | facets_sync::SyncAuthorityError::PublicDataJsonData
            | facets_sync::SyncAuthorityError::PublicDataJsonEof
            | facets_sync::SyncAuthorityError::InvalidAuthorityState
            | facets_sync::SyncAuthorityError::MissingAuthorParticipantId
            | facets_sync::SyncAuthorityError::MissingAuthorDeviceId
            | facets_sync::SyncAuthorityError::MissingAuthorityFrontierId
            | facets_sync::SyncAuthorityError::MissingAuthorDeviceSignature
            | facets_sync::SyncAuthorityError::MalformedAuthorityFrontierId
            | facets_sync::SyncAuthorityError::MissingFrontierState
            | facets_sync::SyncAuthorityError::ScopeMismatch
            | facets_sync::SyncAuthorityError::StreamMismatch
            | facets_sync::SyncAuthorityError::FrontierEpochMismatch
            | facets_sync::SyncAuthorityError::UnknownAuthorityFrontier
            | facets_sync::SyncAuthorityError::AuthorityFrontierMismatch
            | facets_sync::SyncAuthorityError::ParticipantNotGranted
            | facets_sync::SyncAuthorityError::DeviceNotGranted
            | facets_sync::SyncAuthorityError::DeviceSignatureMismatch => {
                SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
            }
        },
        SyncGateRefusal::StoreFailure(failure) => {
            store_error_space_authority_refusal(failure.error())
        }
        SyncGateRefusal::Files(_)
        | SyncGateRefusal::AccountBootstrapRequired
        | SyncGateRefusal::AccountFrozen
        | SyncGateRefusal::AccountSessionExpired
        | SyncGateRefusal::AccountSessionInvalid
        | SyncGateRefusal::BindingStatementRequired
        | SyncGateRefusal::CaptureDefaultSpaceUnavailable
        | SyncGateRefusal::CaptureThoughtIsNotSpaceScoped
        | SyncGateRefusal::CloudSessionDenied
        | SyncGateRefusal::CloudSessionExpired
        | SyncGateRefusal::CloudSessionInvalid
        | SyncGateRefusal::CloudSessionRequired
        | SyncGateRefusal::DocumentLaneBaselineAlreadySettled
        | SyncGateRefusal::DocumentLaneBaselineAuthorityChanged
        | SyncGateRefusal::DocumentLaneBaselineAuthorityUnavailable
        | SyncGateRefusal::DocumentLaneBaselinePartInvalid
        | SyncGateRefusal::DocumentLaneBodyAuthenticationFailed
        | SyncGateRefusal::DocumentLaneBodyCanonicalizationInvalid
        | SyncGateRefusal::DocumentLaneBodyKindUnsupported
        | SyncGateRefusal::DocumentLaneBodyRequiresDocumentRoute
        | SyncGateRefusal::DocumentLaneBodySealFailed
        | SyncGateRefusal::DocumentLaneContentIdentityInvalid
        | SyncGateRefusal::DocumentLaneCoordinateRequired
        | SyncGateRefusal::DocumentLaneEnvelopeShapeInvalid
        | SyncGateRefusal::DocumentLaneEpochKeyDerivationFailed
        | SyncGateRefusal::DocumentLaneEpochMismatch
        | SyncGateRefusal::DocumentLaneEpochSuperseded
        | SyncGateRefusal::DocumentLaneProfileRequired
        | SyncGateRefusal::DocumentLaneRelayPositionRequired
        | SyncGateRefusal::DocumentLaneRemovedAuthorRow
        | SyncGateRefusal::DocumentLaneUnboundDocument
        | SyncGateRefusal::DocumentLaneUpdatePartInvalid
        | SyncGateRefusal::FileUploadCancelled
        | SyncGateRefusal::FileUploadUnfinished
        | SyncGateRefusal::InvalidAccountBinding
        | SyncGateRefusal::InvalidSyncLocator
        | SyncGateRefusal::NativeReplayContentIdentityInvalid
        | SyncGateRefusal::OnboardingSessionUnavailable
        | SyncGateRefusal::OpenmlsRemoveMemberFailed
        | SyncGateRefusal::OpenmlsRoleUpdateFailed
        | SyncGateRefusal::RecoveryPhraseDisplaySessionUnavailable
        | SyncGateRefusal::RelayConfigInvalid
        | SyncGateRefusal::RemovalFreezeBoundaryInvalid
        | SyncGateRefusal::RemovalManifestSigningFailed
        | SyncGateRefusal::ReplaySpaceCapabilityAuthorizationFailed
        | SyncGateRefusal::RestorePendingRevalidation
        | SyncGateRefusal::RuntimeAccountBindingUnavailable
        | SyncGateRefusal::RuntimeError
        | SyncGateRefusal::RuntimeMaterialMismatch
        | SyncGateRefusal::RuntimeMaterialRequired
        | SyncGateRefusal::RuntimeRecoveryProofUnavailable
        | SyncGateRefusal::RuntimeStateUnavailable
        | SyncGateRefusal::SpaceAuthorityRequired
        | SyncGateRefusal::SpaceClosureEvidenceMissing
        | SyncGateRefusal::SpacesReadModelUnavailable
        | SyncGateRefusal::StaleFileUploadJob
        | SyncGateRefusal::StoreFailed(_)
        | SyncGateRefusal::StructureUpdateEncodeFailed
        | SyncGateRefusal::SyncAcceptedEpochMismatch
        | SyncGateRefusal::SyncAuthorityInvalid
        | SyncGateRefusal::SyncAuthorityMismatch
        | SyncGateRefusal::SyncControlEnvelopeInvalid
        | SyncGateRefusal::SyncDeviceSigningKeyMismatch
        | SyncGateRefusal::SyncEnvelopeAuthoringFailed
        | SyncGateRefusal::SyncEnvelopeNotAuthorized
        | SyncGateRefusal::SyncKeyingStateMismatch
        | SyncGateRefusal::SyncOpenmlsOwnLeafSigningKeyMismatch
        | SyncGateRefusal::SyncOutboxReservedAuthorMismatch
        | SyncGateRefusal::SyncOutboxSpaceGrantAuthorizationFailed
        | SyncGateRefusal::Unavailable
        | SyncGateRefusal::UnknownSyncGate
        | SyncGateRefusal::SpaceGrantUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
        SyncGateRefusal::AccountLinkRequired => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::AccountLinkRequired)
        }
        SyncGateRefusal::AccountVerificationRequired
        | SyncGateRefusal::AccountVerificationUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::AccountVerificationRequired)
        }
        SyncGateRefusal::CliGrantStale => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::CliGrantStale)
        }
        SyncGateRefusal::CloudSessionUnavailable | SyncGateRefusal::RelayUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::ConnectionRequired)
        }
        SyncGateRefusal::DeviceSigningKeyUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::ProviderUnavailable)
        }
        SyncGateRefusal::InvalidRole => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::InvalidRole)
        }
        SyncGateRefusal::LocalStoreNotOpen => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::LocalStoreNotOpen)
        }
        SyncGateRefusal::Locked => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::LocalStoreLocked)
        }
        SyncGateRefusal::MemberLimitExceeded => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::MemberLimitExceeded)
        }
        SyncGateRefusal::MembershipTransitionStale => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::MembershipTransitionStale)
        }
        SyncGateRefusal::OwnerTransferUnavailable => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::OwnerTransferUnavailable)
        }
        SyncGateRefusal::RuntimeBusy
        | SyncGateRefusal::SpaceClosureAuthorityCatchupPending
        | SyncGateRefusal::SpaceRelayHistoryStopped
        | SyncGateRefusal::SyncScopeBusy => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::AuthorityTransitionInProgress)
        }
        SyncGateRefusal::RuntimePaused | SyncGateRefusal::SyncServiceUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::SyncServiceUnavailable)
        }
        SyncGateRefusal::SpaceMemberNotFound => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::SpaceMemberNotFound)
        }
    }
}

fn security_failure_space_authority_refusal(
    runtime: &facets_runtime::FacetsRuntime,
    code: &SecurityFailureCode,
) -> SpaceAuthorityRefusal {
    match code {
        SecurityFailureCode::SpacePublishDenied => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::SpacePublishDenied)
        }
        SecurityFailureCode::DeviceRetired(reason) => {
            SpaceAuthorityRefusal::Denied(device_retirement_space_refusal(*reason))
        }
        SecurityFailureCode::ProviderUnavailable
        | SecurityFailureCode::ProvisionedWrapProviderMismatch
        | SecurityFailureCode::ProvisionedWrapPortabilityMismatch
        | SecurityFailureCode::ProvisionedWrapVaultMismatch
        | SecurityFailureCode::ProvisionedWrapAccountMismatch
        | SecurityFailureCode::ProvisionedWrapMetadataInvalid
        | SecurityFailureCode::ProvisionedWrapDeviceMismatch
        | SecurityFailureCode::WrapBindingProviderMismatch
        | SecurityFailureCode::WrapBindingPortabilityMismatch
        | SecurityFailureCode::ProvisionedVaultMetadataInvalid
        | SecurityFailureCode::ProvisionedVaultRootLineageMismatch
        | SecurityFailureCode::RecoveryBindingSerializationIo
        | SecurityFailureCode::RecoveryBindingSerializationSyntax
        | SecurityFailureCode::RecoveryBindingSerializationData
        | SecurityFailureCode::RecoveryBindingSerializationEof => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::ProviderUnavailable)
        }
        SecurityFailureCode::StoreGate(reason) => store_gate_space_authority_refusal(*reason),
        SecurityFailureCode::StoreAccess(error) => space_authority_refusal(runtime, error),
        SecurityFailureCode::HostLocalRoot(_)
        | SecurityFailureCode::IdentityAssertionPublication(_)
        | SecurityFailureCode::AccountBindingMismatch
        | SecurityFailureCode::AccountBindingRequired
        | SecurityFailureCode::AccountMismatch
        | SecurityFailureCode::AuthorityEventConflict
        | SecurityFailureCode::DeliveredInviteStoreInvalid
        | SecurityFailureCode::DeliveredInviteStoreUnavailable
        | SecurityFailureCode::DeviceAdmissionAccountMismatch
        | SecurityFailureCode::DeviceAdmissionDenied
        | SecurityFailureCode::DeviceAdmissionDeviceMismatch
        | SecurityFailureCode::DeviceAdmissionExpired
        | SecurityFailureCode::DeviceAdmissionRequired
        | SecurityFailureCode::DeviceAdmissionRevoked
        | SecurityFailureCode::DeviceAdmissionSpaceMismatch
        | SecurityFailureCode::DeviceAuthorityRequired
        | SecurityFailureCode::DeviceMismatch
        | SecurityFailureCode::IdentityAssertionInvalid
        | SecurityFailureCode::IdentityAssertionRequired
        | SecurityFailureCode::InvalidFileAuthority
        | SecurityFailureCode::InvalidSyncAuthority
        | SecurityFailureCode::InvalidVaultAuthority
        | SecurityFailureCode::WrapBindingMetadataInvalid
        | SecurityFailureCode::WrapBindingVaultMismatch
        | SecurityFailureCode::BootstrapWrapMetadataVaultMismatch
        | SecurityFailureCode::BootstrapWrapManifestVaultMismatch
        | SecurityFailureCode::BootstrapWrapAccountMismatch
        | SecurityFailureCode::BootstrapWrapMetadataAccountMismatch
        | SecurityFailureCode::BootstrapWrapDeviceMismatch
        | SecurityFailureCode::BootstrapWrapLineageMismatch
        | SecurityFailureCode::BootstrapWrapManifestEntryMissing
        | SecurityFailureCode::BootstrapWrapMetadataInvalid
        | SecurityFailureCode::RecoveryBootstrapWrapProviderMismatch
        | SecurityFailureCode::RecoveryBootstrapWrapPortabilityMismatch
        | SecurityFailureCode::RecoveryBootstrapWrapMetadataVaultMismatch
        | SecurityFailureCode::RecoveryBootstrapWrapManifestVaultMismatch
        | SecurityFailureCode::RecoveryBootstrapWrapAccountMismatch
        | SecurityFailureCode::RecoveryBootstrapWrapMetadataAccountMismatch
        | SecurityFailureCode::RecoveryBootstrapWrapLineageMismatch
        | SecurityFailureCode::RecoveryBootstrapWrapManifestEntryMissing
        | SecurityFailureCode::RecoveryBootstrapWrapMetadataInvalid
        | SecurityFailureCode::DeviceBootstrapVaultMismatch
        | SecurityFailureCode::DeviceBootstrapDeviceMismatch
        | SecurityFailureCode::DeviceBootstrapWrapMissing
        | SecurityFailureCode::MainStoreBootstrapMetadataVaultMismatch
        | SecurityFailureCode::MainStoreBootstrapAccountVaultMismatch
        | SecurityFailureCode::MainStoreBootstrapDeviceVaultMismatch
        | SecurityFailureCode::MainStoreBootstrapStateVaultMismatch
        | SecurityFailureCode::MainStoreBootstrapAccountMismatch
        | SecurityFailureCode::MainStoreBootstrapDeviceMismatch
        | SecurityFailureCode::MainStoreBootstrapGenerationMismatch
        | SecurityFailureCode::MainStoreBootstrapLineageMismatch
        | SecurityFailureCode::TransferredMainStoreBootstrapMetadataVaultMismatch
        | SecurityFailureCode::TransferredMainStoreBootstrapAccountVaultMismatch
        | SecurityFailureCode::TransferredMainStoreBootstrapDeviceVaultMismatch
        | SecurityFailureCode::TransferredMainStoreBootstrapStateVaultMismatch
        | SecurityFailureCode::TransferredMainStoreBootstrapAccountMismatch
        | SecurityFailureCode::TransferredMainStoreBootstrapLineageMismatch
        | SecurityFailureCode::RecoveryGenerationManifestMissing
        | SecurityFailureCode::RecoveryBindingLineageMissing
        | SecurityFailureCode::UnlockPendingManifestRequiresCheckpoint
        | SecurityFailureCode::UnlockManifestRevoked
        | SecurityFailureCode::UnlockManifestWrapsMissing
        | SecurityFailureCode::UnlockRootLineageMismatch
        | SecurityFailureCode::UnlockMainStoreMetadataMissing
        | SecurityFailureCode::UnlockMainStoreAccountBindingMissing
        | SecurityFailureCode::UnlockMainStoreDeviceBindingMissing
        | SecurityFailureCode::UnlockMainStoreManifestStateMissing
        | SecurityFailureCode::RecoverySnapshotAccountMismatch
        | SecurityFailureCode::RecoverySnapshotVaultMismatch
        | SecurityFailureCode::RecoverySnapshotDeviceMismatch
        | SecurityFailureCode::RecoverySnapshotManifestMissing
        | SecurityFailureCode::PhraseVerificationManifestMissing
        | SecurityFailureCode::PhraseVerificationManifestRevoked
        | SecurityFailureCode::PhraseVerificationRootLineageMismatch
        | SecurityFailureCode::FreshRecoveryAccountMismatch
        | SecurityFailureCode::FreshRecoveryDeviceMismatch
        | SecurityFailureCode::RecoveredGenerationRefused(_)
        | SecurityFailureCode::VerifiedPhraseRecoveryAuthority(_)
        | SecurityFailureCode::RecoveryPersistenceManifestMissing
        | SecurityFailureCode::RecoveryPersistenceVaultMismatch
        | SecurityFailureCode::RecoveryTransferManifestStateMissing
        | SecurityFailureCode::ProvisionedVaultMismatch
        | SecurityFailureCode::GrantPersistenceDeviceBindingMissing
        | SecurityFailureCode::GrantRevocationDeviceBindingMissing
        | SecurityFailureCode::StoredGrantSpaceMissing
        | SecurityFailureCode::GrantMutationAccountBindingMissing
        | SecurityFailureCode::GrantMutationAccountMismatch
        | SecurityFailureCode::RecoveryBindingPublicKeyBase64(_)
        | SecurityFailureCode::InviteCapsuleOpenFailed
        | SecurityFailureCode::InviteDenied
        | SecurityFailureCode::InviteEmailMismatch
        | SecurityFailureCode::InviteOriginConflict
        | SecurityFailureCode::InviteRecipientMismatch
        | SecurityFailureCode::InviterIdentityAssertionStoreUnavailable
        | SecurityFailureCode::MainStoreMissing
        | SecurityFailureCode::OnboardingCompleteRequired
        | SecurityFailureCode::OpenmlsAddMemberFailed
        | SecurityFailureCode::OpenmlsMembershipObservationFailed
        | SecurityFailureCode::PortableRecoveryRequired
        | SecurityFailureCode::RecoveryPhraseConfirmationRequired
        | SecurityFailureCode::RecoveryPhraseMismatch
        | SecurityFailureCode::RecoveryPhraseUnavailable
        | SecurityFailureCode::RecoveryWrapBindingInvalid
        | SecurityFailureCode::RecoveryWrapBindingMismatch
        | SecurityFailureCode::ReplacementUnlockKeyUnavailable
        | SecurityFailureCode::SchemaMigrationHistoryInvalid
        | SecurityFailureCode::SchemaMigrationManifestInvalid
        | SecurityFailureCode::SchemaMigrationVersionTooNew
        | SecurityFailureCode::SchemaRebaselineRequired
        | SecurityFailureCode::SpaceDisplayNameRequired
        | SecurityFailureCode::SyncAuthorityRequired
        | SecurityFailureCode::SyncEpochMismatch
        | SecurityFailureCode::SyncHistoryReplaced
        | SecurityFailureCode::SyncKeyingRequired
        | SecurityFailureCode::SystemTimeUnavailable
        | SecurityFailureCode::TrustPinQuarantined
        | SecurityFailureCode::TrustPinStoreInvalid
        | SecurityFailureCode::TrustPinStoreUnavailable
        | SecurityFailureCode::VaultBackupRequired => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
        SecurityFailureCode::GrantMissing => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::GrantMissing)
        }
        SecurityFailureCode::SpaceCapabilityMismatch
        | SecurityFailureCode::SpaceCapabilityRequired => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::StaleAuthority)
        }
        SecurityFailureCode::InviteAlreadyPreAdmitted => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::InviteRoleConflict)
        }
        SecurityFailureCode::InviteConsumed
        | SecurityFailureCode::InviteExpired
        | SecurityFailureCode::InviteInvalid
        | SecurityFailureCode::InviteRequired
        | SecurityFailureCode::InviteRevoked
        | SecurityFailureCode::InviteSuperseded => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::InviteNotOpen)
        }
        SecurityFailureCode::OwnerAuthorityRequired => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::OwnerAuthorityRequired)
        }
        SecurityFailureCode::PlatformUnlockRequired => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::LocalStoreLocked)
        }
        SecurityFailureCode::FreshProofRequired => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::FreshProofRequired)
        }
        SecurityFailureCode::VaultBootstrapProvisionStagePoisoned
        | SecurityFailureCode::VaultBootstrapProvisionCommitPoisoned
        | SecurityFailureCode::VaultBootstrapRecoveryGenerationReadPoisoned
        | SecurityFailureCode::VaultBootstrapUnlockManifestReadPoisoned
        | SecurityFailureCode::VaultBootstrapUnlockGenerationCommitPoisoned
        | SecurityFailureCode::VaultBootstrapUnlockPendingDiscardPoisoned
        | SecurityFailureCode::VaultBootstrapBackgroundWrapPoisoned
        | SecurityFailureCode::BackgroundOpenKeyringUnavailable
        | SecurityFailureCode::VaultBootstrapRecoverySnapshotReadPoisoned
        | SecurityFailureCode::VaultBootstrapPhraseVerificationReadPoisoned
        | SecurityFailureCode::VaultBootstrapFreshRecoveryGenerationReadPoisoned
        | SecurityFailureCode::VaultBootstrapFreshRecoveryCommitPoisoned
        | SecurityFailureCode::StoreUnavailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::StoreUnavailable)
        }
    }
}

fn store_gate_space_authority_refusal(reason: SyncGateReason) -> SpaceAuthorityRefusal {
    match reason {
        SyncGateReason::DocumentFull => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::DocumentFull)
        }
        SyncGateReason::SpaceClosed => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::SpaceClosed)
        }
        SyncGateReason::SpaceClosing => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::SpaceClosing)
        }
        SyncGateReason::DocumentArriving => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::DocumentArriving)
        }
        SyncGateReason::DocumentsNotYetAvailable => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::DocumentsNotYetAvailable)
        }
        SyncGateReason::SpaceJoining => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::SpaceJoining)
        }
        SyncGateReason::DocumentLaneReceiptEnvelopeShapeInvalid
        | SyncGateReason::DocumentLaneReceiptRetainedPublicationInvalid
        | SyncGateReason::DuplicateLocator
        | SyncGateReason::PublicAuthorityMismatch
        | SyncGateReason::SpaceClosureArtifactConflict
        | SyncGateReason::StorageInspectionFailed
        | SyncGateReason::StorageWriteFailed
        | SyncGateReason::TerminalCommitAppliedPathDenied => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
    }
}

fn store_error_space_authority_refusal(error: &StoreError) -> SpaceAuthorityRefusal {
    match error {
        StoreError::SyncGateFailed { reason, .. } => store_gate_space_authority_refusal(*reason),
        StoreError::DeviceRetired(retirement) => {
            SpaceAuthorityRefusal::Denied(device_retirement_space_refusal(*retirement))
        }
        StoreError::SyncPayloadTooLarge => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::DocumentTooLarge)
        }
        StoreError::DeletedSurfaceStream => {
            SpaceAuthorityRefusal::Denied(SpaceRefusalReasonDto::DeletedSurfaceStream)
        }
        StoreError::StoreUnavailable { .. } => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::StoreUnavailable)
        }
        StoreError::Sqlite(facets_store::SqliteFailure::DiskFull, ..) => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::LocalStorageFull)
        }
        StoreError::SequenceConflict { .. } | StoreError::ClientMutationConflict => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
        StoreError::Sqlite(..)
        | StoreError::Validation(_)
        | StoreError::Serialization(_)
        | StoreError::Filesystem { .. }
        | StoreError::TimeFormat
        | StoreError::InvariantViolation(_)
        | StoreError::EmptyFileId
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
        | StoreError::EmptyClientMutationId
        | StoreError::EmptyEncryptionKey
        | StoreError::EncryptionUnavailable { .. }
        | StoreError::InvalidEncryptionKey
        | StoreError::InvalidEnvelope { .. }
        | StoreError::InvalidEnvelopeScopeClosedNotice(_)
        | StoreError::InvalidKeyingStateCrypto(_)
        | StoreError::InvalidFileMaterializationStateB2CleanupEnvelope(_)
        | StoreError::InvalidFileMaterializationStateB2SpaceNamespace(_)
        | StoreError::InvalidSpaceAuthorityStateScopeClosedNotice(_)
        | StoreError::InvalidInviteAdmissionStateCrypto(_)
        | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
        | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(_)
        | StoreError::RetainedPublicationMismatch
        | StoreError::SyncLaneWindowExhausted
        | StoreError::SyncSparseReceiptLimitExceeded
        | StoreError::HeadAttestationCoverageExceeded
        | StoreError::JoinerBaselineCoverageInvalid
        | StoreError::InvalidKeyingState
        | StoreError::InvalidAuthorityState { .. }
        | StoreError::DocumentLaneAuthorityGap(_)
        | StoreError::RelayHistoryReplaced
        | StoreError::InvalidFileMaterializationState { .. }
        | StoreError::InvalidFileAuthorityState
        | StoreError::InvalidSpaceAuthorityState { .. }
        | StoreError::InvalidSpaceMembershipState
        | StoreError::InvalidSpaceRole
        | StoreError::InvalidSpaceBillingState
        | StoreError::InvalidSpaceDeviceState
        | StoreError::InvalidInviteAdmissionState { .. }
        | StoreError::InvalidTrustPinState
        | StoreError::InvalidClerkKeyHistoryState { .. }
        | StoreError::InvalidLocalAccountState
        | StoreError::LocalAccountBootstrapConflict
        | StoreError::InvalidVaultAuthorityState { .. }
        | StoreError::NumericRange { .. }
        | StoreError::SchemaRebaselineRequired
        | StoreError::SchemaMigrationManifestInvalid
        | StoreError::SchemaMigrationHistoryInvalid { .. }
        | StoreError::SchemaMigrationVersionTooNew
        | StoreError::StoreAlreadyExists
        | StoreError::StoreMissing
        | StoreError::ProjectOutsideSpace => {
            SpaceAuthorityRefusal::Unavailable(SpaceRefusalReasonDto::Unavailable)
        }
    }
}
