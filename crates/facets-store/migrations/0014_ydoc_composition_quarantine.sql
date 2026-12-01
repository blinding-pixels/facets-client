-- Two individually decodable updates can still fail to compose: the second names a
-- parent item the first never created. A quarantined row is excluded from
-- reconstruction, from replay to a reader, and from every baseline, so one such
-- pair cannot make the local rebuild fail forever.
ALTER TABLE opaque_updates ADD COLUMN ydoc_composition_quarantine_reason TEXT;
ALTER TABLE opaque_updates ADD COLUMN ydoc_composition_failed_attempt_head INTEGER;
CREATE INDEX opaque_updates_ydoc_composition_quarantine_idx
ON opaque_updates (scope_id, stream_id, sequence)
WHERE ydoc_composition_quarantine_reason IS NOT NULL;
CREATE INDEX opaque_updates_ydoc_composition_attempt_idx
ON opaque_updates (scope_id, stream_id, ydoc_composition_failed_attempt_head)
WHERE ydoc_composition_failed_attempt_head IS NOT NULL;
