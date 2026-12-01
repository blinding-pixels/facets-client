-- Recover the last accepted local coordinate from preserved active rows. The
-- sealed generation digest is the exact coordinate used for the next CAS.
UPDATE vault_backup_configuration
SET active_backup_id = (
      SELECT generation.backup_id
      FROM vault_backup_generations AS generation
      WHERE generation.vault_lineage_id = vault_backup_configuration.vault_lineage_id
        AND generation.lifecycle_state = 'active'
      ORDER BY generation.backup_generation DESC, generation.backup_id ASC
      LIMIT 1
    ),
    active_backup_generation = (
      SELECT generation.backup_generation
      FROM vault_backup_generations AS generation
      WHERE generation.vault_lineage_id = vault_backup_configuration.vault_lineage_id
        AND generation.lifecycle_state = 'active'
      ORDER BY generation.backup_generation DESC, generation.backup_id ASC
      LIMIT 1
    ),
    active_ciphertext_sha256 = (
      SELECT generation.sealed_sha256
      FROM vault_backup_generations AS generation
      WHERE generation.vault_lineage_id = vault_backup_configuration.vault_lineage_id
        AND generation.lifecycle_state = 'active'
      ORDER BY generation.backup_generation DESC, generation.backup_id ASC
      LIMIT 1
    )
WHERE EXISTS (
  SELECT 1
  FROM vault_backup_generations AS generation
  WHERE generation.vault_lineage_id = vault_backup_configuration.vault_lineage_id
    AND generation.lifecycle_state = 'active'
);
