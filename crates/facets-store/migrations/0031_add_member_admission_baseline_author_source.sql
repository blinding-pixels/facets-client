DROP TRIGGER sync_stream_authority_native_repair_count_insert_guard;
DROP TRIGGER sync_stream_authority_native_repair_count_update_guard;

CREATE TABLE sync_stream_compromise_policy_member_admission_source_backup AS
SELECT * FROM sync_stream_compromise_policy;
DROP TABLE sync_stream_compromise_policy;

ALTER TABLE sync_stream_authority
  RENAME TO sync_stream_authority_pre_member_admission_source;

CREATE TABLE sync_stream_authority (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  accepted_epoch INTEGER NOT NULL CHECK (accepted_epoch > 0),
  active_snapshot_sequence INTEGER CHECK (
    active_snapshot_sequence IS NULL OR active_snapshot_sequence > 0
  ),
  accepted_cursor_sequence INTEGER CHECK (
    accepted_cursor_sequence IS NULL OR accepted_cursor_sequence > 0
  ),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  space_id TEXT,
  authority_frontier_id TEXT,
  frontier_epoch INTEGER CHECK (frontier_epoch IS NULL OR frontier_epoch > 0),
  snapshot_activation_sequence INTEGER CHECK (
    snapshot_activation_sequence IS NULL OR snapshot_activation_sequence > 0
  ),
  snapshot_activated_frontier_id TEXT,
  snapshot_activated_frontier_epoch INTEGER CHECK (
    snapshot_activated_frontier_epoch IS NULL OR snapshot_activated_frontier_epoch > 0
  ),
  native_repair_anchor_relay_sequence INTEGER CHECK (
    native_repair_anchor_relay_sequence IS NULL OR native_repair_anchor_relay_sequence >= 0
  ),
  native_repair_accepted_cursor_sequence INTEGER CHECK (
    native_repair_accepted_cursor_sequence IS NULL OR native_repair_accepted_cursor_sequence > 0
  ),
  native_repair_attempted_at_unix_ms INTEGER CHECK (
    native_repair_attempted_at_unix_ms IS NULL OR native_repair_attempted_at_unix_ms > 0
  ),
  native_repair_retry_after_unix_ms INTEGER CHECK (
    native_repair_retry_after_unix_ms IS NULL
    OR native_repair_retry_after_unix_ms > native_repair_attempted_at_unix_ms
  ),
  native_repair_diagnostic_state TEXT CHECK (
    (
      native_repair_diagnostic_state IS NULL
      AND native_repair_anchor_relay_sequence IS NULL
      AND native_repair_accepted_cursor_sequence IS NULL
      AND native_repair_attempted_at_unix_ms IS NULL
      AND native_repair_retry_after_unix_ms IS NULL
    )
    OR (
      native_repair_diagnostic_state = 'no-progress'
      AND native_repair_anchor_relay_sequence IS NOT NULL
      AND native_repair_accepted_cursor_sequence IS NOT NULL
      AND native_repair_attempted_at_unix_ms IS NOT NULL
      AND native_repair_retry_after_unix_ms IS NOT NULL
    )
  ),
  native_repair_no_progress_count INTEGER CHECK (
    native_repair_no_progress_count IS NULL OR native_repair_no_progress_count > 0
  ),
  document_baseline_epoch_author_epoch INTEGER CHECK (
    document_baseline_epoch_author_epoch IS NULL
    OR document_baseline_epoch_author_epoch > 0
  ),
  document_baseline_epoch_author_participant_id TEXT CHECK (
    document_baseline_epoch_author_participant_id IS NULL
    OR length(document_baseline_epoch_author_participant_id) > 0
  ),
  document_baseline_epoch_author_device_id TEXT CHECK (
    document_baseline_epoch_author_device_id IS NULL
    OR length(document_baseline_epoch_author_device_id) > 0
  ),
  document_baseline_epoch_author_source TEXT CHECK (
    (
      document_baseline_epoch_author_source IS NULL
      AND document_baseline_epoch_author_epoch IS NULL
      AND document_baseline_epoch_author_participant_id IS NULL
      AND document_baseline_epoch_author_device_id IS NULL
    )
    OR (
      document_baseline_epoch_author_source IN (
        'removal', 'role-change', 'member-admission', 'device-admission', 'recovery', 'rekey'
      )
      AND document_baseline_epoch_author_epoch IS NOT NULL
      AND document_baseline_epoch_author_participant_id IS NOT NULL
      AND document_baseline_epoch_author_device_id IS NOT NULL
    )
  ),
  structure_projection_applied_through_sequence INTEGER CHECK (
    structure_projection_applied_through_sequence IS NULL
    OR structure_projection_applied_through_sequence > 0
  ),
  PRIMARY KEY (scope_id, stream_id)
);

INSERT INTO sync_stream_authority (
  scope_id, stream_id, accepted_epoch, active_snapshot_sequence,
  accepted_cursor_sequence, updated_at_unix_ms, space_id, authority_frontier_id,
  frontier_epoch, snapshot_activation_sequence, snapshot_activated_frontier_id,
  snapshot_activated_frontier_epoch, native_repair_anchor_relay_sequence,
  native_repair_accepted_cursor_sequence, native_repair_attempted_at_unix_ms,
  native_repair_retry_after_unix_ms, native_repair_diagnostic_state,
  native_repair_no_progress_count, document_baseline_epoch_author_epoch,
  document_baseline_epoch_author_participant_id,
  document_baseline_epoch_author_device_id, document_baseline_epoch_author_source,
  structure_projection_applied_through_sequence
)
SELECT
  scope_id, stream_id, accepted_epoch, active_snapshot_sequence,
  accepted_cursor_sequence, updated_at_unix_ms, space_id, authority_frontier_id,
  frontier_epoch, snapshot_activation_sequence, snapshot_activated_frontier_id,
  snapshot_activated_frontier_epoch, native_repair_anchor_relay_sequence,
  native_repair_accepted_cursor_sequence, native_repair_attempted_at_unix_ms,
  native_repair_retry_after_unix_ms, native_repair_diagnostic_state,
  native_repair_no_progress_count, document_baseline_epoch_author_epoch,
  document_baseline_epoch_author_participant_id,
  document_baseline_epoch_author_device_id, document_baseline_epoch_author_source,
  structure_projection_applied_through_sequence
FROM sync_stream_authority_pre_member_admission_source;

DROP TABLE sync_stream_authority_pre_member_admission_source;

CREATE TABLE sync_stream_compromise_policy (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  revocation_policy_kind TEXT NOT NULL
    CHECK (revocation_policy_kind IN ('normal_removal', 'compromise_revocation')),
  compromise_handling_mode TEXT NOT NULL
    CHECK (compromise_handling_mode IN ('deny', 'quarantine')),
  compromised_participant_id TEXT,
  compromised_device_id TEXT,
  compromise_frontier_id TEXT,
  compromise_frontier_epoch INTEGER
    CHECK (compromise_frontier_epoch IS NULL OR compromise_frontier_epoch > 0),
  device_sequence_frontier_device_id TEXT,
  device_sequence_frontier_frontier_id TEXT,
  device_sequence_frontier_frontier_epoch INTEGER
    CHECK (
      device_sequence_frontier_frontier_epoch IS NULL
      OR device_sequence_frontier_frontier_epoch > 0
    ),
  device_sequence_frontier_last_allowed_sequence INTEGER
    CHECK (
      device_sequence_frontier_last_allowed_sequence IS NULL
      OR device_sequence_frontier_last_allowed_sequence > 0
    ),
  quarantined_participant_id TEXT,
  quarantined_device_id TEXT,
  quarantined_authority_frontier_id TEXT,
  quarantined_frontier_epoch INTEGER
    CHECK (quarantined_frontier_epoch IS NULL OR quarantined_frontier_epoch > 0),
  quarantined_sequence INTEGER
    CHECK (quarantined_sequence IS NULL OR quarantined_sequence > 0),
  quarantined_recorded_at_unix_ms INTEGER
    CHECK (
      quarantined_recorded_at_unix_ms IS NULL
      OR quarantined_recorded_at_unix_ms > 0
    ),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  CHECK (
    (compromised_participant_id IS NULL AND compromised_device_id IS NULL
      AND compromise_frontier_id IS NULL AND compromise_frontier_epoch IS NULL)
    OR
    (compromised_participant_id IS NOT NULL AND compromised_device_id IS NOT NULL
      AND compromise_frontier_id IS NOT NULL AND compromise_frontier_epoch IS NOT NULL)
  ),
  CHECK (
    (device_sequence_frontier_device_id IS NULL
      AND device_sequence_frontier_frontier_id IS NULL
      AND device_sequence_frontier_frontier_epoch IS NULL
      AND device_sequence_frontier_last_allowed_sequence IS NULL)
    OR
    (device_sequence_frontier_device_id IS NOT NULL
      AND device_sequence_frontier_frontier_id IS NOT NULL
      AND device_sequence_frontier_frontier_epoch IS NOT NULL
      AND device_sequence_frontier_last_allowed_sequence IS NOT NULL)
  ),
  CHECK (
    (quarantined_participant_id IS NULL AND quarantined_device_id IS NULL
      AND quarantined_authority_frontier_id IS NULL AND quarantined_frontier_epoch IS NULL
      AND quarantined_sequence IS NULL AND quarantined_recorded_at_unix_ms IS NULL)
    OR
    (quarantined_participant_id IS NOT NULL AND quarantined_device_id IS NOT NULL
      AND quarantined_authority_frontier_id IS NOT NULL AND quarantined_frontier_epoch IS NOT NULL
      AND quarantined_sequence IS NOT NULL AND quarantined_recorded_at_unix_ms IS NOT NULL)
  ),
  FOREIGN KEY (scope_id, stream_id)
    REFERENCES sync_stream_authority(scope_id, stream_id)
    ON DELETE CASCADE,
  PRIMARY KEY (scope_id, stream_id)
);

INSERT INTO sync_stream_compromise_policy (
  scope_id, stream_id, revocation_policy_kind, compromise_handling_mode,
  compromised_participant_id, compromised_device_id, compromise_frontier_id,
  compromise_frontier_epoch, device_sequence_frontier_device_id,
  device_sequence_frontier_frontier_id, device_sequence_frontier_frontier_epoch,
  device_sequence_frontier_last_allowed_sequence, quarantined_participant_id,
  quarantined_device_id, quarantined_authority_frontier_id,
  quarantined_frontier_epoch, quarantined_sequence, quarantined_recorded_at_unix_ms,
  updated_at_unix_ms
)
SELECT
  scope_id, stream_id, revocation_policy_kind, compromise_handling_mode,
  compromised_participant_id, compromised_device_id, compromise_frontier_id,
  compromise_frontier_epoch, device_sequence_frontier_device_id,
  device_sequence_frontier_frontier_id, device_sequence_frontier_frontier_epoch,
  device_sequence_frontier_last_allowed_sequence, quarantined_participant_id,
  quarantined_device_id, quarantined_authority_frontier_id,
  quarantined_frontier_epoch, quarantined_sequence, quarantined_recorded_at_unix_ms,
  updated_at_unix_ms
FROM sync_stream_compromise_policy_member_admission_source_backup;

DROP TABLE sync_stream_compromise_policy_member_admission_source_backup;

CREATE INDEX idx_sync_stream_compromise_policy_scope_stream
  ON sync_stream_compromise_policy(scope_id, stream_id);

CREATE INDEX idx_sync_stream_authority_scope_stream
  ON sync_stream_authority(scope_id, stream_id);

CREATE TRIGGER sync_stream_authority_native_repair_count_insert_guard
BEFORE INSERT ON sync_stream_authority
WHEN NOT (
  (NEW.native_repair_diagnostic_state IS NULL
   AND NEW.native_repair_no_progress_count IS NULL)
  OR
  (NEW.native_repair_diagnostic_state = 'no-progress'
   AND NEW.native_repair_no_progress_count > 0)
)
BEGIN
  SELECT RAISE(ABORT, 'invalid native lane repair count');
END;

CREATE TRIGGER sync_stream_authority_native_repair_count_update_guard
BEFORE UPDATE ON sync_stream_authority
WHEN NOT (
  (NEW.native_repair_diagnostic_state IS NULL
   AND NEW.native_repair_no_progress_count IS NULL)
  OR
  (NEW.native_repair_diagnostic_state = 'no-progress'
   AND NEW.native_repair_no_progress_count > 0)
)
BEGIN
  SELECT RAISE(ABORT, 'invalid native lane repair count');
END;
