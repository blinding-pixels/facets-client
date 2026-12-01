DROP INDEX idx_file_manifest_rows_workspace_scope;

ALTER TABLE file_manifest_rows DROP COLUMN workspace_id;

CREATE INDEX idx_file_manifest_rows_space_scope
  ON file_manifest_rows (space_id, source_project_id);
