CREATE TABLE account_recovery_relay_work (
  facets_account_id TEXT NOT NULL CHECK (length(trim(facets_account_id)) > 0),
  work_kind TEXT NOT NULL CHECK (work_kind IN ('wrap-upload', 'notice-confirm')),
  request_id TEXT NOT NULL CHECK (length(request_id) > 0),
  work_state TEXT NOT NULL CHECK (work_state IN ('owed', 'delivered', 'refused')),
  attempt_count INTEGER NOT NULL CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  PRIMARY KEY (facets_account_id, work_kind),
  CHECK (work_state = 'owed' OR next_retry_unix_ms IS NULL)
);
