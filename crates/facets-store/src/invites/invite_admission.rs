use crate::validation::required_text_is_invalid;
use crate::{
    normalize_optional_claim_handle, SpaceAuthorityState, SpaceDeviceState, SpaceMembershipState,
    SpaceRole, StoreError, StoredSpaceAuthorityRecord, StoredSpaceCapabilitySnapshot,
    StoredSpaceDeviceAuthorityRecord, StoredSpaceMemberAuthorityRecord,
};
use facets_crypto::OpenMlsPersistedEpoch;
use std::fmt;

pub const PENDING_EMAIL_INVITE_EXPIRY_MS: u64 = facets_crypto::FACETS_PENDING_INVITE_EXPIRY_MS;

pub const INVITE_MATERIAL_PRUNE_OUTCOME_MEMBERSHIP_ACTIVE: &str = "membership-active";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteState {
    Pending,
    PreAdmitted,
    Claimed,
    Revoked,
    Expired,
    Denied,
    Superseded,
    SpaceClosed,
    SentToOldDevice,
}

impl InviteState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::PreAdmitted => "pre-admitted",
            Self::Claimed => "claimed",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
            Self::Denied => "denied",
            Self::Superseded => "superseded",
            Self::SpaceClosed => "space-closed",
            Self::SentToOldDevice => "sent-to-old-device",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "pending" => Ok(Self::Pending),
            "pre-admitted" => Ok(Self::PreAdmitted),
            "claimed" => Ok(Self::Claimed),
            "revoked" => Ok(Self::Revoked),
            "expired" => Ok(Self::Expired),
            "denied" => Ok(Self::Denied),
            "superseded" => Ok(Self::Superseded),
            "space-closed" => Ok(Self::SpaceClosed),
            "sent-to-old-device" => Ok(Self::SentToOldDevice),
            _ => Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionState {
    Pending,
    Approved,
    Revoked,
    Expired,
    Denied,
}

impl AdmissionState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
            Self::Denied => "denied",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "pending" => Ok(Self::Pending),
            "approved" => Ok(Self::Approved),
            "revoked" => Ok(Self::Revoked),
            "expired" => Ok(Self::Expired),
            "denied" => Ok(Self::Denied),
            _ => Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AuthorityGrantSourceKind {
    InviteClaim,
    DeviceAdmissionApproval,
}

impl AuthorityGrantSourceKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::InviteClaim => "invite-claim",
            Self::DeviceAdmissionApproval => "device-admission-approval",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "invite-claim" => Ok(Self::InviteClaim),
            "device-admission-approval" => Ok(Self::DeviceAdmissionApproval),
            _ => Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            }),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviterAuthorityBinding {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub account_subject: String,
    pub accepted_epoch: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AuthorityActorBinding {
    pub participant_id: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub account_subject: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct IntendedRecipientBinding {
    pub account_subject: Option<String>,
    pub claim_handle: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewInviteAuthorityRecord {
    pub invite_id: String,
    pub space_id: facets_sync::SpaceId,
    pub role: SpaceRole,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub canonical_payload_hash: String,
    pub invite_state: InviteState,
    pub inviter_binding: InviterAuthorityBinding,
    pub actor_binding: AuthorityActorBinding,
    pub delegation_authority_event_id: Option<String>,
    pub expected_joiner_bootstrap_control_event_id: Option<String>,
    pub intended_recipient_binding: IntendedRecipientBinding,
    pub expires_at_unix_ms: u64,
    pub claimed_at_unix_ms: Option<u64>,
    pub claimed_by_participant_id: Option<String>,
    pub claimed_by_device_id: Option<String>,
    pub claimed_by_device_binding_id: Option<String>,
    pub claimed_by_device_signing_public_key: Option<Vec<u8>>,
    pub key_package_bytes: Option<Vec<u8>>,
    pub claimant_identity_assertion_bytes: Option<Vec<u8>>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredInviteAuthorityRecord {
    pub invite_id: String,
    pub space_id: facets_sync::SpaceId,
    pub role: SpaceRole,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub canonical_payload_hash: String,
    pub invite_state: InviteState,
    pub inviter_binding: InviterAuthorityBinding,
    pub actor_binding: AuthorityActorBinding,
    pub delegation_authority_event_id: Option<String>,
    pub expected_joiner_bootstrap_control_event_id: Option<String>,
    pub intended_recipient_binding: IntendedRecipientBinding,
    pub expires_at_unix_ms: u64,
    pub claimed_at_unix_ms: Option<u64>,
    pub claimed_by_participant_id: Option<String>,
    pub claimed_by_device_id: Option<String>,
    pub claimed_by_device_binding_id: Option<String>,
    pub claimed_by_device_signing_public_key: Option<Vec<u8>>,
    pub key_package_bytes: Option<Vec<u8>>,
    pub claimant_identity_assertion_bytes: Option<Vec<u8>>,
    pub membership_active_observed_at_unix_ms: Option<u64>,
    pub retained_material_prune_outcome: Option<String>,
    pub pruned_key_package_bytes_sha256: Option<String>,
    pub pruned_claimant_identity_assertion_bytes_sha256: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewDeliveredInviteRelayMaterial {
    pub invite_id: String,
    pub recipient_claim_handle: String,
    pub space_display_name: String,
    pub inviter_display_name: Option<String>,
    pub package_bytes: Vec<u8>,
    pub sealed_admission_welcome: Option<Vec<u8>>,
    pub pre_admitted: bool,
    pub uploaded_at_unix_ms: u64,
    pub consumed_at_unix_ms: Option<u64>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredDeliveredInviteRelayMaterial {
    pub invite_id: String,
    pub recipient_claim_handle: String,
    pub space_display_name: String,
    pub inviter_display_name: Option<String>,
    pub package_sha256: String,
    pub package_bytes: Vec<u8>,
    pub sealed_admission_welcome: Option<Vec<u8>>,
    pub pre_admitted: bool,
    pub uploaded_at_unix_ms: u64,
    pub consumed_at_unix_ms: Option<u64>,
    pub admission_completed_at_unix_ms: Option<u64>,
    pub materialized_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteRelayPackageUploadKind {
    AdmissionRejection,
    Envelope,
    Claim,
    DeviceAdmissionRequest,
    OpenInviteSeatRelease,
}

impl InviteRelayPackageUploadKind {
    pub const ALL: [Self; 5] = [
        Self::AdmissionRejection,
        Self::Envelope,
        Self::Claim,
        Self::DeviceAdmissionRequest,
        Self::OpenInviteSeatRelease,
    ];

    pub fn sent_without_active_space_grant(self) -> bool {
        match self {
            Self::AdmissionRejection
            | Self::Claim
            | Self::DeviceAdmissionRequest
            | Self::OpenInviteSeatRelease => true,
            Self::Envelope => false,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::AdmissionRejection => "admission-rejection",
            Self::Envelope => "envelope",
            Self::Claim => "claim",
            Self::DeviceAdmissionRequest => "device-admission-request",
            Self::OpenInviteSeatRelease => "open-invite-seat-release",
        }
    }

    pub fn from_label(value: &str) -> Result<Self, StoreError> {
        match value {
            "admission-rejection" => Ok(Self::AdmissionRejection),
            "envelope" => Ok(Self::Envelope),
            "claim" => Ok(Self::Claim),
            "device-admission-request" => Ok(Self::DeviceAdmissionRequest),
            "open-invite-seat-release" => Ok(Self::OpenInviteSeatRelease),
            _ => Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteRelayPackageUploadStatus {
    Pending,
    Publishing,
    Accepted,
    FailedRetryable,
    AwaitingRecipient,
    FailedTerminal,
}

impl InviteRelayPackageUploadStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Publishing => "publishing",
            Self::Accepted => "accepted",
            Self::FailedRetryable => "failed-retryable",
            Self::AwaitingRecipient => "awaiting-recipient",
            Self::FailedTerminal => "failed-terminal",
        }
    }

    pub fn from_label(value: &str) -> Result<Self, StoreError> {
        match value {
            "pending" => Ok(Self::Pending),
            "publishing" => Ok(Self::Publishing),
            "accepted" => Ok(Self::Accepted),
            "failed-retryable" => Ok(Self::FailedRetryable),
            "awaiting-recipient" => Ok(Self::AwaitingRecipient),
            "failed-terminal" => Ok(Self::FailedTerminal),
            _ => Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            }),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewInviteRelayPackageUpload {
    pub upload_id: String,
    pub package_kind: InviteRelayPackageUploadKind,
    pub invite_id: String,
    pub recipient_claim_handle: Option<String>,
    pub inviter_display_name: Option<String>,
    pub package_bytes: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredInviteRelayPackageUpload {
    pub upload_id: String,
    pub package_kind: InviteRelayPackageUploadKind,
    pub invite_id: String,
    pub recipient_claim_handle: Option<String>,
    pub inviter_display_name: Option<String>,
    pub package_sha256: String,
    pub package_bytes: Vec<u8>,
    pub status: InviteRelayPackageUploadStatus,
    pub attempt_count: u64,
    pub next_retry_unix_ms: Option<u64>,
    pub last_error_class: Option<String>,
    pub relay_claim_package_id: Option<u64>,
    pub accepted_at_unix_ms: Option<u64>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteRelayPackageUploadFailure {
    pub error_class: String,
    pub next_retry_unix_ms: Option<u64>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct VerifiedInviteMembershipActiveObservation {
    invite_id: String,
    observed_at_unix_ms: u64,
}

impl VerifiedInviteMembershipActiveObservation {
    pub fn invite_id(&self) -> &str {
        &self.invite_id
    }

    pub fn observed_at_unix_ms(&self) -> u64 {
        self.observed_at_unix_ms
    }
}

pub fn verify_invite_membership_active_observation(
    invite_id: &str,
    observed_at_unix_ms: u64,
    epoch: &OpenMlsPersistedEpoch,
    expected_claimant_leaf_signature_key: &[u8],
) -> Result<VerifiedInviteMembershipActiveObservation, StoreError> {
    if required_text_is_invalid(invite_id)
        || observed_at_unix_ms == 0
        || expected_claimant_leaf_signature_key.is_empty()
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let membership_active = facets_crypto::openmls_persisted_epoch_contains_member_signature_key(
        epoch,
        expected_claimant_leaf_signature_key,
    )
    .map_err(StoreError::InvalidInviteAdmissionStateCrypto)?;
    if !membership_active {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(VerifiedInviteMembershipActiveObservation {
        invite_id: invite_id.to_string(),
        observed_at_unix_ms,
    })
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredClaimedInviteAuthoritySummary {
    pub invite_id: String,
    pub space_id: facets_sync::SpaceId,
    pub role: SpaceRole,
    pub accepted_epoch: u64,
    pub invite_state: InviteState,
    pub inviter_binding: InviterAuthorityBinding,
    pub intended_recipient_binding: IntendedRecipientBinding,
    pub expected_joiner_bootstrap_control_event_id: Option<String>,
    pub expires_at_unix_ms: u64,
    pub claimed_at_unix_ms: Option<u64>,
    pub claimed_by_participant_id: Option<String>,
    pub claimed_by_device_id: Option<String>,
    pub claimed_by_device_binding_id: Option<String>,
    pub updated_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewDeviceAdmissionRequestRecord {
    pub request_id: String,
    pub space_id: facets_sync::SpaceId,
    pub requesting_account_subject: String,
    pub new_device_id: String,
    pub new_device_binding_id: String,
    pub new_device_signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
    pub last_known_device_sequence_frontier: Option<String>,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub canonical_payload_hash: String,
    pub admission_state: AdmissionState,
    pub expires_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredDeviceAdmissionRequestRecord {
    pub request_id: String,
    pub space_id: facets_sync::SpaceId,
    pub requesting_account_subject: String,
    pub new_device_id: String,
    pub new_device_binding_id: String,
    pub new_device_signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
    pub last_known_device_sequence_frontier: Option<String>,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub canonical_payload_hash: String,
    pub admission_state: AdmissionState,
    pub expires_at_unix_ms: u64,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewDeviceAdmissionApprovalRecord {
    pub approval_id: String,
    pub request_id: String,
    pub space_id: facets_sync::SpaceId,
    pub approved_account_subject: String,
    pub new_device_id: String,
    pub new_device_binding_id: String,
    pub new_device_signing_public_key: Vec<u8>,
    pub approved_device_sequence_frontier: Option<String>,
    pub approver_participant_id: String,
    pub approver_device_id: String,
    pub approver_device_binding_id: String,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub canonical_payload_hash: String,
    pub actor_binding: AuthorityActorBinding,
    pub delegation_authority_event_id: Option<String>,
    pub admission_state: AdmissionState,
    pub approved_at_unix_ms: Option<u64>,
    pub expires_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredDeviceAdmissionApprovalRecord {
    pub approval_id: String,
    pub request_id: String,
    pub space_id: facets_sync::SpaceId,
    pub approved_account_subject: String,
    pub new_device_id: String,
    pub new_device_binding_id: String,
    pub new_device_signing_public_key: Vec<u8>,
    pub approved_device_sequence_frontier: Option<String>,
    pub approver_participant_id: String,
    pub approver_device_id: String,
    pub approver_device_binding_id: String,
    pub accepted_epoch: u64,
    pub authority_event_id: String,
    pub canonical_payload_hash: String,
    pub actor_binding: AuthorityActorBinding,
    pub delegation_authority_event_id: Option<String>,
    pub admission_state: AdmissionState,
    pub approved_at_unix_ms: Option<u64>,
    pub expires_at_unix_ms: u64,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NewAuthorityGrantProvenanceRecord {
    pub source_kind: AuthorityGrantSourceKind,
    pub source_record_id: String,
    pub source_authority_event_id: String,
    pub claim_authority_event_id: Option<String>,
    pub space_id: facets_sync::SpaceId,
    pub minted_account_subject: String,
    pub minted_participant_id: Option<String>,
    pub minted_device_id: Option<String>,
    pub authorized_by_participant_id: String,
    pub authorized_by_device_id: String,
    pub accepted_epoch: u64,
    pub trust_pin_entry_id: Option<String>,
    pub trust_grade_at_approval: Option<String>,
    pub authority_generation_at_approval: Option<u64>,
    pub authority_frontier_id: Option<String>,
    pub device_sequence_frontier: Option<String>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredAuthorityGrantProvenanceRecord {
    pub provenance_id: u64,
    pub source_kind: AuthorityGrantSourceKind,
    pub source_record_id: String,
    pub source_authority_event_id: String,
    pub claim_authority_event_id: Option<String>,
    pub space_id: facets_sync::SpaceId,
    pub minted_account_subject: String,
    pub minted_participant_id: Option<String>,
    pub minted_device_id: Option<String>,
    pub authorized_by_participant_id: String,
    pub authorized_by_device_id: String,
    pub accepted_epoch: u64,
    pub trust_pin_entry_id: Option<String>,
    pub trust_grade_at_approval: Option<String>,
    pub authority_generation_at_approval: Option<u64>,
    pub authority_frontier_id: Option<String>,
    pub device_sequence_frontier: Option<String>,
    pub created_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteClaimTarget {
    Claimed,
    PreAdmitted,
}

impl InviteClaimTarget {
    pub(crate) fn recorded_invite_state(self) -> InviteState {
        match self {
            Self::Claimed => InviteState::Claimed,
            Self::PreAdmitted => InviteState::PreAdmitted,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviteClaimRequest {
    pub sibling_devices: Vec<InvitedSiblingDevice>,
    pub invite_id: String,
    pub claimant_account_subject: String,
    pub claimant_participant_id: String,
    pub claimant_device_id: String,
    pub claimant_device_binding_id: String,
    pub claimant_device_signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
    pub claimant_identity_assertion_bytes: Vec<u8>,
    pub claimant_profile_key: Vec<u8>,
    pub claimant_verified_email_claim_handles: Vec<String>,
    pub authority_event_id: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct InvitedSiblingDevice {
    pub device_id: String,
    pub device_binding_id: String,
    pub signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
}

impl fmt::Debug for InvitedSiblingDevice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InvitedSiblingDevice")
            .field("device_id", &self.device_id)
            .field("key_package_bytes", &self.key_package_bytes.len())
            .finish_non_exhaustive()
    }
}

#[derive(PartialEq, Eq)]
pub struct VerifiedDeliveredInviteAcceptanceIntent {
    pub claim: InviteClaimRequest,
    pub delivered_envelope_package_bytes: Vec<u8>,
    pub claimant_authority_generation: u64,
    pub openmls_key_package_state: crate::NewOpenMlsKeyPackageState,
    pub claim_package_upload: Option<NewInviteRelayPackageUpload>,
}

#[derive(PartialEq, Eq)]
pub struct StoredDeliveredInviteAcceptanceIntent {
    pub claim: InviteClaimResult,
    pub openmls_key_package_state: crate::StoredOpenMlsKeyPackageState,
    pub claim_package_upload: Option<StoredInviteRelayPackageUpload>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct InviteClaimResult {
    pub invite: StoredInviteAuthorityRecord,
    pub authority: Option<StoredSpaceAuthorityRecord>,
    pub member: Option<StoredSpaceMemberAuthorityRecord>,
    pub device: Option<StoredSpaceDeviceAuthorityRecord>,
    pub provenance: Option<StoredAuthorityGrantProvenanceRecord>,
    pub welcome_bytes: Vec<u8>,
    pub commit_bytes: Vec<u8>,
}

impl fmt::Debug for InviterAuthorityBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InviterAuthorityBinding")
            .field("space_id", &self.space_id)
            .field("participant_id", &redact_text(&self.participant_id))
            .field("device_id", &redact_text(&self.device_id))
            .field("device_binding_id", &redact_text(&self.device_binding_id))
            .field("account_subject", &redact_text(&self.account_subject))
            .field("accepted_epoch", &self.accepted_epoch)
            .finish()
    }
}

impl fmt::Debug for IntendedRecipientBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IntendedRecipientBinding")
            .field(
                "account_subject",
                &self.account_subject.as_deref().map(redact_text),
            )
            .field(
                "claim_handle",
                &self.claim_handle.as_deref().map(redact_text),
            )
            .finish()
    }
}

impl fmt::Debug for AuthorityActorBinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthorityActorBinding")
            .field("participant_id", &redact_text(&self.participant_id))
            .field("device_id", &redact_text(&self.device_id))
            .field("device_binding_id", &redact_text(&self.device_binding_id))
            .field("account_subject", &redact_text(&self.account_subject))
            .finish()
    }
}

impl fmt::Debug for NewInviteAuthorityRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewInviteAuthorityRecord")
            .field("invite_id", &self.invite_id)
            .field("space_id", &self.space_id)
            .field("accepted_epoch", &self.accepted_epoch)
            .field("authority_event_id", &self.authority_event_id)
            .field(
                "canonical_payload_hash",
                &redact_hash(&self.canonical_payload_hash),
            )
            .field("invite_state", &self.invite_state)
            .field("inviter_binding", &self.inviter_binding)
            .field("actor_binding", &self.actor_binding)
            .field(
                "delegation_authority_event_id",
                &self
                    .delegation_authority_event_id
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "expected_joiner_bootstrap_control_event_id",
                &self
                    .expected_joiner_bootstrap_control_event_id
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "intended_recipient_binding",
                &self.intended_recipient_binding,
            )
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field("claimed_at_unix_ms", &self.claimed_at_unix_ms)
            .field(
                "claimed_by_participant_id",
                &self.claimed_by_participant_id.as_deref().map(redact_text),
            )
            .field(
                "claimed_by_device_id",
                &self.claimed_by_device_id.as_deref().map(redact_text),
            )
            .field(
                "claimed_by_device_binding_id",
                &self
                    .claimed_by_device_binding_id
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "claimed_by_device_signing_public_key",
                &self
                    .claimed_by_device_signing_public_key
                    .as_deref()
                    .map(redact_bytes),
            )
            .field(
                "key_package_bytes",
                &self.key_package_bytes.as_deref().map(redact_bytes),
            )
            .field(
                "claimant_identity_assertion_bytes",
                &self
                    .claimant_identity_assertion_bytes
                    .as_deref()
                    .map(redact_bytes),
            )
            .finish()
    }
}

impl fmt::Debug for StoredInviteAuthorityRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredInviteAuthorityRecord")
            .field("invite_id", &self.invite_id)
            .field("space_id", &self.space_id)
            .field("accepted_epoch", &self.accepted_epoch)
            .field("authority_event_id", &self.authority_event_id)
            .field(
                "canonical_payload_hash",
                &redact_hash(&self.canonical_payload_hash),
            )
            .field("invite_state", &self.invite_state)
            .field("inviter_binding", &self.inviter_binding)
            .field("actor_binding", &self.actor_binding)
            .field(
                "delegation_authority_event_id",
                &self
                    .delegation_authority_event_id
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "expected_joiner_bootstrap_control_event_id",
                &self
                    .expected_joiner_bootstrap_control_event_id
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "intended_recipient_binding",
                &self.intended_recipient_binding,
            )
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field("claimed_at_unix_ms", &self.claimed_at_unix_ms)
            .field(
                "claimed_by_participant_id",
                &self.claimed_by_participant_id.as_deref().map(redact_text),
            )
            .field(
                "claimed_by_device_id",
                &self.claimed_by_device_id.as_deref().map(redact_text),
            )
            .field(
                "claimed_by_device_binding_id",
                &self
                    .claimed_by_device_binding_id
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "claimed_by_device_signing_public_key",
                &self
                    .claimed_by_device_signing_public_key
                    .as_deref()
                    .map(redact_bytes),
            )
            .field(
                "key_package_bytes",
                &self.key_package_bytes.as_deref().map(redact_bytes),
            )
            .field(
                "claimant_identity_assertion_bytes",
                &self
                    .claimant_identity_assertion_bytes
                    .as_deref()
                    .map(redact_bytes),
            )
            .field(
                "membership_active_observed_at_unix_ms",
                &self.membership_active_observed_at_unix_ms,
            )
            .field(
                "retained_material_prune_outcome",
                &self.retained_material_prune_outcome,
            )
            .field(
                "pruned_key_package_bytes_sha256",
                &self
                    .pruned_key_package_bytes_sha256
                    .as_deref()
                    .map(redact_hash),
            )
            .field(
                "pruned_claimant_identity_assertion_bytes_sha256",
                &self
                    .pruned_claimant_identity_assertion_bytes_sha256
                    .as_deref()
                    .map(redact_hash),
            )
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for NewDeliveredInviteRelayMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewDeliveredInviteRelayMaterial")
            .field("invite_id", &self.invite_id)
            .field(
                "recipient_claim_handle",
                &redact_text(&self.recipient_claim_handle),
            )
            .field("space_display_name", &redact_text(&self.space_display_name))
            .field(
                "inviter_display_name",
                &self.inviter_display_name.as_deref().map(redact_text),
            )
            .field("package_bytes", &redact_bytes(&self.package_bytes))
            .field("pre_admitted", &self.pre_admitted)
            .field("uploaded_at_unix_ms", &self.uploaded_at_unix_ms)
            .field("consumed_at_unix_ms", &self.consumed_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for StoredDeliveredInviteRelayMaterial {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredDeliveredInviteRelayMaterial")
            .field("invite_id", &self.invite_id)
            .field(
                "recipient_claim_handle",
                &redact_text(&self.recipient_claim_handle),
            )
            .field("space_display_name", &redact_text(&self.space_display_name))
            .field(
                "inviter_display_name",
                &self.inviter_display_name.as_deref().map(redact_text),
            )
            .field("package_sha256", &redact_hash(&self.package_sha256))
            .field("package_bytes", &redact_bytes(&self.package_bytes))
            .field("pre_admitted", &self.pre_admitted)
            .field("uploaded_at_unix_ms", &self.uploaded_at_unix_ms)
            .field("consumed_at_unix_ms", &self.consumed_at_unix_ms)
            .field("materialized_at_unix_ms", &self.materialized_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for NewInviteRelayPackageUpload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewInviteRelayPackageUpload")
            .field("upload_id", &self.upload_id)
            .field("package_kind", &self.package_kind)
            .field("invite_id", &self.invite_id)
            .field(
                "recipient_claim_handle",
                &self.recipient_claim_handle.as_deref().map(redact_text),
            )
            .field(
                "inviter_display_name",
                &self.inviter_display_name.as_deref().map(redact_text),
            )
            .field("package_bytes", &redact_bytes(&self.package_bytes))
            .finish()
    }
}

impl fmt::Debug for StoredInviteRelayPackageUpload {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredInviteRelayPackageUpload")
            .field("upload_id", &self.upload_id)
            .field("package_kind", &self.package_kind)
            .field("invite_id", &self.invite_id)
            .field(
                "recipient_claim_handle",
                &self.recipient_claim_handle.as_deref().map(redact_text),
            )
            .field(
                "inviter_display_name",
                &self.inviter_display_name.as_deref().map(redact_text),
            )
            .field("package_sha256", &redact_hash(&self.package_sha256))
            .field("package_bytes", &redact_bytes(&self.package_bytes))
            .field("status", &self.status)
            .field("attempt_count", &self.attempt_count)
            .field("next_retry_unix_ms", &self.next_retry_unix_ms)
            .field("last_error_class", &self.last_error_class)
            .field("relay_claim_package_id", &self.relay_claim_package_id)
            .field("accepted_at_unix_ms", &self.accepted_at_unix_ms)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for NewDeviceAdmissionRequestRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewDeviceAdmissionRequestRecord")
            .field("request_id", &self.request_id)
            .field("space_id", &self.space_id)
            .field(
                "requesting_account_subject",
                &redact_text(&self.requesting_account_subject),
            )
            .field("new_device_id", &redact_text(&self.new_device_id))
            .field(
                "new_device_binding_id",
                &redact_text(&self.new_device_binding_id),
            )
            .field(
                "new_device_signing_public_key",
                &redact_bytes(&self.new_device_signing_public_key),
            )
            .field("key_package_bytes", &redact_bytes(&self.key_package_bytes))
            .field(
                "last_known_device_sequence_frontier",
                &self
                    .last_known_device_sequence_frontier
                    .as_deref()
                    .map(redact_text),
            )
            .field("accepted_epoch", &self.accepted_epoch)
            .field("authority_event_id", &self.authority_event_id)
            .field(
                "canonical_payload_hash",
                &redact_hash(&self.canonical_payload_hash),
            )
            .field("admission_state", &self.admission_state)
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for StoredDeviceAdmissionRequestRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredDeviceAdmissionRequestRecord")
            .field("request_id", &self.request_id)
            .field("space_id", &self.space_id)
            .field(
                "requesting_account_subject",
                &redact_text(&self.requesting_account_subject),
            )
            .field("new_device_id", &redact_text(&self.new_device_id))
            .field(
                "new_device_binding_id",
                &redact_text(&self.new_device_binding_id),
            )
            .field(
                "new_device_signing_public_key",
                &redact_bytes(&self.new_device_signing_public_key),
            )
            .field("key_package_bytes", &redact_bytes(&self.key_package_bytes))
            .field(
                "last_known_device_sequence_frontier",
                &self
                    .last_known_device_sequence_frontier
                    .as_deref()
                    .map(redact_text),
            )
            .field("accepted_epoch", &self.accepted_epoch)
            .field("authority_event_id", &self.authority_event_id)
            .field(
                "canonical_payload_hash",
                &redact_hash(&self.canonical_payload_hash),
            )
            .field("admission_state", &self.admission_state)
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for NewDeviceAdmissionApprovalRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewDeviceAdmissionApprovalRecord")
            .field("approval_id", &self.approval_id)
            .field("request_id", &self.request_id)
            .field("space_id", &self.space_id)
            .field(
                "approved_account_subject",
                &redact_text(&self.approved_account_subject),
            )
            .field("new_device_id", &redact_text(&self.new_device_id))
            .field(
                "new_device_binding_id",
                &redact_text(&self.new_device_binding_id),
            )
            .field(
                "new_device_signing_public_key",
                &redact_bytes(&self.new_device_signing_public_key),
            )
            .field(
                "approved_device_sequence_frontier",
                &self
                    .approved_device_sequence_frontier
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "approver_participant_id",
                &redact_text(&self.approver_participant_id),
            )
            .field("approver_device_id", &redact_text(&self.approver_device_id))
            .field(
                "approver_device_binding_id",
                &redact_text(&self.approver_device_binding_id),
            )
            .field("accepted_epoch", &self.accepted_epoch)
            .field("authority_event_id", &self.authority_event_id)
            .field(
                "canonical_payload_hash",
                &redact_hash(&self.canonical_payload_hash),
            )
            .field("actor_binding", &self.actor_binding)
            .field(
                "delegation_authority_event_id",
                &self
                    .delegation_authority_event_id
                    .as_deref()
                    .map(redact_text),
            )
            .field("admission_state", &self.admission_state)
            .field("approved_at_unix_ms", &self.approved_at_unix_ms)
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for StoredDeviceAdmissionApprovalRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredDeviceAdmissionApprovalRecord")
            .field("approval_id", &self.approval_id)
            .field("request_id", &self.request_id)
            .field("space_id", &self.space_id)
            .field(
                "approved_account_subject",
                &redact_text(&self.approved_account_subject),
            )
            .field("new_device_id", &redact_text(&self.new_device_id))
            .field(
                "new_device_binding_id",
                &redact_text(&self.new_device_binding_id),
            )
            .field(
                "new_device_signing_public_key",
                &redact_bytes(&self.new_device_signing_public_key),
            )
            .field(
                "approved_device_sequence_frontier",
                &self
                    .approved_device_sequence_frontier
                    .as_deref()
                    .map(redact_text),
            )
            .field(
                "approver_participant_id",
                &redact_text(&self.approver_participant_id),
            )
            .field("approver_device_id", &redact_text(&self.approver_device_id))
            .field(
                "approver_device_binding_id",
                &redact_text(&self.approver_device_binding_id),
            )
            .field("accepted_epoch", &self.accepted_epoch)
            .field("authority_event_id", &self.authority_event_id)
            .field(
                "canonical_payload_hash",
                &redact_hash(&self.canonical_payload_hash),
            )
            .field("actor_binding", &self.actor_binding)
            .field(
                "delegation_authority_event_id",
                &self
                    .delegation_authority_event_id
                    .as_deref()
                    .map(redact_text),
            )
            .field("admission_state", &self.admission_state)
            .field("approved_at_unix_ms", &self.approved_at_unix_ms)
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for NewAuthorityGrantProvenanceRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NewAuthorityGrantProvenanceRecord")
            .field("source_kind", &self.source_kind)
            .field("source_record_id", &self.source_record_id)
            .field("source_authority_event_id", &self.source_authority_event_id)
            .field("claim_authority_event_id", &self.claim_authority_event_id)
            .field("space_id", &self.space_id)
            .field(
                "minted_account_subject",
                &redact_text(&self.minted_account_subject),
            )
            .field(
                "minted_participant_id",
                &self.minted_participant_id.as_deref().map(redact_text),
            )
            .field(
                "minted_device_id",
                &self.minted_device_id.as_deref().map(redact_text),
            )
            .field(
                "authorized_by_participant_id",
                &redact_text(&self.authorized_by_participant_id),
            )
            .field(
                "authorized_by_device_id",
                &redact_text(&self.authorized_by_device_id),
            )
            .field("accepted_epoch", &self.accepted_epoch)
            .field("trust_pin_entry_id", &self.trust_pin_entry_id)
            .field("trust_grade_at_approval", &self.trust_grade_at_approval)
            .field(
                "authority_generation_at_approval",
                &self.authority_generation_at_approval,
            )
            .field(
                "authority_frontier_id",
                &self.authority_frontier_id.as_deref().map(redact_text),
            )
            .field(
                "device_sequence_frontier",
                &self.device_sequence_frontier.as_deref().map(redact_text),
            )
            .finish()
    }
}

impl fmt::Debug for StoredAuthorityGrantProvenanceRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoredAuthorityGrantProvenanceRecord")
            .field("provenance_id", &self.provenance_id)
            .field("source_kind", &self.source_kind)
            .field("source_record_id", &self.source_record_id)
            .field("source_authority_event_id", &self.source_authority_event_id)
            .field("claim_authority_event_id", &self.claim_authority_event_id)
            .field("space_id", &self.space_id)
            .field(
                "minted_account_subject",
                &redact_text(&self.minted_account_subject),
            )
            .field(
                "minted_participant_id",
                &self.minted_participant_id.as_deref().map(redact_text),
            )
            .field(
                "minted_device_id",
                &self.minted_device_id.as_deref().map(redact_text),
            )
            .field(
                "authorized_by_participant_id",
                &redact_text(&self.authorized_by_participant_id),
            )
            .field(
                "authorized_by_device_id",
                &redact_text(&self.authorized_by_device_id),
            )
            .field("accepted_epoch", &self.accepted_epoch)
            .field("trust_pin_entry_id", &self.trust_pin_entry_id)
            .field("trust_grade_at_approval", &self.trust_grade_at_approval)
            .field(
                "authority_generation_at_approval",
                &self.authority_generation_at_approval,
            )
            .field(
                "authority_frontier_id",
                &self.authority_frontier_id.as_deref().map(redact_text),
            )
            .field(
                "device_sequence_frontier",
                &self.device_sequence_frontier.as_deref().map(redact_text),
            )
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

impl fmt::Debug for InviteClaimRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InviteClaimRequest")
            .field("invite_id", &self.invite_id)
            .field(
                "claimant_account_subject",
                &redact_text(&self.claimant_account_subject),
            )
            .field(
                "claimant_participant_id",
                &redact_text(&self.claimant_participant_id),
            )
            .field("claimant_device_id", &redact_text(&self.claimant_device_id))
            .field(
                "claimant_device_binding_id",
                &redact_text(&self.claimant_device_binding_id),
            )
            .field(
                "claimant_device_signing_public_key",
                &redact_bytes(&self.claimant_device_signing_public_key),
            )
            .field("key_package_bytes", &redact_bytes(&self.key_package_bytes))
            .field(
                "claimant_identity_assertion_bytes",
                &redact_bytes(&self.claimant_identity_assertion_bytes),
            )
            .field(
                "claimant_verified_email_claim_handles",
                &self
                    .claimant_verified_email_claim_handles
                    .iter()
                    .map(|handle| redact_text(handle))
                    .collect::<Vec<_>>(),
            )
            .field("authority_event_id", &self.authority_event_id)
            .finish()
    }
}

impl fmt::Debug for VerifiedDeliveredInviteAcceptanceIntent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VerifiedDeliveredInviteAcceptanceIntent")
            .field("claim", &self.claim)
            .field(
                "delivered_envelope_package_bytes",
                &redact_bytes(&self.delivered_envelope_package_bytes),
            )
            .field(
                "claimant_authority_generation",
                &self.claimant_authority_generation,
            )
            .field("openmls_key_package_state", &"<redacted>")
            .field("claim_package_upload", &self.claim_package_upload)
            .finish()
    }
}

impl fmt::Debug for InviteClaimResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InviteClaimResult")
            .field("invite", &self.invite)
            .field("authority", &self.authority)
            .field("member", &self.member)
            .field("device", &self.device)
            .field("provenance", &self.provenance)
            .field("welcome_bytes", &redact_bytes(&self.welcome_bytes))
            .field("commit_bytes", &redact_bytes(&self.commit_bytes))
            .finish()
    }
}

fn redact_text(value: &str) -> String {
    format!("<redacted:{}>", value.len())
}

fn redact_hash(value: &str) -> String {
    if value.is_empty() {
        "<redacted:0>".to_string()
    } else {
        format!("<redacted:{}>", value.len())
    }
}

fn redact_bytes(value: &[u8]) -> String {
    format!("<redacted:{} bytes>", value.len())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InviteAdmissionError {
    Store(StoreError),
    InviteRequired,
    InviteInvalid { cause: InviteInvalidCause },
    InviteInvalidCrypto(facets_crypto::EnvelopeCryptoError),
    InviteInvalidDeliveredInviteMaterial(facets_crypto::DeliveredInviteMaterialError),
    InviteInvalidCrossAccountClaimPackage(facets_crypto::CrossAccountClaimPackageError),
    InviteRecipientMismatch,
    InviteEmailMismatch,
    InviteRevoked,
    InviteExpired,
    InviteDenied,
    InviteSuperseded,
    InviteAlreadyPreAdmitted,
    DeviceAdmissionRequired,
    DeviceAdmissionAccountMismatch,
    DeviceAdmissionDeviceMismatch,
    DeviceAdmissionSpaceMismatch,
    DeviceAdmissionRevoked,
    DeviceAdmissionExpired,
    DeviceAdmissionDenied,
    DeviceAdmissionDeniedCrypto(facets_crypto::EnvelopeCryptoError),
    AdminAuthorityRequired { cause: InviteAdminAuthorityCause },
    AuthorityEventConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteInvalidCause {
    Direct,
    CanonicalPayloadEncode(serde_json::error::Category),
    ClaimEpoch(crate::AuthorityClaimEpochRejection),
    ValidateClaimantIdentityForInviteRefusal1,
    ValidateVerifiedDeliveredInviteRecordRefusal1,
    ValidateVerifiedDeliveredInviteRecordRefusal2,
    SaveInviteAuthorityRecordWithRelayPackageUploadToConnectionRefusal1,
    SaveInviteAuthorityRecordWithRelayPackageUploadToConnectionRefusal2,
    RecordVerifiedDeliveredInviteAcceptanceIntentToConnectionRefusal1,
    RecordVerifiedDeliveredInviteAcceptanceIntentToConnectionRefusal2,
    SaveVerifiedDeliveredInviteAuthorityRecordWithRelayMaterialToConnectionRefusal1,
    SaveInviteAuthorityRecordInConnectionWithAuthorizationRefusal1,
    SaveInviteAuthorityRecordInConnectionWithAuthorizationRefusal2,
    ClassifyPreAdmittedResendRefusal1,
    ClassifyPreAdmittedResendRefusal2,
    ClassifyPreAdmittedResendRefusal3,
    SignedInviteIssuedAtUnixMsRefusal1,
    RevertPreAdmittedInviteToIssuedInConnectionRefusal1,
    RevertPreAdmittedInviteToIssuedInConnectionRefusal2,
    ValidateClaimedInviteKeyPackageChainInConnectionRefusal1,
    ValidateClaimedInviteKeyPackageChainInConnectionRefusal2,
    ValidateClaimedInviteKeyPackageChainInConnectionRefusal3,
    ValidateClaimedInviteKeyPackageChainInConnectionRefusal4,
    ValidateClaimedInviteKeyPackageChainInConnectionRefusal5,
    ValidateClaimedInviteKeyPackageChainInConnectionRefusal6,
    ValidateClaimedInviteKeyPackageChainInConnectionRefusal7,
    ClaimInviteAuthorityInTransactionRefusal1,
    InviteClaimAuthorizationForRecipientAdmissionRefusal1,
    ValidateVerifiedDeliveredInviteAcceptanceIntentRefusal1,
    BindInviteCanonicalPayloadRefusal1,
    BindInviteCanonicalPayloadRefusal2,
    BindInviteCanonicalPayloadRefusal3,
    NormalizeOptionalClaimHandleRefusal1,
    NormalizeOptionalClaimHandleRefusal2,
    NormalizeOptionalClaimHandleRefusal3,
    NormalizeOptionalClaimHandleRefusal4,
    NormalizeOptionalClaimHandleRefusal5,
    ValidateInviteRecordRefusal1,
    ValidateInviteRecordRefusal2,
    ValidateInviteRecordRefusal3,
    ValidateInviteRecordRefusal4,
    ValidateInviteRecordRefusal5,
    ValidateInviteRecordRefusal6,
    ValidateInviteRecordRefusal7,
    ValidateInviteRecordRefusal8,
    ValidateInviteRecordRefusal9,
    ValidateInviteRecordRefusal10,
    ValidateSpaceSnapshotForInviteRefusal1,
    ValidateSpaceSnapshotForInviteRefusal3,
    ValidateSpaceSnapshotForInviteRefusal4,
    MapInviteTerminalRefusal1,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InviteAdminAuthorityCause {
    Direct,
    NewInviteSnapshot(Box<InviteAdmissionError>),
    NewDeviceApprovalSnapshot(Box<InviteAdmissionError>),
}

impl InviteAdmissionError {
    pub fn public_parent(&self) -> Self {
        match self {
            Self::InviteInvalid { .. } => Self::InviteInvalid {
                cause: InviteInvalidCause::Direct,
            },
            Self::AdminAuthorityRequired { .. } => Self::AdminAuthorityRequired {
                cause: InviteAdminAuthorityCause::Direct,
            },
            Self::InviteInvalidCrypto(_)
            | Self::InviteInvalidDeliveredInviteMaterial(_)
            | Self::InviteInvalidCrossAccountClaimPackage(_) => Self::InviteInvalid {
                cause: crate::InviteInvalidCause::Direct,
            },
            Self::DeviceAdmissionDeniedCrypto(_) => Self::DeviceAdmissionDenied,
            Self::Store(error) => Self::Store(error.public_parent()),
            error => error.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteAdmissionRejectionCause {
    InviteRecordMissing,
    LocalAccountNotPartyToInvite,
    ConflictingRejectionEvidence,
    InviterClaimNotApplicable,
    InviterAuthorityBindingMissing,
    InviterTrustQuarantined,
    InviterTrustPinMissing,
    InvitationTimeUnavailable,
    SignedEnvelopeUnverified,
    SignedEnvelopeBindingMismatch,
    RejectionSignatureUnverified,
    RecipientUploadNotPermitted,
    UploadBindingMismatch,
    InviterUploadMissing,
    ClaimantParticipantMissing,
}

impl InviteAdmissionRejectionCause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InviteRecordMissing => "rejection-invite-record-missing",
            Self::LocalAccountNotPartyToInvite => "rejection-local-account-not-party",
            Self::ConflictingRejectionEvidence => "rejection-evidence-conflict",
            Self::InviterClaimNotApplicable => "rejection-claim-not-applicable",
            Self::InviterAuthorityBindingMissing => "rejection-authority-binding-missing",
            Self::InviterTrustQuarantined => "rejection-inviter-trust-quarantined",
            Self::InviterTrustPinMissing => "rejection-inviter-trust-pin-missing",
            Self::InvitationTimeUnavailable => "rejection-invitation-time-unavailable",
            Self::SignedEnvelopeUnverified => "rejection-signed-envelope-unverified",
            Self::SignedEnvelopeBindingMismatch => "rejection-signed-envelope-binding-mismatch",
            Self::RejectionSignatureUnverified => "rejection-signature-unverified",
            Self::RecipientUploadNotPermitted => "rejection-recipient-upload-not-permitted",
            Self::UploadBindingMismatch => "rejection-upload-binding-mismatch",
            Self::InviterUploadMissing => "rejection-inviter-upload-missing",
            Self::ClaimantParticipantMissing => "rejection-claimant-participant-missing",
        }
    }
}

#[derive(Debug)]
pub enum InviteAdmissionRejectionError {
    SignedEnvelopeUnverified(facets_crypto::SignedInviteEnvelopeError),
    RejectionSignatureUnverified(facets_crypto::SignedInviteEnvelopeError),
    Store(StoreError),
    Invalid(InviteAdmissionRejectionCause),
}

impl From<StoreError> for InviteAdmissionRejectionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<rusqlite::Error> for InviteAdmissionRejectionError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(StoreError::from(error))
    }
}

impl From<InviteAdmissionRejectionCause> for InviteAdmissionRejectionError {
    fn from(cause: InviteAdmissionRejectionCause) -> Self {
        Self::Invalid(cause)
    }
}

impl From<StoreError> for InviteAdmissionError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

impl From<rusqlite::Error> for InviteAdmissionError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Store(StoreError::from(error))
    }
}

pub(crate) fn validate_claimant_identity_for_invite(
    snapshot: &StoredSpaceCapabilitySnapshot,
    request: &InviteClaimRequest,
) -> Result<(), InviteAdmissionError> {
    if snapshot.members.iter().any(|member| {
        member.account_subject == request.claimant_account_subject
            && member.membership_state == SpaceMembershipState::Active
    }) {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateClaimantIdentityForInviteRefusal1,
        });
    }

    if snapshot
        .members
        .iter()
        .any(|member| member.participant_id == request.claimant_participant_id)
        || snapshot.devices.iter().any(|device| {
            (device.device_id == request.claimant_device_id
                || device.device_binding_id == request.claimant_device_binding_id)
                && device.device_state == SpaceDeviceState::Active
                && device.admitted_at_epoch <= snapshot.authority.accepted_epoch
                && device
                    .revoked_at_epoch
                    .is_none_or(|epoch| snapshot.authority.accepted_epoch < epoch)
        })
    {
        return Err(InviteAdmissionError::Store(
            StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            },
        ));
    }

    Ok(())
}

pub(crate) fn validate_verified_delivered_invite_record(
    record: &NewInviteAuthorityRecord,
) -> Result<(), InviteAdmissionError> {
    crate::validate_invite_record(record)?;
    if record.invite_state != InviteState::Pending
        || record.intended_recipient_binding.account_subject.is_some()
        || record
            .intended_recipient_binding
            .claim_handle
            .as_deref()
            .is_none_or(required_text_is_invalid)
        || record.claimed_at_unix_ms.is_some()
        || record.claimed_by_participant_id.is_some()
        || record.claimed_by_device_id.is_some()
        || record.claimed_by_device_binding_id.is_some()
        || record.claimed_by_device_signing_public_key.is_some()
        || record.key_package_bytes.is_some()
        || record.claimant_identity_assertion_bytes.is_some()
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateVerifiedDeliveredInviteRecordRefusal1,
        });
    }
    if record.actor_binding.participant_id != record.inviter_binding.participant_id
        || record.actor_binding.device_id != record.inviter_binding.device_id
        || record.actor_binding.device_binding_id != record.inviter_binding.device_binding_id
        || record.actor_binding.account_subject != record.inviter_binding.account_subject
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ValidateVerifiedDeliveredInviteRecordRefusal2,
        });
    }
    Ok(())
}

pub(crate) fn validate_verified_delivered_stored_invite_record(
    record: &StoredInviteAuthorityRecord,
) -> Result<(), InviteAdmissionError> {
    validate_verified_delivered_invite_record(&NewInviteAuthorityRecord {
        invite_id: record.invite_id.clone(),
        space_id: record.space_id.clone(),
        role: record.role,
        accepted_epoch: record.accepted_epoch,
        authority_event_id: record.authority_event_id.clone(),
        canonical_payload_hash: record.canonical_payload_hash.clone(),
        invite_state: record.invite_state,
        inviter_binding: record.inviter_binding.clone(),
        actor_binding: record.actor_binding.clone(),
        delegation_authority_event_id: record.delegation_authority_event_id.clone(),
        expected_joiner_bootstrap_control_event_id: record
            .expected_joiner_bootstrap_control_event_id
            .clone(),
        intended_recipient_binding: record.intended_recipient_binding.clone(),
        expires_at_unix_ms: record.expires_at_unix_ms,
        claimed_at_unix_ms: record.claimed_at_unix_ms,
        claimed_by_participant_id: record.claimed_by_participant_id.clone(),
        claimed_by_device_id: record.claimed_by_device_id.clone(),
        claimed_by_device_binding_id: record.claimed_by_device_binding_id.clone(),
        claimed_by_device_signing_public_key: record.claimed_by_device_signing_public_key.clone(),
        key_package_bytes: record.key_package_bytes.clone(),
        claimant_identity_assertion_bytes: record.claimant_identity_assertion_bytes.clone(),
    })
}

pub(crate) fn validate_loaded_invite_record(
    record: StoredInviteAuthorityRecord,
) -> Result<StoredInviteAuthorityRecord, StoreError> {
    if invite_record_has_pruned_retained_material(&record) {
        validate_pruned_loaded_invite_record(&record)?;
        return Ok(record);
    }
    crate::validate_invite_record(&NewInviteAuthorityRecord {
        invite_id: record.invite_id.clone(),
        space_id: record.space_id.clone(),
        role: record.role,
        accepted_epoch: record.accepted_epoch,
        authority_event_id: record.authority_event_id.clone(),
        canonical_payload_hash: record.canonical_payload_hash.clone(),
        invite_state: record.invite_state,
        inviter_binding: record.inviter_binding.clone(),
        actor_binding: record.actor_binding.clone(),
        delegation_authority_event_id: record.delegation_authority_event_id.clone(),
        expected_joiner_bootstrap_control_event_id: record
            .expected_joiner_bootstrap_control_event_id
            .clone(),
        intended_recipient_binding: record.intended_recipient_binding.clone(),
        expires_at_unix_ms: record.expires_at_unix_ms,
        claimed_at_unix_ms: record.claimed_at_unix_ms,
        claimed_by_participant_id: record.claimed_by_participant_id.clone(),
        claimed_by_device_id: record.claimed_by_device_id.clone(),
        claimed_by_device_binding_id: record.claimed_by_device_binding_id.clone(),
        claimed_by_device_signing_public_key: record.claimed_by_device_signing_public_key.clone(),
        key_package_bytes: record.key_package_bytes.clone(),
        claimant_identity_assertion_bytes: record.claimant_identity_assertion_bytes.clone(),
    })
    .map_err(|error| StoreError::InvalidInviteAdmissionState {
        cause: crate::StoreInviteAdmissionCause::LoadedInvite(Box::new(error)),
    })?;
    Ok(record)
}

pub(crate) fn invite_record_has_pruned_retained_material(
    record: &StoredInviteAuthorityRecord,
) -> bool {
    record.membership_active_observed_at_unix_ms.is_some()
        || record.retained_material_prune_outcome.is_some()
        || record.pruned_key_package_bytes_sha256.is_some()
        || record
            .pruned_claimant_identity_assertion_bytes_sha256
            .is_some()
}

fn validate_pruned_loaded_invite_record(
    record: &StoredInviteAuthorityRecord,
) -> Result<(), StoreError> {
    if !crate::invite_admission_validation::invite_state_retains_pruned_claim_binding(
        record.invite_state,
    ) || record.accepted_epoch == 0
        || record.inviter_binding.space_id != record.space_id
        || record.inviter_binding.accepted_epoch != record.accepted_epoch
        || record.intended_recipient_binding.account_subject.is_none()
        || record.claimed_at_unix_ms.is_none()
        || record
            .claimed_by_device_signing_public_key
            .as_deref()
            .is_none_or(<[u8]>::is_empty)
        || record.key_package_bytes.is_some()
        || record.claimant_identity_assertion_bytes.is_some()
        || record
            .membership_active_observed_at_unix_ms
            .is_none_or(|value| value == 0)
        || record.retained_material_prune_outcome.as_deref()
            != Some(INVITE_MATERIAL_PRUNE_OUTCOME_MEMBERSHIP_ACTIVE)
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let participant_id = record.claimed_by_participant_id.as_deref().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    let device_id =
        record
            .claimed_by_device_id
            .as_deref()
            .ok_or(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            })?;
    let device_binding_id = record.claimed_by_device_binding_id.as_deref().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    if !crate::invite_admission_validation::identifier_is_valid(&record.invite_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    crate::validate_space_id(&record.space_id)?;
    if !crate::invite_admission_validation::identifier_is_valid(
        &record.actor_binding.participant_id,
    ) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if !crate::invite_admission_validation::identifier_is_valid(&record.actor_binding.device_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    crate::validate_device_binding_id(&record.actor_binding.device_binding_id)?;
    crate::validate_space_id(&record.inviter_binding.space_id)?;
    if !crate::invite_admission_validation::identifier_is_valid(participant_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if !crate::invite_admission_validation::identifier_is_valid(device_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    crate::validate_device_binding_id(device_binding_id)?;
    let key_package_hash = record.pruned_key_package_bytes_sha256.as_deref().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    crate::validate_sha256_hex(key_package_hash).map_err(|error| {
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::PrunedKeyPackageHash(Box::new(error)),
        }
    })?;
    if let Some(assertion_hash) = record
        .pruned_claimant_identity_assertion_bytes_sha256
        .as_deref()
    {
        crate::validate_sha256_hex(assertion_hash).map_err(|error| {
            StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::PrunedAssertionHash(Box::new(error)),
            }
        })?;
    }
    Ok(())
}

pub(crate) fn validate_loaded_claimed_invite_summary(
    summary: StoredClaimedInviteAuthoritySummary,
) -> Result<StoredClaimedInviteAuthoritySummary, StoreError> {
    if !crate::invite_admission_validation::invite_state_carries_claim_material(
        summary.invite_state,
    ) || summary.accepted_epoch == 0
        || summary.expires_at_unix_ms == 0
        || summary.inviter_binding.space_id != summary.space_id
        || summary.inviter_binding.accepted_epoch != summary.accepted_epoch
        || summary.claimed_at_unix_ms.is_none()
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if !crate::invite_admission_validation::identifier_is_valid(&summary.invite_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    crate::validate_space_id(&summary.space_id)?;
    if !crate::invite_admission_validation::identifier_is_valid(
        &summary.inviter_binding.participant_id,
    ) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if !crate::invite_admission_validation::identifier_is_valid(&summary.inviter_binding.device_id)
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    crate::validate_device_binding_id(&summary.inviter_binding.device_binding_id)?;
    crate::validate_account_subject(&summary.inviter_binding.account_subject)?;
    if let Some(expected_event_id) = summary
        .expected_joiner_bootstrap_control_event_id
        .as_deref()
    {
        if !crate::invite_admission_validation::identifier_is_valid(expected_event_id) {
            return Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            });
        }
    }
    let recipient_account_subject = summary
        .intended_recipient_binding
        .account_subject
        .as_deref()
        .ok_or(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        })?;
    crate::validate_account_subject(recipient_account_subject)?;
    if let Some(claim_handle) = summary.intended_recipient_binding.claim_handle.as_deref() {
        crate::normalize_optional_claim_handle(Some(claim_handle)).map_err(|error| {
            StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::ClaimedSummaryHandle(Box::new(error)),
            }
        })?;
    }
    let claimed_by_participant_id = summary.claimed_by_participant_id.as_deref().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    let claimed_by_device_id =
        summary
            .claimed_by_device_id
            .as_deref()
            .ok_or(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            })?;
    let claimed_by_device_binding_id = summary.claimed_by_device_binding_id.as_deref().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    if !crate::invite_admission_validation::identifier_is_valid(claimed_by_participant_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if !crate::invite_admission_validation::identifier_is_valid(claimed_by_device_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    crate::validate_device_binding_id(claimed_by_device_binding_id)?;
    Ok(summary)
}

pub(crate) fn validate_loaded_request_record(
    record: StoredDeviceAdmissionRequestRecord,
) -> Result<StoredDeviceAdmissionRequestRecord, StoreError> {
    crate::validate_device_admission_request_record(&NewDeviceAdmissionRequestRecord {
        request_id: record.request_id.clone(),
        space_id: record.space_id.clone(),
        requesting_account_subject: record.requesting_account_subject.clone(),
        new_device_id: record.new_device_id.clone(),
        new_device_binding_id: record.new_device_binding_id.clone(),
        new_device_signing_public_key: record.new_device_signing_public_key.clone(),
        key_package_bytes: record.key_package_bytes.clone(),
        last_known_device_sequence_frontier: record.last_known_device_sequence_frontier.clone(),
        accepted_epoch: record.accepted_epoch,
        authority_event_id: record.authority_event_id.clone(),
        canonical_payload_hash: record.canonical_payload_hash.clone(),
        admission_state: record.admission_state,
        expires_at_unix_ms: record.expires_at_unix_ms,
    })
    .map_err(|error| StoreError::InvalidInviteAdmissionState {
        cause: crate::StoreInviteAdmissionCause::LoadedRequest(Box::new(error)),
    })?;
    Ok(record)
}

pub(crate) fn validate_loaded_approval_record(
    record: StoredDeviceAdmissionApprovalRecord,
) -> Result<StoredDeviceAdmissionApprovalRecord, StoreError> {
    crate::validate_device_admission_approval_record(&NewDeviceAdmissionApprovalRecord {
        approval_id: record.approval_id.clone(),
        request_id: record.request_id.clone(),
        space_id: record.space_id.clone(),
        approved_account_subject: record.approved_account_subject.clone(),
        new_device_id: record.new_device_id.clone(),
        new_device_binding_id: record.new_device_binding_id.clone(),
        new_device_signing_public_key: record.new_device_signing_public_key.clone(),
        approved_device_sequence_frontier: record.approved_device_sequence_frontier.clone(),
        approver_participant_id: record.approver_participant_id.clone(),
        approver_device_id: record.approver_device_id.clone(),
        approver_device_binding_id: record.approver_device_binding_id.clone(),
        accepted_epoch: record.accepted_epoch,
        authority_event_id: record.authority_event_id.clone(),
        canonical_payload_hash: record.canonical_payload_hash.clone(),
        actor_binding: record.actor_binding.clone(),
        delegation_authority_event_id: record.delegation_authority_event_id.clone(),
        admission_state: record.admission_state,
        approved_at_unix_ms: record.approved_at_unix_ms,
        expires_at_unix_ms: record.expires_at_unix_ms,
    })
    .map_err(|error| StoreError::InvalidInviteAdmissionState {
        cause: crate::StoreInviteAdmissionCause::LoadedApproval(Box::new(error)),
    })?;
    Ok(record)
}

fn validate_space_snapshot_for_new_invite(
    snapshot: &StoredSpaceCapabilitySnapshot,
    invite: &NewInviteAuthorityRecord,
) -> Result<(), InviteAdmissionError> {
    crate::validate_space_snapshot_for_invite(
        snapshot,
        &StoredInviteAuthorityRecord {
            invite_id: invite.invite_id.clone(),
            space_id: invite.space_id.clone(),
            role: invite.role,
            accepted_epoch: invite.accepted_epoch,
            authority_event_id: invite.authority_event_id.clone(),
            canonical_payload_hash: invite.canonical_payload_hash.clone(),
            invite_state: invite.invite_state,
            inviter_binding: invite.inviter_binding.clone(),
            actor_binding: invite.actor_binding.clone(),
            delegation_authority_event_id: invite.delegation_authority_event_id.clone(),
            expected_joiner_bootstrap_control_event_id: invite
                .expected_joiner_bootstrap_control_event_id
                .clone(),
            intended_recipient_binding: invite.intended_recipient_binding.clone(),
            expires_at_unix_ms: invite.expires_at_unix_ms,
            claimed_at_unix_ms: invite.claimed_at_unix_ms,
            claimed_by_participant_id: invite.claimed_by_participant_id.clone(),
            claimed_by_device_id: invite.claimed_by_device_id.clone(),
            claimed_by_device_binding_id: invite.claimed_by_device_binding_id.clone(),
            claimed_by_device_signing_public_key: invite
                .claimed_by_device_signing_public_key
                .clone(),
            key_package_bytes: invite.key_package_bytes.clone(),
            claimant_identity_assertion_bytes: invite.claimant_identity_assertion_bytes.clone(),
            membership_active_observed_at_unix_ms: None,
            retained_material_prune_outcome: None,
            pruned_key_package_bytes_sha256: None,
            pruned_claimant_identity_assertion_bytes_sha256: None,
            created_at_unix_ms: 0,
            updated_at_unix_ms: 0,
        },
        crate::AuthorityClaimEpochMode::StrictCurrentEpoch,
    )
}

fn validate_email_claim_binding_impl(
    expected_claim_handle: Option<&str>,
    verified_claim_handles: &[String],
) -> Result<(), InviteAdmissionError> {
    let Some(expected_claim_handle) = normalize_optional_claim_handle(expected_claim_handle)?
    else {
        return Ok(());
    };
    if normalize_verified_claim_handles(verified_claim_handles)?
        .into_iter()
        .any(|candidate| candidate == expected_claim_handle)
    {
        Ok(())
    } else {
        Err(InviteAdmissionError::InviteEmailMismatch)
    }
}

pub(crate) fn validate_admin_issued_invite_record(
    snapshot: &StoredSpaceCapabilitySnapshot,
    invite: &NewInviteAuthorityRecord,
) -> Result<(), InviteAdmissionError> {
    validate_admin_actor_for_invite(snapshot, invite)?;
    validate_space_snapshot_for_new_invite(snapshot, invite).map_err(|error| {
        InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::NewInviteSnapshot(Box::new(error)),
        }
    })
}

pub(crate) fn validate_admin_issued_device_admission_approval(
    snapshot: &StoredSpaceCapabilitySnapshot,
    approval: &NewDeviceAdmissionApprovalRecord,
) -> Result<(), InviteAdmissionError> {
    validate_admin_actor_for_device_admission_approval(snapshot, approval)?;
    validate_space_snapshot_for_new_device_admission_approval(snapshot, approval).map_err(|error| {
        InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::NewDeviceApprovalSnapshot(Box::new(error)),
        }
    })
}

pub(crate) fn validate_email_claim_binding(
    expected_claim_handle: Option<&str>,
    verified_claim_handles: &[String],
) -> Result<(), InviteAdmissionError> {
    validate_email_claim_binding_impl(expected_claim_handle, verified_claim_handles)
}

fn normalize_verified_claim_handles(
    verified_claim_handles: &[String],
) -> Result<Vec<String>, InviteAdmissionError> {
    verified_claim_handles
        .iter()
        .map(|candidate| {
            normalize_optional_claim_handle(Some(candidate.as_str()))
                .map(|value| value.expect("claim handle normalization should preserve Some"))
        })
        .collect()
}

fn validate_admin_actor_for_invite(
    snapshot: &StoredSpaceCapabilitySnapshot,
    invite: &NewInviteAuthorityRecord,
) -> Result<(), InviteAdmissionError> {
    validate_executable_delegation(invite.delegation_authority_event_id.as_deref())?;
    let actor = validate_active_actor_binding(snapshot, &invite.actor_binding)?;
    if !actor_matches_inviter(&invite.actor_binding, &invite.inviter_binding) {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    if !actor.role.may_issue_member_invites() {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    let may_assign_invited_role = match actor.role {
        SpaceRole::Owner => matches!(
            invite.role,
            SpaceRole::Admin | SpaceRole::Member | SpaceRole::Viewer
        ),
        SpaceRole::Admin => matches!(invite.role, SpaceRole::Member | SpaceRole::Viewer),
        SpaceRole::Member | SpaceRole::Viewer => false,
    };
    if !may_assign_invited_role {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_admin_actor_for_device_admission_approval(
    snapshot: &StoredSpaceCapabilitySnapshot,
    approval: &NewDeviceAdmissionApprovalRecord,
) -> Result<(), InviteAdmissionError> {
    validate_executable_delegation(approval.delegation_authority_event_id.as_deref())?;
    validate_active_actor_binding(snapshot, &approval.actor_binding)?;
    if approval.actor_binding.participant_id != approval.approver_participant_id
        || approval.actor_binding.device_id != approval.approver_device_id
        || approval.actor_binding.device_binding_id != approval.approver_device_binding_id
    {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_space_snapshot_for_new_device_admission_approval(
    snapshot: &StoredSpaceCapabilitySnapshot,
    approval: &NewDeviceAdmissionApprovalRecord,
) -> Result<(), InviteAdmissionError> {
    if snapshot.authority.authority_state != SpaceAuthorityState::Active
        || snapshot.authority.space_id != approval.space_id
    {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_executable_delegation(
    delegation_authority_event_id: Option<&str>,
) -> Result<(), InviteAdmissionError> {
    if delegation_authority_event_id.is_some() {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_active_actor_binding<'a>(
    snapshot: &'a StoredSpaceCapabilitySnapshot,
    actor: &AuthorityActorBinding,
) -> Result<&'a StoredSpaceMemberAuthorityRecord, InviteAdmissionError> {
    let member = snapshot
        .members
        .iter()
        .find(|member| member.participant_id == actor.participant_id)
        .ok_or(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        })?;
    if member.membership_state != SpaceMembershipState::Active
        || member.account_subject != actor.account_subject
        || member.granted_at_epoch > snapshot.authority.accepted_epoch
        || member
            .revoked_at_epoch
            .is_some_and(|revoked_at_epoch| revoked_at_epoch <= snapshot.authority.accepted_epoch)
    {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    let device = snapshot
        .devices
        .iter()
        .find(|device| {
            device.device_id == actor.device_id
                && device.participant_id == actor.participant_id
                && device.admitted_at_epoch <= snapshot.authority.accepted_epoch
                && device
                    .revoked_at_epoch
                    .is_none_or(|epoch| snapshot.authority.accepted_epoch < epoch)
        })
        .ok_or(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        })?;
    if device.device_state != SpaceDeviceState::Active
        || device.account_subject != actor.account_subject
        || device.device_binding_id != actor.device_binding_id
        || device.admitted_at_epoch > snapshot.authority.accepted_epoch
        || device
            .revoked_at_epoch
            .is_some_and(|revoked_at_epoch| revoked_at_epoch <= snapshot.authority.accepted_epoch)
    {
        return Err(InviteAdmissionError::AdminAuthorityRequired {
            cause: crate::InviteAdminAuthorityCause::Direct,
        });
    }
    Ok(member)
}

fn actor_matches_inviter(actor: &AuthorityActorBinding, inviter: &InviterAuthorityBinding) -> bool {
    actor.participant_id == inviter.participant_id
        && actor.device_id == inviter.device_id
        && actor.device_binding_id == inviter.device_binding_id
        && actor.account_subject == inviter.account_subject
}
