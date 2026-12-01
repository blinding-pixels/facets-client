ALTER TABLE file_upload_jobs ADD COLUMN relay_object_id TEXT
  CHECK (relay_object_id IS NULL OR length(trim(relay_object_id)) > 0);
