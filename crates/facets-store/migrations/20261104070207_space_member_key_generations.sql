CREATE TABLE space_member_key_generations (
  vault_id TEXT NOT NULL CHECK (length(trim(vault_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  member_key_generation INTEGER NOT NULL CHECK (member_key_generation >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (vault_id, space_id)
) STRICT;
