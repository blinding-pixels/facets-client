ALTER TABLE invite_authority ADD COLUMN admission_seat_wait TEXT
  CHECK (
    admission_seat_wait IS NULL
    OR admission_seat_wait IN (
      'member-limit-exceeded',
      'seat-overage',
      'subscription-lapsed',
      'entitlement-expired',
      'entitlement-unavailable'
    )
  );
