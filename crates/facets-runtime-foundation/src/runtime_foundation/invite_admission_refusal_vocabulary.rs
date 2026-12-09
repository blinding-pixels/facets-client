use facets_sync::RelayErrorClass;

use crate::{
    RuntimeCloudRelayConfigError, RuntimeStoreAccessError, RuntimeSyncStartError, SecurityFailure,
    SecurityFailureCode, SyncGateRefusal,
};

const SPACE_PLAN_ADMISSION_BLOCKS: [RelayErrorClass; 5] = [
    RelayErrorClass::MemberLimitExceeded,
    RelayErrorClass::SeatOverage,
    RelayErrorClass::SubscriptionLapsed,
    RelayErrorClass::EntitlementExpired,
    RelayErrorClass::EntitlementUnavailable,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InviteAdmissionRefusal {
    AccountBindingMismatch,
    AccountBindingRequired,
    AdmissionCatchUpPending,
    AdmissionLeaseCoolDown,
    AdmissionLeaseDeadline,
    AdmissionEpochHeldOnDevice,
    AdmissionLeaseHeld,
    CloudSessionUnavailable,
    DeviceAdmissionDenied,
    DeviceAuthorityRequired,
    FacetsRelayConfigInvalid,
    FacetsRelayUrlNotConfigured,
    InvalidAuthorityState,
    InvalidSpaceMembershipState,
    InviteInvalid,
    InviteRequired,
    IssuanceAdmissionPending,
    JoinContentSendPending,
    IssuanceAdmissionSuperseded,
    KeyPackageCredentialChainInvalid,
    KeyPackageIdentityInvalid,
    KeyPackageSigningKeyInvalid,
    LocalUnlockRequired,
    MembershipProofUnavailable,
    NumericRange,
    OpenmlsArtifactInvalid,
    OwnerAuthorityRequired,
    RecipientIdentityInvalid,
    RecipientIdentityPinMismatch,
    RecipientPinnedAccountAmbiguous,
    RecipientPinnedAccountEvidenceUnverifiable,
    RecipientPinnedAccountMismatch,
    RecipientKeyPackagePoolEmpty,
    RecipientMismatch,
    RelayConfigInvalid,
    RelayScopeBootstrapPending,
    RelaySettlementDenied,
    RelaySettlementInvalid,
    RelayUnavailable,
    RuntimeError,
    SpaceAuthorityRequired,
    StoreUnavailable,
    SyncAuthorityRequired,
    SyncKeyingRequired,
    SystemTimeUnavailable,
    Relay(RelayErrorClass),
    Gate(SyncGateRefusal),
}

impl InviteAdmissionRefusal {
    pub fn public_parent(&self) -> Self {
        match self {
            Self::Gate(refusal) => Self::Gate(refusal.public_parent()),
            refusal => refusal.clone(),
        }
    }

    pub fn as_str(&self) -> &'static str {
        self.public_parent().diagnostic_class().as_str()
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::AccountBindingMismatch => crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_MISMATCH,
            Self::AccountBindingRequired => crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
            Self::AdmissionCatchUpPending => crate::RuntimeDiagnosticErrorClass::ADMISSION_CATCH_UP_PENDING,
            Self::AdmissionLeaseCoolDown => crate::RuntimeDiagnosticErrorClass::ADMISSION_LEASE_COOL_DOWN,
            Self::AdmissionLeaseDeadline => crate::RuntimeDiagnosticErrorClass::ADMISSION_LEASE_DEADLINE,
            Self::AdmissionLeaseHeld => crate::RuntimeDiagnosticErrorClass::ADMISSION_LEASE_HELD,
            Self::AdmissionEpochHeldOnDevice => {
                crate::RuntimeDiagnosticErrorClass::ADMISSION_EPOCH_HELD_ON_DEVICE
            }
            Self::CloudSessionUnavailable => crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_UNAVAILABLE,
            Self::DeviceAdmissionDenied => crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
            Self::DeviceAuthorityRequired => crate::RuntimeDiagnosticErrorClass::DEVICE_AUTHORITY_REQUIRED,
            Self::FacetsRelayConfigInvalid => crate::RuntimeDiagnosticErrorClass::FACETS_RELAY_CONFIG_INVALID,
            Self::FacetsRelayUrlNotConfigured => crate::RuntimeDiagnosticErrorClass::FACETS_RELAY_URL_NOT_CONFIGURED,
            Self::InvalidAuthorityState => crate::RuntimeDiagnosticErrorClass::INVALID_AUTHORITY_STATE,
            Self::InvalidSpaceMembershipState => crate::RuntimeDiagnosticErrorClass::INVALID_SPACE_MEMBERSHIP_STATE,
            Self::InviteInvalid => crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
            Self::InviteRequired => crate::RuntimeDiagnosticErrorClass::INVITE_REQUIRED,
            Self::IssuanceAdmissionPending => crate::RuntimeDiagnosticErrorClass::INVITE_ISSUANCE_ADMISSION_PENDING,
            Self::JoinContentSendPending => crate::RuntimeDiagnosticErrorClass::JOIN_CONTENT_SEND_PENDING,
            Self::IssuanceAdmissionSuperseded => crate::RuntimeDiagnosticErrorClass::INVITE_ISSUANCE_ADMISSION_SUPERSEDED,
            Self::KeyPackageCredentialChainInvalid => crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_CREDENTIAL_CHAIN_INVALID,
            Self::KeyPackageIdentityInvalid => crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_IDENTITY_INVALID,
            Self::KeyPackageSigningKeyInvalid => crate::RuntimeDiagnosticErrorClass::INVITE_KEY_PACKAGE_SIGNING_KEY_INVALID,
            Self::LocalUnlockRequired => crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            Self::MembershipProofUnavailable => crate::RuntimeDiagnosticErrorClass::MEMBERSHIP_PROOF_UNAVAILABLE,
            Self::NumericRange => crate::RuntimeDiagnosticErrorClass::NUMERIC_RANGE,
            Self::OpenmlsArtifactInvalid => crate::RuntimeDiagnosticErrorClass::OPENMLS_ARTIFACT_INVALID,
            Self::OwnerAuthorityRequired => crate::RuntimeDiagnosticErrorClass::OWNER_AUTHORITY_REQUIRED,
            Self::RecipientIdentityInvalid => crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_IDENTITY_INVALID,
            Self::RecipientIdentityPinMismatch => crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_IDENTITY_PIN_MISMATCH,
            Self::RecipientPinnedAccountAmbiguous => crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_PINNED_ACCOUNT_AMBIGUOUS,
            Self::RecipientPinnedAccountEvidenceUnverifiable => {
                crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_PINNED_ACCOUNT_EVIDENCE_UNVERIFIABLE
            }
            Self::RecipientPinnedAccountMismatch => crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_PINNED_ACCOUNT_MISMATCH,
            Self::RecipientKeyPackagePoolEmpty => crate::RuntimeDiagnosticErrorClass::RECIPIENT_KEY_PACKAGE_POOL_EMPTY,
            Self::RecipientMismatch => crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_MISMATCH,
            Self::RelayConfigInvalid => crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_INVALID,
            Self::RelayScopeBootstrapPending => crate::RuntimeDiagnosticErrorClass::RELAY_SCOPE_BOOTSTRAP_PENDING,
            Self::RelaySettlementDenied => crate::RuntimeDiagnosticErrorClass::RELAY_SETTLEMENT_DENIED,
            Self::RelaySettlementInvalid => crate::RuntimeDiagnosticErrorClass::RELAY_SETTLEMENT_INVALID,
            Self::RelayUnavailable => crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
            Self::RuntimeError => crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR,
            Self::SpaceAuthorityRequired => crate::RuntimeDiagnosticErrorClass::SPACE_AUTHORITY_REQUIRED,
            Self::StoreUnavailable => crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            Self::SyncAuthorityRequired => crate::RuntimeDiagnosticErrorClass::SYNC_AUTHORITY_REQUIRED,
            Self::SyncKeyingRequired => crate::RuntimeDiagnosticErrorClass::SYNC_KEYING_REQUIRED,
            Self::SystemTimeUnavailable => crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            Self::Relay(class) => crate::diagnostics::runtime_relay_response_diagnostic_class(*class),
            Self::Gate(refusal) => refusal.diagnostic_class(),
        }
    }

    pub fn is_retryable(&self) -> bool {
        match self {
            Self::AdmissionCatchUpPending
            | Self::AdmissionLeaseCoolDown
            | Self::AdmissionLeaseDeadline
            | Self::AdmissionLeaseHeld
            | Self::AdmissionEpochHeldOnDevice
            | Self::CloudSessionUnavailable
            | Self::IssuanceAdmissionPending
            | Self::RelayUnavailable => true,
            Self::Gate(refusal) => refusal.is_retryable(),
            _ => false,
        }
    }

    pub fn awaits_account(&self) -> bool {
        matches!(self, Self::Relay(class) if class.awaits_account())
    }

    pub fn refused_after_duplicate_lookup(&self) -> bool {
        matches!(self, Self::Relay(class) if class.refused_after_duplicate_lookup())
    }

    pub fn class_refused_after_duplicate_lookup(error_class: &str) -> bool {
        RelayErrorClass::REFUSED_AFTER_DUPLICATE_LOOKUP
            .into_iter()
            .any(|class| class.as_str() == error_class)
    }

    pub fn is_space_plan_admission_block(&self) -> bool {
        matches!(self, Self::Relay(class) if SPACE_PLAN_ADMISSION_BLOCKS.contains(class))
    }

    pub fn stored_space_plan_admission_block(error_class: &str) -> Option<Self> {
        SPACE_PLAN_ADMISSION_BLOCKS
            .into_iter()
            .map(Self::Relay)
            .find(|block| block.as_str() == error_class)
    }

    pub fn is_member_limit_exceeded(&self) -> bool {
        matches!(self, Self::Relay(RelayErrorClass::MemberLimitExceeded))
    }
}

impl From<SyncGateRefusal> for InviteAdmissionRefusal {
    fn from(refusal: SyncGateRefusal) -> Self {
        Self::Gate(refusal)
    }
}

impl From<SecurityFailureCode> for InviteAdmissionRefusal {
    fn from(code: SecurityFailureCode) -> Self {
        Self::Gate(code.into())
    }
}

impl From<SecurityFailure> for InviteAdmissionRefusal {
    fn from(failure: SecurityFailure) -> Self {
        Self::Gate(failure.into())
    }
}

impl From<RuntimeStoreAccessError> for InviteAdmissionRefusal {
    fn from(error: RuntimeStoreAccessError) -> Self {
        Self::Gate(error.into())
    }
}

impl From<RuntimeSyncStartError> for InviteAdmissionRefusal {
    fn from(error: RuntimeSyncStartError) -> Self {
        Self::Gate(error.into())
    }
}

impl From<RelayErrorClass> for InviteAdmissionRefusal {
    fn from(class: RelayErrorClass) -> Self {
        Self::Relay(class)
    }
}

impl From<RuntimeCloudRelayConfigError> for InviteAdmissionRefusal {
    fn from(error: RuntimeCloudRelayConfigError) -> Self {
        match error {
            RuntimeCloudRelayConfigError::MissingRelayConfig => Self::FacetsRelayUrlNotConfigured,
            RuntimeCloudRelayConfigError::RelayConfig(_) => Self::FacetsRelayConfigInvalid,
            RuntimeCloudRelayConfigError::AccountVerification(error) => error.into(),
            RuntimeCloudRelayConfigError::CloudSession(error) => Self::Gate(error.into()),
        }
    }
}
