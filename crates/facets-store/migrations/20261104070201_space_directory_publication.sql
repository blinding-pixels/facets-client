CREATE TABLE space_directory_publications (
  account_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(account_id)) > 0),
  published_local_entries TEXT NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0)
) STRICT;
