ALTER TABLE sync_native_receive_receipts ADD COLUMN opaque_update_sequence INTEGER
CHECK (opaque_update_sequence IS NULL OR opaque_update_sequence > 0);

CREATE UNIQUE INDEX sync_native_receive_receipts_opaque_update_idx
  ON sync_native_receive_receipts (scope_id, lane_id, opaque_update_sequence)
  WHERE opaque_update_sequence IS NOT NULL;
