ALTER TABLE opaque_update_writer_ids RENAME TO opaque_update_writer_ids_32_bit;

CREATE TABLE opaque_update_writer_ids (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  client_id INTEGER NOT NULL CHECK (client_id >= 0 AND client_id <= 9007199254740991),
  next_clock INTEGER NOT NULL CHECK (next_clock >= 0),
  is_current INTEGER NOT NULL CHECK (is_current IN (0, 1)),
  PRIMARY KEY (scope_id, stream_id, client_id)
);

INSERT INTO opaque_update_writer_ids (scope_id, stream_id, client_id, next_clock, is_current)
SELECT scope_id, stream_id, client_id, next_clock, is_current
FROM opaque_update_writer_ids_32_bit;

DROP TABLE opaque_update_writer_ids_32_bit;

CREATE UNIQUE INDEX opaque_update_writer_ids_current_idx
  ON opaque_update_writer_ids (scope_id, stream_id)
  WHERE is_current = 1;
