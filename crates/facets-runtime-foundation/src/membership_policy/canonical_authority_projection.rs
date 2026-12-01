use facets_store::{
    NewSyncAuthorityState, StoreError, StoredSpaceCapabilitySnapshot, SyncStreamAuthorityState,
};

use super::MembershipLifecycle;

impl MembershipLifecycle {
    pub fn project_next_sync_authority_from_canonical_snapshot(
        snapshot: &StoredSpaceCapabilitySnapshot,
        current_authority: &SyncStreamAuthorityState,
        next_epoch: u64,
    ) -> Result<NewSyncAuthorityState, StoreError> {
        if snapshot.authority.accepted_epoch != next_epoch
            || snapshot.authority.current_epoch != next_epoch
            || snapshot.authority.space_id != current_authority.space_id
            || current_authority
                .accepted_epoch
                .checked_add(1)
                .is_none_or(|expected| expected != next_epoch)
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: facets_store::StoreSpaceAuthorityCause::Direct,
            });
        }

        let canonical = snapshot.project_sync_authority_state()?;
        let mut next = super::authority_epoch_advance::begin_sync_authority_epoch_advance(
            current_authority,
            next_epoch,
        )?;
        next.participants = canonical.participants;
        next.devices = canonical.devices;
        Self::carry_forward_verified_participant_history(
            &mut next.participants,
            current_authority,
            next_epoch,
        )?;
        Self::validate_device_continuity_for_next_frontier(
            &next.devices,
            current_authority,
            next_epoch,
        )?;
        super::authority_epoch_advance::finish_sync_authority_epoch_advance(next)
    }

    pub fn preserve_matching_verified_role_history(
        projected: &mut SyncStreamAuthorityState,
        verified: &SyncStreamAuthorityState,
    ) -> Result<(), StoreError> {
        if projected.accepted_epoch != verified.accepted_epoch {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        for projected_participant in &mut projected.participants {
            let verified_participant = verified
                .participants
                .iter()
                .find(|participant| {
                    participant.participant_id == projected_participant.participant_id
                })
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?;
            if verified_participant.account_subject != projected_participant.account_subject
                || verified_participant.granted_at_epoch != projected_participant.granted_at_epoch
                || verified_participant.role != projected_participant.role
                || verified_participant.role_at_epoch(projected.accepted_epoch)
                    != Some(projected_participant.role)
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                });
            }
            projected_participant.role_history = verified_participant.role_history.clone();
            projected_participant
                .account_binding_public_key
                .clone_from(&verified_participant.account_binding_public_key);
            projected_participant
                .profile_key
                .clone_from(&verified_participant.profile_key);
        }
        Ok(())
    }

    fn carry_forward_verified_participant_history(
        projected: &mut [facets_store::SyncParticipantAuthority],
        current_authority: &SyncStreamAuthorityState,
        next_epoch: u64,
    ) -> Result<(), StoreError> {
        for projected_participant in projected.iter_mut() {
            let desired_role = projected_participant.role;
            let Some(current_participant) =
                current_authority.participants.iter().find(|participant| {
                    participant.participant_id == projected_participant.participant_id
                })
            else {
                if projected_participant.granted_at_epoch != next_epoch {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: facets_store::StoreSyncAuthorityCause::Direct,
                    });
                }
                continue;
            };
            if current_participant.account_subject != projected_participant.account_subject
                || current_participant.granted_at_epoch != projected_participant.granted_at_epoch
                || current_participant.role_at_epoch(current_authority.accepted_epoch)
                    != Some(current_participant.role)
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                });
            }
            projected_participant.role = current_participant.role;
            projected_participant.role_history = current_participant.role_history.clone();
            projected_participant
                .account_binding_public_key
                .clone_from(&current_participant.account_binding_public_key);
            projected_participant
                .profile_key
                .clone_from(&current_participant.profile_key);
            if desired_role != current_participant.role {
                projected_participant.assign_role_at_epoch(desired_role, next_epoch)?;
            }
        }
        if current_authority.participants.iter().any(|current| {
            !projected
                .iter()
                .any(|projected| projected.participant_id == current.participant_id)
        }) {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        Ok(())
    }

    fn validate_device_continuity_for_next_frontier(
        projected: &[facets_store::SyncDeviceAuthority],
        current_authority: &SyncStreamAuthorityState,
        next_epoch: u64,
    ) -> Result<(), StoreError> {
        if projected.iter().any(|projected| {
            !current_authority.devices.iter().any(|current| {
                projected.participant_id == current.participant_id
                    && projected.device_id == current.device_id
                    && projected.granted_at_epoch == current.granted_at_epoch
            }) && projected.granted_at_epoch != next_epoch
        }) {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        for current in &current_authority.devices {
            let projected = projected
                .iter()
                .find(|projected| {
                    projected.participant_id == current.participant_id
                        && projected.device_id == current.device_id
                        && projected.granted_at_epoch == current.granted_at_epoch
                })
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                })?;
            if projected.device_binding_id != current.device_binding_id
                || projected.signing_public_key != current.signing_public_key
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                });
            }
            match (current.device_state, projected.device_state) {
                (
                    facets_store::SyncDeviceState::Revoked,
                    facets_store::SyncDeviceState::Revoked,
                ) if projected.revoked_at_epoch == current.revoked_at_epoch => {}
                (facets_store::SyncDeviceState::Active, facets_store::SyncDeviceState::Active)
                    if projected.revoked_at_epoch.is_none() => {}
                (facets_store::SyncDeviceState::Active, facets_store::SyncDeviceState::Revoked)
                    if projected.revoked_at_epoch == Some(next_epoch) => {}
                (
                    facets_store::SyncDeviceState::Active | facets_store::SyncDeviceState::Revoked,
                    facets_store::SyncDeviceState::Active | facets_store::SyncDeviceState::Revoked,
                ) => {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: facets_store::StoreSyncAuthorityCause::Direct,
                    });
                }
            }
        }
        Ok(())
    }
}
