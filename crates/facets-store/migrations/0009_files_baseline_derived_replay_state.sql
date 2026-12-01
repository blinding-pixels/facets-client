ALTER TABLE file_tree_snapshots ADD COLUMN replay_state_bytes BLOB
    CHECK (replay_state_bytes IS NULL OR length(replay_state_bytes) > 0);
ALTER TABLE file_tree_snapshots ADD COLUMN replay_state_sha256 BLOB
    CHECK ((replay_state_bytes IS NULL AND replay_state_sha256 IS NULL)
        OR (replay_state_bytes IS NOT NULL AND length(replay_state_sha256) = 32));
