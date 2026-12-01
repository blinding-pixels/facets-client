ALTER TABLE file_manifest_rows
  ADD COLUMN preview_relay_file_id TEXT
    CHECK (preview_relay_file_id IS NULL OR length(trim(preview_relay_file_id)) > 0);

ALTER TABLE file_manifest_rows
  ADD COLUMN preview_relay_revision_id TEXT
    CHECK (preview_relay_revision_id IS NULL OR length(trim(preview_relay_revision_id)) > 0);

UPDATE file_manifest_rows
SET preview_relay_file_id = lower(hex(randomblob(32))),
    preview_relay_revision_id = 'rev-' || lower(hex(randomblob(16)))
WHERE preview_pixel_width IS NOT NULL;

ALTER TABLE file_manifest_tombstones
  ADD COLUMN client_mutation_id TEXT
    CHECK (client_mutation_id IS NULL OR length(trim(client_mutation_id)) > 0);

UPDATE file_manifest_tombstones
SET client_mutation_id = 'delete-' || tombstone_id
WHERE target_kind = 'revision';

DROP TRIGGER immutable_tombstone_cleanup_object;
DROP TABLE file_tombstone_cleanup_objects;

CREATE TABLE file_tombstone_cleanup_objects (
  tombstone_id TEXT NOT NULL REFERENCES file_manifest_tombstones(tombstone_id) ON DELETE CASCADE,
  rendition TEXT NOT NULL CHECK (rendition IN ('preview')),
  object_id TEXT NOT NULL CHECK (
    length(object_id) = 37
    AND substr(object_id, 1, 5) = 'fobj_'
    AND substr(object_id, 6) NOT GLOB '*[^0-9a-f]*'
  ),
  relay_file_id TEXT NOT NULL CHECK (length(trim(relay_file_id)) > 0),
  relay_revision_id TEXT NOT NULL CHECK (length(trim(relay_revision_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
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
  OR NEW.relay_file_id IS NOT OLD.relay_file_id
  OR NEW.relay_revision_id IS NOT OLD.relay_revision_id
  OR NEW.client_mutation_id IS NOT OLD.client_mutation_id
  OR (OLD.signed_cleanup_request IS NOT NULL
      AND NEW.signed_cleanup_request IS NOT OLD.signed_cleanup_request)
BEGIN
  SELECT RAISE(ABORT, 'immutable-provider-cleanup-request');
END;
