DROP INDEX sync_outbox_local_update_unique_idx;
CREATE UNIQUE INDEX sync_outbox_local_update_unique_idx
  ON sync_outbox (scope_id, COALESCE(native_logical_stream_id, stream_id),
    COALESCE(logical_document_id, ''), local_update_sequence, lane_sequence)
  WHERE local_update_sequence IS NOT NULL;

ALTER TABLE sync_document_historical_pending_updates ADD COLUMN part_group_digest BLOB;
ALTER TABLE sync_document_historical_pending_updates ADD COLUMN part_index INTEGER;
ALTER TABLE sync_document_historical_pending_updates ADD COLUMN part_count INTEGER;
ALTER TABLE sync_document_historical_pending_updates ADD COLUMN part_refusal_reason TEXT;
CREATE INDEX sync_document_pending_part_group_idx
  ON sync_document_historical_pending_updates (scope_id, logical_document_id, author_device_id, part_group_digest, part_index)
  WHERE part_group_digest IS NOT NULL;
