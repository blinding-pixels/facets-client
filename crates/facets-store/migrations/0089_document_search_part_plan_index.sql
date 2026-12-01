DROP INDEX document_plaintext_search_parts_by_document;

CREATE INDEX document_plaintext_search_parts_by_document
  ON document_plaintext_search_parts
    (workspace_id, search_row_id, part_order, part_digest, body_bytes);
