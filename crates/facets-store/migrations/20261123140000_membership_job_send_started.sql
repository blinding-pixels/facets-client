ALTER TABLE space_membership_reconciliation_outbox
  ADD COLUMN send_started_at_unix_ms INTEGER
    CHECK (send_started_at_unix_ms IS NULL OR send_started_at_unix_ms > 0);
