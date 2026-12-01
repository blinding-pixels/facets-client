ALTER TABLE space_membership_reconciliation_outbox ADD COLUMN wait_kind TEXT NULL
  CHECK (wait_kind IS NULL OR wait_kind IN ('data', 'process', 'gate'));
