use crate::{
    validate_locator, validate_space_id, StoreError, StoredSpaceAuthorityRecord,
    StoredSpaceCapabilitySnapshot, StoredSyncAuthorityState,
};

pub(crate) fn validate_space_scoped_sync_authority_link(
    authority: &StoredSyncAuthorityState,
    linked_space_authority: Option<&StoredSpaceAuthorityRecord>,
) -> Result<(), StoreError> {
    validate_space_id(&authority.authority.space_id)?;
    validate_locator(
        &authority.authority.scope_id,
        &authority.authority.stream_id,
    )?;

    let Some(linked_space_authority) = linked_space_authority else {
        return Ok(());
    };
    validate_space_id(&linked_space_authority.space_id)?;
    validate_locator(
        &linked_space_authority.sync_scope_id,
        &linked_space_authority.sync_stream_id,
    )?;
    if authority.authority.space_id != linked_space_authority.space_id
        || authority.authority.scope_id != linked_space_authority.sync_scope_id
        || authority.authority.stream_id != linked_space_authority.sync_stream_id
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    Ok(())
}

pub(crate) fn validate_space_scoped_snapshot_link(
    snapshot: &StoredSpaceCapabilitySnapshot,
    linked_sync_authority: Option<&StoredSyncAuthorityState>,
) -> Result<(), StoreError> {
    snapshot.validate_invariants()?;

    let Some(linked_sync_authority) = linked_sync_authority else {
        return Ok(());
    };
    validate_space_scoped_sync_authority_link(linked_sync_authority, Some(&snapshot.authority))
        .map_err(|error| StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::SnapshotSyncLink(Box::new(error)),
        })
}
