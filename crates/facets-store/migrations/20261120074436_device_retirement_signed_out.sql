CREATE TABLE device_retirement_next (
  singleton_id INTEGER PRIMARY KEY NOT NULL CHECK (singleton_id = 1),
  facets_account_id TEXT NOT NULL CHECK (length(trim(facets_account_id)) > 0),
  retirement_reason TEXT NOT NULL CHECK (
    retirement_reason IN ('account-deleted', 'signed-out-of-account')
  ),
  retired_at_unix_ms INTEGER NOT NULL CHECK (retired_at_unix_ms > 0)
) STRICT;

INSERT INTO device_retirement_next
  (singleton_id, facets_account_id, retirement_reason, retired_at_unix_ms)
SELECT singleton_id, facets_account_id,
  CASE retirement_reason WHEN 'recovered-on-another-mac' THEN 'signed-out-of-account'
       ELSE retirement_reason END,
  retired_at_unix_ms
FROM device_retirement;

DROP TABLE device_retirement;
ALTER TABLE device_retirement_next RENAME TO device_retirement;
