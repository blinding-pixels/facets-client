CREATE INDEX sync_outbox_lane_head_idx
  ON sync_outbox (
    scope_id, id, envelope_kind, stream_id, status, next_retry_unix_ms,
    updated_at_unix_ms, claim_owner_id, wait_kind, logical_document_id,
    native_logical_stream_id, local_update_sequence, author_device_id
  )
  WHERE status <> 'acknowledged';

CREATE INDEX opaque_updates_project_structure_idx
  ON opaque_updates (scope_id, stream_id, sequence)
  WHERE origin_id = 'host-project-structure';
