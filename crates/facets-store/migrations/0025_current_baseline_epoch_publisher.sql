ALTER TABLE sync_stream_authority ADD COLUMN document_baseline_epoch_author_epoch INTEGER
CHECK (
  document_baseline_epoch_author_epoch IS NULL
  OR document_baseline_epoch_author_epoch > 0
);

ALTER TABLE sync_stream_authority ADD COLUMN document_baseline_epoch_author_participant_id TEXT
CHECK (
  document_baseline_epoch_author_participant_id IS NULL
  OR length(document_baseline_epoch_author_participant_id) > 0
);

ALTER TABLE sync_stream_authority ADD COLUMN document_baseline_epoch_author_device_id TEXT
CHECK (
  document_baseline_epoch_author_device_id IS NULL
  OR length(document_baseline_epoch_author_device_id) > 0
);

ALTER TABLE sync_stream_authority ADD COLUMN document_baseline_epoch_author_source TEXT
CHECK (
  (
    document_baseline_epoch_author_source IS NULL
    AND document_baseline_epoch_author_epoch IS NULL
    AND document_baseline_epoch_author_participant_id IS NULL
    AND document_baseline_epoch_author_device_id IS NULL
  )
  OR (
    document_baseline_epoch_author_source IN (
      'removal',
      'role-change',
      'device-admission',
      'recovery',
      'rekey'
    )
    AND document_baseline_epoch_author_epoch IS NOT NULL
    AND document_baseline_epoch_author_participant_id IS NOT NULL
    AND document_baseline_epoch_author_device_id IS NOT NULL
  )
);
