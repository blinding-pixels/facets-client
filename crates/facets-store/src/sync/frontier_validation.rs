use std::collections::BTreeSet;

use crate::{
    validate_account_subject, validate_device_authority_grant_history, validate_device_binding_id,
    validate_device_id, validate_participant_id, validate_participant_role_history,
    validate_space_id, CanonicalFrontierDeviceAuthorityEntryV1,
    CanonicalFrontierMemberAuthorityEntryV1, CanonicalFrontierMetadataV1, DeviceAuthorityGrantView,
    RecognizedAuthorityFrontier, RecognizedAuthorityFrontierStatus, StoreError,
    SyncDeviceAuthority, SyncDeviceState, SyncMemberState, SyncParticipantAuthority,
    SyncParticipantPublishAuthority, SyncStreamAuthorityState, CANONICAL_FRONTIER_NO_CLOSURE,
    CANONICAL_FRONTIER_SCHEMA_VERSION_V6, RETIRED_FRONTIER_REVOCATION_POLICY_V6,
};

pub fn compute_authority_frontier_id_v1(
    metadata: &CanonicalFrontierMetadataV1,
) -> Result<String, StoreError> {
    let encoded =
        serde_json::to_vec(metadata).map_err(|error| StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::FrontierMetadataEncode(error.classify()),
        })?;
    Ok(facets_crypto::authority_frontier_metadata_sha256_hex(
        &encoded,
    ))
}

pub fn validate_sync_authority_frontier_state(
    authority: &SyncStreamAuthorityState,
) -> Result<(), StoreError> {
    validate_space_id(&authority.space_id)?;
    if authority.accepted_epoch == 0 || authority.frontier_epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if authority.frontier_epoch != authority.accepted_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if facets_crypto::Sha256Hex::parse(&authority.authority_frontier_id).is_err() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let mut participant_ids = BTreeSet::new();
    for participant in &authority.participants {
        validate_sync_participant_authority(participant, authority.accepted_epoch)?;
        if !participant_ids.insert(participant.participant_id.as_str()) {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }

    for device in &authority.devices {
        validate_sync_device_authority(device, authority.accepted_epoch)?;
        if !participant_ids.contains(device.participant_id.as_str()) {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    let participant_accounts = authority
        .participants
        .iter()
        .map(|participant| {
            (
                participant.participant_id.as_str(),
                participant.account_subject.as_str(),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    validate_device_authority_grant_history(authority.devices.iter().map(|device| {
        DeviceAuthorityGrantView {
            participant_id: &device.participant_id,
            account_subject: participant_accounts
                .get(device.participant_id.as_str())
                .copied()
                .unwrap_or_default(),
            device_id: &device.device_id,
            device_binding_id: &device.device_binding_id,
            signing_public_key: &device.signing_public_key,
            granted_at_epoch: device.granted_at_epoch,
            revoked_at_epoch: device.revoked_at_epoch,
        }
    }))?;

    let expected_frontier_id = compute_authority_frontier_id_v1(&canonical_frontier_metadata_v1(
        authority,
        authority.frontier_epoch,
    )?)?;
    if authority.authority_frontier_id != expected_frontier_id {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let recognized = recognized_authority_frontiers_v1(authority)?;
    let mut recognized_ids = BTreeSet::new();
    for frontier in recognized {
        if !recognized_ids.insert(frontier.authority_frontier_id) {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }

    Ok(())
}

pub fn recognized_authority_frontiers_v1(
    authority: &SyncStreamAuthorityState,
) -> Result<Vec<RecognizedAuthorityFrontier>, StoreError> {
    let mut frontiers = Vec::new();
    for frontier_epoch in 1..=authority.accepted_epoch {
        let frontier_id = compute_authority_frontier_id_v1(&canonical_frontier_metadata_v1(
            authority,
            frontier_epoch,
        )?)?;
        let status = if frontier_epoch == authority.accepted_epoch {
            RecognizedAuthorityFrontierStatus::Current
        } else {
            RecognizedAuthorityFrontierStatus::HistoricalOpen
        };
        frontiers.push(RecognizedAuthorityFrontier {
            authority_frontier_id: frontier_id,
            frontier_epoch,
            status,
        });
    }
    Ok(frontiers)
}

pub fn canonical_frontier_metadata_v1(
    authority: &SyncStreamAuthorityState,
    frontier_epoch: u64,
) -> Result<CanonicalFrontierMetadataV1, StoreError> {
    if frontier_epoch == 0 || frontier_epoch > authority.accepted_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let mut members = authority
        .participants
        .iter()
        .filter(|participant| participant.granted_at_epoch <= frontier_epoch)
        .map(|participant| {
            Ok(CanonicalFrontierMemberAuthorityEntryV1 {
                participant_id: participant.participant_id.clone(),
                role: participant.role_at_epoch(frontier_epoch).ok_or(
                    StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    },
                )?,
                member_state: if participant
                    .removed_at_epoch
                    .is_some_and(|removed_at_epoch| removed_at_epoch <= frontier_epoch)
                {
                    SyncMemberState::Removed
                } else {
                    SyncMemberState::Active
                },
                granted_at_epoch: participant.granted_at_epoch,
                publish_authority: if participant
                    .publish_denied_at_epoch
                    .is_some_and(|denied_at_epoch| denied_at_epoch <= frontier_epoch)
                {
                    SyncParticipantPublishAuthority::Denied
                } else {
                    SyncParticipantPublishAuthority::Allowed
                },
                publish_denied_at_epoch: participant
                    .publish_denied_at_epoch
                    .filter(|denied_at_epoch| *denied_at_epoch <= frontier_epoch),
                removed_at_epoch: participant
                    .removed_at_epoch
                    .filter(|removed_at_epoch| *removed_at_epoch <= frontier_epoch),
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    members.sort_by(|left, right| {
        left.participant_id
            .cmp(&right.participant_id)
            .then(left.granted_at_epoch.cmp(&right.granted_at_epoch))
            .then(left.removed_at_epoch.cmp(&right.removed_at_epoch))
    });

    let mut devices = authority
        .devices
        .iter()
        .filter(|device| device.granted_at_epoch <= frontier_epoch)
        .map(|device| CanonicalFrontierDeviceAuthorityEntryV1 {
            device_id: device.device_id.clone(),
            participant_id: device.participant_id.clone(),
            signing_public_key_fingerprint: lowercase_hex(
                &facets_crypto::certified_device_signing_key_sha256(&device.signing_public_key),
            ),
            device_state: if device
                .revoked_at_epoch
                .is_some_and(|revoked_at_epoch| revoked_at_epoch <= frontier_epoch)
            {
                SyncDeviceState::Revoked
            } else {
                SyncDeviceState::Active
            },
            granted_at_epoch: device.granted_at_epoch,
            revoked_at_epoch: device
                .revoked_at_epoch
                .filter(|revoked_at_epoch| *revoked_at_epoch <= frontier_epoch),
        })
        .collect::<Vec<_>>();
    devices.sort_by(|left, right| {
        left.device_id
            .cmp(&right.device_id)
            .then(left.participant_id.cmp(&right.participant_id))
            .then(
                left.signing_public_key_fingerprint
                    .cmp(&right.signing_public_key_fingerprint),
            )
            .then(left.granted_at_epoch.cmp(&right.granted_at_epoch))
            .then(left.revoked_at_epoch.cmp(&right.revoked_at_epoch))
    });

    Ok(CanonicalFrontierMetadataV1 {
        frontier_schema_version: CANONICAL_FRONTIER_SCHEMA_VERSION_V6,
        space_id: authority.space_id.clone(),
        accepted_epoch: frontier_epoch,
        retired_revocation_policy: RETIRED_FRONTIER_REVOCATION_POLICY_V6,
        members,
        devices,
        closure_snapshot_epoch: CANONICAL_FRONTIER_NO_CLOSURE,
    })
}
fn validate_sync_participant_authority(
    participant: &SyncParticipantAuthority,
    accepted_epoch: u64,
) -> Result<(), StoreError> {
    validate_participant_id(&participant.participant_id)?;
    validate_account_subject(&participant.account_subject)?;
    validate_participant_role_history(participant, accepted_epoch)?;
    if participant.granted_at_epoch == 0 || participant.granted_at_epoch > accepted_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if participant
        .publish_denied_at_epoch
        .is_some_and(|epoch| epoch < participant.granted_at_epoch || epoch > accepted_epoch)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    match participant.member_state {
        SyncMemberState::Active => {
            if participant.removed_at_epoch.is_some() {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
        SyncMemberState::Removed => {
            let Some(removed_at_epoch) = participant.removed_at_epoch else {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            };
            if removed_at_epoch < participant.granted_at_epoch || removed_at_epoch > accepted_epoch
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
    }
    match (
        participant.publish_authority,
        participant.publish_denied_at_epoch,
    ) {
        (SyncParticipantPublishAuthority::Allowed, Some(_)) => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        (SyncParticipantPublishAuthority::Denied, None) => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        _ => {}
    }
    if participant.member_state == SyncMemberState::Active
        && participant.role.may_publish()
            != (participant.publish_authority == SyncParticipantPublishAuthority::Allowed)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    Ok(())
}

fn validate_sync_device_authority(
    device: &SyncDeviceAuthority,
    accepted_epoch: u64,
) -> Result<(), StoreError> {
    validate_device_id(&device.device_id)?;
    validate_participant_id(&device.participant_id)?;
    validate_device_binding_id(&device.device_binding_id)?;
    if device.granted_at_epoch == 0 || device.granted_at_epoch > accepted_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if device.signing_public_key.is_empty() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    match device.device_state {
        SyncDeviceState::Active => {
            if device.revoked_at_epoch.is_some() {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
        SyncDeviceState::Revoked => {
            let Some(revoked_at_epoch) = device.revoked_at_epoch else {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            };
            if revoked_at_epoch < device.granted_at_epoch || revoked_at_epoch > accepted_epoch {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
    }

    Ok(())
}

fn lowercase_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}
