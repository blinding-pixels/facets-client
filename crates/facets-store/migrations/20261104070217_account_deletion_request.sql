CREATE TABLE account_deletion_request (
  facets_account_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(facets_account_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  deletion_state TEXT NOT NULL CHECK (
    deletion_state IN (
      'requested', 'deletion-started', 'backups-deleted', 'relay-deleted', 'local-unlinked'
    )
  ),
  signed_backup_cleanup_request BLOB NOT NULL CHECK (length(signed_backup_cleanup_request) > 0),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_outcome TEXT CHECK (last_outcome IS NULL OR length(trim(last_outcome)) > 0),
  requested_at_unix_ms INTEGER NOT NULL CHECK (requested_at_unix_ms > 0),
  backup_cleanup_owed INTEGER NOT NULL DEFAULT 0 CHECK (backup_cleanup_owed IN (0, 1)),
  backup_final_sweep_after_unix_ms INTEGER
    CHECK (backup_final_sweep_after_unix_ms IS NULL OR backup_final_sweep_after_unix_ms > 0),
  CHECK (backup_cleanup_owed = 0 OR deletion_state = 'local-unlinked'),
  CHECK (backup_cleanup_owed = 0 OR backup_final_sweep_after_unix_ms IS NOT NULL)
) STRICT;
