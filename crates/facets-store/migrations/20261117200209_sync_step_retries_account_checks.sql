CREATE TABLE sync_step_retries_next (
  step_kind TEXT NOT NULL CHECK (length(trim(step_kind)) > 0),
  step_key TEXT NOT NULL CHECK (length(trim(step_key)) > 0),
  attempt_count INTEGER NOT NULL CHECK (attempt_count >= 0),
  next_attempt_unix_ms INTEGER CHECK (next_attempt_unix_ms IS NULL OR next_attempt_unix_ms > 0),
  PRIMARY KEY (step_kind, step_key)
) STRICT, WITHOUT ROWID;

INSERT INTO sync_step_retries_next SELECT * FROM sync_step_retries;

DROP TABLE sync_step_retries;

ALTER TABLE sync_step_retries_next RENAME TO sync_step_retries;
