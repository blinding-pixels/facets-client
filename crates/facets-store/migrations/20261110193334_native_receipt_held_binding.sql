ALTER TABLE sync_native_receive_receipts RENAME TO sync_native_receive_receipts_without_held;

CREATE TABLE sync_native_receive_receipts (
  scope_id TEXT NOT NULL,
  lane_id TEXT NOT NULL,
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  author_device_id TEXT NOT NULL,
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  applied_at_unix_ms INTEGER NOT NULL CHECK (applied_at_unix_ms > 0),
  opaque_update_sequence INTEGER CHECK (
    opaque_update_sequence IS NULL OR opaque_update_sequence > 0
  ),
  settlement_kind TEXT NOT NULL DEFAULT 'applied'
    CHECK (settlement_kind IN ('applied', 'refused', 'held')),
  held_project_id TEXT CHECK (
    held_project_id IS NULL OR length(trim(held_project_id)) > 0
  ),
  held_binding_key TEXT CHECK (
    held_binding_key IS NULL OR length(trim(held_binding_key)) > 0
  ),
  held_binding_stream_id TEXT CHECK (
    held_binding_stream_id IS NULL OR length(trim(held_binding_stream_id)) > 0
  ),
  held_binding_display_id TEXT CHECK (
    held_binding_display_id IS NULL OR length(trim(held_binding_display_id)) > 0
  ),
  held_update_bytes BLOB CHECK (
    held_update_bytes IS NULL OR length(held_update_bytes) > 0
  ),
  held_update_origin_id TEXT CHECK (
    held_update_origin_id IS NULL OR length(trim(held_update_origin_id)) > 0
  ),
  CHECK (
    (
      settlement_kind = 'held'
      AND held_project_id IS NOT NULL
      AND held_binding_key IS NOT NULL
      AND held_binding_stream_id IS NOT NULL
      AND held_binding_display_id IS NOT NULL
      AND held_update_bytes IS NOT NULL
      AND opaque_update_sequence IS NULL
    )
    OR (
      settlement_kind <> 'held'
      AND held_project_id IS NULL
      AND held_binding_key IS NULL
      AND held_binding_stream_id IS NULL
      AND held_binding_display_id IS NULL
      AND held_update_bytes IS NULL
      AND held_update_origin_id IS NULL
    )
  ),
  PRIMARY KEY (scope_id, lane_id, epoch, author_device_id, lane_sequence),
  UNIQUE (scope_id, lane_id, relay_sequence),
  FOREIGN KEY (scope_id, lane_id, epoch, author_device_id)
    REFERENCES sync_native_receive_frontiers (
      scope_id, lane_id, epoch, author_device_id
    ) ON DELETE CASCADE
);

INSERT INTO sync_native_receive_receipts (
  scope_id, lane_id, epoch, author_device_id, lane_sequence, body_identity,
  relay_sequence, applied_at_unix_ms, opaque_update_sequence, settlement_kind
)
SELECT
  scope_id, lane_id, epoch, author_device_id, lane_sequence, body_identity,
  relay_sequence, applied_at_unix_ms, opaque_update_sequence, settlement_kind
FROM sync_native_receive_receipts_without_held;

DROP TABLE sync_native_receive_receipts_without_held;

CREATE UNIQUE INDEX sync_native_receive_receipts_opaque_update_idx
  ON sync_native_receive_receipts (scope_id, lane_id, opaque_update_sequence)
  WHERE opaque_update_sequence IS NOT NULL;

CREATE INDEX sync_native_receive_receipts_held_project_idx
  ON sync_native_receive_receipts (scope_id, lane_id, held_project_id, relay_sequence)
  WHERE settlement_kind = 'held';
