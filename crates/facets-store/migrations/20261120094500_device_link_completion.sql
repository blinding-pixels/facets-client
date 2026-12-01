-- When this device joined its account by linking from another device, as recovery and transfer
-- already record. Together the three say whether this device joined an existing account.
ALTER TABLE local_account_bootstrap
ADD COLUMN device_link_completed_at_unix_ms INTEGER
CHECK (
  device_link_completed_at_unix_ms IS NULL
  OR device_link_completed_at_unix_ms > 0
);
