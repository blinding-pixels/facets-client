-- Envelope identities can change across admission while the logical update does not.
ALTER TABLE sync_document_receive_receipts ADD COLUMN part_group_digest BLOB;
CREATE INDEX sync_document_completed_part_group_idx
ON sync_document_receive_receipts (scope_id, logical_document_id, author_device_id, part_group_digest)
WHERE applied = 1 AND part_group_digest IS NOT NULL;
