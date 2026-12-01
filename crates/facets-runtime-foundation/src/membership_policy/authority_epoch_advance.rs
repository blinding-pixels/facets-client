use facets_store::{
    canonical_frontier_metadata_v1, compute_authority_frontier_id_v1,
    validate_sync_authority_frontier_state, NewSyncAuthorityState, StoreError,
    SyncStreamAuthorityState,
};

pub fn begin_sync_authority_epoch_advance(
    current: &SyncStreamAuthorityState,
    next_epoch: u64,
) -> Result<SyncStreamAuthorityState, StoreError> {
    if current.accepted_epoch.checked_add(1) != Some(next_epoch) {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }

    let SyncStreamAuthorityState {
        space_id,
        scope_id,
        stream_id,
        accepted_epoch: _,
        authority_frontier_id,
        frontier_epoch: _,
        participants,
        devices,
    } = current.clone();

    Ok(SyncStreamAuthorityState {
        space_id,
        scope_id,
        stream_id,
        accepted_epoch: next_epoch,
        authority_frontier_id,
        frontier_epoch: next_epoch,
        participants,
        devices,
    })
}

pub fn finish_sync_authority_epoch_advance(
    mut next: SyncStreamAuthorityState,
) -> Result<NewSyncAuthorityState, StoreError> {
    let next_epoch = next.accepted_epoch;
    next.authority_frontier_id =
        compute_authority_frontier_id_v1(&canonical_frontier_metadata_v1(&next, next_epoch)?)?;
    validate_sync_authority_frontier_state(&next)?;
    Ok(NewSyncAuthorityState { authority: next })
}
