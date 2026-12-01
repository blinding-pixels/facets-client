DROP TABLE space_member_display_profiles;

ALTER TABLE sync_participant_authority ADD COLUMN profile_key BLOB NOT NULL DEFAULT X'';

CREATE TABLE member_profiles (
  account_subject TEXT PRIMARY KEY CHECK (length(trim(account_subject)) > 0),
  revision INTEGER NOT NULL CHECK (revision >= 0),
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  account_binding_public_key BLOB NOT NULL CHECK (length(account_binding_public_key) > 0),
  display_name TEXT,
  picture_jpeg BLOB,
  verified_email TEXT NOT NULL,
  fetched_at_unix_ms INTEGER NOT NULL CHECK (fetched_at_unix_ms >= 0)
);

ALTER TABLE invite_authority ADD COLUMN claimant_profile_key BLOB NOT NULL DEFAULT X'';
