ALTER TABLE space_relay_billing_status
  ADD COLUMN refresh_due INTEGER NOT NULL DEFAULT 1 CHECK (refresh_due IN (0, 1));

ALTER TABLE space_relay_billing_status
  ADD COLUMN covered_rejections TEXT NOT NULL DEFAULT '';
