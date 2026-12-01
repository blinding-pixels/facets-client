use facets_store::{
    SpaceAuthorityState, SpaceDeviceState, SpaceMembershipState, SpaceRole, StoreError,
    StoredSpaceCapabilitySnapshot, StoredSpaceMemberAuthorityRecord, SyncDeviceState,
    SyncMemberState, SyncParticipantPublishAuthority, SyncStreamAuthorityState,
};
use facets_sync::{
    ReplayControlEnvelope, SyncAuthorityState, SyncDeviceState as ProtocolSyncDeviceState,
    SyncMemberState as ProtocolSyncMemberState,
    SyncParticipantPublishAuthority as ProtocolSyncParticipantPublishAuthority,
};

use crate::{
    runtime_foundation::runtime_control_contracts::RuntimeControlAdmissionSourceKind,
    LocalRuntimeStore,
};

use super::MembershipLifecycle;

impl MembershipLifecycle {
    pub fn stored_sync_participant_is_active_at(
        participant: &facets_store::SyncParticipantAuthority,
        effective_epoch: u64,
    ) -> bool {
        participant.member_state == SyncMemberState::Active
            && Self::epoch_is_active(
                participant.granted_at_epoch,
                participant.removed_at_epoch,
                effective_epoch,
            )
    }

    pub fn stored_sync_device_is_active_at(
        device: &facets_store::SyncDeviceAuthority,
        effective_epoch: u64,
    ) -> bool {
        device.device_state == SyncDeviceState::Active
            && Self::epoch_is_active(
                device.granted_at_epoch,
                device.revoked_at_epoch,
                effective_epoch,
            )
    }

    pub fn resolve_sync_publish_access(
        authority: &SyncAuthorityState,
        participant_id: &str,
        device_id: &str,
    ) -> Option<bool> {
        let participant = authority
            .participants
            .iter()
            .find(|participant| participant.participant_id == participant_id)?;
        if participant.member_state != ProtocolSyncMemberState::Active
            || !Self::epoch_is_unset(participant.removed_at_epoch)
        {
            return None;
        }
        if participant.publish_authority != ProtocolSyncParticipantPublishAuthority::Allowed
            || participant.publish_denied_at_epoch.is_some()
        {
            return Some(false);
        }
        authority
            .devices
            .iter()
            .any(|device| {
                device.device_id == device_id
                    && device.participant_id == participant_id
                    && device.device_state == ProtocolSyncDeviceState::Active
                    && device.revoked_at_epoch.is_none()
            })
            .then_some(true)
    }

    pub fn validate_replayed_authority_control(
        store: &mut dyn LocalRuntimeStore,
        current_authority: &SyncStreamAuthorityState,
        next_authority: &SyncStreamAuthorityState,
        control: &ReplayControlEnvelope,
        admission_source: Option<RuntimeControlAdmissionSourceKind>,
    ) -> Result<bool, StoreError> {
        if control.epoch != next_authority.accepted_epoch
            || control.authority.frontier_epoch != next_authority.frontier_epoch
            || control.authority.authority_frontier_id != next_authority.authority_frontier_id
        {
            return Ok(false);
        }

        let Some(participant) = current_authority.participants.iter().find(|participant| {
            participant.participant_id == control.authority.author_participant_id
                && participant.member_state == SyncMemberState::Active
                && Self::epoch_is_active(
                    participant.granted_at_epoch,
                    participant.removed_at_epoch,
                    control.epoch,
                )
        }) else {
            return Ok(false);
        };
        let Some(device) = current_authority.devices.iter().find(|device| {
            device.device_id == control.authority.author_device_id
                && device.participant_id == participant.participant_id
                && device.device_state == SyncDeviceState::Active
                && Self::epoch_is_active(
                    device.granted_at_epoch,
                    device.revoked_at_epoch,
                    control.epoch,
                )
        }) else {
            return Ok(false);
        };

        let snapshot = store
            .load_space_capability_snapshot(&current_authority.space_id)?
            .ok_or(StoreError::InvalidSpaceAuthorityState {
                cause: facets_store::StoreSpaceAuthorityCause::Direct,
            })?;
        if snapshot.authority.authority_state != SpaceAuthorityState::Active
            || snapshot.authority.accepted_epoch != current_authority.accepted_epoch
            || snapshot.authority.sync_scope_id != current_authority.scope_id
            || snapshot.authority.sync_stream_id != current_authority.stream_id
        {
            return Ok(false);
        }
        let Some(requester) = snapshot.members.iter().find(|member| {
            member.participant_id == participant.participant_id
                && member.account_subject == participant.account_subject
        }) else {
            return Ok(false);
        };
        let author_device_matches = snapshot.devices.iter().any(|snapshot_device| {
            snapshot_device.device_id == device.device_id
                && snapshot_device.participant_id == participant.participant_id
                && snapshot_device.account_subject == participant.account_subject
                && snapshot_device.device_binding_id == device.device_binding_id
                && snapshot_device.signing_public_key == device.signing_public_key
                && snapshot_device.device_state == SpaceDeviceState::Active
                && Self::epoch_is_active(
                    snapshot_device.admitted_at_epoch,
                    snapshot_device.revoked_at_epoch,
                    control.epoch,
                )
        });
        if !author_device_matches {
            return Ok(false);
        }

        if admission_source.is_none()
            && (key_refresh_is_valid(current_authority, next_authority, participant)
                || own_device_retirement_is_valid(
                    current_authority,
                    next_authority,
                    device,
                    control.epoch,
                ))
        {
            return Ok(true);
        }

        if admission_source == Some(RuntimeControlAdmissionSourceKind::DeviceAdmissionApproval) {
            return Ok(device_admission_is_valid(
                &snapshot,
                current_authority,
                next_authority,
                participant,
                requester,
                control.epoch,
            ));
        }

        let access = Self::resolve_member_access(requester, requester, control.epoch);
        if admission_source == Some(RuntimeControlAdmissionSourceKind::InviteClaim) {
            return Ok(access.can_invite
                && member_admission_is_valid(
                    current_authority,
                    next_authority,
                    requester.role,
                    control.epoch,
                ));
        }
        if !access.can_manage_roster {
            return Ok(false);
        }

        Ok(match requester.role {
            SpaceRole::Owner | SpaceRole::Admin => {
                role_authorized_member_removal_is_valid(
                    &snapshot,
                    current_authority,
                    next_authority,
                    requester,
                    control.epoch,
                ) || role_authorized_role_change_is_valid(
                    &snapshot,
                    current_authority,
                    next_authority,
                    requester,
                    control.epoch,
                )
            }
            SpaceRole::Member | SpaceRole::Viewer => false,
        })
    }

    pub fn added_devices_meet_pinned_generations(
        current_authority: &SyncStreamAuthorityState,
        next_authority: &SyncStreamAuthorityState,
        own_account_subject: &str,
        leaf_generation: impl Fn(&[u8]) -> Option<u64>,
        pinned_generation: impl Fn(&str) -> Option<u64>,
    ) -> bool {
        next_authority
            .devices
            .iter()
            .filter(|next| {
                !current_authority
                    .devices
                    .iter()
                    .any(|current| current.device_id == next.device_id)
            })
            .filter_map(|device| {
                current_authority
                    .participants
                    .iter()
                    .find(|participant| participant.participant_id == device.participant_id)
                    .filter(|participant| participant.account_subject != own_account_subject)
                    .map(|participant| (device, participant))
            })
            .all(|(device, participant)| {
                leaf_generation(&device.signing_public_key).is_some_and(|generation| {
                    pinned_generation(&participant.account_subject)
                        .is_none_or(|pinned| generation >= pinned)
                })
            })
    }

    pub fn admits_participant_without_account_key(
        current_authority: Option<&SyncStreamAuthorityState>,
        next_authority: &SyncStreamAuthorityState,
    ) -> bool {
        next_authority.participants.iter().any(|participant| {
            participant.account_binding_public_key.is_empty()
                && current_authority.is_none_or(|current| {
                    !current
                        .participants
                        .iter()
                        .any(|existing| existing.participant_id == participant.participant_id)
                })
        })
    }

    pub fn authority_account_bindings_are_consistent(authority: &SyncStreamAuthorityState) -> bool {
        authority.participants.iter().all(|participant| {
            authority
                .participants
                .iter()
                .filter(|other| {
                    other.participant_id != participant.participant_id
                        && other.account_subject == participant.account_subject
                })
                .all(|other| {
                    other.account_binding_public_key == participant.account_binding_public_key
                        && !(Self::stored_sync_participant_is_active_at(
                            other,
                            authority.accepted_epoch,
                        ) && Self::stored_sync_participant_is_active_at(
                            participant,
                            authority.accepted_epoch,
                        ))
                })
        })
    }
}

fn member_admission_is_valid(
    current_authority: &SyncStreamAuthorityState,
    next_authority: &SyncStreamAuthorityState,
    requester_role: SpaceRole,
    control_epoch: u64,
) -> bool {
    if current_authority.participants.len().checked_add(1)
        != Some(next_authority.participants.len())
        || next_authority.devices.len() <= current_authority.devices.len()
        || !existing_authority_entries_are_unchanged(current_authority, next_authority)
    {
        return false;
    }

    let new_participants = next_authority
        .participants
        .iter()
        .filter(|next| {
            !current_authority
                .participants
                .iter()
                .any(|current| current.participant_id == next.participant_id)
        })
        .collect::<Vec<_>>();
    let [participant] = new_participants.as_slice() else {
        return false;
    };
    let allowed_role = match requester_role {
        SpaceRole::Owner => matches!(
            participant.role,
            SpaceRole::Admin | SpaceRole::Member | SpaceRole::Viewer
        ),
        SpaceRole::Admin => matches!(participant.role, SpaceRole::Member | SpaceRole::Viewer),
        SpaceRole::Member | SpaceRole::Viewer => false,
    };
    if !allowed_role
        || MembershipLifecycle::admits_participant_without_account_key(
            Some(current_authority),
            next_authority,
        )
        || participant.member_state != SyncMemberState::Active
        || participant.granted_at_epoch != control_epoch
        || participant.removed_at_epoch.is_some()
        || participant.role_history.as_slice()
            != [facets_store::SyncParticipantRoleAssignment {
                role: participant.role,
                effective_at_epoch: control_epoch,
            }]
        || participant.publish_authority != publish_authority_for_role(participant.role)
        || participant.publish_denied_at_epoch
            != (!participant.role.may_publish()).then_some(control_epoch)
    {
        return false;
    }

    let new_devices = next_authority
        .devices
        .iter()
        .filter(|next| {
            !current_authority
                .devices
                .iter()
                .any(|current| same_device_admission(current, next))
        })
        .collect::<Vec<_>>();
    !new_devices.is_empty()
        && current_authority.devices.len() + new_devices.len() == next_authority.devices.len()
        && new_devices.iter().all(|device| {
            device.participant_id == participant.participant_id
                && device.device_state == SyncDeviceState::Active
                && device.granted_at_epoch == control_epoch
                && device.revoked_at_epoch.is_none()
                && !device.signing_public_key.is_empty()
        })
}

fn own_device_retirement_is_valid(
    current_authority: &SyncStreamAuthorityState,
    next_authority: &SyncStreamAuthorityState,
    author_device: &facets_store::SyncDeviceAuthority,
    control_epoch: u64,
) -> bool {
    let changed = current_authority
        .devices
        .iter()
        .filter(|current| !next_authority.devices.contains(current))
        .collect::<Vec<_>>();
    let [retired] = changed.as_slice() else {
        return false;
    };
    current_authority.participants == next_authority.participants
        && current_authority.devices.len() == next_authority.devices.len()
        && retired.participant_id == author_device.participant_id
        && retired.device_id != author_device.device_id
        && retired.device_state == SyncDeviceState::Active
        && next_authority
            .devices
            .contains(&facets_store::SyncDeviceAuthority {
                device_state: SyncDeviceState::Revoked,
                revoked_at_epoch: Some(control_epoch),
                ..(*retired).clone()
            })
}

fn key_refresh_is_valid(
    current_authority: &SyncStreamAuthorityState,
    next_authority: &SyncStreamAuthorityState,
    author: &facets_store::SyncParticipantAuthority,
) -> bool {
    next_authority.frontier_epoch == next_authority.accepted_epoch
        && current_authority.participants.len() == next_authority.participants.len()
        && current_authority.devices.len() == next_authority.devices.len()
        && current_authority.participants.iter().all(|current| {
            next_authority.participants.iter().any(|next| {
                next == current
                    || (current.participant_id == author.participant_id
                        && next.profile_key.len() == facets_crypto::PROFILE_KEY_BYTES
                        && next.same_membership_as(current))
            })
        })
        && current_authority
            .devices
            .iter()
            .all(|current| next_authority.devices.contains(current))
}

fn device_admission_is_valid(
    snapshot: &StoredSpaceCapabilitySnapshot,
    current_authority: &SyncStreamAuthorityState,
    next_authority: &SyncStreamAuthorityState,
    author: &facets_store::SyncParticipantAuthority,
    requester: &StoredSpaceMemberAuthorityRecord,
    control_epoch: u64,
) -> bool {
    if current_authority.participants != next_authority.participants
        || current_authority.devices.len().checked_add(1) != Some(next_authority.devices.len())
        || !current_authority.devices.iter().all(|current| {
            next_authority
                .devices
                .iter()
                .find(|next| next.device_id == current.device_id)
                == Some(current)
        })
    {
        return false;
    }

    let new_devices = next_authority
        .devices
        .iter()
        .filter(|next| {
            !current_authority
                .devices
                .iter()
                .any(|current| current.device_id == next.device_id)
        })
        .collect::<Vec<_>>();
    let [device] = new_devices.as_slice() else {
        return false;
    };
    if device.device_state != SyncDeviceState::Active
        || device.granted_at_epoch != control_epoch
        || device.revoked_at_epoch.is_some()
        || device.signing_public_key.is_empty()
    {
        return false;
    }
    if device.participant_id == requester.participant_id {
        return true;
    }
    !current_authority
        .devices
        .iter()
        .any(|current| current.signing_public_key == device.signing_public_key)
        && member_return_device_admission_is_valid(
            snapshot,
            current_authority,
            author,
            requester,
            &device.participant_id,
            control_epoch,
        )
}

fn member_return_device_admission_is_valid(
    snapshot: &StoredSpaceCapabilitySnapshot,
    current_authority: &SyncStreamAuthorityState,
    author: &facets_store::SyncParticipantAuthority,
    requester: &StoredSpaceMemberAuthorityRecord,
    returning_participant_id: &str,
    control_epoch: u64,
) -> bool {
    let author_may_publish = requester.role.may_publish()
        && requester.membership_state == SpaceMembershipState::Active
        && requester.publish_denied_at_epoch.is_none()
        && author.publish_authority == SyncParticipantPublishAuthority::Allowed
        && author.publish_denied_at_epoch.is_none();
    let Some(returning) = current_authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == returning_participant_id)
    else {
        return false;
    };
    let returning_member_active = snapshot.members.iter().any(|member| {
        member.participant_id == returning.participant_id
            && member.account_subject == returning.account_subject
            && member.role == returning.role
            && member.membership_state == SpaceMembershipState::Active
            && member.revoked_at_epoch.is_none()
    });
    author_may_publish
        && returning_member_active
        && returning.account_subject != requester.account_subject
        && !returning.account_binding_public_key.is_empty()
        && returning.granted_at_epoch < control_epoch
        && MembershipLifecycle::stored_sync_participant_is_active_at(returning, control_epoch)
}

fn role_authorized_role_change_is_valid(
    snapshot: &StoredSpaceCapabilitySnapshot,
    current_authority: &SyncStreamAuthorityState,
    next_authority: &SyncStreamAuthorityState,
    requester: &StoredSpaceMemberAuthorityRecord,
    control_epoch: u64,
) -> bool {
    if current_authority.participants.len() != next_authority.participants.len()
        || current_authority.devices != next_authority.devices
    {
        return false;
    }

    let changed_participants = current_authority
        .participants
        .iter()
        .filter_map(|current| {
            let next = next_authority
                .participants
                .iter()
                .find(|next| next.participant_id == current.participant_id)?;
            (current != next).then_some((current, next))
        })
        .collect::<Vec<_>>();
    let [(current_target, next_target)] = changed_participants.as_slice() else {
        return false;
    };
    let Some(target) = snapshot.members.iter().find(|member| {
        member.participant_id == current_target.participant_id
            && member.account_subject == current_target.account_subject
    }) else {
        return false;
    };
    if next_target.role == SpaceRole::Owner
        || target.role != current_target.role
        || !MembershipLifecycle::resolve_member_access(
            requester,
            target,
            snapshot.authority.accepted_epoch,
        )
        .can_remove
        || !MembershipLifecycle::can_assign_role(requester.role, next_target.role)
    {
        return false;
    }

    let mut expected = (*current_target).clone();
    if expected
        .assign_role_at_epoch(next_target.role, control_epoch)
        .is_err()
    {
        return false;
    }
    expected.publish_authority = publish_authority_for_role(next_target.role);
    expected.publish_denied_at_epoch = (!next_target.role.may_publish()).then_some(control_epoch);
    expected == **next_target
}

fn role_authorized_member_removal_is_valid(
    snapshot: &StoredSpaceCapabilitySnapshot,
    current_authority: &SyncStreamAuthorityState,
    next_authority: &SyncStreamAuthorityState,
    requester: &StoredSpaceMemberAuthorityRecord,
    control_epoch: u64,
) -> bool {
    if current_authority.participants.len() != next_authority.participants.len()
        || current_authority.devices.len() != next_authority.devices.len()
    {
        return false;
    }

    let changed_participants = current_authority
        .participants
        .iter()
        .filter_map(|current| {
            let next = next_authority
                .participants
                .iter()
                .find(|next| next.participant_id == current.participant_id)?;
            (current != next).then_some((current, next))
        })
        .collect::<Vec<_>>();
    let [(current_target, next_target)] = changed_participants.as_slice() else {
        return false;
    };
    if current_target.member_state != SyncMemberState::Active
        || next_target.member_state != SyncMemberState::Removed
        || !MembershipLifecycle::epoch_matches(next_target.removed_at_epoch, control_epoch)
    {
        return false;
    }
    let Some(target) = snapshot.members.iter().find(|member| {
        member.participant_id == current_target.participant_id
            && member.account_subject == current_target.account_subject
    }) else {
        return false;
    };
    if target.role != current_target.role
        || !MembershipLifecycle::resolve_member_access(
            requester,
            target,
            snapshot.authority.accepted_epoch,
        )
        .can_remove
    {
        return false;
    }

    let mut revoked_active_target_device = false;
    for current in &current_authority.devices {
        let Some(next) = next_authority
            .devices
            .iter()
            .find(|next| same_device_admission(current, next))
        else {
            return false;
        };
        if current.participant_id != current_target.participant_id {
            if current != next {
                return false;
            }
            continue;
        }
        match current.device_state {
            SyncDeviceState::Active => {
                if next.device_state != SyncDeviceState::Revoked
                    || !MembershipLifecycle::epoch_matches(next.revoked_at_epoch, control_epoch)
                {
                    return false;
                }
                revoked_active_target_device = true;
            }
            SyncDeviceState::Revoked if current != next => return false,
            SyncDeviceState::Revoked => {}
        }
    }

    revoked_active_target_device
}

fn existing_authority_entries_are_unchanged(
    current_authority: &SyncStreamAuthorityState,
    next_authority: &SyncStreamAuthorityState,
) -> bool {
    current_authority.participants.iter().all(|current| {
        next_authority
            .participants
            .iter()
            .find(|next| next.participant_id == current.participant_id)
            == Some(current)
    }) && current_authority.devices.iter().all(|current| {
        next_authority
            .devices
            .iter()
            .find(|next| same_device_admission(current, next))
            == Some(current)
    })
}

fn same_device_admission(
    left: &facets_store::SyncDeviceAuthority,
    right: &facets_store::SyncDeviceAuthority,
) -> bool {
    left.participant_id == right.participant_id
        && left.device_id == right.device_id
        && left.granted_at_epoch == right.granted_at_epoch
}

fn publish_authority_for_role(role: SpaceRole) -> SyncParticipantPublishAuthority {
    if role.may_publish() {
        SyncParticipantPublishAuthority::Allowed
    } else {
        SyncParticipantPublishAuthority::Denied
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use facets_store::{SyncParticipantAuthority, SyncParticipantRoleAssignment};

    fn participant(id: &str, profile_key: &[u8]) -> SyncParticipantAuthority {
        SyncParticipantAuthority {
            participant_id: id.to_string(),
            account_subject: format!("account-{id}"),
            account_binding_public_key: vec![1; 32],
            profile_key: profile_key.to_vec(),
            role: SpaceRole::Member,
            role_history: vec![SyncParticipantRoleAssignment {
                role: SpaceRole::Member,
                effective_at_epoch: 1,
            }],
            member_state: SyncMemberState::Active,
            granted_at_epoch: 1,
            publish_authority: SyncParticipantPublishAuthority::Allowed,
            publish_denied_at_epoch: None,
            removed_at_epoch: None,
        }
    }

    fn authority(
        epoch: u64,
        participants: Vec<SyncParticipantAuthority>,
    ) -> SyncStreamAuthorityState {
        SyncStreamAuthorityState {
            space_id: "space".into(),
            scope_id: facets_sync::ScopeId::for_space(&"space".into()),
            stream_id: facets_sync::SPACE_AUTHORITY_STREAM_ID.to_string(),
            accepted_epoch: epoch,
            authority_frontier_id: format!("frontier-{epoch}"),
            frontier_epoch: epoch,
            participants,
            devices: Vec::new(),
        }
    }

    #[test]
    fn a_member_writes_only_their_own_profile_key_and_never_anyone_elses() {
        let current = authority(
            1,
            vec![participant("alice", &[1; 32]), participant("bob", &[])],
        );
        let bob_writes_his_own = authority(
            2,
            vec![participant("alice", &[1; 32]), participant("bob", &[2; 32])],
        );
        let alice = &current.participants[0];
        let bob = &current.participants[1];
        assert!(key_refresh_is_valid(&current, &bob_writes_his_own, bob));
        assert!(!key_refresh_is_valid(&current, &bob_writes_his_own, alice));
        let alice_changes_hers = authority(
            2,
            vec![participant("alice", &[3; 32]), participant("bob", &[])],
        );
        assert!(key_refresh_is_valid(&current, &alice_changes_hers, alice));
        assert!(!key_refresh_is_valid(&current, &alice_changes_hers, bob));
        let alice_also_writes_bobs = authority(
            2,
            vec![participant("alice", &[3; 32]), participant("bob", &[9; 32])],
        );
        assert!(!key_refresh_is_valid(
            &current,
            &alice_also_writes_bobs,
            alice
        ));
        let a_short_key = authority(
            2,
            vec![participant("alice", &[1; 32]), participant("bob", &[2; 31])],
        );
        assert!(!key_refresh_is_valid(&current, &a_short_key, bob));
        let mut bob_also_changes_his_role = bob_writes_his_own.clone();
        bob_also_changes_his_role.participants[1].role = SpaceRole::Admin;
        assert!(!key_refresh_is_valid(
            &current,
            &bob_also_changes_his_role,
            bob
        ));
    }

    #[test]
    fn an_admission_or_role_change_that_rewrites_an_existing_members_key_is_refused() {
        let current = authority(
            1,
            vec![participant("alice", &[1; 32]), participant("bob", &[2; 32])],
        );
        let rewritten = authority(
            2,
            vec![participant("alice", &[1; 32]), participant("bob", &[9; 32])],
        );
        assert!(!existing_authority_entries_are_unchanged(
            &current, &rewritten
        ));
    }
}
