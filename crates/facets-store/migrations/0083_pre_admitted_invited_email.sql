ALTER TABLE space_member_authority
  ADD COLUMN pre_admitted_invited_email TEXT
  CHECK (pre_admitted_invited_email IS NULL OR length(pre_admitted_invited_email) BETWEEN 3 AND 320);

ALTER TABLE space_membership_reconciliation_candidates
  ADD COLUMN pre_admitted_invited_email TEXT
  CHECK (pre_admitted_invited_email IS NULL OR length(pre_admitted_invited_email) BETWEEN 3 AND 320);
