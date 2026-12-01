ALTER TABLE sync_document_route_receipts RENAME TO sync_document_route_receipts_without_document;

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
  pending_logical_document_id TEXT CHECK (
    pending_logical_document_id IS NULL
    OR length(trim(pending_logical_document_id)) > 0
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
      AND pending_logical_document_id IS NOT NULL
      AND part_group_digest IS NOT NULL
      AND part_index IS NOT NULL
    )
    OR (
      settlement_kind = 'refused'
      AND (
        (
          pending_logical_document_id IS NULL
          AND part_group_digest IS NULL
          AND part_index IS NULL
        )
        OR (
          pending_logical_document_id IS NOT NULL
          AND part_group_digest IS NOT NULL
          AND part_index IS NOT NULL
        )
      )
    )
    OR (
      settlement_kind NOT IN ('pending-multipart', 'refused')
      AND pending_logical_document_id IS NULL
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

INSERT INTO sync_document_route_receipts (
  scope_id,
  lane_id,
  history_generation,
  relay_sequence,
  author_participant_id,
  author_device_id,
  epoch,
  lane_sequence,
  body_identity,
  pending_logical_document_id,
  part_group_digest,
  part_index,
  settlement_kind,
  protected_body_bytes,
  received_at_unix_ms
)
SELECT
  receipt.scope_id,
  receipt.lane_id,
  receipt.history_generation,
  receipt.relay_sequence,
  receipt.author_participant_id,
  receipt.author_device_id,
  receipt.epoch,
  receipt.lane_sequence,
  receipt.body_identity,
  CASE WHEN receipt.settlement_kind = 'pending-multipart' THEN (
    SELECT CASE WHEN COUNT(*) = 1 THEN MIN(pending.logical_document_id) END
    FROM sync_document_pending_parts AS pending
    WHERE pending.scope_id = receipt.scope_id
      AND pending.lane_id = receipt.lane_id
      AND pending.history_generation = receipt.history_generation
      AND pending.epoch = receipt.epoch
      AND pending.author_device_id = receipt.author_device_id
      AND pending.group_digest = receipt.part_group_digest
      AND pending.part_index = receipt.part_index
  ) END,
  receipt.part_group_digest,
  receipt.part_index,
  receipt.settlement_kind,
  receipt.protected_body_bytes,
  receipt.received_at_unix_ms
FROM sync_document_route_receipts_without_document AS receipt;

DROP TABLE sync_document_route_receipts_without_document;

CREATE INDEX sync_document_route_receipts_unsettled_idx
  ON sync_document_route_receipts (
    scope_id,
    lane_id,
    history_generation,
    settlement_kind,
    relay_sequence
  );
