CREATE TABLE made_share_links (
  share_id TEXT PRIMARY KEY CHECK (length(share_id) = 22),
  space_id TEXT NOT NULL CHECK (space_id <> ''),
  scope_id TEXT NOT NULL CHECK (scope_id <> ''),
  file_id TEXT NOT NULL CHECK (file_id <> ''),
  link_secret BLOB NOT NULL CHECK (length(link_secret) = 32),
  has_password INTEGER NOT NULL CHECK (has_password IN (0, 1)),
  pending_create_request TEXT,
  expires_at_unix_seconds INTEGER,
  retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
  next_retry_after_unix_ms INTEGER,
  CHECK ((pending_create_request IS NULL) = (expires_at_unix_seconds IS NOT NULL))
) STRICT;

CREATE INDEX made_share_links_by_file ON made_share_links (file_id);

CREATE TABLE share_link_revocations (
  client_mutation_id TEXT PRIMARY KEY CHECK (client_mutation_id <> ''),
  scope_id TEXT NOT NULL CHECK (scope_id <> ''),
  share_id TEXT,
  file_id TEXT,
  retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
  next_retry_after_unix_ms INTEGER,
  CHECK ((share_id IS NULL) <> (file_id IS NULL))
) STRICT;
