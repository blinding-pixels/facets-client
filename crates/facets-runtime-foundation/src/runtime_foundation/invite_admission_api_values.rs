use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptSpaceInviteRequest {
    pub invite_id: String,
}

#[derive(PartialEq, Eq)]
pub struct AcceptDeliveredSpaceInvitePackageRequest {
    pub invite_id: String,
    pub delivered_envelope_package_bytes: Vec<u8>,
    pub claim_secret_preimage: Vec<u8>,
}

impl std::fmt::Debug for AcceptDeliveredSpaceInvitePackageRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AcceptDeliveredSpaceInvitePackageRequest")
            .field("invite_id", &self.invite_id)
            .field(
                "delivered_envelope_package_bytes",
                &format_args!("<redacted:{}>", self.delivered_envelope_package_bytes.len()),
            )
            .field(
                "claim_secret_preimage",
                &format_args!("<redacted:{}>", self.claim_secret_preimage.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct AcceptDeliveredSpaceInvitePackageReport {
    pub command: RuntimeCommandReport,
    pub claim_package_bytes: Option<Vec<u8>>,
    pub admission: Option<RecipientInviteAdmission>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecipientInviteAdmission {
    PreAdmitted,
    Claimed,
    AcceptOnAdmittedDevice { admitted_device_id: String },
    SentToOldDevice,
}

impl RecipientInviteAdmission {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::PreAdmitted => "pre-admitted",
            Self::Claimed => "claimed",
            Self::AcceptOnAdmittedDevice { .. } => "accept-on-admitted-device",
            Self::SentToOldDevice => "sent-to-old-device",
        }
    }
}

impl AcceptDeliveredSpaceInvitePackageReport {
    pub fn claimed(state: LocalRuntimeState, claim_package_bytes: Vec<u8>) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            claim_package_bytes: Some(claim_package_bytes),
            admission: Some(RecipientInviteAdmission::Claimed),
        }
    }

    pub fn pre_admitted(state: LocalRuntimeState) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            claim_package_bytes: None,
            admission: Some(RecipientInviteAdmission::PreAdmitted),
        }
    }

    pub fn accept_on_admitted_device(state: LocalRuntimeState, admitted_device_id: String) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            claim_package_bytes: None,
            admission: Some(RecipientInviteAdmission::AcceptOnAdmittedDevice {
                admitted_device_id,
            }),
        }
    }

    pub fn sent_to_old_device(state: LocalRuntimeState) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            claim_package_bytes: None,
            admission: Some(RecipientInviteAdmission::SentToOldDevice),
        }
    }

    pub fn unavailable(
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::unavailable(state, reason),
            claim_package_bytes: None,
            admission: None,
        }
    }
}

impl std::fmt::Debug for AcceptDeliveredSpaceInvitePackageReport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AcceptDeliveredSpaceInvitePackageReport")
            .field("command", &self.command)
            .field(
                "claim_package_bytes",
                &self
                    .claim_package_bytes
                    .as_ref()
                    .map(|bytes| format!("<redacted:{}>", bytes.len())),
            )
            .field("admission", &self.admission)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProcessDeliveredClaimPackageRequest {
    pub invite_id: String,
    pub delivered_envelope_package_bytes: Vec<u8>,
    pub claim_package_bytes: Vec<u8>,
    pub claimed_at_unix_ms: u64,
    pub claim_authority_event_id: String,
    pub process_authority_event_id: String,
    pub sibling_devices: Vec<facets_store::InvitedSiblingDevice>,
}

impl std::fmt::Debug for ProcessDeliveredClaimPackageRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProcessDeliveredClaimPackageRequest")
            .field("invite_id", &self.invite_id)
            .field(
                "delivered_envelope_package_bytes",
                &format_args!("<redacted:{}>", self.delivered_envelope_package_bytes.len()),
            )
            .field(
                "claim_package_bytes",
                &format_args!("<redacted:{}>", self.claim_package_bytes.len()),
            )
            .field("claimed_at_unix_ms", &self.claimed_at_unix_ms)
            .field("claim_authority_event_id", &self.claim_authority_event_id)
            .field("sibling_devices", &self.sibling_devices.len())
            .field(
                "process_authority_event_id",
                &self.process_authority_event_id,
            )
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveredClaimPackageGauntletStep {
    EnvelopeLookupAndLifecycle,
    ClaimSecretCommitment,
    ClaimantIdentityAssertion,
    PinAnchoredKeyPackage,
    ClaimantDeviceLiveState,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProcessDeliveredClaimPackageReport {
    pub command: RuntimeCommandReport,
    pub completed_steps: Vec<DeliveredClaimPackageGauntletStep>,
}

impl ProcessDeliveredClaimPackageReport {
    pub fn applied(
        state: LocalRuntimeState,
        completed_steps: Vec<DeliveredClaimPackageGauntletStep>,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::applied(state),
            completed_steps,
        }
    }

    pub fn unavailable(
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
        completed_steps: Vec<DeliveredClaimPackageGauntletStep>,
    ) -> Self {
        Self {
            command: RuntimeCommandReport::unavailable(state, reason),
            completed_steps,
        }
    }
}

impl std::fmt::Debug for ProcessDeliveredClaimPackageReport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProcessDeliveredClaimPackageReport")
            .field("command", &self.command)
            .field("completed_steps", &self.completed_steps)
            .finish()
    }
}
