ALTER TABLE sync_mls_processed_commit_evidence ADD COLUMN removal_frozen_native_relay_sequence INTEGER CHECK (removal_frozen_native_relay_sequence IS NULL OR (removal_frozen_native_relay_sequence >= 0 AND applied = 1));

ALTER TABLE sync_mls_processed_commit_evidence ADD COLUMN removal_frozen_document_relay_sequence INTEGER CHECK ((removal_frozen_document_relay_sequence IS NULL) = (removal_frozen_native_relay_sequence IS NULL) AND (removal_frozen_document_relay_sequence IS NULL OR removal_frozen_document_relay_sequence >= 0));
