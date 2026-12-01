CREATE TABLE file_tree_projection_revisions (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  operations_revision INTEGER NOT NULL CHECK (operations_revision > 0),
  projected_revision INTEGER NOT NULL DEFAULT 0
    CHECK (projected_revision >= 0 AND projected_revision <= operations_revision),
  PRIMARY KEY (space_id, stream_id)
);

INSERT INTO file_tree_projection_revisions (space_id, stream_id, operations_revision)
SELECT space_id, stream_id, 1 FROM file_tree_operations GROUP BY space_id, stream_id;

CREATE TRIGGER file_tree_operations_revision_after_insert
AFTER INSERT ON file_tree_operations
BEGIN
  INSERT INTO file_tree_projection_revisions (space_id, stream_id, operations_revision)
  VALUES (NEW.space_id, NEW.stream_id, 1)
  ON CONFLICT (space_id, stream_id)
  DO UPDATE SET operations_revision = operations_revision + 1;
END;

CREATE TRIGGER file_tree_operations_revision_after_update
AFTER UPDATE ON file_tree_operations
BEGIN
  UPDATE file_tree_projection_revisions
  SET operations_revision = operations_revision + 1
  WHERE space_id = NEW.space_id AND stream_id = NEW.stream_id;
END;

CREATE TRIGGER file_tree_operations_revision_after_delete
AFTER DELETE ON file_tree_operations
BEGIN
  UPDATE file_tree_projection_revisions
  SET operations_revision = operations_revision + 1
  WHERE space_id = OLD.space_id AND stream_id = OLD.stream_id;
END;
