CREATE TABLE device_retirement (
  singleton_id INTEGER PRIMARY KEY NOT NULL CHECK (singleton_id = 1),
  facets_account_id TEXT NOT NULL CHECK (length(trim(facets_account_id)) > 0),
  retirement_reason TEXT NOT NULL CHECK (
    retirement_reason IN ('account-deleted', 'recovered-on-another-mac')
  ),
  retired_at_unix_ms INTEGER NOT NULL CHECK (retired_at_unix_ms > 0)
) STRICT;
