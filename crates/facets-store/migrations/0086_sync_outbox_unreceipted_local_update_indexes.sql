CREATE INDEX sync_outbox_unreceipted_native_local_update_idx
  ON sync_outbox (
    scope_id, COALESCE(native_logical_stream_id, stream_id), local_update_sequence
  )
  WHERE local_update_sequence IS NOT NULL
    AND NOT (
      (status = 'published' AND published_relay_sequence IS NOT NULL)
      OR (status = 'failed' AND last_error_class = 'sync-epoch-superseded')
    );

CREATE INDEX sync_outbox_unreceipted_document_local_update_idx
  ON sync_outbox (scope_id, logical_document_id, local_update_sequence)
  WHERE logical_document_id IS NOT NULL
    AND local_update_sequence IS NOT NULL
    AND NOT (
      (status = 'published' AND published_relay_sequence IS NOT NULL)
      OR (status = 'failed' AND last_error_class = 'sync-epoch-superseded')
    );
