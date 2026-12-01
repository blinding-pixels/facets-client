use crate::StoreError;
use serde::{Deserialize, Serialize};

use crate::{SpaceRole, SyncDeviceState, SyncMemberState, SyncParticipantPublishAuthority};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncParticipantAuthority {
    pub participant_id: String,
    pub account_subject: String,
    pub account_binding_public_key: Vec<u8>,
    pub profile_key: Vec<u8>,
    pub role: SpaceRole,
    pub role_history: Vec<crate::SyncParticipantRoleAssignment>,
    pub member_state: SyncMemberState,
    pub granted_at_epoch: u64,
    pub publish_authority: SyncParticipantPublishAuthority,
    pub publish_denied_at_epoch: Option<u64>,
    pub removed_at_epoch: Option<u64>,
}

impl std::fmt::Debug for SyncParticipantAuthority {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SyncParticipantAuthority")
            .field("participant_id", &self.participant_id)
            .field("account_subject", &self.account_subject)
            .field(
                "account_binding_public_key",
                &self.account_binding_public_key,
            )
            .field("role", &self.role)
            .field("role_history", &self.role_history)
            .field("member_state", &self.member_state)
            .field("granted_at_epoch", &self.granted_at_epoch)
            .field("publish_authority", &self.publish_authority)
            .field("publish_denied_at_epoch", &self.publish_denied_at_epoch)
            .field("removed_at_epoch", &self.removed_at_epoch)
            .finish_non_exhaustive()
    }
}

impl SyncParticipantAuthority {
    pub fn same_membership_as(&self, other: &Self) -> bool {
        *self
            == Self {
                profile_key: self.profile_key.clone(),
                ..other.clone()
            }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncDeviceAuthority {
    pub device_id: String,
    pub device_binding_id: String,
    pub participant_id: String,
    pub signing_public_key: Vec<u8>,
    pub device_state: SyncDeviceState,
    pub granted_at_epoch: u64,
    pub revoked_at_epoch: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStreamAuthorityState {
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub participants: Vec<SyncParticipantAuthority>,
    pub devices: Vec<SyncDeviceAuthority>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewSyncAuthorityState {
    pub authority: SyncStreamAuthorityState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSyncAuthorityState {
    pub authority: SyncStreamAuthorityState,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentBaselineEpochAuthorSource {
    Removal,
    RoleChange,
    MemberAdmission,
    DeviceAdmission,
    Recovery,
    Rekey,
}

impl DocumentBaselineEpochAuthorSource {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Removal => "removal",
            Self::RoleChange => "role-change",
            Self::MemberAdmission => "member-admission",
            Self::DeviceAdmission => "device-admission",
            Self::Recovery => "recovery",
            Self::Rekey => "rekey",
        }
    }

    pub(crate) fn from_str(value: &str) -> Result<Self, StoreError> {
        match value {
            "removal" => Ok(Self::Removal),
            "role-change" => Ok(Self::RoleChange),
            "member-admission" => Ok(Self::MemberAdmission),
            "device-admission" => Ok(Self::DeviceAdmission),
            "recovery" => Ok(Self::Recovery),
            "rekey" => Ok(Self::Rekey),
            _ => Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentBaselineEpochAuthorBinding {
    pub epoch: u64,
    pub participant_id: String,
    pub device_id: String,
    pub source: DocumentBaselineEpochAuthorSource,
}
