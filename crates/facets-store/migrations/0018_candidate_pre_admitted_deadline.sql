ALTER TABLE space_membership_reconciliation_candidates
  ADD COLUMN pre_admitted_deadline_space_id TEXT;

ALTER TABLE space_membership_reconciliation_candidates
  ADD COLUMN pre_admitted_deadline_participant_id TEXT;

ALTER TABLE space_membership_reconciliation_candidates
  ADD COLUMN pre_admitted_until_unix_ms INTEGER
  CHECK (pre_admitted_until_unix_ms IS NULL OR pre_admitted_until_unix_ms > 0);
