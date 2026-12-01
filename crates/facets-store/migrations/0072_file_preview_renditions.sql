ALTER TABLE file_manifest_rows
  ADD COLUMN content_facts_json TEXT NOT NULL DEFAULT '{"kind":"other"}'
    CHECK (json_valid(content_facts_json));

ALTER TABLE file_manifest_rows
  ADD COLUMN preview_pixel_width INTEGER
    CHECK (preview_pixel_width IS NULL OR preview_pixel_width > 0);

ALTER TABLE file_manifest_rows
  ADD COLUMN preview_pixel_height INTEGER
    CHECK (preview_pixel_height IS NULL OR preview_pixel_height > 0);

ALTER TABLE file_manifest_rows
  ADD COLUMN preview_plaintext_size_bytes INTEGER
    CHECK (preview_plaintext_size_bytes IS NULL OR preview_plaintext_size_bytes > 0);

ALTER TABLE file_manifest_rows
  ADD COLUMN preview_ciphertext_sha256 TEXT
    CHECK (preview_ciphertext_sha256 IS NULL OR length(preview_ciphertext_sha256) = 64);

ALTER TABLE file_manifest_rows
  ADD COLUMN preview_relay_object_id TEXT
    CHECK (preview_relay_object_id IS NULL OR length(trim(preview_relay_object_id)) > 0);

CREATE TABLE file_encryption_frames_by_rendition (
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  revision_id TEXT NOT NULL CHECK (length(trim(revision_id)) > 0),
  rendition TEXT NOT NULL CHECK (rendition IN ('original', 'preview')),
  frame_index INTEGER NOT NULL CHECK (frame_index >= 0),
  ciphertext_bytes BLOB NOT NULL CHECK (length(ciphertext_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0),
  PRIMARY KEY (file_id, revision_id, rendition, frame_index)
);

INSERT INTO file_encryption_frames_by_rendition (
  file_id, revision_id, rendition, frame_index, ciphertext_bytes,
  created_at_unix_ms, updated_at_unix_ms
)
SELECT
  file_id, revision_id, 'original', frame_index, ciphertext_bytes,
  created_at_unix_ms, updated_at_unix_ms
FROM file_encryption_frames;

DROP TABLE file_encryption_frames;

ALTER TABLE file_encryption_frames_by_rendition RENAME TO file_encryption_frames;

ALTER TABLE file_upload_jobs
  ADD COLUMN rendition TEXT NOT NULL DEFAULT 'original'
    CHECK (rendition IN ('original', 'preview'));

CREATE UNIQUE INDEX file_upload_jobs_one_per_rendition
  ON file_upload_jobs (file_id, revision_id, rendition);
