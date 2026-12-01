use super::sync_authority_mapping::{map_store_device_to_sync, map_store_participant_to_sync};
use crate::LocalRuntimeStore;
use facets_store::recognized_authority_frontiers_v1;
use facets_store::{StoreError, StoredSyncAuthorityState};
use facets_sync::SyncAuthorityState;
pub fn known_frontiers_from_store_authority(
    authority: &facets_store::SyncStreamAuthorityState,
) -> Result<Vec<facets_sync::KnownAuthorityFrontier>, StoreError> {
    recognized_authority_frontiers_v1(authority).map(|frontiers| {
        frontiers
            .into_iter()
            .map(|frontier| facets_sync::KnownAuthorityFrontier {
                authority_frontier_id: frontier.authority_frontier_id,
                frontier_epoch: frontier.frontier_epoch,
                status: match frontier.status {
                    facets_store::RecognizedAuthorityFrontierStatus::Current => {
                        facets_sync::KnownAuthorityFrontierStatus::Current
                    }
                    facets_store::RecognizedAuthorityFrontierStatus::HistoricalOpen => {
                        facets_sync::KnownAuthorityFrontierStatus::HistoricalOpen
                    }
                },
            })
            .collect()
    })
}

pub fn validate_persisted_sync_keying_epoch_alignment(
    store: &mut dyn LocalRuntimeStore,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    accepted_epoch: u64,
) -> Result<(), StoreError> {
    if accepted_epoch == 0 {
        return Err(StoreError::InvalidKeyingState);
    }
    match store.load_latest_sync_keying_epoch(scope_id, stream_id)? {
        Some(latest) if latest.epoch.epoch == accepted_epoch => Ok(()),
        _ => Err(StoreError::InvalidKeyingState),
    }
}

pub fn sync_authority_from_store(
    stored: StoredSyncAuthorityState,
) -> Result<SyncAuthorityState, StoreError> {
    let known_frontiers = known_frontiers_from_store_authority(&stored.authority)?;
    Ok(SyncAuthorityState {
        space_id: stored.authority.space_id,
        scope_id: stored.authority.scope_id,
        stream_id: stored.authority.stream_id,
        accepted_epoch: stored.authority.accepted_epoch,
        authority_frontier_id: stored.authority.authority_frontier_id,
        frontier_epoch: stored.authority.frontier_epoch,
        known_frontiers,
        participants: stored
            .authority
            .participants
            .into_iter()
            .map(map_store_participant_to_sync)
            .collect(),
        devices: stored
            .authority
            .devices
            .into_iter()
            .map(map_store_device_to_sync)
            .collect(),
    })
}
