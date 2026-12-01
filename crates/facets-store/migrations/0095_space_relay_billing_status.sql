CREATE TABLE space_relay_billing_status (
  space_id TEXT PRIMARY KEY REFERENCES space_authority(space_id) ON DELETE CASCADE,
  freeze_reason TEXT CHECK (
    freeze_reason IS NULL OR freeze_reason IN (
      'seat-overage',
      'storage-overage',
      'subscription-lapsed',
      'entitlement-expired',
      'entitlement-unavailable',
      'entitlement-pending'
    )
  ),
  observed_at_unix_ms INTEGER NOT NULL CHECK (observed_at_unix_ms > 0)
);
