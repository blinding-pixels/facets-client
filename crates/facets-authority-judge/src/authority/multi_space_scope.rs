use facets_sync::SyncEnvelope;

use facets_sync::SyncAuthorityError;

pub(crate) fn validate_expected_scope_stream(
    expected_scope_id: &facets_sync::ScopeId,
    expected_stream_id: &str,
    envelope: &SyncEnvelope,
) -> Result<(), SyncAuthorityError> {
    if envelope.scope_id != *expected_scope_id {
        return Err(SyncAuthorityError::ScopeMismatch);
    }
    if envelope.stream_id != expected_stream_id {
        return Err(SyncAuthorityError::StreamMismatch);
    }

    Ok(())
}
