ALTER TABLE member_profiles ADD COLUMN wake_address TEXT CHECK (
  wake_address IS NULL OR length(wake_address) = 43
);

ALTER TABLE opaque_update_mutation_ledger ADD COLUMN alerts_members INTEGER NOT NULL DEFAULT 0
  CHECK (alerts_members IN (0, 1));

CREATE TABLE push_wakes_owed (
  owed_id INTEGER PRIMARY KEY AUTOINCREMENT,
  scope_id TEXT,
  alerts_members INTEGER NOT NULL CHECK (alerts_members IN (0, 1))
) STRICT;

ALTER TABLE sync_step_retries ADD COLUMN wakes_own_phones INTEGER NOT NULL DEFAULT 0
  CHECK (wakes_own_phones IN (0, 1));
