CREATE TABLE space_membership_reconciliation_candidate_artifacts_retained (
  job_id TEXT NOT NULL,
  upload_id TEXT NOT NULL CHECK (length(trim(upload_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  commit_bytes BLOB NOT NULL CHECK (length(commit_bytes) > 0),
  welcome_target_device_id TEXT,
  welcome_bytes BLOB,
  removal_head_manifest BLOB
    CHECK (removal_head_manifest IS NULL OR length(removal_head_manifest) > 0),
  PRIMARY KEY (job_id, upload_id),
  FOREIGN KEY (job_id)
    REFERENCES space_membership_reconciliation_outbox(job_id)
    ON DELETE CASCADE
);

INSERT INTO space_membership_reconciliation_candidate_artifacts_retained (
  job_id, upload_id, space_id, scope_id, stream_id, epoch, commit_bytes,
  welcome_target_device_id, welcome_bytes, removal_head_manifest
)
SELECT
  job_id, upload_id, space_id, scope_id, stream_id, epoch, commit_bytes,
  welcome_target_device_id, welcome_bytes, removal_head_manifest
FROM space_membership_reconciliation_candidate_artifacts;

DROP TABLE space_membership_reconciliation_candidate_artifacts;

ALTER TABLE space_membership_reconciliation_candidate_artifacts_retained
  RENAME TO space_membership_reconciliation_candidate_artifacts;
