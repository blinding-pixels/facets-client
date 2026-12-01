use facets_sync::{SyncAuthorityState, SyncDeviceAuthority, SyncParticipantAuthority};

pub fn map_store_participant_to_sync(
    participant: facets_store::SyncParticipantAuthority,
) -> SyncParticipantAuthority {
    SyncParticipantAuthority {
        participant_id: participant.participant_id,
        account_subject: participant.account_subject,
        member_state: participant.member_state,
        granted_at_epoch: participant.granted_at_epoch,
        publish_authority: participant.publish_authority,
        publish_denied_at_epoch: participant.publish_denied_at_epoch,
        removed_at_epoch: participant.removed_at_epoch,
    }
}

pub fn map_store_device_to_sync(device: facets_store::SyncDeviceAuthority) -> SyncDeviceAuthority {
    SyncDeviceAuthority {
        device_id: device.device_id,
        device_binding_id: device.device_binding_id,
        participant_id: device.participant_id,
        signing_public_key: device.signing_public_key,
        device_state: device.device_state,
        granted_at_epoch: device.granted_at_epoch,
        revoked_at_epoch: device.revoked_at_epoch,
    }
}

pub fn map_new_participant_to_sync(
    participant: &facets_store::SyncParticipantAuthority,
) -> SyncParticipantAuthority {
    SyncParticipantAuthority {
        participant_id: participant.participant_id.clone(),
        account_subject: participant.account_subject.clone(),
        member_state: participant.member_state,
        granted_at_epoch: participant.granted_at_epoch,
        publish_authority: participant.publish_authority,
        publish_denied_at_epoch: participant.publish_denied_at_epoch,
        removed_at_epoch: participant.removed_at_epoch,
    }
}

pub fn map_new_device_to_sync(device: &facets_store::SyncDeviceAuthority) -> SyncDeviceAuthority {
    SyncDeviceAuthority {
        device_id: device.device_id.clone(),
        device_binding_id: device.device_binding_id.clone(),
        participant_id: device.participant_id.clone(),
        signing_public_key: device.signing_public_key.clone(),
        device_state: device.device_state,
        granted_at_epoch: device.granted_at_epoch,
        revoked_at_epoch: device.revoked_at_epoch,
    }
}

pub fn map_new_sync_authority_to_sync(
    authority: &facets_store::NewSyncAuthorityState,
    known_frontiers: Vec<facets_sync::KnownAuthorityFrontier>,
) -> SyncAuthorityState {
    SyncAuthorityState {
        space_id: authority.authority.space_id.clone(),
        scope_id: authority.authority.scope_id.clone(),
        stream_id: authority.authority.stream_id.clone(),
        accepted_epoch: authority.authority.accepted_epoch,
        authority_frontier_id: authority.authority.authority_frontier_id.clone(),
        frontier_epoch: authority.authority.frontier_epoch,
        known_frontiers,
        participants: authority
            .authority
            .participants
            .iter()
            .map(map_new_participant_to_sync)
            .collect(),
        devices: authority
            .authority
            .devices
            .iter()
            .map(map_new_device_to_sync)
            .collect(),
    }
}
