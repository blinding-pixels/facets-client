ALTER TABLE file_manifest_tombstones ADD COLUMN preview_revision_object_id TEXT CHECK (
  (target_kind = 'revision' AND (
    preview_revision_object_id IS NULL OR (
      length(preview_revision_object_id) = 37
      AND substr(preview_revision_object_id, 1, 5) = 'fobj_'
      AND substr(preview_revision_object_id, 6) NOT GLOB '*[^0-9a-f]*'
    )
  ))
  OR (target_kind = 'backup' AND preview_revision_object_id IS NULL)
);

ALTER TABLE file_manifest_tombstones ADD COLUMN preview_signed_cleanup_request BLOB CHECK (
  preview_signed_cleanup_request IS NULL
  OR (preview_revision_object_id IS NOT NULL AND length(preview_signed_cleanup_request) > 0)
);

ALTER TABLE file_manifest_tombstones ADD COLUMN preview_cleanup_completed INTEGER NOT NULL DEFAULT 0
  CHECK (preview_cleanup_completed IN (0, 1));

CREATE TRIGGER immutable_preview_cleanup_request
BEFORE UPDATE ON file_manifest_tombstones
WHEN OLD.preview_signed_cleanup_request IS NOT NULL AND (
  NEW.preview_signed_cleanup_request IS NOT OLD.preview_signed_cleanup_request
  OR NEW.preview_revision_object_id IS NOT OLD.preview_revision_object_id
)
BEGIN
  SELECT RAISE(ABORT, 'immutable-provider-cleanup-request');
END;
