CREATE TABLE sync_lane_exchange_attempts (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  attempt_count INTEGER NOT NULL CHECK (attempt_count > 0),
  next_attempt_unix_ms INTEGER NOT NULL CHECK (next_attempt_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id)
) WITHOUT ROWID;
