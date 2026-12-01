ALTER TABLE space_authority ADD COLUMN signed_cleanup_request BLOB;
ALTER TABLE space_authority ADD COLUMN cleanup_status TEXT
  CHECK (cleanup_status IN ('pending', 'in-progress', 'complete', 'needs-attention'));
ALTER TABLE space_authority ADD COLUMN cleanup_attempt_count INTEGER NOT NULL DEFAULT 0
  CHECK (cleanup_attempt_count >= 0);
ALTER TABLE space_authority ADD COLUMN cleanup_next_retry_unix_ms INTEGER
  CHECK (cleanup_next_retry_unix_ms IS NULL OR cleanup_next_retry_unix_ms > 0);
ALTER TABLE space_authority ADD COLUMN cleanup_last_outcome TEXT
  CHECK ((signed_cleanup_request IS NULL AND cleanup_status IS NULL)
    OR (signed_cleanup_request IS NOT NULL AND length(signed_cleanup_request) > 0
      AND cleanup_status IS NOT NULL AND authority_state = 'closed'));
CREATE TRIGGER immutable_space_cleanup_request
BEFORE UPDATE ON space_authority
WHEN OLD.signed_cleanup_request IS NOT NULL
  AND NEW.signed_cleanup_request IS NOT OLD.signed_cleanup_request
BEGIN
  SELECT RAISE(ABORT, 'immutable-space-cleanup-request');
END;
