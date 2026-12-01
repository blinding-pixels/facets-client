CREATE TABLE invite_relay_package_upload_outbox_replacement (
  upload_id TEXT PRIMARY KEY CHECK (length(trim(upload_id)) > 0),
  package_kind TEXT NOT NULL CHECK (
    package_kind IN ('envelope', 'claim', 'device-admission-request', 'admission-rejection')
  ),
  invite_id TEXT NOT NULL CHECK (length(trim(invite_id)) > 0),
  recipient_claim_handle TEXT CHECK (
    recipient_claim_handle IS NULL OR length(trim(recipient_claim_handle)) > 0
  ),
  inviter_display_name TEXT CHECK (
    inviter_display_name IS NULL OR length(trim(inviter_display_name)) > 0
  ),
  package_sha256 TEXT NOT NULL CHECK (length(trim(package_sha256)) = 64),
  package_bytes BLOB NOT NULL CHECK (length(package_bytes) > 0),
  status TEXT NOT NULL CHECK (
    status IN (
      'pending', 'publishing', 'accepted', 'failed-retryable', 'awaiting-recipient',
      'failed-terminal'
    )
  ),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_error_class TEXT CHECK (last_error_class IS NULL OR length(trim(last_error_class)) > 0),
  relay_claim_package_id INTEGER CHECK (
    relay_claim_package_id IS NULL OR relay_claim_package_id > 0
  ),
  accepted_at_unix_ms INTEGER CHECK (accepted_at_unix_ms IS NULL OR accepted_at_unix_ms > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  CHECK (
    (package_kind IN ('envelope', 'admission-rejection') AND recipient_claim_handle IS NOT NULL)
    OR (package_kind IN ('claim', 'device-admission-request') AND recipient_claim_handle IS NULL)
  )
);
INSERT INTO invite_relay_package_upload_outbox_replacement SELECT * FROM invite_relay_package_upload_outbox;
UPDATE invite_relay_package_upload_outbox_replacement
SET status = 'awaiting-recipient', last_error_class = NULL
WHERE package_kind = 'envelope'
  AND status = 'failed-retryable'
  AND last_error_class = 'invite-recipient-key-pending';
DROP TABLE invite_relay_package_upload_outbox;
ALTER TABLE invite_relay_package_upload_outbox_replacement RENAME TO invite_relay_package_upload_outbox;
CREATE INDEX idx_invite_relay_package_upload_outbox_claim
  ON invite_relay_package_upload_outbox(status, next_retry_unix_ms, created_at_unix_ms, upload_id);
CREATE INDEX idx_invite_relay_package_upload_outbox_invite
  ON invite_relay_package_upload_outbox(invite_id, package_kind, status, created_at_unix_ms);
