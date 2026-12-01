CREATE TABLE account_relay_billing_status (
  singleton_id INTEGER PRIMARY KEY NOT NULL CHECK (singleton_id = 1),
  devices_allowed INTEGER NOT NULL CHECK (devices_allowed > 0),
  storage_limit_bytes INTEGER NOT NULL CHECK (storage_limit_bytes >= 0),
  observed_at_unix_ms INTEGER NOT NULL CHECK (observed_at_unix_ms > 0),
  refresh_due INTEGER NOT NULL DEFAULT 0 CHECK (refresh_due IN (0, 1))
) STRICT;
