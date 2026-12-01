CREATE INDEX sync_outbox_unresolved_lane_idx
  ON sync_outbox (
    scope_id, stream_id, id, envelope_kind, status, last_error_class,
    logical_document_id, native_logical_stream_id, local_update_sequence
  )
  WHERE status <> 'published';

CREATE INDEX sync_outbox_unresolved_profile_idx
  ON sync_outbox (protection_profile, scope_id, id)
  WHERE status <> 'published';
