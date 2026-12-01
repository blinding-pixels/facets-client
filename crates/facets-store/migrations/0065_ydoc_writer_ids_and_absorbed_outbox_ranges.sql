CREATE TABLE opaque_update_writer_ids (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  client_id INTEGER NOT NULL CHECK (client_id >= 0 AND client_id <= 4294967295),
  next_clock INTEGER NOT NULL CHECK (next_clock >= 0),
  is_current INTEGER NOT NULL CHECK (is_current IN (0, 1)),
  PRIMARY KEY (scope_id, stream_id, client_id)
);

CREATE UNIQUE INDEX opaque_update_writer_ids_current_idx
  ON opaque_update_writer_ids (scope_id, stream_id)
  WHERE is_current = 1;

ALTER TABLE sync_outbox ADD COLUMN local_update_sequence_through INTEGER CHECK (
  local_update_sequence_through IS NULL
  OR local_update_sequence_through > local_update_sequence
);
