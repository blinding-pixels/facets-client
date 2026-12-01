ALTER TABLE sync_document_receive_receipts ADD COLUMN is_update_part INTEGER NOT NULL DEFAULT 0 CHECK (is_update_part IN (0, 1));
