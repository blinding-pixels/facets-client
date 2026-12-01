ALTER TABLE sync_step_retries ADD COLUMN owed_mark INTEGER NOT NULL DEFAULT 0 CHECK (owed_mark >= 0);
