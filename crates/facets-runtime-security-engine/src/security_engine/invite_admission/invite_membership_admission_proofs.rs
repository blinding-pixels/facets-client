use super::{
    NewSyncAuthorityState, OpenMlsPersistedEpoch, OpenMlsVerifiedEpochAdvance,
    StoredInviteAuthorityRecord,
};

pub(super) struct MembershipAdmissionOutcome {
    pub(super) epoch_transition: OpenMlsVerifiedEpochAdvance,
    pub(super) next_authority: NewSyncAuthorityState,
    pub(super) welcome_bytes: Vec<u8>,
    pub(super) commit_bytes: Vec<u8>,
    pub(super) claimed_invite_approval: Option<ClaimedInviteApprovalMetadata>,
}

pub(super) use facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::ClaimedInviteApprovalMetadata;

pub(super) struct ClaimedInviteGauntletAdmissionProof {
    pub(super) pin_entry_id: String,
    pub(super) pinned_account_binding_public_key: Vec<u8>,
    pub(super) pinned_authority_generation: u64,
    pub(super) pinned_trust_grade: String,
}

pub(super) enum MembershipAdmissionProof<'a> {
    ClaimedInvite {
        current_keying: &'a OpenMlsPersistedEpoch,
        current_snapshot: &'a facets_store::StoredSpaceCapabilitySnapshot,
        current_authority: &'a facets_store::SyncStreamAuthorityState,
        invite: &'a StoredInviteAuthorityRecord,
        siblings: &'a [facets_store::InvitedSiblingDevice],
        profile_key: &'a [u8],
        gauntlet: ClaimedInviteGauntletAdmissionProof,
    },
    MemberReturn {
        current_keying: &'a OpenMlsPersistedEpoch,
        current_snapshot: &'a facets_store::StoredSpaceCapabilitySnapshot,
        current_authority: &'a facets_store::SyncStreamAuthorityState,
        request: &'a facets_store::StoredDeviceAdmissionRequestRecord,
        gauntlet: super::member_return_admission::MemberReturnGauntletAdmissionProof,
    },
}
