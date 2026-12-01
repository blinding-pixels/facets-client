-- The active coordinate is sufficient for CAS, but a no-download refresh may
-- succeed only when every authenticated manifest field is cached locally.
ALTER TABLE vault_backup_configuration ADD COLUMN active_envelope_version INTEGER;
ALTER TABLE vault_backup_configuration ADD COLUMN active_store_schema_version INTEGER;
ALTER TABLE vault_backup_configuration ADD COLUMN active_export_format_version INTEGER;
ALTER TABLE vault_backup_configuration ADD COLUMN active_ciphertext_size_bytes INTEGER;

CREATE TRIGGER vault_backup_configuration_active_manifest_insert
BEFORE INSERT ON vault_backup_configuration
WHEN (NEW.active_backup_generation = 0
      AND (NEW.active_envelope_version IS NOT NULL
           OR NEW.active_store_schema_version IS NOT NULL
           OR NEW.active_export_format_version IS NOT NULL
           OR NEW.active_ciphertext_size_bytes IS NOT NULL))
  OR (NEW.active_backup_generation > 0
      AND NOT (
        (NEW.active_envelope_version IS NULL
         AND NEW.active_store_schema_version IS NULL
         AND NEW.active_export_format_version IS NULL
         AND NEW.active_ciphertext_size_bytes IS NULL)
        OR
        (typeof(NEW.active_envelope_version) = 'integer'
         AND NEW.active_envelope_version > 0
         AND typeof(NEW.active_store_schema_version) = 'integer'
         AND NEW.active_store_schema_version > 0
         AND typeof(NEW.active_export_format_version) = 'integer'
         AND NEW.active_export_format_version > 0
         AND typeof(NEW.active_ciphertext_size_bytes) = 'integer'
         AND NEW.active_ciphertext_size_bytes > 0)
      ))
BEGIN
  SELECT RAISE(ABORT, 'invalid vault backup active manifest');
END;

CREATE TRIGGER vault_backup_configuration_active_manifest_update
BEFORE UPDATE OF active_backup_id, active_backup_generation,
                 active_envelope_version, active_store_schema_version,
                 active_export_format_version, active_ciphertext_size_bytes
ON vault_backup_configuration
WHEN (NEW.active_backup_generation = 0
      AND (NEW.active_envelope_version IS NOT NULL
           OR NEW.active_store_schema_version IS NOT NULL
           OR NEW.active_export_format_version IS NOT NULL
           OR NEW.active_ciphertext_size_bytes IS NOT NULL))
  OR (NEW.active_backup_generation > 0
      AND NOT (
        (NEW.active_envelope_version IS NULL
         AND NEW.active_store_schema_version IS NULL
         AND NEW.active_export_format_version IS NULL
         AND NEW.active_ciphertext_size_bytes IS NULL)
        OR
        (typeof(NEW.active_envelope_version) = 'integer'
         AND NEW.active_envelope_version > 0
         AND typeof(NEW.active_store_schema_version) = 'integer'
         AND NEW.active_store_schema_version > 0
         AND typeof(NEW.active_export_format_version) = 'integer'
         AND NEW.active_export_format_version > 0
         AND typeof(NEW.active_ciphertext_size_bytes) = 'integer'
         AND NEW.active_ciphertext_size_bytes > 0)
      ))
BEGIN
  SELECT RAISE(ABORT, 'invalid vault backup active manifest');
END;
