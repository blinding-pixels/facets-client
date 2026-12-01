ALTER TABLE invite_authority RENAME COLUMN admission_seat_wait TO admission_wait_reason;
ALTER TABLE invite_authority ADD COLUMN admission_wait_kind TEXT NULL
  CHECK (admission_wait_kind IS NULL OR admission_wait_kind IN ('data', 'process', 'gate'));
UPDATE invite_authority SET admission_wait_kind = 'data' WHERE admission_wait_reason IS NOT NULL;
