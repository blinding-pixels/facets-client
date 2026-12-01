ALTER TABLE document_plaintext_search_parts
  ADD COLUMN body_bytes INTEGER NOT NULL DEFAULT 0 CHECK (body_bytes >= 0);

UPDATE document_plaintext_search_parts
SET body_bytes = length(CAST(body AS BLOB));
