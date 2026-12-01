use facets_store::{SpaceMembershipState, SpaceRole, StoredSpaceMemberAuthorityRecord};

use super::MembershipLifecycle;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberAccess {
    pub account_subject: String,
    pub role: SpaceRole,
    pub membership_state: SpaceMembershipState,
    pub effective_epoch: u64,
    pub can_read: bool,
    pub can_publish: bool,
    pub can_invite: bool,
    pub can_manage_roster: bool,
    pub can_permanently_delete_files: bool,
    pub can_remove: bool,
}

impl MembershipLifecycle {
    pub fn resolve_member_access(
        requester: &StoredSpaceMemberAuthorityRecord,
        member: &StoredSpaceMemberAuthorityRecord,
        effective_epoch: u64,
    ) -> MemberAccess {
        let is_active = member.membership_state == SpaceMembershipState::Active
            && Self::epoch_is_active(
                member.granted_at_epoch,
                member.revoked_at_epoch,
                effective_epoch,
            );
        let requester_is_active = requester.membership_state == SpaceMembershipState::Active
            && Self::epoch_is_active(
                requester.granted_at_epoch,
                requester.revoked_at_epoch,
                effective_epoch,
            );
        let can_publish = is_active
            && member.role.may_publish()
            && member
                .publish_denied_at_epoch
                .is_none_or(|denied_at_epoch| effective_epoch < denied_at_epoch);
        let can_invite = requester_is_active && requester.role.may_issue_member_invites();
        let can_manage_roster =
            requester_is_active && matches!(requester.role, SpaceRole::Owner | SpaceRole::Admin);
        let can_permanently_delete_files =
            requester_is_active && Self::role_may_permanently_delete_files(requester.role);
        let can_remove = can_manage_roster
            && is_active
            && match requester.role {
                SpaceRole::Owner => member.role != SpaceRole::Owner,
                SpaceRole::Admin => {
                    matches!(member.role, SpaceRole::Member | SpaceRole::Viewer)
                }
                SpaceRole::Member | SpaceRole::Viewer => false,
            };

        MemberAccess {
            account_subject: member.account_subject.clone(),
            role: member.role,
            membership_state: member.membership_state,
            effective_epoch,
            can_read: is_active,
            can_publish,
            can_invite,
            can_manage_roster,
            can_permanently_delete_files,
            can_remove,
        }
    }

    pub fn role_may_permanently_delete_files(role: SpaceRole) -> bool {
        role.may_publish()
    }

    pub fn sync_participant_could_publish_at_epoch(
        participant: &facets_store::SyncParticipantAuthority,
        effective_epoch: u64,
    ) -> bool {
        participant
            .role_at_epoch(effective_epoch)
            .is_some_and(SpaceRole::may_publish)
            && participant
                .publish_denied_at_epoch
                .is_none_or(|denied_at_epoch| effective_epoch < denied_at_epoch)
    }

    pub fn can_assign_role(requester_role: SpaceRole, requested_role: SpaceRole) -> bool {
        match requester_role {
            SpaceRole::Owner => true,
            SpaceRole::Admin => matches!(requested_role, SpaceRole::Member | SpaceRole::Viewer),
            SpaceRole::Member | SpaceRole::Viewer => false,
        }
    }
}

use facets_store::{
    FreshRejoinAdmissionPreparation, MembershipLifecycleStore, StoreError,
    StoredSpaceCapabilitySnapshot,
};

impl MembershipLifecycle {
    pub fn recipient_has_active_admission_in_snapshot(
        snapshot: &StoredSpaceCapabilitySnapshot,
        recipient_account_subject: &str,
    ) -> bool {
        snapshot.members.iter().any(|member| {
            member.account_subject == recipient_account_subject
                && member.membership_state == SpaceMembershipState::Active
                && Self::epoch_is_active(
                    member.granted_at_epoch,
                    member.revoked_at_epoch,
                    snapshot.authority.current_epoch,
                )
        })
    }

    pub fn prepare_recipient_fresh_rejoin(
        store: &mut dyn MembershipLifecycleStore,
        vault_id: String,
        invite_id: String,
    ) -> Result<facets_store::FreshRejoinAdmissionPreparationOutcome, StoreError> {
        store.prepare_fresh_rejoin_admission(FreshRejoinAdmissionPreparation {
            vault_id,
            invite_id,
        })
    }
}
