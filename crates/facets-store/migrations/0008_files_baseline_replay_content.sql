ALTER TABLE file_tree_snapshots ADD COLUMN baseline_content_bytes BLOB
    CHECK (baseline_content_bytes IS NULL OR length(baseline_content_bytes) BETWEEN 1 AND 67108864);
