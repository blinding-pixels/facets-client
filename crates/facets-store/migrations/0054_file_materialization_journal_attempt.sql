ALTER TABLE file_materialization_journal ADD COLUMN attempt_id TEXT NOT NULL DEFAULT '';

UPDATE file_materialization_journal
SET attempt_id = 'pre-attempt:' || file_id
WHERE attempt_id = '';
