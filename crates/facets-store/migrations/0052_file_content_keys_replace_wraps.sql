DROP INDEX idx_file_key_wrap_records_scope_epoch;
DROP TABLE file_key_wrap_records;

CREATE TABLE file_content_keys (
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  revision_id TEXT NOT NULL CHECK (length(trim(revision_id)) > 0),
  content_key BLOB NOT NULL CHECK (length(content_key) = 32),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  PRIMARY KEY (file_id, revision_id)
);

CREATE INDEX idx_file_content_keys_space ON file_content_keys (space_id);

ALTER TABLE file_upload_jobs DROP COLUMN authority_epoch;
ALTER TABLE file_upload_jobs DROP COLUMN authority_frontier_id;
