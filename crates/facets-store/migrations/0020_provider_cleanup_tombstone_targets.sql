ALTER TABLE file_manifest_tombstones RENAME TO prior_file_manifest_tombstones;

CREATE TABLE "file_manifest_tombstones" (
  file_id TEXT UNIQUE CHECK (length(trim(file_id)) > 0),
  tombstone_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(tombstone_id)) > 0),
  revision_id TEXT CHECK (length(trim(revision_id)) > 0),
  scope_id TEXT CHECK (length(trim(scope_id)) > 0),
  encrypted_size_bytes INTEGER CHECK (encrypted_size_bytes > 0),
  plaintext_size_bytes INTEGER CHECK (plaintext_size_bytes > 0),
  manifest_generation INTEGER CHECK (manifest_generation > 0),
  reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
  retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
  next_retry_after_unix_ms INTEGER CHECK (
    next_retry_after_unix_ms IS NULL OR next_retry_after_unix_ms > 0
  ),
  last_failure TEXT,
  state TEXT NOT NULL CHECK (
    state IN ('delete_pending', 'gc_ready', 'delete_completed', 'delete_failed')
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0),
  target_kind TEXT NOT NULL DEFAULT 'revision' CHECK (target_kind IN ('revision', 'backup')),
  backup_id TEXT,
  backup_account_id TEXT,
  provider_object_key TEXT,
  provider_file_id TEXT,
  signed_cleanup_request BLOB,
  CHECK (
    (target_kind = 'revision' AND file_id IS NOT NULL AND revision_id IS NOT NULL
      AND scope_id IS NOT NULL AND encrypted_size_bytes IS NOT NULL
      AND plaintext_size_bytes IS NOT NULL AND manifest_generation IS NOT NULL
      AND backup_id IS NULL AND backup_account_id IS NULL)
    OR
    (target_kind = 'backup' AND file_id IS NULL AND revision_id IS NULL AND scope_id IS NULL
      AND encrypted_size_bytes IS NULL AND plaintext_size_bytes IS NULL AND manifest_generation IS NULL
      AND backup_id IS NOT NULL AND length(trim(backup_id)) > 0
      AND backup_account_id IS NOT NULL AND length(trim(backup_account_id)) > 0
      AND provider_object_key IS NOT NULL AND length(trim(provider_object_key)) > 0
      AND provider_file_id IS NOT NULL AND length(trim(provider_file_id)) > 0)
  ),
  CHECK (signed_cleanup_request IS NULL OR length(signed_cleanup_request) > 0)
);

INSERT INTO file_manifest_tombstones (file_id, tombstone_id, revision_id, scope_id, encrypted_size_bytes, plaintext_size_bytes, manifest_generation, reason, retry_count, next_retry_after_unix_ms, last_failure, state, created_at_unix_ms, updated_at_unix_ms)
SELECT file_id, tombstone_id, revision_id, scope_id, encrypted_size_bytes, plaintext_size_bytes, manifest_generation, reason, retry_count, next_retry_after_unix_ms, last_failure, state, created_at_unix_ms, updated_at_unix_ms FROM prior_file_manifest_tombstones;
DROP TABLE prior_file_manifest_tombstones;

CREATE INDEX idx_file_manifest_tombstones_state
  ON file_manifest_tombstones (state, next_retry_after_unix_ms, updated_at_unix_ms);
CREATE TRIGGER immutable_provider_cleanup_request
BEFORE UPDATE ON file_manifest_tombstones
WHEN OLD.signed_cleanup_request IS NOT NULL AND (
  NEW.signed_cleanup_request IS NOT OLD.signed_cleanup_request
  OR NEW.tombstone_id IS NOT OLD.tombstone_id OR NEW.target_kind IS NOT OLD.target_kind
  OR NEW.file_id IS NOT OLD.file_id OR NEW.revision_id IS NOT OLD.revision_id
  OR NEW.scope_id IS NOT OLD.scope_id OR NEW.backup_id IS NOT OLD.backup_id
  OR NEW.backup_account_id IS NOT OLD.backup_account_id
  OR NEW.provider_object_key IS NOT OLD.provider_object_key OR NEW.provider_file_id IS NOT OLD.provider_file_id
)
BEGIN
  SELECT RAISE(ABORT, 'immutable-provider-cleanup-request');
END;
