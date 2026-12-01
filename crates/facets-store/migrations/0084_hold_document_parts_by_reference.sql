CREATE TABLE sync_document_pending_parts_by_reference (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  history_generation TEXT NOT NULL CHECK (length(trim(history_generation)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  logical_document_id TEXT NOT NULL CHECK (length(trim(logical_document_id)) > 0),
  group_digest BLOB NOT NULL CHECK (length(group_digest) = 32),
  part_index INTEGER NOT NULL CHECK (part_index > 0),
  part_count INTEGER NOT NULL CHECK (part_count > 0 AND part_index <= part_count),
  staged_baseline_frame BLOB CHECK (
    staged_baseline_frame IS NULL OR length(staged_baseline_frame) > 0
  ),
  awaiting_file_ids TEXT CHECK (
    awaiting_file_ids IS NULL OR length(trim(awaiting_file_ids)) > 0
  ),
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

INSERT INTO sync_document_pending_parts_by_reference (
  scope_id, lane_id, history_generation, epoch, author_device_id,
  logical_document_id, group_digest, part_index, part_count,
  staged_baseline_frame, awaiting_file_ids, protected_body_bytes,
  refusal_reason, received_at_unix_ms
)
SELECT
  scope_id, lane_id, history_generation, epoch, author_device_id,
  logical_document_id, group_digest, part_index, part_count,
  CASE
    WHEN refusal_reason IS NULL
     AND substr(logical_document_id, 1, length('space-document-baseline:v2:'))
         = 'space-document-baseline:v2:'
    THEN chunk
  END,
  NULL, protected_body_bytes, refusal_reason, received_at_unix_ms
FROM sync_document_pending_parts;

DROP TABLE sync_document_pending_parts;

ALTER TABLE sync_document_pending_parts_by_reference RENAME TO sync_document_pending_parts;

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
