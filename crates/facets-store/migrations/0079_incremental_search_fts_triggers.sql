CREATE TRIGGER document_plaintext_search_rows_fts_insert AFTER INSERT ON document_plaintext_search_rows BEGIN
  INSERT INTO document_plaintext_search_rows_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;

CREATE TRIGGER document_plaintext_search_rows_fts_delete AFTER DELETE ON document_plaintext_search_rows BEGIN
  INSERT INTO document_plaintext_search_rows_fts(document_plaintext_search_rows_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
END;

CREATE TRIGGER document_plaintext_search_rows_fts_update AFTER UPDATE OF title, body ON document_plaintext_search_rows BEGIN
  INSERT INTO document_plaintext_search_rows_fts(document_plaintext_search_rows_fts, rowid, title, body) VALUES ('delete', old.rowid, old.title, old.body);
  INSERT INTO document_plaintext_search_rows_fts(rowid, title, body) VALUES (new.rowid, new.title, new.body);
END;

INSERT INTO document_plaintext_search_rows_fts(document_plaintext_search_rows_fts) VALUES ('rebuild');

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
