ALTER TABLE space_member_authority
  ADD COLUMN accepted_at_unix_ms INTEGER
  CHECK (accepted_at_unix_ms IS NULL OR accepted_at_unix_ms > 0);

CREATE INDEX idx_space_member_authority_accepted
  ON space_member_authority(space_id, accepted_at_unix_ms)
  WHERE accepted_at_unix_ms IS NOT NULL;
