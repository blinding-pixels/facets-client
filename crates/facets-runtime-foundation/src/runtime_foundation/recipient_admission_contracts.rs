use facets_sync::RelayControlPlaneHeaders;
use std::fmt;
pub trait RecipientKeyPackagePoolTransport {
    type Error;

    fn publish_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        key_packages: Vec<RuntimeRecipientKeyPackagePublication>,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error>;

    fn consume_key_packages(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        owner: &crate::runtime_foundation::invite_package_transport_port::InviteEnvelopeOwnerSecret,
        target_facets_account_id: &str,
        envelope_id: &str,
        exclude_device_id: Option<&str>,
    ) -> Result<Vec<RuntimeConsumedRecipientKeyPackage>, Self::Error>;

    fn recipient_key_package_pool_status(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error>;

    fn purge_recipient_key_package_pool(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeRecipientKeyPackagePoolStatus, Self::Error>;

    fn devices_admitted_for_invite_envelope(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        envelope_id: &str,
    ) -> Result<Vec<String>, Self::Error>;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RuntimeRecipientKeyPackagePoolStatus {
    pub unconsumed_count: u32,
    pub held_key_package_ids: Vec<String>,
    pub unclaimed_last_resort_key_package_id: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeRecipientKeyPackagePublication {
    pub key_package_id: String,
    pub key_package_bytes: Vec<u8>,
}

impl fmt::Debug for RuntimeRecipientKeyPackagePublication {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RuntimeRecipientKeyPackagePublication")
            .field("key_package_id", &self.key_package_id)
            .field(
                "key_package_bytes",
                &format_args!("<redacted:{}>", self.key_package_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeConsumedRecipientKeyPackage {
    pub facets_account_id: String,
    pub device_id: String,
    pub key_package_id: String,
    pub key_package_bytes: Vec<u8>,
}

impl fmt::Debug for RuntimeConsumedRecipientKeyPackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RuntimeConsumedRecipientKeyPackage")
            .field("facets_account_id", &"<redacted>")
            .field("device_id", &"<redacted>")
            .field("key_package_id", &self.key_package_id)
            .field(
                "key_package_bytes",
                &format_args!("<redacted:{}>", self.key_package_bytes.len()),
            )
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RecipientKeyPackagePoolReplenishmentReport {
    pub published_count: u32,
    pub unavailable_reason: Option<&'static str>,
}

impl RecipientKeyPackagePoolReplenishmentReport {
    pub fn unavailable(reason: &'static str) -> Self {
        Self {
            published_count: 0,
            unavailable_reason: Some(reason),
        }
    }

    pub fn published(published_count: u32) -> Self {
        Self {
            published_count,
            unavailable_reason: None,
        }
    }
}

use crate::SecurityFailure;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecipientInviteAcceptanceStage {
    RequestValidation,
    LocalStore,
    RelayHealth,
    AccountAuthority,
    DeliveredMaterial,
    DeliveredPackage,
    ExistingIntent,
    InviteAuthority,
    InviterAssertion,
    EnvelopeVerification,
    ClaimLifecycle,
    ClaimantAssertion,
    RecipientBinding,
    DeviceAuthority,
    KeyPackageGeneration,
    ClaimPackageIssuance,
    AtomicIntentCommit,
}

impl RecipientInviteAcceptanceStage {
    pub const fn diagnostic_stage(self) -> crate::RuntimeDiagnosticStage {
        match self {
            Self::RequestValidation => crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
            Self::LocalStore => crate::RuntimeDiagnosticStage::LOCAL_STORE,
            Self::RelayHealth => crate::RuntimeDiagnosticStage::RELAY_HEALTH,
            Self::AccountAuthority => crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
            Self::DeliveredMaterial => crate::RuntimeDiagnosticStage::DELIVERED_MATERIAL,
            Self::DeliveredPackage => crate::RuntimeDiagnosticStage::DELIVERED_PACKAGE,
            Self::ExistingIntent => crate::RuntimeDiagnosticStage::EXISTING_INTENT,
            Self::InviteAuthority => crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            Self::InviterAssertion => crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
            Self::EnvelopeVerification => crate::RuntimeDiagnosticStage::ENVELOPE_VERIFICATION,
            Self::ClaimLifecycle => crate::RuntimeDiagnosticStage::CLAIM_LIFECYCLE,
            Self::ClaimantAssertion => crate::RuntimeDiagnosticStage::CLAIMANT_ASSERTION,
            Self::RecipientBinding => crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            Self::DeviceAuthority => crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
            Self::KeyPackageGeneration => crate::RuntimeDiagnosticStage::KEY_PACKAGE_GENERATION,
            Self::ClaimPackageIssuance => crate::RuntimeDiagnosticStage::CLAIM_PACKAGE_ISSUANCE,
            Self::AtomicIntentCommit => crate::RuntimeDiagnosticStage::ATOMIC_INTENT_COMMIT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecipientInviteAcceptanceFailure {
    stage: RecipientInviteAcceptanceStage,
    error_class: crate::RuntimeDiagnosticErrorClass,
    public_reason: crate::RuntimeDiagnosticErrorClass,
    retryable: bool,
    diagnostic_already_recorded: bool,
}

impl RecipientInviteAcceptanceFailure {
    pub const fn new(
        stage: RecipientInviteAcceptanceStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        public_reason: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) -> Self {
        Self {
            stage,
            error_class,
            public_reason,
            retryable,
            diagnostic_already_recorded: false,
        }
    }

    pub fn propagated(
        stage: RecipientInviteAcceptanceStage,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self::new(
            stage,
            reason,
            reason,
            recipient_acceptance_reason_is_retryable(reason),
        )
    }

    pub fn propagated_after_diagnostic(
        stage: RecipientInviteAcceptanceStage,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            diagnostic_already_recorded: true,
            ..Self::propagated(stage, reason)
        }
    }

    pub fn propagated_security(
        stage: RecipientInviteAcceptanceStage,
        error: &SecurityFailure,
    ) -> Self {
        let public_reason = error.code().security_failure_code_public_class();
        Self {
            diagnostic_already_recorded: error.diagnostic_already_recorded(),
            ..Self::new(
                stage,
                error.security_failure_diagnostic_class(),
                public_reason,
                recipient_acceptance_reason_is_retryable(public_reason),
            )
        }
    }

    pub const fn stage(self) -> RecipientInviteAcceptanceStage {
        self.stage
    }

    pub const fn error_class(self) -> crate::RuntimeDiagnosticErrorClass {
        self.error_class
    }

    pub const fn public_reason(self) -> crate::RuntimeDiagnosticErrorClass {
        self.public_reason
    }

    pub const fn retryable(self) -> bool {
        self.retryable
    }

    pub const fn diagnostic_already_recorded(self) -> bool {
        self.diagnostic_already_recorded
    }
}

pub(super) fn recipient_acceptance_reason_is_retryable(
    reason: crate::RuntimeDiagnosticErrorClass,
) -> bool {
    use crate::RuntimeDiagnosticErrorClass as Class;
    matches!(
        reason,
        Class::LOCAL_STORE_NOT_OPEN
            | Class::STORE_UNAVAILABLE
            | Class::PROVIDER_UNAVAILABLE
            | Class::ACCOUNT_VERIFICATION_UNAVAILABLE
            | Class::SYSTEM_TIME_UNAVAILABLE
            | Class::RUNTIME_BUSY
    )
}

use crate::runtime_foundation::spaces_membership_mutation_contracts::SpaceMembershipMutationOutcome;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectedAdmissionCompensation {
    Removal(SpaceMembershipMutationOutcome),
    Superseded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinerBootstrapControlOutcome {
    AdmissionControlPending { scanned: usize },
    InheritedParticipantAssertionPending,
    Applied { relay_sequence: u64 },
    DerivedStreamEnrollmentFailed(crate::RuntimeStoreAccessError),
    Refused,
}
