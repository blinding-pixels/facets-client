ALTER TABLE sync_native_receive_receipts
  ADD COLUMN settlement_kind TEXT NOT NULL DEFAULT 'applied'
    CHECK (settlement_kind IN ('applied', 'refused'));
