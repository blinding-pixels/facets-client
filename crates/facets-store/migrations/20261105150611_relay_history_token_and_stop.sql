ALTER TABLE sync_relay_history DROP COLUMN accepted_cursor_row_identity;

ALTER TABLE sync_relay_history ADD COLUMN history_broken_at_unix_ms INTEGER
CHECK (
  history_broken_at_unix_ms IS NULL
  OR history_broken_at_unix_ms > 0
);

ALTER TABLE sync_relay_history ADD COLUMN history_broken_kind TEXT
CHECK (
  (history_broken_kind IS NULL AND history_broken_at_unix_ms IS NULL)
  OR (
    history_broken_kind IN ('behind', 'forked')
    AND history_broken_at_unix_ms IS NOT NULL
  )
);

CREATE TABLE sync_relay_row_identities (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  row_identity TEXT NOT NULL CHECK (
    length(row_identity) = 64 AND row_identity = lower(row_identity)
  ),
  PRIMARY KEY (scope_id, stream_id, relay_sequence),
  FOREIGN KEY (scope_id, stream_id)
    REFERENCES sync_relay_history (scope_id, stream_id)
    ON DELETE CASCADE
);
