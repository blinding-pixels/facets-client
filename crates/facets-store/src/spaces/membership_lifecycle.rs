#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MembershipLifecycleObserverRole {
    Inviter,
    Recipient,
}

impl MembershipLifecycleObserverRole {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Inviter => "inviter",
            Self::Recipient => "recipient",
        }
    }

    pub(crate) fn from_str(value: &str) -> Option<Self> {
        match value {
            "inviter" => Some(Self::Inviter),
            "recipient" => Some(Self::Recipient),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum MembershipLifecycleMilestone {
    InviteClaimed = 1 << 0,
    MlsCommitAuthored = 1 << 1,
    AuthorityCommitted = 1 << 2,
    ControlPublished = 1 << 3,
    WelcomePublished = 1 << 4,
    WelcomeInstalled = 1 << 5,
    ControlApplied = 1 << 6,
    SpaceOperationalStreamEnrolled = 1 << 7,
    FilesStreamEnrolled = 1 << 8,
    ReadModelMaterialized = 1 << 10,
    Terminal = 1 << 11,
    FilesBaselineInstalled = 1 << 12,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MembershipLifecycleMilestones(u16);

impl MembershipLifecycleMilestones {
    pub const ALL_BITS: u16 = (1 << 13) - 1;

    pub const fn one(milestone: MembershipLifecycleMilestone) -> Self {
        Self(milestone as u16)
    }

    pub const fn from_bits(bits: u16) -> Option<Self> {
        if bits == 0 || bits & !Self::ALL_BITS != 0 {
            None
        } else {
            Some(Self(bits))
        }
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn contains(self, milestone: MembershipLifecycleMilestone) -> bool {
        self.0 & milestone as u16 != 0
    }

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn inviter_started() -> Self {
        Self(
            MembershipLifecycleMilestone::InviteClaimed as u16
                | MembershipLifecycleMilestone::MlsCommitAuthored as u16
                | MembershipLifecycleMilestone::AuthorityCommitted as u16,
        )
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewMembershipLifecycleEvidence {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub admitted_at_epoch: u64,
    pub observer_role: MembershipLifecycleObserverRole,
    pub completed_milestones: MembershipLifecycleMilestones,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredMembershipLifecycleEvidence {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub admitted_at_epoch: u64,
    pub observer_role: MembershipLifecycleObserverRole,
    pub completed_milestones: MembershipLifecycleMilestones,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredMembershipLifecycleEvidence {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredMembershipLifecycleEvidence")
            .field("space_id", &"redacted")
            .field("participant_id", &"redacted")
            .field("admitted_at_epoch", &self.admitted_at_epoch)
            .field("observer_role", &self.observer_role)
            .field("completed_milestones", &self.completed_milestones)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredScopeClosedNotice {
    pub space_id: facets_sync::SpaceId,
    pub envelope: facets_crypto::ScopeClosedNotice,
    pub signed_bytes: Option<Vec<u8>>,
    pub attempt_count: u64,
    pub next_retry_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeClosedNoticeSettlement {
    Delivered,
    RetryAt(u64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalRemovalPendingTransition {
    pub vault_id: String,
    pub space_id: facets_sync::SpaceId,
    pub account_subject: String,
    pub participant_id: String,
    pub device_id: String,
    pub admitted_at_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSelfRemovalTransition {
    pub vault_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub participant_id: String,
    pub admitted_at_epoch: u64,
    pub removed_at_epoch: u64,
    pub retired_device_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSpaceClosureTransition {
    pub vault_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub closed_at_epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceClosureOutcome {
    Applied,
    AlreadyClosed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshRejoinAdmissionPreparation {
    pub vault_id: String,
    pub invite_id: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FreshRejoinAdmissionPreparationOutcome {
    pub already_prepared: bool,
}
