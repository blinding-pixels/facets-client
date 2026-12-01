ALTER TABLE space_relay_billing_status
  ADD COLUMN seat_limit INTEGER CHECK (seat_limit IS NULL OR seat_limit > 0);
