CREATE TABLE sync_step_retries (
  step_kind TEXT NOT NULL CHECK (
    step_kind IN (
      'account-sealed-record',
      'space-step',
      'pruned-history-probe',
      'invite-discovery'
    )
  ),
  step_key TEXT NOT NULL CHECK (length(trim(step_key)) > 0),
  attempt_count INTEGER NOT NULL CHECK (attempt_count >= 0),
  next_attempt_unix_ms INTEGER CHECK (next_attempt_unix_ms IS NULL OR next_attempt_unix_ms > 0),
  PRIMARY KEY (step_kind, step_key)
) STRICT, WITHOUT ROWID;
