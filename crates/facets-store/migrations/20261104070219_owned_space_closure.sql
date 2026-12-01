CREATE TABLE owned_space_closure (
  scope_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(scope_id)) > 0),
  facets_account_id TEXT NOT NULL CHECK (length(trim(facets_account_id)) > 0),
  signed_closure_notice BLOB NOT NULL CHECK (length(signed_closure_notice) > 0),
  signed_cleanup_request BLOB NOT NULL CHECK (length(signed_cleanup_request) > 0),
  closure_state TEXT NOT NULL CHECK (closure_state IN ('requested', 'closed')),
  cleanup_state TEXT NOT NULL CHECK (cleanup_state IN ('pending', 'complete')),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_outcome TEXT CHECK (last_outcome IS NULL OR length(trim(last_outcome)) > 0)
) STRICT;
