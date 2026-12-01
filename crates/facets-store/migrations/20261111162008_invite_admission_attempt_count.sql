ALTER TABLE invite_authority ADD COLUMN admission_attempt_count INTEGER NOT NULL DEFAULT 0
  CHECK (admission_attempt_count >= 0);
