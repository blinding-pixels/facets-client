DROP TRIGGER document_plaintext_search_rows_fts_insert;
DROP TRIGGER document_plaintext_search_rows_fts_delete;
DROP TRIGGER document_plaintext_search_rows_fts_update;
DROP TABLE document_plaintext_search_rows_fts;

DELETE FROM document_plaintext_search_rows;
ALTER TABLE document_plaintext_search_rows DROP COLUMN body;

CREATE VIRTUAL TABLE document_plaintext_search_rows_fts USING fts5(
  title,
  content='document_plaintext_search_rows',
  tokenize='unicode61'
);

CREATE TABLE document_plaintext_search_parts (
  id INTEGER PRIMARY KEY,
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  search_row_id TEXT NOT NULL CHECK (length(trim(search_row_id)) > 0),
  part_digest TEXT NOT NULL CHECK (length(part_digest) = 64),
  part_order INTEGER NOT NULL CHECK (part_order >= 0),
  body TEXT NOT NULL
);

CREATE INDEX document_plaintext_search_parts_by_document
  ON document_plaintext_search_parts (workspace_id, search_row_id, part_order);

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
  DELETE FROM document_plaintext_search_parts
  WHERE workspace_id = old.workspace_id AND search_row_id = old.search_row_id;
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
