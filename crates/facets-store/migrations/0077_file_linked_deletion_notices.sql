CREATE TABLE file_linked_deletion_notices (
  tombstone_id TEXT NOT NULL,
  file_id TEXT NOT NULL CHECK (length(file_id) = 64 AND file_id NOT GLOB '*[^0-9a-f]*'),
  space_id TEXT NOT NULL CHECK (length(space_id) > 0),
  document_scope_id TEXT NOT NULL CHECK (length(document_scope_id) > 0),
  document_stream_id TEXT NOT NULL CHECK (length(document_stream_id) > 0),
  deleted_by_device_id TEXT CHECK (deleted_by_device_id IS NULL OR length(deleted_by_device_id) > 0),
  recorded_at_unix_ms INTEGER NOT NULL CHECK (recorded_at_unix_ms > 0),
  PRIMARY KEY (tombstone_id, document_scope_id, document_stream_id)
);
