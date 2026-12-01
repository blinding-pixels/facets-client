ALTER TABLE local_account_bootstrap
ADD COLUMN device_transfer_completed_at_unix_ms INTEGER
CHECK (
  device_transfer_completed_at_unix_ms IS NULL
  OR device_transfer_completed_at_unix_ms > 0
);
