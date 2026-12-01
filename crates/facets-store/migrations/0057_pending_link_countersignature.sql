ALTER TABLE identity_assertion_publication_state
  ADD COLUMN pending_countersignature_clerk_subject_id TEXT
  CHECK (pending_countersignature_clerk_subject_id IS NULL
         OR length(trim(pending_countersignature_clerk_subject_id)) > 0);

ALTER TABLE identity_assertion_publication_state
  ADD COLUMN pending_countersignature_authority_generation INTEGER
  CHECK (pending_countersignature_authority_generation IS NULL
         OR pending_countersignature_authority_generation > 0);

ALTER TABLE identity_assertion_publication_state
  ADD COLUMN pending_countersignature_issued_at_unix_ms INTEGER
  CHECK (pending_countersignature_issued_at_unix_ms IS NULL
         OR pending_countersignature_issued_at_unix_ms > 0);

ALTER TABLE identity_assertion_publication_state
  ADD COLUMN pending_countersignature_token TEXT
  CHECK (pending_countersignature_token IS NULL
         OR length(trim(pending_countersignature_token)) > 0);
