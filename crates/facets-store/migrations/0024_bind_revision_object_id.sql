ALTER TABLE file_manifest_rows ADD COLUMN revision_object_id TEXT CHECK (
  revision_object_id IS NULL OR (
    length(revision_object_id) = 37
    AND substr(revision_object_id, 1, 5) = 'fobj_'
    AND substr(revision_object_id, 6) NOT GLOB '*[^0-9a-f]*'
  )
);

ALTER TABLE file_manifest_tombstones ADD COLUMN revision_object_id TEXT CHECK (
  (target_kind = 'revision' AND (
    revision_object_id IS NULL OR (
      length(revision_object_id) = 37
      AND substr(revision_object_id, 1, 5) = 'fobj_'
      AND substr(revision_object_id, 6) NOT GLOB '*[^0-9a-f]*'
    )
  ))
  OR (target_kind = 'backup' AND revision_object_id IS NULL)
);

DROP TRIGGER immutable_provider_cleanup_request;
CREATE TRIGGER immutable_provider_cleanup_request
BEFORE UPDATE ON file_manifest_tombstones
WHEN OLD.signed_cleanup_request IS NOT NULL AND (
  NEW.signed_cleanup_request IS NOT OLD.signed_cleanup_request
  OR NEW.tombstone_id IS NOT OLD.tombstone_id OR NEW.target_kind IS NOT OLD.target_kind
  OR NEW.file_id IS NOT OLD.file_id OR NEW.revision_id IS NOT OLD.revision_id
  OR NEW.scope_id IS NOT OLD.scope_id OR NEW.revision_object_id IS NOT OLD.revision_object_id
  OR NEW.backup_id IS NOT OLD.backup_id OR NEW.backup_account_id IS NOT OLD.backup_account_id
  OR NEW.provider_object_key IS NOT OLD.provider_object_key OR NEW.provider_file_id IS NOT OLD.provider_file_id
)
BEGIN
  SELECT RAISE(ABORT, 'immutable-provider-cleanup-request');
END;
