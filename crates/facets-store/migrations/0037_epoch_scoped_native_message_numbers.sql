CREATE TABLE sync_lane_publication_receipts_global_epoch AS
SELECT * FROM sync_lane_publication_receipts;
DROP TABLE sync_lane_publication_receipts;

ALTER TABLE sync_lane_sender_state RENAME TO sync_lane_sender_state_global_epoch;

CREATE TABLE sync_lane_sender_state (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  protection_profile TEXT NOT NULL CHECK (
    protection_profile IN ('openmls-private-message', 'space-document-epoch')
  ),
  generation_epoch INTEGER NOT NULL CHECK (generation_epoch >= 0),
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
  CHECK (
    (protection_profile = 'openmls-private-message' AND generation_epoch > 0)
    OR (protection_profile = 'space-document-epoch' AND generation_epoch = 0)
  ),
  PRIMARY KEY (
    scope_id, lane_id, protection_profile, generation_epoch, author_device_id
  )
);

INSERT INTO sync_lane_sender_state (
  scope_id, lane_id, protection_profile, generation_epoch, author_device_id,
  highest_allocated_sequence, confirmed_sequence, confirmed_relay_sequence,
  confirmed_body_identity, updated_at_unix_ms
)
SELECT
  old.scope_id,
  old.lane_id,
  old.protection_profile,
  CASE old.protection_profile
    WHEN 'openmls-private-message' THEN COALESCE((
      SELECT authority.accepted_epoch
      FROM sync_stream_authority authority
      WHERE authority.scope_id = old.scope_id AND authority.stream_id = old.lane_id
    ), 1)
    ELSE 0
  END,
  old.author_device_id,
  old.highest_allocated_sequence,
  old.confirmed_sequence,
  old.confirmed_relay_sequence,
  old.confirmed_body_identity,
  old.updated_at_unix_ms
FROM sync_lane_sender_state_global_epoch old;

DROP TABLE sync_lane_sender_state_global_epoch;

CREATE TABLE sync_lane_publication_receipts (
  scope_id TEXT NOT NULL,
  lane_id TEXT NOT NULL,
  protection_profile TEXT NOT NULL,
  generation_epoch INTEGER NOT NULL CHECK (generation_epoch >= 0),
  author_device_id TEXT NOT NULL,
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  confirmed_at_unix_ms INTEGER NOT NULL CHECK (confirmed_at_unix_ms > 0),
  PRIMARY KEY (
    scope_id, lane_id, protection_profile, generation_epoch,
    author_device_id, lane_sequence
  ),
  UNIQUE (scope_id, lane_id, relay_sequence),
  FOREIGN KEY (
    scope_id, lane_id, protection_profile, generation_epoch, author_device_id
  ) REFERENCES sync_lane_sender_state (
    scope_id, lane_id, protection_profile, generation_epoch, author_device_id
  ) ON DELETE CASCADE
);

INSERT INTO sync_lane_publication_receipts (
  scope_id, lane_id, protection_profile, generation_epoch, author_device_id,
  lane_sequence, relay_sequence, body_identity, confirmed_at_unix_ms
)
SELECT
  old.scope_id,
  old.lane_id,
  old.protection_profile,
  CASE old.protection_profile
    WHEN 'openmls-private-message' THEN COALESCE((
      SELECT authority.accepted_epoch
      FROM sync_stream_authority authority
      WHERE authority.scope_id = old.scope_id AND authority.stream_id = old.lane_id
    ), 1)
    ELSE 0
  END,
  old.author_device_id,
  old.lane_sequence,
  old.relay_sequence,
  old.body_identity,
  old.confirmed_at_unix_ms
FROM sync_lane_publication_receipts_global_epoch old;

DROP TABLE sync_lane_publication_receipts_global_epoch;

CREATE TABLE sync_native_receive_receipts_global_epoch AS
SELECT * FROM sync_native_receive_receipts;
DROP TABLE sync_native_receive_receipts;
ALTER TABLE sync_native_receive_frontiers RENAME TO sync_native_receive_frontiers_global_epoch;

CREATE TABLE sync_native_receive_frontiers (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  contiguous_sequence INTEGER NOT NULL CHECK (contiguous_sequence >= 0),
  highest_observed_sequence INTEGER NOT NULL DEFAULT 0 CHECK (highest_observed_sequence >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (scope_id, lane_id, epoch, author_device_id)
);

INSERT INTO sync_native_receive_frontiers (
  scope_id, lane_id, epoch, author_device_id, contiguous_sequence,
  highest_observed_sequence, updated_at_unix_ms
)
SELECT
  old.scope_id,
  old.lane_id,
  COALESCE((
    SELECT authority.accepted_epoch
    FROM sync_stream_authority authority
    WHERE authority.scope_id = old.scope_id AND authority.stream_id = old.lane_id
  ), 1),
  old.author_device_id,
  old.contiguous_sequence,
  old.highest_observed_sequence,
  old.updated_at_unix_ms
FROM sync_native_receive_frontiers_global_epoch old;

DROP TABLE sync_native_receive_frontiers_global_epoch;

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
  PRIMARY KEY (scope_id, lane_id, epoch, author_device_id, lane_sequence),
  UNIQUE (scope_id, lane_id, relay_sequence),
  FOREIGN KEY (scope_id, lane_id, epoch, author_device_id)
    REFERENCES sync_native_receive_frontiers (
      scope_id, lane_id, epoch, author_device_id
    ) ON DELETE CASCADE
);

INSERT INTO sync_native_receive_receipts (
  scope_id, lane_id, epoch, author_device_id, lane_sequence, body_identity,
  relay_sequence, applied_at_unix_ms, opaque_update_sequence
)
SELECT
  old.scope_id,
  old.lane_id,
  COALESCE((
    SELECT authority.accepted_epoch
    FROM sync_stream_authority authority
    WHERE authority.scope_id = old.scope_id AND authority.stream_id = old.lane_id
  ), 1),
  old.author_device_id,
  old.lane_sequence,
  old.body_identity,
  old.relay_sequence,
  old.applied_at_unix_ms,
  old.opaque_update_sequence
FROM sync_native_receive_receipts_global_epoch old;

DROP TABLE sync_native_receive_receipts_global_epoch;

CREATE UNIQUE INDEX sync_native_receive_receipts_opaque_update_idx
  ON sync_native_receive_receipts (scope_id, lane_id, opaque_update_sequence)
  WHERE opaque_update_sequence IS NOT NULL;

ALTER TABLE sync_stream_head_vector RENAME TO sync_stream_head_vector_global_epoch;

CREATE TABLE sync_stream_head_vector (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  highest_seen_sequence INTEGER NOT NULL CHECK (highest_seen_sequence > 0),
  contiguous_frontier_sequence INTEGER NOT NULL CHECK (contiguous_frontier_sequence >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, epoch, device_id)
);

INSERT INTO sync_stream_head_vector (
  scope_id, stream_id, epoch, device_id, highest_seen_sequence,
  contiguous_frontier_sequence, updated_at_unix_ms
)
SELECT
  old.scope_id,
  old.stream_id,
  COALESCE((
    SELECT authority.accepted_epoch
    FROM sync_stream_authority authority
    WHERE authority.scope_id = old.scope_id AND authority.stream_id = old.stream_id
  ), 1),
  old.device_id,
  old.highest_seen_sequence,
  old.contiguous_frontier_sequence,
  old.updated_at_unix_ms
FROM sync_stream_head_vector_global_epoch old;

DROP TABLE sync_stream_head_vector_global_epoch;

ALTER TABLE sync_stream_head_observation RENAME TO sync_stream_head_observation_global_epoch;

CREATE TABLE sync_stream_head_observation (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  source_device_id TEXT NOT NULL CHECK (length(trim(source_device_id)) > 0),
  observed_device_id TEXT NOT NULL CHECK (length(trim(observed_device_id)) > 0),
  highest_seen_sequence INTEGER NOT NULL CHECK (highest_seen_sequence > 0),
  contiguous_frontier_sequence INTEGER NOT NULL CHECK (contiguous_frontier_sequence >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, epoch, source_device_id, observed_device_id)
);

INSERT INTO sync_stream_head_observation (
  scope_id, stream_id, epoch, source_device_id, observed_device_id,
  highest_seen_sequence, contiguous_frontier_sequence, updated_at_unix_ms
)
SELECT
  old.scope_id,
  old.stream_id,
  COALESCE((
    SELECT authority.accepted_epoch
    FROM sync_stream_authority authority
    WHERE authority.scope_id = old.scope_id AND authority.stream_id = old.stream_id
  ), 1),
  old.source_device_id,
  old.observed_device_id,
  old.highest_seen_sequence,
  old.contiguous_frontier_sequence,
  old.updated_at_unix_ms
FROM sync_stream_head_observation_global_epoch old;

DROP TABLE sync_stream_head_observation_global_epoch;

CREATE INDEX idx_sync_stream_head_observation_scope_stream
  ON sync_stream_head_observation(scope_id, stream_id, epoch);
CREATE INDEX idx_sync_stream_head_vector_scope_stream
  ON sync_stream_head_vector(scope_id, stream_id, epoch);

DROP INDEX sync_outbox_authored_lane_sequence_unique_idx;
CREATE UNIQUE INDEX sync_outbox_authored_lane_sequence_unique_idx
  ON sync_outbox (
    scope_id, stream_id, epoch, protection_profile, author_device_id, lane_sequence
  )
  WHERE author_device_id IS NOT NULL;

DROP INDEX sync_outbox_published_lane_pacing_idx;
CREATE INDEX sync_outbox_published_lane_pacing_idx
  ON sync_outbox (
    scope_id, stream_id, epoch, protection_profile, author_device_id, lane_sequence
  )
  WHERE status = 'published';
