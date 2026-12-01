DROP INDEX space_membership_relay_roster_members_space_idx;
DROP TABLE space_membership_relay_roster_members;

CREATE TABLE space_membership_relay_roster_members (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  member_id TEXT NOT NULL CHECK (length(trim(member_id)) > 0),
  member_key_id TEXT NOT NULL CHECK (length(trim(member_key_id)) > 0),
  role TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'member', 'viewer')),
  member_state TEXT NOT NULL CHECK (member_state IN ('active', 'revoked')),
  granted_at_epoch INTEGER NOT NULL CHECK (granted_at_epoch > 0),
  publish_denied_at_epoch INTEGER CHECK (publish_denied_at_epoch IS NULL OR publish_denied_at_epoch > 0),
  revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (space_id, member_id),
  FOREIGN KEY (space_id)
    REFERENCES space_membership_relay_roster_state(space_id)
    ON DELETE CASCADE
);

CREATE INDEX space_membership_relay_roster_members_space_idx
  ON space_membership_relay_roster_members (space_id, role, member_state);

ALTER TABLE space_membership_reconciliation_outbox
  ADD COLUMN target_member_public_key BLOB
    CHECK (target_member_public_key IS NULL OR length(target_member_public_key) = 32);
ALTER TABLE space_membership_reconciliation_outbox
  ADD COLUMN invite_envelope_id TEXT
    CHECK (invite_envelope_id IS NULL OR length(trim(invite_envelope_id)) > 0);

