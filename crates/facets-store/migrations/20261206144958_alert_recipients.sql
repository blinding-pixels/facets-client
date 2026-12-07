-- Who an alerting edit alerts: a JSON array of member account subjects, or NULL for the whole
-- Space. Rows from before keep NULL, which is what they meant.
ALTER TABLE opaque_update_mutation_ledger ADD COLUMN alert_account_subjects TEXT
  CHECK (alert_account_subjects IS NULL OR json_valid(alert_account_subjects));

ALTER TABLE push_wakes_owed ADD COLUMN alert_account_subjects TEXT
  CHECK (alert_account_subjects IS NULL OR json_valid(alert_account_subjects));
