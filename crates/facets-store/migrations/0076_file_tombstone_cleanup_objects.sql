CREATE TABLE file_tombstone_cleanup_objects (
  tombstone_id TEXT NOT NULL REFERENCES file_manifest_tombstones(tombstone_id) ON DELETE CASCADE,
  rendition TEXT NOT NULL CHECK (rendition IN ('preview')),
  object_id TEXT NOT NULL CHECK (
    length(object_id) = 37
    AND substr(object_id, 1, 5) = 'fobj_'
    AND substr(object_id, 6) NOT GLOB '*[^0-9a-f]*'
  ),
  signed_cleanup_request BLOB CHECK (
    signed_cleanup_request IS NULL OR length(signed_cleanup_request) > 0
  ),
  cleanup_completed INTEGER NOT NULL DEFAULT 0 CHECK (cleanup_completed IN (0, 1)),
  PRIMARY KEY (tombstone_id, rendition)
);

CREATE TRIGGER immutable_tombstone_cleanup_object
BEFORE UPDATE ON file_tombstone_cleanup_objects
WHEN NEW.tombstone_id IS NOT OLD.tombstone_id
  OR NEW.rendition IS NOT OLD.rendition
  OR NEW.object_id IS NOT OLD.object_id
  OR (OLD.signed_cleanup_request IS NOT NULL
      AND NEW.signed_cleanup_request IS NOT OLD.signed_cleanup_request)
BEGIN
  SELECT RAISE(ABORT, 'immutable-provider-cleanup-request');
END;

INSERT INTO file_tombstone_cleanup_objects
  (tombstone_id, rendition, object_id, signed_cleanup_request, cleanup_completed)
SELECT tombstone_id, 'preview', preview_revision_object_id,
       preview_signed_cleanup_request, preview_cleanup_completed
FROM file_manifest_tombstones
WHERE preview_revision_object_id IS NOT NULL;

DROP TRIGGER immutable_preview_cleanup_request;
ALTER TABLE file_manifest_tombstones DROP COLUMN preview_cleanup_completed;
ALTER TABLE file_manifest_tombstones DROP COLUMN preview_signed_cleanup_request;
ALTER TABLE file_manifest_tombstones DROP COLUMN preview_revision_object_id;
