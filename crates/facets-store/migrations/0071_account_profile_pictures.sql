ALTER TABLE space_member_display_profiles DROP COLUMN avatar_reference_json;
ALTER TABLE local_profile_avatar_revision_state ADD COLUMN published_revision INTEGER NOT NULL DEFAULT 0;
