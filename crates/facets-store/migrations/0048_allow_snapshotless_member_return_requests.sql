CREATE TABLE device_admission_request_snapshotless (
  request_id TEXT PRIMARY KEY,
  space_id TEXT NOT NULL,
  requesting_account_subject TEXT NOT NULL,
  new_device_id TEXT NOT NULL,
  new_device_binding_id TEXT NOT NULL,
  new_device_signing_public_key BLOB NOT NULL
    CHECK (length(new_device_signing_public_key) > 0),
  key_package_bytes BLOB NOT NULL
    CHECK (length(key_package_bytes) > 0),
  last_known_device_sequence_frontier TEXT,
  accepted_epoch INTEGER NOT NULL,
  authority_event_id TEXT NOT NULL UNIQUE,
  canonical_payload_hash TEXT NOT NULL,
  admission_state TEXT NOT NULL,
  expires_at_unix_ms INTEGER NOT NULL,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

INSERT INTO device_admission_request_snapshotless (
  request_id,
  space_id,
  requesting_account_subject,
  new_device_id,
  new_device_binding_id,
  new_device_signing_public_key,
  key_package_bytes,
  last_known_device_sequence_frontier,
  accepted_epoch,
  authority_event_id,
  canonical_payload_hash,
  admission_state,
  expires_at_unix_ms,
  created_at_unix_ms,
  updated_at_unix_ms
)
SELECT
  request_id,
  space_id,
  requesting_account_subject,
  new_device_id,
  new_device_binding_id,
  new_device_signing_public_key,
  key_package_bytes,
  last_known_device_sequence_frontier,
  accepted_epoch,
  authority_event_id,
  canonical_payload_hash,
  admission_state,
  expires_at_unix_ms,
  created_at_unix_ms,
  updated_at_unix_ms
FROM device_admission_request;

CREATE TABLE device_admission_approval_snapshotless (
  approval_id TEXT PRIMARY KEY,
  request_id TEXT NOT NULL UNIQUE,
  space_id TEXT NOT NULL,
  approved_account_subject TEXT NOT NULL,
  new_device_id TEXT NOT NULL,
  new_device_binding_id TEXT NOT NULL,
  new_device_signing_public_key BLOB NOT NULL
    CHECK (length(new_device_signing_public_key) > 0),
  approved_device_sequence_frontier TEXT,
  approver_participant_id TEXT NOT NULL,
  approver_device_id TEXT NOT NULL,
  approver_device_binding_id TEXT NOT NULL,
  accepted_epoch INTEGER NOT NULL,
  authority_event_id TEXT NOT NULL UNIQUE,
  canonical_payload_hash TEXT NOT NULL,
  actor_participant_id TEXT,
  actor_device_id TEXT,
  actor_device_binding_id TEXT,
  actor_account_subject TEXT,
  delegation_authority_event_id TEXT,
  admission_state TEXT NOT NULL,
  approved_at_unix_ms INTEGER,
  expires_at_unix_ms INTEGER NOT NULL,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  FOREIGN KEY (request_id) REFERENCES device_admission_request_snapshotless(request_id) ON DELETE CASCADE,
  FOREIGN KEY (space_id) REFERENCES space_authority(space_id) ON DELETE CASCADE
);

INSERT INTO device_admission_approval_snapshotless (
  approval_id,
  request_id,
  space_id,
  approved_account_subject,
  new_device_id,
  new_device_binding_id,
  new_device_signing_public_key,
  approved_device_sequence_frontier,
  approver_participant_id,
  approver_device_id,
  approver_device_binding_id,
  accepted_epoch,
  authority_event_id,
  canonical_payload_hash,
  actor_participant_id,
  actor_device_id,
  actor_device_binding_id,
  actor_account_subject,
  delegation_authority_event_id,
  admission_state,
  approved_at_unix_ms,
  expires_at_unix_ms,
  created_at_unix_ms,
  updated_at_unix_ms
)
SELECT
  approval_id,
  request_id,
  space_id,
  approved_account_subject,
  new_device_id,
  new_device_binding_id,
  new_device_signing_public_key,
  approved_device_sequence_frontier,
  approver_participant_id,
  approver_device_id,
  approver_device_binding_id,
  accepted_epoch,
  authority_event_id,
  canonical_payload_hash,
  actor_participant_id,
  actor_device_id,
  actor_device_binding_id,
  actor_account_subject,
  delegation_authority_event_id,
  admission_state,
  approved_at_unix_ms,
  expires_at_unix_ms,
  created_at_unix_ms,
  updated_at_unix_ms
FROM device_admission_approval;

DROP TABLE device_admission_approval;
DROP TABLE device_admission_request;

ALTER TABLE device_admission_request_snapshotless RENAME TO device_admission_request;
ALTER TABLE device_admission_approval_snapshotless RENAME TO device_admission_approval;

CREATE INDEX idx_device_admission_approval_space
  ON device_admission_approval(space_id, approval_id);

CREATE INDEX idx_device_admission_request_space
  ON device_admission_request(space_id, request_id);
