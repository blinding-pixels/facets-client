UPDATE opaque_update_mutation_ledger
SET sequence = NULL, checkpoint_id = NULL
WHERE (scope_id, stream_id, sequence) IN (
  SELECT outbox.scope_id, outbox.native_logical_stream_id, outbox.local_update_sequence
  FROM sync_outbox AS outbox
  JOIN opaque_updates AS updates
    ON updates.scope_id = outbox.scope_id
   AND updates.stream_id = outbox.native_logical_stream_id
   AND updates.sequence = outbox.local_update_sequence
  WHERE updates.origin_id = 'files-tree-operation'
    AND outbox.published_relay_sequence IS NULL
);

DELETE FROM opaque_update_provenance
WHERE (scope_id, stream_id, sequence) IN (
  SELECT outbox.scope_id, outbox.native_logical_stream_id, outbox.local_update_sequence
  FROM sync_outbox AS outbox
  JOIN opaque_updates AS updates
    ON updates.scope_id = outbox.scope_id
   AND updates.stream_id = outbox.native_logical_stream_id
   AND updates.sequence = outbox.local_update_sequence
  WHERE updates.origin_id = 'files-tree-operation'
    AND outbox.published_relay_sequence IS NULL
);

CREATE TEMP TABLE discarded_unsent_file_tree_outbox AS
SELECT outbox.id AS outbox_id, outbox.scope_id, outbox.native_logical_stream_id AS stream_id,
       outbox.local_update_sequence
FROM sync_outbox AS outbox
JOIN opaque_updates AS updates
  ON updates.scope_id = outbox.scope_id
 AND updates.stream_id = outbox.native_logical_stream_id
 AND updates.sequence = outbox.local_update_sequence
WHERE updates.origin_id = 'files-tree-operation'
  AND outbox.published_relay_sequence IS NULL;

DELETE FROM sync_outbox
WHERE id IN (SELECT outbox_id FROM discarded_unsent_file_tree_outbox);

DELETE FROM opaque_updates
WHERE (scope_id, stream_id, sequence) IN (
  SELECT scope_id, stream_id, local_update_sequence FROM discarded_unsent_file_tree_outbox
);

DROP TABLE discarded_unsent_file_tree_outbox;

UPDATE file_upload_jobs
SET state = 'failed_closed',
  next_retry_after_unix_ms = NULL,
  last_failure = 'files-tree-create-discarded',
  updated_at_unix_ms = MAX(
    updated_at_unix_ms + 1,
    CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER)
  )
WHERE state NOT IN ('completed', 'failed_closed');

DROP TABLE file_tree_compaction_watermarks;
DROP TABLE file_tree_snapshot_publications;
DROP TABLE file_tree_snapshots;
DELETE FROM file_tree_file_node_mappings;
DELETE FROM file_tree_nodes;
DROP TABLE file_tree_operations;

CREATE TABLE file_tree_operations (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  operation_id TEXT NOT NULL CHECK (length(trim(operation_id)) > 0),
  actor_id TEXT NOT NULL CHECK (length(trim(actor_id)) > 0),
  local_order INTEGER CHECK (local_order IS NULL OR local_order > 0),
  relay_sequence INTEGER CHECK (relay_sequence IS NULL OR relay_sequence > 0),
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  admission_status TEXT NOT NULL CHECK (admission_status IN ('local', 'received', 'migrated')),
  admitted_at_unix_ms INTEGER NOT NULL CHECK (admitted_at_unix_ms > 0),
  parent_node_id TEXT NOT NULL CHECK (length(trim(parent_node_id)) > 0),
  child_node_id TEXT NOT NULL CHECK (length(trim(child_node_id)) > 0),
  metadata_kind TEXT NOT NULL CHECK (metadata_kind IN ('space_root', 'folder', 'file', 'trash')),
  metadata_display_name TEXT NOT NULL CHECK (length(trim(metadata_display_name)) > 0),
  metadata_sibling_order_key TEXT NOT NULL CHECK (length(trim(metadata_sibling_order_key)) > 0),
  metadata_bytes BLOB NOT NULL,
  envelope_sequence INTEGER CHECK (envelope_sequence IS NULL OR envelope_sequence > 0),
  applied_at_unix_ms INTEGER NOT NULL CHECK (applied_at_unix_ms > 0),
  author_signature BLOB,
  PRIMARY KEY (space_id, stream_id, operation_id),
  CHECK (parent_node_id != child_node_id),
  CHECK ((admission_status = 'local') = (local_order IS NOT NULL)),
  CHECK (admission_status = 'local' OR relay_sequence IS NOT NULL)
);

CREATE UNIQUE INDEX file_tree_operations_relay_position
  ON file_tree_operations (space_id, stream_id, relay_sequence)
  WHERE relay_sequence IS NOT NULL;

CREATE UNIQUE INDEX file_tree_operations_local_order
  ON file_tree_operations (space_id, stream_id, local_order)
  WHERE local_order IS NOT NULL;

CREATE TABLE file_tree_snapshots (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  confirmed_state BLOB NOT NULL CHECK (length(confirmed_state) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (space_id, stream_id, relay_sequence)
);

ALTER TABLE sync_stream_authority
  ADD COLUMN join_relay_sequence INTEGER
    CHECK (join_relay_sequence IS NULL OR join_relay_sequence >= 0);
