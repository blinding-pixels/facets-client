ALTER TABLE membership_lifecycle_evidence RENAME TO membership_lifecycle_evidence_v12;

CREATE TABLE membership_lifecycle_evidence (
  space_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  admitted_at_epoch INTEGER NOT NULL CHECK (admitted_at_epoch > 0),
  observer_role TEXT NOT NULL CHECK (observer_role IN ('inviter', 'recipient')),
  completed_milestones INTEGER NOT NULL CHECK (
    completed_milestones > 0
    AND completed_milestones <= 8191
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (
    updated_at_unix_ms >= created_at_unix_ms
  ),
  PRIMARY KEY (space_id, participant_id, admitted_at_epoch)
);

INSERT INTO membership_lifecycle_evidence (
  space_id, participant_id, admitted_at_epoch, observer_role,
  completed_milestones, created_at_unix_ms, updated_at_unix_ms
)
SELECT
  space_id, participant_id, admitted_at_epoch, observer_role,
  completed_milestones, created_at_unix_ms, updated_at_unix_ms
FROM membership_lifecycle_evidence_v12;

DROP TABLE membership_lifecycle_evidence_v12;
