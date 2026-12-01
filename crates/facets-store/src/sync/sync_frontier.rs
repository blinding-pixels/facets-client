use serde::Serialize;

use crate::{SyncDeviceState, SyncMemberState, SyncParticipantPublishAuthority};

pub(crate) const CANONICAL_FRONTIER_SCHEMA_VERSION_V6: u64 = 6;
pub(crate) const CANONICAL_FRONTIER_NO_CLOSURE: u64 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecognizedAuthorityFrontierStatus {
    Current,
    HistoricalOpen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecognizedAuthorityFrontier {
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub status: RecognizedAuthorityFrontierStatus,
}

impl RecognizedAuthorityFrontier {
    pub fn is_current(&self) -> bool {
        self.status == RecognizedAuthorityFrontierStatus::Current
    }
}

#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct CanonicalFrontierMetadataV1 {
    pub frontier_schema_version: u64,
    pub space_id: facets_sync::SpaceId,
    pub accepted_epoch: u64,
    #[serde(rename = "compromise_policy")]
    pub retired_revocation_policy: RetiredFrontierRevocationPolicyV6,
    pub members: Vec<CanonicalFrontierMemberAuthorityEntryV1>,
    pub devices: Vec<CanonicalFrontierDeviceAuthorityEntryV1>,
    pub closure_snapshot_epoch: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
pub struct RetiredFrontierRevocationPolicyV6 {
    revocation_policy_kind: &'static str,
    compromise_handling_mode: &'static str,
    compromise_metadata: Option<()>,
    device_sequence_frontier: Option<()>,
}

pub(crate) const RETIRED_FRONTIER_REVOCATION_POLICY_V6: RetiredFrontierRevocationPolicyV6 =
    RetiredFrontierRevocationPolicyV6 {
        revocation_policy_kind: "normalRemoval",
        compromise_handling_mode: "deny",
        compromise_metadata: None,
        device_sequence_frontier: None,
    };

#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct CanonicalFrontierMemberAuthorityEntryV1 {
    pub participant_id: String,
    pub role: crate::SpaceRole,
    pub member_state: SyncMemberState,
    pub granted_at_epoch: u64,
    pub publish_authority: SyncParticipantPublishAuthority,
    pub publish_denied_at_epoch: Option<u64>,
    pub removed_at_epoch: Option<u64>,
}

#[derive(Clone, PartialEq, Eq, Serialize)]
pub struct CanonicalFrontierDeviceAuthorityEntryV1 {
    pub device_id: String,
    pub participant_id: String,
    pub signing_public_key_fingerprint: String,
    pub device_state: SyncDeviceState,
    pub granted_at_epoch: u64,
    pub revoked_at_epoch: Option<u64>,
}
