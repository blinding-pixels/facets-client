-- Retain frame coordinates when fresh rejoin removes prior epoch keys.
ALTER TABLE sync_outbox ADD COLUMN document_part_group_digest BLOB;
ALTER TABLE sync_outbox ADD COLUMN document_part_index INTEGER;
ALTER TABLE sync_outbox ADD COLUMN document_part_count INTEGER;
