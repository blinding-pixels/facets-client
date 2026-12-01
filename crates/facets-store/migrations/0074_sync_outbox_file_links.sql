CREATE TABLE sync_outbox_file_links (
  outbox_id INTEGER NOT NULL REFERENCES sync_outbox(id) ON DELETE CASCADE,
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  link TEXT NOT NULL CHECK (link IN ('creates', 'needs-create-published')),
  PRIMARY KEY (outbox_id, file_id, link)
);

CREATE INDEX sync_outbox_file_links_by_file
  ON sync_outbox_file_links (file_id, link);
