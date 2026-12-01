ALTER TABLE identity_assertion_publication_state
  ADD COLUMN pending_countersignature_link_challenge_id TEXT
  CHECK (pending_countersignature_link_challenge_id IS NULL
         OR length(trim(pending_countersignature_link_challenge_id)) > 0);
