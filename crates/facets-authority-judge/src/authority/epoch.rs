use facets_sync::SyncEnvelope;

use facets_sync::{RelaySignedHeader, SyncAuthorityError, SyncAuthorityState};

pub(crate) fn validate_epoch_state(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
) -> Result<(), SyncAuthorityError> {
    if authority.accepted_epoch == 0
        || authority.frontier_epoch != authority.accepted_epoch
        || authority.authority_frontier_id.trim().is_empty()
        || authority.known_frontiers.is_empty()
    {
        return Err(SyncAuthorityError::MissingFrontierState);
    }
    if public_data.frontier_epoch == 0
        || public_data.frontier_epoch > authority.accepted_epoch
        || envelope.epoch != public_data.frontier_epoch
    {
        return Err(SyncAuthorityError::FrontierEpochMismatch);
    }

    Ok(())
}
