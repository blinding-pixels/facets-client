ALTER TABLE identity_assertion_publication_state
  ADD COLUMN countersignature_expires_at_unix_ms INTEGER
  CHECK (countersignature_expires_at_unix_ms IS NULL OR countersignature_expires_at_unix_ms > 0);
