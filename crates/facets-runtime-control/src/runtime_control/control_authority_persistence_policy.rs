use crate::{runtime_control::SyncAuthorityPersistenceAuthorization, LocalRuntimeStore};
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_store::{NewSyncAuthorityState, StoreError, SyncDeviceState, SyncMemberState};

pub fn ensure_sync_authority_persistence_authorized(
    store: &mut dyn LocalRuntimeStore,
    current_authority: &facets_store::SyncStreamAuthorityState,
    next_authority: &NewSyncAuthorityState,
    authorization: SyncAuthorityPersistenceAuthorization<'_>,
) -> Result<(), StoreError> {
    if authorize_sync_authority_persistence(
        store,
        current_authority,
        next_authority,
        authorization,
    )? {
        Ok(())
    } else {
        Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        })
    }
}

pub fn authorize_sync_authority_persistence(
    store: &mut dyn LocalRuntimeStore,
    current_authority: &facets_store::SyncStreamAuthorityState,
    next_authority: &NewSyncAuthorityState,
    authorization: SyncAuthorityPersistenceAuthorization<'_>,
) -> Result<bool, StoreError> {
    if next_authority.authority.space_id != current_authority.space_id
        || next_authority.authority.scope_id != current_authority.scope_id
        || next_authority.authority.stream_id != current_authority.stream_id
    {
        return Ok(false);
    }

    if !MembershipLifecycle::authority_account_bindings_are_consistent(&next_authority.authority) {
        return Ok(false);
    }

    match authorization {
        SyncAuthorityPersistenceAuthorization::RuntimeAuthoredTransition => Ok(next_authority
            .authority
            .accepted_epoch
            > current_authority.accepted_epoch
            && preserves_existing_authority_bindings(current_authority, &next_authority.authority)),
        SyncAuthorityPersistenceAuthorization::RemoteControlReplay {
            control,
            admission_source,
        } => {
            if next_authority.authority.accepted_epoch <= current_authority.accepted_epoch {
                return Ok(false);
            }
            if !preserves_existing_authority_bindings(current_authority, &next_authority.authority)
            {
                return Ok(false);
            }
            MembershipLifecycle::validate_replayed_authority_control(
                store,
                current_authority,
                &next_authority.authority,
                control,
                admission_source,
            )
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
pub fn preserves_existing_authority_bindings_for_test(
    current_authority: &facets_store::SyncStreamAuthorityState,
    next_authority: &facets_store::SyncStreamAuthorityState,
) -> bool {
    preserves_existing_authority_bindings(current_authority, next_authority)
}

fn preserves_existing_authority_bindings(
    current_authority: &facets_store::SyncStreamAuthorityState,
    next_authority: &facets_store::SyncStreamAuthorityState,
) -> bool {
    current_authority.participants.iter().all(|current| {
        let Some(next) = next_authority
            .participants
            .iter()
            .find(|next| next.participant_id == current.participant_id)
        else {
            return false;
        };
        participant_binding_and_terminal_state_are_preserved(
            current,
            next,
            next_authority.accepted_epoch,
        )
    }) && current_authority.devices.iter().all(|current| {
        let Some(next) = next_authority.devices.iter().find(|next| {
            next.participant_id == current.participant_id
                && next.device_id == current.device_id
                && MembershipLifecycle::epochs_match(
                    next.granted_at_epoch,
                    current.granted_at_epoch,
                )
        }) else {
            return false;
        };
        let Some(next_participant) = next_authority
            .participants
            .iter()
            .find(|participant| participant.participant_id == next.participant_id)
        else {
            return false;
        };
        device_binding_and_terminal_state_are_preserved(
            current,
            next,
            next_participant,
            next_authority.accepted_epoch,
        )
    })
}

fn participant_binding_and_terminal_state_are_preserved(
    current: &facets_store::SyncParticipantAuthority,
    next: &facets_store::SyncParticipantAuthority,
    next_accepted_epoch: u64,
) -> bool {
    next.account_subject == current.account_subject
        && next.account_binding_public_key == current.account_binding_public_key
        && MembershipLifecycle::epochs_match(next.granted_at_epoch, current.granted_at_epoch)
        && match (current.member_state, next.member_state) {
            (SyncMemberState::Active, SyncMemberState::Active) => {
                MembershipLifecycle::epoch_is_unset(next.removed_at_epoch)
            }
            (SyncMemberState::Active, SyncMemberState::Removed) => {
                MembershipLifecycle::epoch_matches(next.removed_at_epoch, next_accepted_epoch)
            }
            (SyncMemberState::Removed, SyncMemberState::Removed) => {
                MembershipLifecycle::optional_epochs_match(
                    next.removed_at_epoch,
                    current.removed_at_epoch,
                )
            }
            (SyncMemberState::Removed, SyncMemberState::Active) => false,
        }
}

fn device_binding_and_terminal_state_are_preserved(
    current: &facets_store::SyncDeviceAuthority,
    next: &facets_store::SyncDeviceAuthority,
    next_participant: &facets_store::SyncParticipantAuthority,
    next_accepted_epoch: u64,
) -> bool {
    next.participant_id == current.participant_id
        && next.device_binding_id == current.device_binding_id
        && next.signing_public_key == current.signing_public_key
        && MembershipLifecycle::epochs_match(next.granted_at_epoch, current.granted_at_epoch)
        && !(next_participant.member_state == SyncMemberState::Removed
            && next.device_state == SyncDeviceState::Active)
        && match (current.device_state, next.device_state) {
            (SyncDeviceState::Active, SyncDeviceState::Active) => {
                MembershipLifecycle::epoch_is_unset(next.revoked_at_epoch)
            }
            (SyncDeviceState::Active, SyncDeviceState::Revoked) => {
                MembershipLifecycle::epoch_matches(next.revoked_at_epoch, next_accepted_epoch)
            }
            (SyncDeviceState::Revoked, SyncDeviceState::Revoked) => {
                MembershipLifecycle::optional_epochs_match(
                    next.revoked_at_epoch,
                    current.revoked_at_epoch,
                )
            }
            (SyncDeviceState::Revoked, SyncDeviceState::Active) => false,
        }
}
