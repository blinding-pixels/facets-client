ALTER TABLE file_tree_snapshot_publications
  RENAME TO file_tree_snapshot_publications_nonempty_frontier_v1;

CREATE TABLE file_tree_snapshot_publications (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  frontier_actor_id TEXT NOT NULL CHECK (length(trim(frontier_actor_id)) > 0),
  frontier_counter INTEGER NOT NULL CHECK (frontier_counter >= 0),
  active_device_set_hash TEXT NOT NULL CHECK (length(trim(active_device_set_hash)) > 0),
  publisher_device_id TEXT NOT NULL CHECK (length(trim(publisher_device_id)) > 0),
  publisher_authority_generation INTEGER NOT NULL CHECK (publisher_authority_generation > 0),
  snapshot_payload_hash BLOB NOT NULL CHECK (length(snapshot_payload_hash) > 0),
  commitment_hash BLOB NOT NULL CHECK (length(commitment_hash) > 0),
  snapshot_bytes BLOB NOT NULL CHECK (length(snapshot_bytes) > 0),
  commitment_bytes BLOB NOT NULL CHECK (length(commitment_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (
    space_id,
    stream_id,
    frontier_actor_id,
    frontier_counter,
    active_device_set_hash
  )
);

INSERT INTO file_tree_snapshot_publications (
  space_id,
  stream_id,
  frontier_actor_id,
  frontier_counter,
  active_device_set_hash,
  publisher_device_id,
  publisher_authority_generation,
  snapshot_payload_hash,
  commitment_hash,
  snapshot_bytes,
  commitment_bytes,
  created_at_unix_ms
)
SELECT
  space_id,
  stream_id,
  frontier_actor_id,
  frontier_counter,
  active_device_set_hash,
  publisher_device_id,
  publisher_authority_generation,
  snapshot_payload_hash,
  commitment_hash,
  snapshot_bytes,
  commitment_bytes,
  created_at_unix_ms
FROM file_tree_snapshot_publications_nonempty_frontier_v1;

DROP TABLE file_tree_snapshot_publications_nonempty_frontier_v1;

CREATE INDEX idx_file_tree_snapshot_publications_stream_frontier
  ON file_tree_snapshot_publications(space_id, stream_id, frontier_counter, frontier_actor_id);

ALTER TABLE file_tree_snapshots
  RENAME TO file_tree_snapshots_nonempty_frontier_v1;

CREATE TABLE file_tree_snapshots (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  snapshot_id TEXT NOT NULL CHECK (length(trim(snapshot_id)) > 0),
  snapshot_sequence INTEGER NOT NULL CHECK (snapshot_sequence > 0),
  compacted_through_sequence INTEGER NOT NULL CHECK (compacted_through_sequence >= 0),
  max_compacted_actor_id TEXT NOT NULL CHECK (length(trim(max_compacted_actor_id)) > 0),
  max_compacted_counter INTEGER NOT NULL CHECK (max_compacted_counter >= 0),
  active_device_set_hash TEXT NOT NULL CHECK (length(trim(active_device_set_hash)) > 0),
  snapshot_bytes BLOB NOT NULL CHECK (length(snapshot_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (space_id, stream_id, snapshot_id),
  UNIQUE (space_id, stream_id, snapshot_sequence)
);

INSERT INTO file_tree_snapshots (
  space_id,
  stream_id,
  snapshot_id,
  snapshot_sequence,
  compacted_through_sequence,
  max_compacted_actor_id,
  max_compacted_counter,
  active_device_set_hash,
  snapshot_bytes,
  created_at_unix_ms
)
SELECT
  space_id,
  stream_id,
  snapshot_id,
  snapshot_sequence,
  compacted_through_sequence,
  max_compacted_actor_id,
  max_compacted_counter,
  active_device_set_hash,
  snapshot_bytes,
  created_at_unix_ms
FROM file_tree_snapshots_nonempty_frontier_v1;

DROP TABLE file_tree_snapshots_nonempty_frontier_v1;

CREATE INDEX idx_file_tree_snapshots_latest
  ON file_tree_snapshots(space_id, stream_id, snapshot_sequence DESC);
