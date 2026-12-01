DELETE FROM sync_outbox_file_links
WHERE outbox_id IN (
  SELECT id FROM sync_outbox
  WHERE protection_profile = 'space-document-epoch'
    AND logical_document_id IS NOT NULL
    AND (
      logical_document_id = stream_id
      OR substr(logical_document_id, 1, length('space-document-baseline:v2:'))
         = 'space-document-baseline:v2:'
    )
);

DELETE FROM sync_outbox
WHERE protection_profile = 'space-document-epoch'
  AND logical_document_id IS NOT NULL
  AND (
    logical_document_id = stream_id
    OR substr(logical_document_id, 1, length('space-document-baseline:v2:'))
       = 'space-document-baseline:v2:'
  );

DELETE FROM sync_document_pending_parts
WHERE substr(logical_document_id, 1, length('space-document-baseline:v2:'))
      = 'space-document-baseline:v2:';

DELETE FROM sync_document_route_receipts
WHERE settlement_kind = 'baseline-part';

ALTER TABLE sync_document_pending_parts DROP COLUMN staged_baseline_frame;

ALTER TABLE space_document_join_installs DROP COLUMN missing_requested_at_unix_ms;

DROP TABLE space_admission_snapshot_status;
