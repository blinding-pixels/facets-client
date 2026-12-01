-- Unsealed main migration. Replace this comment with forward-only SQL, then run npm run migration:seal.
ALTER TABLE local_account_bootstrap
ADD COLUMN account_recovery_completed_at_unix_ms INTEGER
CHECK (
  account_recovery_completed_at_unix_ms IS NULL
  OR account_recovery_completed_at_unix_ms > 0
);
