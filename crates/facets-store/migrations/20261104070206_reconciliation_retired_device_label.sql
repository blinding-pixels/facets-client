ALTER TABLE space_membership_reconciliation_outbox
  ADD COLUMN retired_device_label TEXT
    CHECK (retired_device_label IS NULL OR retired_device_label <> '');
