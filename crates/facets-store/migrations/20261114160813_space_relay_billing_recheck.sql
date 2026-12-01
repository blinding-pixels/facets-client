ALTER TABLE space_relay_billing_status
  ADD COLUMN recheck_at_unix_ms INTEGER CHECK (recheck_at_unix_ms IS NULL OR recheck_at_unix_ms > 0);
