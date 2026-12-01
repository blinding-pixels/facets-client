DROP TRIGGER document_plaintext_search_rows_fts_insert;
DROP TRIGGER document_plaintext_search_rows_fts_delete;
DROP TRIGGER document_plaintext_search_rows_fts_update;
DROP TRIGGER document_plaintext_search_parts_fts_insert;
DROP TRIGGER document_plaintext_search_parts_fts_delete;
DROP TRIGGER document_plaintext_search_parts_fts_update;
DROP TABLE document_plaintext_search_rows_fts;
DROP TABLE document_plaintext_search_parts_fts;
DROP TABLE document_plaintext_search_parts;
DROP TABLE document_plaintext_search_rows;

CREATE TABLE document_plaintext_search_rows (
  search_row_id TEXT NOT NULL PRIMARY KEY CHECK (length(trim(search_row_id)) > 0),
  document_id TEXT NOT NULL CHECK (length(trim(document_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT NOT NULL CHECK (length(trim(source_project_id)) > 0),
  title TEXT NOT NULL,
  updated_at TEXT,
  document_version TEXT,
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  generation TEXT NOT NULL CHECK (length(trim(generation)) > 0),
  content_role TEXT NOT NULL CHECK (length(trim(content_role)) > 0),
  extraction_policy TEXT NOT NULL CHECK (length(trim(extraction_policy)) > 0)
);

CREATE INDEX document_plaintext_rows_document_idx
  ON document_plaintext_search_rows (space_id, document_id);

CREATE INDEX document_plaintext_rows_scope_idx
  ON document_plaintext_search_rows (space_id, source_project_id);

CREATE VIRTUAL TABLE document_plaintext_search_rows_fts USING fts5(
  title,
  content='document_plaintext_search_rows',
  tokenize='unicode61'
);

CREATE TABLE document_plaintext_search_parts (
  id INTEGER PRIMARY KEY,
  search_row_id TEXT NOT NULL CHECK (length(trim(search_row_id)) > 0),
  part_digest TEXT NOT NULL CHECK (length(part_digest) = 64),
  part_order INTEGER NOT NULL CHECK (part_order >= 0),
  body TEXT NOT NULL,
  body_bytes INTEGER NOT NULL DEFAULT 0 CHECK (body_bytes >= 0)
);

CREATE INDEX document_plaintext_search_parts_by_document
  ON document_plaintext_search_parts (search_row_id, part_order, part_digest, body_bytes);

CREATE VIRTUAL TABLE document_plaintext_search_parts_fts USING fts5(
  body,
  content='document_plaintext_search_parts',
  content_rowid='id',
  tokenize='unicode61'
);

CREATE TRIGGER document_plaintext_search_rows_fts_insert AFTER INSERT ON document_plaintext_search_rows BEGIN
  INSERT INTO document_plaintext_search_rows_fts(rowid, title) VALUES (new.rowid, new.title);
END;

CREATE TRIGGER document_plaintext_search_rows_fts_delete AFTER DELETE ON document_plaintext_search_rows BEGIN
  INSERT INTO document_plaintext_search_rows_fts(document_plaintext_search_rows_fts, rowid, title) VALUES ('delete', old.rowid, old.title);
  DELETE FROM document_plaintext_search_parts WHERE search_row_id = old.search_row_id;
END;

CREATE TRIGGER document_plaintext_search_rows_fts_update AFTER UPDATE OF title ON document_plaintext_search_rows BEGIN
  INSERT INTO document_plaintext_search_rows_fts(document_plaintext_search_rows_fts, rowid, title) VALUES ('delete', old.rowid, old.title);
  INSERT INTO document_plaintext_search_rows_fts(rowid, title) VALUES (new.rowid, new.title);
END;

CREATE TRIGGER document_plaintext_search_parts_fts_insert AFTER INSERT ON document_plaintext_search_parts BEGIN
  INSERT INTO document_plaintext_search_parts_fts(rowid, body) VALUES (new.id, new.body);
END;

CREATE TRIGGER document_plaintext_search_parts_fts_delete AFTER DELETE ON document_plaintext_search_parts BEGIN
  INSERT INTO document_plaintext_search_parts_fts(document_plaintext_search_parts_fts, rowid, body) VALUES ('delete', old.id, old.body);
END;

CREATE TRIGGER document_plaintext_search_parts_fts_update AFTER UPDATE OF body ON document_plaintext_search_parts BEGIN
  INSERT INTO document_plaintext_search_parts_fts(document_plaintext_search_parts_fts, rowid, body) VALUES ('delete', old.id, old.body);
  INSERT INTO document_plaintext_search_parts_fts(rowid, body) VALUES (new.id, new.body);
END;

DROP TRIGGER file_search_rows_fts_insert;
DROP TRIGGER file_search_rows_fts_delete;
DROP TRIGGER file_search_rows_fts_update;
DROP INDEX idx_file_search_rows_file;
DROP INDEX idx_file_search_rows_scope_file;
DROP INDEX idx_file_search_rows_workspace_scope;

ALTER TABLE file_search_rows RENAME TO file_search_rows_with_workspace;

CREATE TABLE file_search_rows (
  search_row_id TEXT NOT NULL PRIMARY KEY CHECK (length(trim(search_row_id)) > 0),
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT,
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  updated_at TEXT,
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  generation TEXT NOT NULL CHECK (length(trim(generation)) > 0)
);

INSERT OR IGNORE INTO file_search_rows (
  search_row_id, file_id, scope_id, space_id, source_project_id, title, body, updated_at,
  projection_version, generation
)
SELECT
  search_row_id, file_id, scope_id, space_id, source_project_id, title, body, updated_at,
  projection_version, generation
FROM file_search_rows_with_workspace
ORDER BY workspace_id = space_id DESC, rowid ASC;

DROP TABLE file_search_rows_with_workspace;

CREATE INDEX idx_file_search_rows_file
  ON file_search_rows (space_id, file_id);

CREATE INDEX idx_file_search_rows_scope_file
  ON file_search_rows (scope_id, file_id);

CREATE INDEX idx_file_search_rows_space_scope
  ON file_search_rows (space_id, source_project_id);

CREATE TRIGGER file_search_rows_fts_insert AFTER INSERT ON file_search_rows BEGIN
  INSERT INTO file_search_rows_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;

CREATE TRIGGER file_search_rows_fts_delete AFTER DELETE ON file_search_rows BEGIN
  INSERT INTO file_search_rows_fts(file_search_rows_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
END;

CREATE TRIGGER file_search_rows_fts_update AFTER UPDATE OF title, body ON file_search_rows BEGIN
  INSERT INTO file_search_rows_fts(file_search_rows_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
  INSERT INTO file_search_rows_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;

INSERT INTO file_search_rows_fts(file_search_rows_fts) VALUES ('rebuild');

DROP TRIGGER search_metadata_rows_fts_insert;
DROP TRIGGER search_metadata_rows_fts_delete;
DROP TRIGGER search_metadata_rows_fts_update;
DROP INDEX idx_search_metadata_rows_workspace_scope;

ALTER TABLE search_metadata_rows RENAME TO search_metadata_rows_with_workspace;

CREATE TABLE search_metadata_rows (
  search_id TEXT NOT NULL PRIMARY KEY CHECK (length(trim(search_id)) > 0),
  entity_kind TEXT NOT NULL CHECK (length(trim(entity_kind)) > 0),
  entity_id TEXT NOT NULL CHECK (length(trim(entity_id)) > 0),
  space_id TEXT,
  source_project_id TEXT,
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  updated_at TEXT,
  grant_epoch INTEGER NOT NULL CHECK (grant_epoch > 0),
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  read_model_generation TEXT NOT NULL CHECK (length(trim(read_model_generation)) > 0)
);

INSERT OR IGNORE INTO search_metadata_rows (
  search_id, entity_kind, entity_id, space_id, source_project_id, title, body, updated_at,
  grant_epoch, projection_version, read_model_generation
)
SELECT
  search_id, entity_kind, entity_id, space_id, source_project_id, title, body, updated_at,
  grant_epoch, projection_version, read_model_generation
FROM search_metadata_rows_with_workspace
ORDER BY workspace_id = 'workspace-home-demo' DESC, rowid ASC;

DROP TABLE search_metadata_rows_with_workspace;

CREATE INDEX idx_search_metadata_rows_kind_scope
  ON search_metadata_rows (entity_kind, space_id, source_project_id);

CREATE TRIGGER search_metadata_rows_fts_insert AFTER INSERT ON search_metadata_rows BEGIN
  INSERT INTO search_metadata_rows_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;

CREATE TRIGGER search_metadata_rows_fts_delete AFTER DELETE ON search_metadata_rows BEGIN
  INSERT INTO search_metadata_rows_fts(search_metadata_rows_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
END;

CREATE TRIGGER search_metadata_rows_fts_update AFTER UPDATE OF title, body ON search_metadata_rows BEGIN
  INSERT INTO search_metadata_rows_fts(search_metadata_rows_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
  INSERT INTO search_metadata_rows_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;

INSERT INTO search_metadata_rows_fts(search_metadata_rows_fts) VALUES ('rebuild');
