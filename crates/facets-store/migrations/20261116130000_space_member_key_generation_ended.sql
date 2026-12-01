ALTER TABLE space_member_key_generations
  ADD COLUMN ended_authority_state TEXT
    CHECK (ended_authority_state IS NULL OR ended_authority_state IN ('revoked', 'closed'));
