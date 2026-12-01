ALTER TABLE space_member_authority
  ADD COLUMN pre_admitted_until_unix_ms INTEGER
  CHECK (pre_admitted_until_unix_ms IS NULL OR pre_admitted_until_unix_ms > 0);

CREATE INDEX idx_space_member_authority_pre_admitted_deadline
  ON space_member_authority(space_id, pre_admitted_until_unix_ms)
  WHERE pre_admitted_until_unix_ms IS NOT NULL AND membership_state = 'active';
