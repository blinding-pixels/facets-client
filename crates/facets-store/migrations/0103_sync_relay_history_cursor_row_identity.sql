ALTER TABLE sync_relay_history ADD COLUMN accepted_cursor_row_identity TEXT
CHECK (
  accepted_cursor_row_identity IS NULL
  OR length(trim(accepted_cursor_row_identity)) > 0
);
