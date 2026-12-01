ALTER TABLE sync_mls_processed_commit_evidence
ADD COLUMN applied INTEGER NOT NULL DEFAULT 1 CHECK (
    applied IN (0, 1)
    AND (applied = 1 OR authenticated_closure_marker IS NOT NULL)
);
