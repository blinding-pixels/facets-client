#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundDenial {
    Locked,
    Unavailable,
    AccountBindingUnavailable,
    GrantRevoked,
    ProviderUnavailable,
}

impl BackgroundDenial {
    pub fn reason(&self) -> &'static str {
        self.diagnostic_class().as_str()
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        crate::SyncGateRefusal::from(*self).diagnostic_class()
    }
}

impl From<crate::BackgroundDenial> for crate::SyncGateRefusal {
    fn from(denial: crate::BackgroundDenial) -> Self {
        match denial {
            crate::BackgroundDenial::Locked => Self::Locked,
            crate::BackgroundDenial::Unavailable => Self::Unavailable,
            crate::BackgroundDenial::AccountBindingUnavailable => {
                Self::RuntimeAccountBindingUnavailable
            }
            crate::BackgroundDenial::GrantRevoked => Self::GrantRevoked,
            crate::BackgroundDenial::ProviderUnavailable => {
                Self::Security(crate::SecurityFailureCode::ProviderUnavailable)
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InviteHomeNotificationDetails {
    pub display_space_name: Option<String>,
    pub member_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictingCarrierNotificationDetails {
    pub author_device_id: String,
    pub epoch: u64,
    pub lane_sequence: u64,
}

pub struct ClaimedInviteProcessingCandidate {
    pub invite_id: String,
    pub space_id: facets_sync::SpaceId,
    pub invite_state: InviteState,
    pub inviter_account_subject: String,
    pub recipient_account_subject: Option<String>,
    pub claimed_by_participant_id: Option<String>,
    pub claimed_by_device_id: Option<String>,
    pub claimed_by_device_binding_id: Option<String>,
    pub expected_joiner_bootstrap_control_event_id: Option<String>,
}

use facets_store::InviteState;

use crate::runtime_foundation::command_status::{RuntimeCommandReport, RuntimeCommandStatus};
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveredInviteDiscoverySnapshot {
    pub attempted_at_unix_ms: u64,
    pub status: RuntimeCommandStatus,
    pub unavailable_reason: Option<&'static str>,
    pub relay_package_count: Option<usize>,
    pub materialized_invite_count: usize,
    pub packages: Vec<DeliveredInviteDiscoveryPackageSnapshot>,
}

impl DeliveredInviteDiscoverySnapshot {
    pub fn from_report(
        attempted_at_unix_ms: u64,
        command: &RuntimeCommandReport,
        relay_package_count: Option<usize>,
        materialized_invite_count: usize,
        packages: Vec<DeliveredInviteDiscoveryPackageSnapshot>,
    ) -> Self {
        Self {
            attempted_at_unix_ms,
            status: command.status,
            unavailable_reason: command
                .reason
                .map(crate::RuntimeDiagnosticErrorClass::as_str),
            relay_package_count,
            materialized_invite_count,
            packages,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveredInviteDiscoveryPackageSnapshot {
    pub envelope_id: String,
    pub recipient_claim_handle: String,
    pub state: DeliveredInviteDiscoveryPackageState,
    pub reason: Option<&'static str>,
}

impl DeliveredInviteDiscoveryPackageSnapshot {
    pub fn materialized(package: &crate::InviteRelayEnvelopePackage) -> Self {
        Self::new(
            package,
            DeliveredInviteDiscoveryPackageState::Materialized,
            None,
        )
    }

    pub fn already_materialized(package: &crate::InviteRelayEnvelopePackage) -> Self {
        Self::new(
            package,
            DeliveredInviteDiscoveryPackageState::AlreadyMaterialized,
            None,
        )
    }

    pub fn materialization_failed(
        package: &crate::InviteRelayEnvelopePackage,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self::new(
            package,
            DeliveredInviteDiscoveryPackageState::MaterializationFailed,
            Some(reason.as_str()),
        )
    }

    pub fn new(
        package: &crate::InviteRelayEnvelopePackage,
        state: DeliveredInviteDiscoveryPackageState,
        reason: Option<&'static str>,
    ) -> Self {
        Self {
            envelope_id: package.envelope_id.clone(),
            recipient_claim_handle: package.recipient_claim_handle.clone(),
            state,
            reason,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveredInviteDiscoveryPackageState {
    Materialized,
    AlreadyMaterialized,
    MaterializationFailed,
}

impl DeliveredInviteDiscoveryPackageState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Materialized => "materialized",
            Self::AlreadyMaterialized => "already-materialized",
            Self::MaterializationFailed => "materialization-failed",
        }
    }
}
