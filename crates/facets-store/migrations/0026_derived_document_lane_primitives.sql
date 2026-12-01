-- Unsealed main migration. Replace this comment with forward-only SQL, then run npm run migration:seal.
ALTER TABLE sync_relay_history ADD COLUMN accepted_cursor_sequence INTEGER NOT NULL DEFAULT 0
CHECK (accepted_cursor_sequence >= 0);

CREATE TABLE sync_document_route_receipts (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  history_generation TEXT NOT NULL CHECK (length(trim(history_generation)) > 0),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  author_participant_id TEXT NOT NULL CHECK (length(trim(author_participant_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  body_identity TEXT NOT NULL CHECK (
    length(body_identity) = 64 AND body_identity = lower(body_identity)
  ),
  part_group_digest BLOB CHECK (
    part_group_digest IS NULL OR length(part_group_digest) = 32
  ),
  part_index INTEGER CHECK (part_index IS NULL OR part_index > 0),
  settlement_kind TEXT NOT NULL CHECK (settlement_kind IN (
    'pending-multipart',
    'applied',
    'exact-duplicate',
    'tombstoned',
    'refused',
    'baseline-part'
  )),
  protected_body_bytes INTEGER NOT NULL CHECK (protected_body_bytes > 0),
  received_at_unix_ms INTEGER NOT NULL CHECK (received_at_unix_ms > 0),
  CHECK (
    (
      settlement_kind = 'pending-multipart'
      AND part_group_digest IS NOT NULL
      AND part_index IS NOT NULL
    )
    OR (
      settlement_kind != 'pending-multipart'
      AND part_group_digest IS NULL
      AND part_index IS NULL
    )
  ),
  PRIMARY KEY (scope_id, lane_id, history_generation, relay_sequence),
  UNIQUE (
    scope_id,
    lane_id,
    history_generation,
    author_device_id,
    lane_sequence
  )
);

CREATE INDEX sync_document_route_receipts_unsettled_idx
  ON sync_document_route_receipts (
    scope_id,
    lane_id,
    history_generation,
    settlement_kind,
    relay_sequence
  );

CREATE TABLE sync_document_pending_parts (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  history_generation TEXT NOT NULL CHECK (length(trim(history_generation)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  logical_document_id TEXT NOT NULL CHECK (length(trim(logical_document_id)) > 0),
  group_digest BLOB NOT NULL CHECK (length(group_digest) = 32),
  part_index INTEGER NOT NULL CHECK (part_index > 0),
  part_count INTEGER NOT NULL CHECK (part_count > 0 AND part_index <= part_count),
  chunk BLOB NOT NULL CHECK (length(chunk) > 0),
  protected_body_bytes INTEGER NOT NULL CHECK (protected_body_bytes > 0),
  refusal_reason TEXT CHECK (
    refusal_reason IS NULL OR length(trim(refusal_reason)) > 0
  ),
  received_at_unix_ms INTEGER NOT NULL CHECK (received_at_unix_ms > 0),
  PRIMARY KEY (
    scope_id,
    lane_id,
    history_generation,
    epoch,
    author_device_id,
    logical_document_id,
    group_digest,
    part_index
  )
);

CREATE INDEX sync_document_pending_parts_group_idx
  ON sync_document_pending_parts (
    scope_id,
    lane_id,
    history_generation,
    epoch,
    author_device_id,
    logical_document_id,
    group_digest,
    part_count
  );
