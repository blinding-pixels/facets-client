-- The local configuration caches the last relay-verified account coordinate.
-- It is deliberately not a generation allocator: a proposal is derived from
-- this coordinate and accepted only through the relay CAS.
ALTER TABLE vault_backup_configuration DROP COLUMN next_backup_generation;
ALTER TABLE vault_backup_configuration ADD COLUMN active_backup_id TEXT;
ALTER TABLE vault_backup_configuration
  ADD COLUMN active_backup_generation INTEGER NOT NULL DEFAULT 0;
ALTER TABLE vault_backup_configuration ADD COLUMN active_ciphertext_sha256 TEXT;

CREATE TRIGGER vault_backup_configuration_active_coordinate_insert
BEFORE INSERT ON vault_backup_configuration
WHEN NEW.active_backup_generation IS NULL
  OR typeof(NEW.active_backup_generation) <> 'integer'
  OR NEW.active_backup_generation < 0
  OR (NEW.active_backup_generation = 0
      AND (NEW.active_backup_id IS NOT NULL OR NEW.active_ciphertext_sha256 IS NOT NULL))
  OR (NEW.active_backup_generation > 0
      AND (NEW.active_backup_id IS NULL
           OR length(trim(NEW.active_backup_id)) = 0
           OR NEW.active_ciphertext_sha256 IS NULL
           OR length(NEW.active_ciphertext_sha256) <> 64
           OR NEW.active_ciphertext_sha256 GLOB '*[^0-9a-f]*'))
BEGIN
  SELECT RAISE(ABORT, 'invalid vault backup active coordinate');
END;

CREATE TRIGGER vault_backup_configuration_active_coordinate_update
BEFORE UPDATE OF active_backup_id, active_backup_generation, active_ciphertext_sha256
ON vault_backup_configuration
WHEN NEW.active_backup_generation IS NULL
  OR typeof(NEW.active_backup_generation) <> 'integer'
  OR NEW.active_backup_generation < 0
  OR (NEW.active_backup_generation = 0
      AND (NEW.active_backup_id IS NOT NULL OR NEW.active_ciphertext_sha256 IS NOT NULL))
  OR (NEW.active_backup_generation > 0
      AND (NEW.active_backup_id IS NULL
           OR length(trim(NEW.active_backup_id)) = 0
           OR NEW.active_ciphertext_sha256 IS NULL
           OR length(NEW.active_ciphertext_sha256) <> 64
           OR NEW.active_ciphertext_sha256 GLOB '*[^0-9a-f]*'))
BEGIN
  SELECT RAISE(ABORT, 'invalid vault backup active coordinate');
END;

-- A failed local proposal is retained for diagnosis and may be replaced at
-- its generation. Every other lifecycle state remains unique per lineage and
-- proposal generation.
CREATE TABLE vault_backup_generations_account_wide (
  backup_id TEXT PRIMARY KEY CHECK (length(trim(backup_id)) > 0),
  vault_lineage_id TEXT NOT NULL REFERENCES vault_backup_configuration(vault_lineage_id) ON DELETE CASCADE,
  backup_generation INTEGER NOT NULL CHECK (backup_generation > 0),
  predecessor_backup_id TEXT,
  predecessor_backup_generation INTEGER NOT NULL CHECK (predecessor_backup_generation >= 0),
  predecessor_ciphertext_sha256 TEXT,
  request_kind TEXT NOT NULL CHECK (request_kind IN ('automatic', 'manual', 'backup-now')),
  lifecycle_state TEXT NOT NULL CHECK (lifecycle_state IN (
    'requested',
    'waiting-for-settle',
    'capturing',
    'interrupted-needs-unlock',
    'sealed-local',
    'upload-authorized',
    'uploading',
    'provider-verified',
    'active',
    'quota-blocked',
    'failed'
  )),
  notification_id TEXT NOT NULL UNIQUE CHECK (length(trim(notification_id)) > 0),
  protected_through_unix_ms INTEGER CHECK (protected_through_unix_ms IS NULL OR protected_through_unix_ms > 0),
  sealed_envelope BLOB,
  sealed_size_bytes INTEGER CHECK (sealed_size_bytes IS NULL OR sealed_size_bytes > 0),
  sealed_sha256 TEXT CHECK (sealed_sha256 IS NULL OR length(sealed_sha256) = 64),
  public_reason TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  CHECK (
    (backup_generation = predecessor_backup_generation + 1
      AND backup_generation = 1
      AND predecessor_backup_generation = 0
      AND predecessor_backup_id IS NULL
      AND predecessor_ciphertext_sha256 IS NULL)
    OR
    (backup_generation = predecessor_backup_generation + 1
      AND backup_generation > 1
      AND predecessor_backup_id IS NOT NULL
      AND length(trim(predecessor_backup_id)) > 0
      AND predecessor_ciphertext_sha256 IS NOT NULL
      AND length(predecessor_ciphertext_sha256) = 64
      AND predecessor_ciphertext_sha256 NOT GLOB '*[^0-9a-f]*')
  ),
  CHECK (
    (lifecycle_state IN ('sealed-local', 'upload-authorized', 'uploading', 'provider-verified', 'active', 'quota-blocked')
      AND sealed_envelope IS NOT NULL
      AND sealed_size_bytes = length(sealed_envelope)
      AND sealed_sha256 IS NOT NULL
      AND protected_through_unix_ms IS NOT NULL)
    OR
    (lifecycle_state NOT IN ('sealed-local', 'upload-authorized', 'uploading', 'provider-verified', 'active', 'quota-blocked')
      AND sealed_envelope IS NULL
      AND sealed_size_bytes IS NULL
      AND sealed_sha256 IS NULL)
  )
);

-- Preserve existing rows when they have an exact predecessor in the old
-- lineage. If the old local history cannot prove that coordinate, the
-- migration fails closed rather than inventing one.
INSERT INTO vault_backup_generations_account_wide (
  backup_id, vault_lineage_id, backup_generation,
  predecessor_backup_id, predecessor_backup_generation,
  predecessor_ciphertext_sha256, request_kind, lifecycle_state,
  notification_id, protected_through_unix_ms, sealed_envelope,
  sealed_size_bytes, sealed_sha256, public_reason,
  created_at_unix_ms, updated_at_unix_ms
)
SELECT current.backup_id,
       current.vault_lineage_id,
       current.backup_generation,
       CASE WHEN current.backup_generation = 1 THEN NULL ELSE previous.backup_id END,
       CASE WHEN current.backup_generation = 1 THEN 0 ELSE current.backup_generation - 1 END,
       CASE WHEN current.backup_generation = 1 THEN NULL ELSE previous.sealed_sha256 END,
       current.request_kind,
       current.lifecycle_state,
       current.notification_id,
       current.protected_through_unix_ms,
       current.sealed_envelope,
       current.sealed_size_bytes,
       current.sealed_sha256,
       current.public_reason,
       current.created_at_unix_ms,
       current.updated_at_unix_ms
FROM vault_backup_generations AS current
LEFT JOIN vault_backup_generations AS previous
  ON previous.vault_lineage_id = current.vault_lineage_id
 AND previous.backup_generation = current.backup_generation - 1
;

CREATE TABLE vault_backup_generation_request_aliases_account_wide (
  request_backup_id TEXT PRIMARY KEY CHECK (length(trim(request_backup_id)) > 0),
  canonical_backup_id TEXT NOT NULL REFERENCES vault_backup_generations_account_wide(backup_id) ON UPDATE CASCADE ON DELETE CASCADE,
  vault_lineage_id TEXT NOT NULL CHECK (length(trim(vault_lineage_id)) > 0),
  request_kind TEXT NOT NULL CHECK (request_kind IN ('automatic', 'manual', 'backup-now')),
  notification_id TEXT NOT NULL CHECK (length(trim(notification_id)) > 0)
);
INSERT INTO vault_backup_generation_request_aliases_account_wide (
  request_backup_id, canonical_backup_id, vault_lineage_id, request_kind, notification_id
)
SELECT request_backup_id, canonical_backup_id, vault_lineage_id, request_kind, notification_id
FROM vault_backup_generation_request_aliases;

CREATE TABLE vault_backup_space_frontiers_account_wide (
  backup_id TEXT NOT NULL REFERENCES vault_backup_generations_account_wide(backup_id) ON DELETE CASCADE,
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  authority_epoch INTEGER NOT NULL CHECK (authority_epoch > 0),
  accepted_epoch INTEGER NOT NULL CHECK (accepted_epoch > 0),
  accepted_cursor_sequence INTEGER NOT NULL CHECK (accepted_cursor_sequence >= 0),
  relay_history_generation TEXT NOT NULL CHECK (length(trim(relay_history_generation)) > 0),
  freshness_state TEXT NOT NULL CHECK (freshness_state IN ('current', 'stale')),
  stale_at_unix_ms INTEGER,
  PRIMARY KEY (backup_id, space_id),
  CHECK (accepted_epoch <= authority_epoch),
  CHECK ((freshness_state = 'current' AND stale_at_unix_ms IS NULL)
    OR (freshness_state = 'stale' AND stale_at_unix_ms IS NOT NULL))
);
INSERT INTO vault_backup_space_frontiers_account_wide (
  backup_id, space_id, scope_id, authority_epoch, accepted_epoch,
  accepted_cursor_sequence, relay_history_generation, freshness_state,
  stale_at_unix_ms
)
SELECT backup_id, space_id, scope_id, authority_epoch, accepted_epoch,
       accepted_cursor_sequence, relay_history_generation, freshness_state,
       stale_at_unix_ms
FROM vault_backup_space_frontiers;

DROP TABLE vault_backup_generation_request_aliases;
DROP TABLE vault_backup_space_frontiers;
DROP TABLE vault_backup_generations;

ALTER TABLE vault_backup_generation_request_aliases_account_wide
  RENAME TO vault_backup_generation_request_aliases;
ALTER TABLE vault_backup_space_frontiers_account_wide
  RENAME TO vault_backup_space_frontiers;
ALTER TABLE vault_backup_generations_account_wide
  RENAME TO vault_backup_generations;

CREATE INDEX idx_vault_backup_generation_request_aliases_canonical
  ON vault_backup_generation_request_aliases(canonical_backup_id);
CREATE INDEX idx_vault_backup_generations_lineage_state
  ON vault_backup_generations(vault_lineage_id, lifecycle_state, backup_generation DESC);
CREATE UNIQUE INDEX vault_backup_generations_live_lineage_generation
  ON vault_backup_generations(vault_lineage_id, backup_generation)
  WHERE lifecycle_state <> 'failed';
