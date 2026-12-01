use crate::LocalRuntimeStore;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_store::{
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceMemberAuthorityRecord,
    NewSyncAuthorityCapabilityProjection, NewSyncAuthorityState, SpaceAuthorityState,
    SpaceDeviceState, SpaceMembershipState, StoreError, SyncMemberState,
};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(any(test, feature = "test-support"))]
pub fn persist_space_capability_from_sync_authority(
    store: &mut dyn LocalRuntimeStore,
    authority: &NewSyncAuthorityState,
) -> Result<(), StoreError> {
    let projection = space_capability_projection_from_sync_authority(store, authority)?;
    store.save_space_authority_record(projection.authority)?;
    for member in projection.members {
        store.save_space_member_authority_record(member)?;
    }
    for device in projection.devices {
        store.save_space_device_authority_record(device)?;
    }
    Ok(())
}

pub fn space_capability_projection_from_sync_authority(
    store: &mut dyn LocalRuntimeStore,
    authority: &NewSyncAuthorityState,
) -> Result<NewSyncAuthorityCapabilityProjection, StoreError> {
    let existing_snapshot = store.load_space_capability_snapshot(&authority.authority.space_id)?;
    let existing_devices = existing_snapshot
        .as_ref()
        .map(|snapshot| {
            snapshot
                .devices
                .iter()
                .map(|device| {
                    (
                        (
                            device.participant_id.clone(),
                            device.device_id.clone(),
                            device.admitted_at_epoch,
                        ),
                        device.clone(),
                    )
                })
                .collect::<BTreeMap<_, _>>()
        })
        .unwrap_or_default();
    let authority_state = existing_snapshot
        .as_ref()
        .map(|snapshot| snapshot.authority.authority_state)
        .unwrap_or(SpaceAuthorityState::Active);
    let authority_record = NewSpaceAuthorityRecord {
        space_id: authority.authority.space_id.clone(),
        authority_state,
        current_epoch: authority.authority.accepted_epoch,
        accepted_epoch: authority.authority.accepted_epoch,
        sync_scope_id: authority.authority.scope_id.clone(),
        sync_stream_id: authority.authority.stream_id.clone(),
        last_authority_event_id: Some(authority.authority.authority_frontier_id.clone()),
    };

    let participant_accounts = authority
        .authority
        .participants
        .iter()
        .map(|participant| {
            (
                participant.participant_id.clone(),
                participant.account_subject.clone(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let participant_removed_epochs = authority
        .authority
        .participants
        .iter()
        .filter_map(|participant| {
            participant
                .removed_at_epoch
                .map(|removed_at_epoch| (participant.participant_id.clone(), removed_at_epoch))
        })
        .collect::<BTreeMap<_, _>>();
    let authority_device_grants = authority
        .authority
        .devices
        .iter()
        .map(|device| {
            (
                device.participant_id.clone(),
                device.device_id.clone(),
                device.granted_at_epoch,
            )
        })
        .collect::<BTreeSet<_>>();

    let members = authority
        .authority
        .participants
        .iter()
        .map(|participant| NewSpaceMemberAuthorityRecord {
            space_id: authority.authority.space_id.clone(),
            participant_id: participant.participant_id.clone(),
            account_subject: participant.account_subject.clone(),
            role: participant.role,
            membership_state: if MembershipLifecycle::effective_terminal_epoch(
                participant.removed_at_epoch,
                authority.authority.accepted_epoch,
            )
            .is_some()
            {
                SpaceMembershipState::Revoked
            } else {
                SpaceMembershipState::Active
            },
            granted_at_epoch: participant.granted_at_epoch,
            publish_denied_at_epoch: participant.publish_denied_at_epoch,
            revoked_at_epoch: participant.removed_at_epoch,
        })
        .collect::<Vec<_>>();

    let mut devices = Vec::new();
    for device in &authority.authority.devices {
        let existing_device = existing_devices.get(&(
            device.participant_id.clone(),
            device.device_id.clone(),
            device.granted_at_epoch,
        ));
        let effective_revoked_at_epoch = MembershipLifecycle::effective_terminal_epoch(
            device.revoked_at_epoch,
            authority.authority.accepted_epoch,
        )
        .or_else(|| {
            MembershipLifecycle::effective_terminal_epoch(
                participant_removed_epochs
                    .get(&device.participant_id)
                    .copied(),
                authority.authority.accepted_epoch,
            )
        });
        devices.push(NewSpaceDeviceAuthorityRecord {
            space_id: authority.authority.space_id.clone(),
            participant_id: device.participant_id.clone(),
            device_id: device.device_id.clone(),
            account_subject: existing_device
                .map(|existing| existing.account_subject.clone())
                .or_else(|| participant_accounts.get(&device.participant_id).cloned())
                .ok_or(StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                })?,
            device_binding_id: device.device_binding_id.clone(),
            signing_public_key: device.signing_public_key.clone(),
            key_package_bytes: existing_device
                .map(|existing| existing.key_package_bytes.clone())
                .unwrap_or_default(),
            device_state: if effective_revoked_at_epoch.is_some() {
                SpaceDeviceState::Revoked
            } else {
                SpaceDeviceState::Active
            },
            admitted_at_epoch: device.granted_at_epoch,
            revoked_at_epoch: effective_revoked_at_epoch,
        });
    }

    for existing_device in existing_devices.values() {
        if authority_device_grants.contains(&(
            existing_device.participant_id.clone(),
            existing_device.device_id.clone(),
            existing_device.admitted_at_epoch,
        )) {
            continue;
        }
        let Some(removed_at_epoch) = MembershipLifecycle::effective_terminal_epoch(
            participant_removed_epochs
                .get(&existing_device.participant_id)
                .copied(),
            authority.authority.accepted_epoch,
        ) else {
            continue;
        };
        let revoked_at_epoch = MembershipLifecycle::effective_terminal_epoch(
            existing_device.revoked_at_epoch,
            authority.authority.accepted_epoch,
        )
        .unwrap_or(removed_at_epoch);
        devices.push(NewSpaceDeviceAuthorityRecord {
            space_id: authority.authority.space_id.clone(),
            participant_id: existing_device.participant_id.clone(),
            device_id: existing_device.device_id.clone(),
            account_subject: existing_device.account_subject.clone(),
            device_binding_id: existing_device.device_binding_id.clone(),
            signing_public_key: existing_device.signing_public_key.clone(),
            key_package_bytes: existing_device.key_package_bytes.clone(),
            device_state: SpaceDeviceState::Revoked,
            admitted_at_epoch: existing_device.admitted_at_epoch,
            revoked_at_epoch: Some(revoked_at_epoch),
        });
    }

    Ok(NewSyncAuthorityCapabilityProjection {
        authority: authority_record,
        members,
        devices,
    })
}

pub fn record_recipient_membership_active_observation(
    store: &mut dyn LocalRuntimeStore,
    authority: &NewSyncAuthorityState,
    account_subject: &str,
    device_id: &str,
    observed_at_unix_ms: u64,
) -> Result<bool, StoreError> {
    let Some(participant_id) =
        processed_identity_participant(authority, account_subject, device_id)
    else {
        return Ok(false);
    };
    store.record_recipient_invite_membership_active(
        account_subject,
        &authority.authority.space_id,
        participant_id,
        observed_at_unix_ms,
    )
}

pub(crate) fn processed_identity_participant<'a>(
    authority: &'a NewSyncAuthorityState,
    account_subject: &str,
    device_id: &str,
) -> Option<&'a str> {
    let device = authority
        .authority
        .devices
        .iter()
        .filter(|device| device.device_id == device_id)
        .max_by_key(|device| {
            (
                device.device_state == facets_store::SyncDeviceState::Active
                    && MembershipLifecycle::epoch_is_unset(device.revoked_at_epoch),
                device.granted_at_epoch,
            )
        })?;
    authority
        .authority
        .participants
        .iter()
        .find(|participant| {
            participant.participant_id == device.participant_id
                && participant.account_subject == account_subject
                && participant.member_state == SyncMemberState::Active
                && MembershipLifecycle::epoch_is_unset(participant.removed_at_epoch)
        })
        .map(|participant| participant.participant_id.as_str())
}
