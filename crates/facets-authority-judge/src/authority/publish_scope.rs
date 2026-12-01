use facets_sync::SyncEnvelope;

use facets_sync::{SyncAuthorityError, SyncAuthorityState};

use super::multi_space_scope::validate_expected_scope_stream;

pub(crate) fn validate_publish_scope(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
) -> Result<(), SyncAuthorityError> {
    validate_expected_scope_stream(&authority.scope_id, &authority.stream_id, envelope)
}
