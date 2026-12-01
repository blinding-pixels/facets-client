DROP TABLE sync_document_receive_receipts;
DROP TABLE sync_document_receive_state;
DROP TABLE sync_document_lane_receive_receipts;
DROP TABLE sync_document_received_update_heads;
DROP TABLE sync_document_removal_update_heads;
DROP TABLE sync_document_sender_state;
DROP TABLE sync_document_historical_pending_updates;

DROP INDEX opaque_updates_one_document_baseline_manifest_per_epoch;

ALTER TABLE sync_outbox RENAME TO sync_outbox_retired_document_protocol;

CREATE TABLE sync_outbox (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  envelope_kind TEXT NOT NULL CHECK (envelope_kind IN ('snapshot', 'update', 'control')),
  protection_profile TEXT NOT NULL CHECK (
    protection_profile IN ('openmls-private-message', 'space-document-epoch')
  ),
  protected_body BLOB CHECK (protected_body IS NULL OR length(protected_body) > 0),
  document_nonce BLOB CHECK (document_nonce IS NULL OR length(document_nonce) = 12),
  relay_signed_header_json TEXT CHECK (
    relay_signed_header_json IS NULL OR length(trim(relay_signed_header_json)) > 0
  ),
  author_device_id TEXT CHECK (
    author_device_id IS NULL OR length(trim(author_device_id)) > 0
  ),
  native_logical_stream_id TEXT CHECK (
    native_logical_stream_id IS NULL OR length(trim(native_logical_stream_id)) > 0
  ),
  native_logical_kind TEXT CHECK (
    native_logical_kind IS NULL OR native_logical_kind IN ('snapshot', 'update', 'control')
  ),
  logical_document_id TEXT CHECK (
    logical_document_id IS NULL OR length(trim(logical_document_id)) > 0
  ),
  local_update_sequence INTEGER CHECK (
    local_update_sequence IS NULL OR local_update_sequence > 0
  ),
  pending_payload BLOB CHECK (pending_payload IS NULL OR length(pending_payload) > 0),
  status TEXT NOT NULL CHECK (
    status IN ('pending', 'publishing', 'published', 'failed-retryable', 'failed')
  ),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_error_class TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  published_at_unix_ms INTEGER CHECK (published_at_unix_ms IS NULL OR published_at_unix_ms > 0),
  published_relay_sequence INTEGER CHECK (
    published_relay_sequence IS NULL OR (
      published_relay_sequence > 0
      AND status = 'published'
    )
  ),
  claim_owner_id TEXT CHECK (
    claim_owner_id IS NULL OR (
      length(trim(claim_owner_id)) > 0
      AND length(CAST(claim_owner_id AS BLOB)) <= 128
      AND claim_owner_id NOT GLOB '*[^A-Za-z0-9._:-]*'
    )
  ),
  document_part_group_digest BLOB,
  document_part_index INTEGER,
  document_part_count INTEGER,
  CHECK (
    (
      protection_profile = 'openmls-private-message'
      AND protected_body IS NOT NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NOT NULL
      AND author_device_id IS NOT NULL
      AND native_logical_stream_id IS NOT NULL
      AND native_logical_kind IS NOT NULL
      AND logical_document_id IS NULL
      AND pending_payload IS NULL
    )
    OR (
      protection_profile = 'space-document-epoch'
      AND protected_body IS NOT NULL
      AND length(protected_body) >= 16
      AND document_nonce IS NOT NULL
      AND relay_signed_header_json IS NOT NULL
      AND author_device_id IS NOT NULL
      AND native_logical_stream_id IS NULL
      AND native_logical_kind IS NULL
      AND logical_document_id IS NOT NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NULL
      AND envelope_kind IN ('snapshot', 'update')
    )
    OR (
      protection_profile = 'openmls-private-message'
      AND status != 'published'
      AND protected_body IS NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NULL
      AND native_logical_stream_id IS NOT NULL
      AND native_logical_kind IS NOT NULL
      AND logical_document_id IS NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NOT NULL
    )
    OR (
      protection_profile = 'space-document-epoch'
      AND status != 'published'
      AND protected_body IS NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NULL
      AND author_device_id IS NOT NULL
      AND native_logical_stream_id IS NULL
      AND native_logical_kind IS NULL
      AND logical_document_id IS NOT NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NOT NULL
      AND envelope_kind IN ('snapshot', 'update')
    )
    OR (
      protection_profile = 'openmls-private-message'
      AND document_nonce IS NULL
      AND native_logical_stream_id IS NULL
      AND native_logical_kind IS NULL
      AND logical_document_id IS NULL
      AND envelope_kind IN ('control', 'snapshot', 'update')
      AND (
        (
          protected_body IS NOT NULL
          AND relay_signed_header_json IS NOT NULL
          AND author_device_id IS NOT NULL
          AND pending_payload IS NULL
        )
        OR (
          status != 'published'
          AND protected_body IS NULL
          AND relay_signed_header_json IS NULL
          AND author_device_id IS NULL
          AND local_update_sequence IS NOT NULL
          AND pending_payload IS NOT NULL
        )
      )
    )
  ),
  CHECK (envelope_kind != 'control' OR local_update_sequence IS NULL)
);

INSERT INTO sync_outbox (
  id, scope_id, stream_id, epoch, lane_sequence, envelope_kind,
  protection_profile, protected_body, document_nonce, relay_signed_header_json,
  author_device_id, native_logical_stream_id, native_logical_kind,
  logical_document_id, local_update_sequence, pending_payload, status,
  attempt_count, next_retry_unix_ms, last_error_class, created_at_unix_ms,
  updated_at_unix_ms, published_at_unix_ms, published_relay_sequence,
  claim_owner_id, document_part_group_digest, document_part_index,
  document_part_count
)
SELECT
  id, scope_id, stream_id, epoch, lane_sequence, envelope_kind,
  protection_profile, protected_body, document_nonce, relay_signed_header_json,
  author_device_id, native_logical_stream_id, native_logical_kind,
  logical_document_id, local_update_sequence, pending_payload, status,
  attempt_count, next_retry_unix_ms, last_error_class, created_at_unix_ms,
  updated_at_unix_ms, published_at_unix_ms, published_relay_sequence,
  claim_owner_id, document_part_group_digest, document_part_index,
  document_part_count
FROM sync_outbox_retired_document_protocol
WHERE protection_profile != 'space-document-epoch';

DROP TABLE sync_outbox_retired_document_protocol;

CREATE UNIQUE INDEX sync_outbox_authored_lane_sequence_unique_idx
  ON sync_outbox (
    scope_id, stream_id, protection_profile, author_device_id, lane_sequence
  )
  WHERE author_device_id IS NOT NULL;
CREATE INDEX sync_outbox_claim_owner_idx
  ON sync_outbox (claim_owner_id, status, id);
CREATE INDEX sync_outbox_control_predecessor_idx
  ON sync_outbox (scope_id, envelope_kind, status, id);
CREATE UNIQUE INDEX sync_outbox_local_update_unique_idx
  ON sync_outbox (
    scope_id, COALESCE(native_logical_stream_id, stream_id),
    COALESCE(logical_document_id, ''), local_update_sequence, lane_sequence
  )
  WHERE local_update_sequence IS NOT NULL;
CREATE INDEX sync_outbox_logical_document_idx
  ON sync_outbox (scope_id, logical_document_id, id)
  WHERE logical_document_id IS NOT NULL;
CREATE INDEX sync_outbox_published_lane_pacing_idx
  ON sync_outbox (scope_id, stream_id, protection_profile, author_device_id, lane_sequence)
  WHERE status = 'published';
CREATE INDEX sync_outbox_published_prune_idx
  ON sync_outbox (status, published_at_unix_ms, id);
CREATE INDEX sync_outbox_ready_idx
  ON sync_outbox (status, next_retry_unix_ms, id);
CREATE UNIQUE INDEX sync_outbox_relay_receipt_unique_idx
  ON sync_outbox (scope_id, stream_id, published_relay_sequence)
  WHERE published_relay_sequence IS NOT NULL;
CREATE INDEX sync_outbox_stream_idx
  ON sync_outbox (scope_id, stream_id, epoch, lane_sequence);
CREATE INDEX sync_outbox_terminal_prune_idx
  ON sync_outbox (status, updated_at_unix_ms, id);

CREATE TRIGGER sync_outbox_published_requires_authored_insert
BEFORE INSERT ON sync_outbox
WHEN NEW.status = 'published' AND (
  NEW.protected_body IS NULL
  OR NEW.relay_signed_header_json IS NULL
  OR NEW.author_device_id IS NULL
  OR NEW.pending_payload IS NOT NULL
)
BEGIN
  SELECT RAISE(ABORT, 'published sync_outbox rows require an exact authored protected body');
END;

CREATE TRIGGER sync_outbox_published_requires_authored_update
BEFORE UPDATE ON sync_outbox
WHEN NEW.status = 'published' AND (
  NEW.protected_body IS NULL
  OR NEW.relay_signed_header_json IS NULL
  OR NEW.author_device_id IS NULL
  OR NEW.pending_payload IS NOT NULL
)
BEGIN
  SELECT RAISE(ABORT, 'published sync_outbox rows require an exact authored protected body');
END;

CREATE TABLE sync_lane_publication_receipts_cutover_backup AS
SELECT * FROM sync_lane_publication_receipts;
DROP TABLE sync_lane_publication_receipts;

ALTER TABLE sync_lane_sender_state RENAME TO sync_lane_sender_state_retired_document_protocol;

CREATE TABLE sync_lane_sender_state (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  protection_profile TEXT NOT NULL CHECK (
    protection_profile IN ('openmls-private-message', 'space-document-epoch')
  ),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  highest_allocated_sequence INTEGER NOT NULL CHECK (highest_allocated_sequence > 0),
  confirmed_sequence INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_sequence >= 0),
  confirmed_relay_sequence INTEGER CHECK (
    (confirmed_sequence = 0 AND confirmed_relay_sequence IS NULL)
    OR (confirmed_sequence > 0 AND confirmed_relay_sequence > 0)
  ),
  confirmed_body_identity TEXT CHECK (
    (confirmed_sequence = 0 AND confirmed_body_identity IS NULL)
    OR (confirmed_sequence > 0 AND length(confirmed_body_identity) = 64)
  ),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  CHECK (confirmed_sequence <= highest_allocated_sequence),
  PRIMARY KEY (scope_id, lane_id, protection_profile, author_device_id)
);

INSERT INTO sync_lane_sender_state (
  scope_id, lane_id, protection_profile, author_device_id,
  highest_allocated_sequence, confirmed_sequence, confirmed_relay_sequence,
  confirmed_body_identity, updated_at_unix_ms
)
SELECT
  scope_id, lane_id, protection_profile, author_device_id,
  highest_allocated_sequence, confirmed_sequence, confirmed_relay_sequence,
  confirmed_body_identity, updated_at_unix_ms
FROM sync_lane_sender_state_retired_document_protocol;

DROP TABLE sync_lane_sender_state_retired_document_protocol;

CREATE TABLE sync_lane_publication_receipts (
  scope_id TEXT NOT NULL,
  lane_id TEXT NOT NULL,
  protection_profile TEXT NOT NULL,
  author_device_id TEXT NOT NULL,
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  confirmed_at_unix_ms INTEGER NOT NULL CHECK (confirmed_at_unix_ms > 0),
  PRIMARY KEY (
    scope_id,
    lane_id,
    protection_profile,
    author_device_id,
    lane_sequence
  ),
  UNIQUE (scope_id, lane_id, relay_sequence),
  FOREIGN KEY (scope_id, lane_id, protection_profile, author_device_id)
    REFERENCES sync_lane_sender_state (
      scope_id,
      lane_id,
      protection_profile,
      author_device_id
    )
    ON DELETE CASCADE
);

INSERT INTO sync_lane_publication_receipts (
  scope_id, lane_id, protection_profile, author_device_id, lane_sequence,
  relay_sequence, body_identity, confirmed_at_unix_ms
)
SELECT
  scope_id, lane_id, protection_profile, author_device_id, lane_sequence,
  relay_sequence, body_identity, confirmed_at_unix_ms
FROM sync_lane_publication_receipts_cutover_backup;

DROP TABLE sync_lane_publication_receipts_cutover_backup;

DROP TRIGGER sync_stream_authority_lane_bootstrap_scan_insert_guard;
DROP TRIGGER sync_stream_authority_lane_bootstrap_scan_update_guard;
DROP TRIGGER sync_stream_authority_native_repair_count_insert_guard;
DROP TRIGGER sync_stream_authority_native_repair_count_update_guard;

CREATE TABLE sync_stream_compromise_policy_cutover_backup AS
SELECT * FROM sync_stream_compromise_policy;
DROP TABLE sync_stream_compromise_policy;

ALTER TABLE sync_stream_authority RENAME TO sync_stream_authority_retired_document_protocol;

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
        'removal', 'role-change', 'device-admission', 'recovery', 'rekey'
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
FROM sync_stream_authority_retired_document_protocol
WHERE stream_id NOT LIKE 'space-document-lane:%';

DROP TABLE sync_stream_authority_retired_document_protocol;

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
FROM sync_stream_compromise_policy_cutover_backup
WHERE stream_id NOT LIKE 'space-document-lane:%';

DROP TABLE sync_stream_compromise_policy_cutover_backup;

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
