CREATE TABLE host_project_structure_v2 (
  project_id TEXT PRIMARY KEY,
  space_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  is_pinned INTEGER NOT NULL CHECK (is_pinned IN (0, 1)),
  is_accessible INTEGER NOT NULL CHECK (is_accessible IN (0, 1)),
  visible_order INTEGER NOT NULL CHECK (visible_order >= 0),
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  FOREIGN KEY (space_id) REFERENCES host_space_structure(space_id) ON DELETE CASCADE
);

INSERT INTO host_project_structure_v2
  (project_id, space_id, display_name, is_pinned, is_accessible, visible_order,
   created_at_unix_ms, updated_at_unix_ms)
SELECT project_id, space_id, display_name, is_pinned, is_accessible, visible_order,
       created_at_unix_ms, updated_at_unix_ms
FROM host_project_structure
WHERE is_visible = 1;

DROP TABLE host_project_structure;
ALTER TABLE host_project_structure_v2 RENAME TO host_project_structure;

CREATE INDEX idx_host_project_structure_space_order
  ON host_project_structure(space_id, visible_order, project_id);
