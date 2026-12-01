CREATE TABLE local_account_bootstrap_unlock_key (
  facets_account_id TEXT PRIMARY KEY CHECK (length(trim(facets_account_id)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  vault_id TEXT NOT NULL CHECK (length(trim(vault_id)) > 0),
  bootstrap_state TEXT NOT NULL CHECK (bootstrap_state IN (
    'uninitialized',
    'creating-local-account',
    'binding-unlock-key',
    'generating-recovery-phrase',
    'confirming-recovery-phrase',
    'bootstrap-complete',
    'bootstrap-failed'
  )),
  profile_first_name TEXT CHECK (profile_first_name IS NULL OR length(trim(profile_first_name)) > 0),
  profile_last_name TEXT CHECK (profile_last_name IS NULL OR length(trim(profile_last_name)) > 0),
  profile_email TEXT CHECK (profile_email IS NULL OR length(trim(profile_email)) > 0),
  profile_picture_ref TEXT CHECK (profile_picture_ref IS NULL OR length(trim(profile_picture_ref)) > 0),
  vault_lineage_id TEXT CHECK (vault_lineage_id IS NULL OR length(trim(vault_lineage_id)) > 0),
  platform_unlock_key_id TEXT CHECK (platform_unlock_key_id IS NULL OR length(trim(platform_unlock_key_id)) > 0),
  platform_unlock_public_key TEXT CHECK (platform_unlock_public_key IS NULL OR length(trim(platform_unlock_public_key)) > 0),
  binding_public_key_base64 TEXT CHECK (binding_public_key_base64 IS NULL OR length(trim(binding_public_key_base64)) > 0),
  binding_payload_base64 TEXT CHECK (binding_payload_base64 IS NULL OR length(trim(binding_payload_base64)) > 0),
  binding_signature_base64 TEXT CHECK (binding_signature_base64 IS NULL OR length(trim(binding_signature_base64)) > 0),
  binding_created_at_unix_ms INTEGER,
  recovery_phrase_revealed_at_unix_ms INTEGER,
  recovery_phrase_confirmed_at_unix_ms INTEGER,
  onboarding_completed_at_unix_ms INTEGER,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  account_recovery_completed_at_unix_ms INTEGER CHECK (
    account_recovery_completed_at_unix_ms IS NULL
    OR account_recovery_completed_at_unix_ms > 0
  ),
  CHECK ((platform_unlock_key_id IS NULL) = (platform_unlock_public_key IS NULL)),
  CHECK (
    (binding_public_key_base64 IS NULL AND binding_payload_base64 IS NULL AND binding_signature_base64 IS NULL AND binding_created_at_unix_ms IS NULL)
    OR
    (binding_public_key_base64 IS NOT NULL AND binding_payload_base64 IS NOT NULL AND binding_signature_base64 IS NOT NULL AND binding_created_at_unix_ms IS NOT NULL)
  ),
  CHECK (
    recovery_phrase_confirmed_at_unix_ms IS NULL
    OR (
      recovery_phrase_revealed_at_unix_ms IS NOT NULL
      AND recovery_phrase_confirmed_at_unix_ms >= recovery_phrase_revealed_at_unix_ms
    )
  ),
  CHECK (
    onboarding_completed_at_unix_ms IS NULL
    OR (
      recovery_phrase_confirmed_at_unix_ms IS NOT NULL
      AND onboarding_completed_at_unix_ms >= recovery_phrase_confirmed_at_unix_ms
    )
  )
);

INSERT INTO local_account_bootstrap_unlock_key (
  facets_account_id,
  device_id,
  vault_id,
  bootstrap_state,
  profile_first_name,
  profile_last_name,
  profile_email,
  profile_picture_ref,
  vault_lineage_id,
  platform_unlock_key_id,
  platform_unlock_public_key,
  binding_public_key_base64,
  binding_payload_base64,
  binding_signature_base64,
  binding_created_at_unix_ms,
  recovery_phrase_revealed_at_unix_ms,
  recovery_phrase_confirmed_at_unix_ms,
  onboarding_completed_at_unix_ms,
  created_at_unix_ms,
  updated_at_unix_ms,
  account_recovery_completed_at_unix_ms
)
SELECT
  facets_account_id,
  device_id,
  vault_id,
  bootstrap_state,
  profile_first_name,
  profile_last_name,
  profile_email,
  profile_picture_ref,
  vault_lineage_id,
  NULL,
  NULL,
  binding_public_key_base64,
  binding_payload_base64,
  binding_signature_base64,
  binding_created_at_unix_ms,
  recovery_phrase_revealed_at_unix_ms,
  recovery_phrase_confirmed_at_unix_ms,
  onboarding_completed_at_unix_ms,
  created_at_unix_ms,
  updated_at_unix_ms,
  account_recovery_completed_at_unix_ms
FROM local_account_bootstrap;

DROP TABLE local_account_bootstrap;

ALTER TABLE local_account_bootstrap_unlock_key RENAME TO local_account_bootstrap;
