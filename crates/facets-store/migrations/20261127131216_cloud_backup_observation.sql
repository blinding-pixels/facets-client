CREATE TABLE cloud_backup_observation (
  singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
  backup_generation INTEGER CHECK (backup_generation IS NULL OR backup_generation > 0),
  artifact_size_bytes INTEGER CHECK (artifact_size_bytes IS NULL OR artifact_size_bytes > 0),
  artifact_created_at_unix_ms INTEGER
    CHECK (artifact_created_at_unix_ms IS NULL OR artifact_created_at_unix_ms > 0),
  checked_at_unix_ms INTEGER NOT NULL CHECK (checked_at_unix_ms > 0),
  CHECK ((backup_generation IS NULL) = (artifact_size_bytes IS NULL)),
  CHECK ((backup_generation IS NULL) = (artifact_created_at_unix_ms IS NULL))
) STRICT;
