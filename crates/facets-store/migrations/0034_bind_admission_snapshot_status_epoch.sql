CREATE TABLE space_admission_snapshot_status_epoch_bound (
  space_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(space_id)) > 0),
  accepted_epoch INTEGER NOT NULL CHECK (accepted_epoch > 0),
  status TEXT NOT NULL CHECK (status IN ('success', 'pending', 'failure')),
  failure_reason TEXT CHECK (
    failure_reason IS NULL OR length(trim(failure_reason)) > 0
  ),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  CHECK (
    (status = 'success' AND failure_reason IS NULL)
    OR (status IN ('pending', 'failure') AND failure_reason IS NOT NULL)
  )
);

INSERT INTO space_admission_snapshot_status_epoch_bound (
  space_id, accepted_epoch, status, failure_reason, updated_at_unix_ms
)
SELECT
  status.space_id,
  (
    SELECT authority.accepted_epoch
    FROM space_authority AS authority
    WHERE authority.space_id = status.space_id
  ),
  status.status,
  status.failure_reason,
  status.updated_at_unix_ms
FROM space_admission_snapshot_status AS status;

DROP TABLE space_admission_snapshot_status;
ALTER TABLE space_admission_snapshot_status_epoch_bound
  RENAME TO space_admission_snapshot_status;
