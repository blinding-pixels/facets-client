ALTER TABLE identity_assertion_publication_state
  ADD COLUMN next_attempt_unix_ms INTEGER
  CHECK (next_attempt_unix_ms IS NULL OR next_attempt_unix_ms >= 0);
