ALTER TABLE delivered_invite_relay_material
  ADD COLUMN pre_admitted_acceptance_package BLOB
    CHECK (pre_admitted_acceptance_package IS NULL OR length(pre_admitted_acceptance_package) > 0);

ALTER TABLE space_member_display_profiles
  ADD COLUMN pre_admitted_acceptance_package BLOB
    CHECK (pre_admitted_acceptance_package IS NULL OR length(pre_admitted_acceptance_package) > 0);

ALTER TABLE space_member_display_profiles
  ADD COLUMN pre_admitted_accepted_at_unix_ms INTEGER
    CHECK (
      (pre_admitted_accepted_at_unix_ms IS NULL) = (pre_admitted_acceptance_package IS NULL)
      AND (pre_admitted_accepted_at_unix_ms IS NULL OR pre_admitted_accepted_at_unix_ms > 0)
    );
