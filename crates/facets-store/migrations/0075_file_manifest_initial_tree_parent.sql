ALTER TABLE file_manifest_rows ADD COLUMN initial_tree_parent_node_id TEXT CHECK (
  initial_tree_parent_node_id IS NULL OR length(trim(initial_tree_parent_node_id)) > 0
);
