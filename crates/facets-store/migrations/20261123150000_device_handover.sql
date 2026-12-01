CREATE TABLE device_handover (
  singleton_id INTEGER PRIMARY KEY NOT NULL CHECK (singleton_id = 1),
  facets_account_id TEXT NOT NULL CHECK (length(trim(facets_account_id)) > 0),
  handed_over_at_unix_ms INTEGER NOT NULL CHECK (handed_over_at_unix_ms > 0)
) STRICT;
