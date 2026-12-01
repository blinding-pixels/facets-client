CREATE TABLE space_storage_usage (
  space_id TEXT PRIMARY KEY REFERENCES space_authority(space_id) ON DELETE CASCADE,
  pool TEXT NOT NULL CHECK (pool IN ('space', 'account')),
  files_bytes INTEGER NOT NULL CHECK (files_bytes >= 0),
  used_bytes INTEGER CHECK (used_bytes IS NULL OR used_bytes >= 0),
  limit_bytes INTEGER CHECK (limit_bytes IS NULL OR limit_bytes >= 0),
  observed_at_unix_ms INTEGER NOT NULL CHECK (observed_at_unix_ms > 0),
  refresh_due INTEGER NOT NULL CHECK (refresh_due IN (0, 1)),
  CHECK ((used_bytes IS NULL) = (limit_bytes IS NULL))
) STRICT;
