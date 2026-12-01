CREATE TEMP TABLE closure_rebuild_0 AS SELECT * FROM space_membership_reconciliation_outbox;

CREATE TEMP TABLE closure_rebuild_1 AS SELECT * FROM space_membership_reconciliation_candidates;

CREATE TEMP TABLE closure_rebuild_2 AS SELECT * FROM space_membership_reconciliation_candidate_devices;

CREATE TEMP TABLE closure_rebuild_3 AS SELECT * FROM space_membership_reconciliation_candidate_artifacts;

DROP TABLE space_membership_reconciliation_candidate_artifacts;

DROP TABLE space_membership_reconciliation_candidate_devices;

DROP TABLE space_membership_reconciliation_candidates;

DROP TABLE space_membership_reconciliation_outbox;

CREATE TABLE space_membership_reconciliation_outbox (
  job_id TEXT PRIMARY KEY CHECK (length(trim(job_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  authority_event_id TEXT NOT NULL CHECK (length(trim(authority_event_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  operation TEXT NOT NULL CHECK (operation IN ('advance-epoch', 'remove-member', 'update-member-role', 'close-space')),
  actor_account_id TEXT NOT NULL CHECK (length(trim(actor_account_id)) > 0),
  actor_device_id TEXT NOT NULL CHECK (length(trim(actor_device_id)) > 0),
  actor_member_id TEXT NOT NULL CHECK (length(trim(actor_member_id)) > 0),
  target_member_id TEXT NOT NULL CHECK (length(trim(target_member_id)) > 0),
  target_account_id TEXT NOT NULL CHECK (length(trim(target_account_id)) > 0),
  target_account_subject TEXT NOT NULL CHECK (length(trim(target_account_subject)) > 0),
  from_role TEXT NOT NULL CHECK (from_role IN ('owner', 'admin', 'member', 'viewer')),
  to_role TEXT NOT NULL CHECK (to_role IN ('owner', 'admin', 'member', 'viewer')),
  target_state TEXT NOT NULL CHECK (target_state IN ('active', 'revoked')),
  granted_at_epoch INTEGER NOT NULL CHECK (granted_at_epoch > 0),
  publish_denied_at_epoch INTEGER CHECK (publish_denied_at_epoch IS NULL OR publish_denied_at_epoch > 0),
  revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
  base_epoch INTEGER NOT NULL CHECK (base_epoch > 0),
  resulting_epoch INTEGER NOT NULL CHECK (resulting_epoch > 0),
  status TEXT NOT NULL CHECK (status IN ('pending', 'publishing', 'accepted', 'failed-retryable', 'failed-terminal')),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_error_class TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  accepted_at_unix_ms INTEGER CHECK (accepted_at_unix_ms IS NULL OR accepted_at_unix_ms > 0),
  CHECK (
    (status = 'accepted' AND accepted_at_unix_ms IS NOT NULL)
    OR (status <> 'accepted' AND accepted_at_unix_ms IS NULL)
  ),
  CHECK (
    (status = 'failed-retryable' AND next_retry_unix_ms IS NOT NULL)
    OR status <> 'failed-retryable'
  ),
  CHECK (base_epoch <= resulting_epoch),
  CHECK (
    (operation = 'advance-epoch' AND target_state = 'active' AND revoked_at_epoch IS NULL)
    OR (operation = 'remove-member' AND target_state = 'revoked' AND revoked_at_epoch IS NOT NULL)
    OR (operation = 'close-space' AND target_state = 'revoked' AND revoked_at_epoch = resulting_epoch
        AND target_member_id = actor_member_id AND target_account_id = actor_account_id
        AND target_account_subject = actor_account_id AND from_role = 'owner' AND to_role = 'owner'
        AND resulting_epoch = base_epoch + 1)
    OR (operation = 'update-member-role' AND target_state = 'active' AND revoked_at_epoch IS NULL)
  ),
  UNIQUE (space_id, authority_event_id),
  UNIQUE (space_id, client_mutation_id)
);

CREATE TABLE space_membership_reconciliation_candidates (
  job_id TEXT PRIMARY KEY,
  expected_base_authority_event_id TEXT,
  previous_epoch INTEGER NOT NULL CHECK (previous_epoch > 0),
  keying_scope_id TEXT NOT NULL CHECK (length(trim(keying_scope_id)) > 0),
  keying_stream_id TEXT NOT NULL CHECK (length(trim(keying_stream_id)) > 0),
  resulting_epoch INTEGER NOT NULL CHECK (resulting_epoch = previous_epoch + 1),
  serialized_group_state BLOB NOT NULL CHECK (length(serialized_group_state) > 0),
  exporter_secret BLOB NOT NULL CHECK (length(exporter_secret) > 0),
  sync_authority_json BLOB NOT NULL CHECK (length(sync_authority_json) > 0),
  control_envelope_json BLOB NOT NULL CHECK (length(control_envelope_json) > 0),
  control_author_device_id TEXT NOT NULL CHECK (length(trim(control_author_device_id)) > 0),
  control_lane_sequence INTEGER NOT NULL CHECK (control_lane_sequence > 0),
  pending_payload_bytes BLOB,
  authority_state TEXT NOT NULL CHECK (authority_state IN ('active', 'paused', 'revoked', 'denied', 'unavailable', 'closed')),
  authority_last_event_id TEXT NOT NULL CHECK (length(trim(authority_last_event_id)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  pre_admitted_deadline_space_id TEXT,
  pre_admitted_deadline_participant_id TEXT,
  pre_admitted_until_unix_ms INTEGER CHECK (pre_admitted_until_unix_ms IS NULL OR pre_admitted_until_unix_ms > 0),
  FOREIGN KEY (job_id)
    REFERENCES space_membership_reconciliation_outbox(job_id)
    ON DELETE CASCADE
);

CREATE TABLE space_membership_reconciliation_candidate_devices (
  job_id TEXT NOT NULL,
  participant_id TEXT NOT NULL CHECK (length(trim(participant_id)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  account_subject TEXT NOT NULL CHECK (length(trim(account_subject)) > 0),
  device_binding_id TEXT NOT NULL CHECK (length(trim(device_binding_id)) > 0),
  signing_public_key BLOB NOT NULL CHECK (length(signing_public_key) > 0),
  key_package_bytes BLOB NOT NULL,
  device_state TEXT NOT NULL CHECK (device_state IN ('active', 'revoked')),
  admitted_at_epoch INTEGER NOT NULL CHECK (admitted_at_epoch > 0),
  revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
  PRIMARY KEY (job_id, participant_id, device_id),
  FOREIGN KEY (job_id)
    REFERENCES space_membership_reconciliation_candidates(job_id)
    ON DELETE CASCADE
);

CREATE TABLE space_membership_reconciliation_candidate_artifacts (
  job_id TEXT NOT NULL,
  upload_id TEXT NOT NULL CHECK (length(trim(upload_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  commit_bytes BLOB NOT NULL CHECK (length(commit_bytes) > 0),
  welcome_target_device_id TEXT,
  welcome_bytes BLOB,
  ratchet_tree_bytes BLOB, removal_head_manifest BLOB
  CHECK (removal_head_manifest IS NULL OR length(removal_head_manifest) > 0),
  PRIMARY KEY (job_id, upload_id),
  FOREIGN KEY (job_id)
    REFERENCES space_membership_reconciliation_candidates(job_id)
    ON DELETE CASCADE
);

CREATE TABLE space_membership_reconciliation_candidate_members (
  job_id TEXT NOT NULL,
  participant_id TEXT NOT NULL CHECK (length(trim(participant_id)) > 0),
  account_subject TEXT NOT NULL CHECK (length(trim(account_subject)) > 0),
  role TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'member', 'viewer')),
  billing_state TEXT NOT NULL CHECK (billing_state IN ('active', 'frozen')),
  membership_state TEXT NOT NULL CHECK (membership_state IN ('active', 'revoked')),
  granted_at_epoch INTEGER NOT NULL CHECK (granted_at_epoch > 0),
  publish_denied_at_epoch INTEGER CHECK (publish_denied_at_epoch IS NULL OR publish_denied_at_epoch > 0),
  revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
  PRIMARY KEY (job_id, participant_id),
  FOREIGN KEY (job_id) REFERENCES space_membership_reconciliation_candidates(job_id) ON DELETE CASCADE
);

INSERT INTO space_membership_reconciliation_outbox (job_id, space_id, authority_event_id, client_mutation_id, operation, actor_account_id, actor_device_id, actor_member_id, target_member_id, target_account_id, target_account_subject, from_role, to_role, target_state, granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch, base_epoch, resulting_epoch, status, attempt_count, next_retry_unix_ms, last_error_class, created_at_unix_ms, updated_at_unix_ms, accepted_at_unix_ms) SELECT job_id, space_id, authority_event_id, client_mutation_id, operation, actor_account_id, actor_device_id, actor_member_id, target_member_id, target_account_id, target_account_subject, from_role, to_role, target_state, granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch, base_epoch, resulting_epoch, status, attempt_count, next_retry_unix_ms, last_error_class, created_at_unix_ms, updated_at_unix_ms, accepted_at_unix_ms FROM closure_rebuild_0;

INSERT INTO space_membership_reconciliation_candidates (job_id, expected_base_authority_event_id, previous_epoch, keying_scope_id, keying_stream_id, resulting_epoch, serialized_group_state, exporter_secret, sync_authority_json, control_envelope_json, control_author_device_id, control_lane_sequence, pending_payload_bytes, authority_state, authority_last_event_id, created_at_unix_ms, updated_at_unix_ms, pre_admitted_deadline_space_id, pre_admitted_deadline_participant_id, pre_admitted_until_unix_ms) SELECT job_id, expected_base_authority_event_id, previous_epoch, keying_scope_id, keying_stream_id, resulting_epoch, serialized_group_state, exporter_secret, sync_authority_json, control_envelope_json, control_author_device_id, control_lane_sequence, pending_payload_bytes, authority_state, authority_last_event_id, created_at_unix_ms, updated_at_unix_ms, pre_admitted_deadline_space_id, pre_admitted_deadline_participant_id, pre_admitted_until_unix_ms FROM closure_rebuild_1;

INSERT INTO space_membership_reconciliation_candidate_devices (job_id, participant_id, device_id, account_subject, device_binding_id, signing_public_key, key_package_bytes, device_state, admitted_at_epoch, revoked_at_epoch) SELECT job_id, participant_id, device_id, account_subject, device_binding_id, signing_public_key, key_package_bytes, device_state, admitted_at_epoch, revoked_at_epoch FROM closure_rebuild_2;

INSERT INTO space_membership_reconciliation_candidate_artifacts (job_id, upload_id, space_id, scope_id, stream_id, epoch, commit_bytes, welcome_target_device_id, welcome_bytes, ratchet_tree_bytes, removal_head_manifest) SELECT job_id, upload_id, space_id, scope_id, stream_id, epoch, commit_bytes, welcome_target_device_id, welcome_bytes, ratchet_tree_bytes, removal_head_manifest FROM closure_rebuild_3;

INSERT INTO space_membership_reconciliation_candidate_members
  (job_id, participant_id, account_subject, role, billing_state, membership_state,
   granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch)
SELECT job_id, member_participant_id, member_account_subject, member_role, member_billing_state,
       member_state, member_granted_at_epoch, member_publish_denied_at_epoch, member_revoked_at_epoch
FROM closure_rebuild_1;

CREATE INDEX space_membership_reconciliation_outbox_ready_idx
  ON space_membership_reconciliation_outbox (status, next_retry_unix_ms, created_at_unix_ms);

CREATE INDEX space_membership_reconciliation_outbox_space_idx
  ON space_membership_reconciliation_outbox (space_id, status, resulting_epoch);

DROP TABLE closure_rebuild_0;

DROP TABLE closure_rebuild_1;

DROP TABLE closure_rebuild_2;

DROP TABLE closure_rebuild_3;

ALTER TABLE sync_mls_processed_commit_evidence ADD COLUMN commit_sha256 TEXT CHECK (commit_sha256 IS NULL OR length(commit_sha256) = 64);

ALTER TABLE sync_mls_processed_commit_evidence ADD COLUMN authenticated_closure_marker BLOB CHECK (authenticated_closure_marker IS NULL OR (length(authenticated_closure_marker) > 0 AND commit_sha256 IS NOT NULL));
