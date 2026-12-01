ALTER TABLE space_authority ADD COLUMN closure_owner_account_id TEXT;
ALTER TABLE space_authority ADD COLUMN closure_commit_identity TEXT CHECK (closure_commit_identity IS NULL OR length(closure_commit_identity) = 64);
ALTER TABLE space_authority ADD COLUMN closure_evidence BLOB;
ALTER TABLE space_authority ADD COLUMN closure_notice_bytes BLOB;
ALTER TABLE space_authority ADD COLUMN closure_notice_retry_unix_ms INTEGER;
ALTER TABLE space_authority ADD COLUMN closure_notice_acknowledged INTEGER NOT NULL DEFAULT 0 CHECK (closure_notice_acknowledged IN (0, 1));
ALTER TABLE space_authority ADD COLUMN closure_notice_attempt_count INTEGER NOT NULL DEFAULT 0;
