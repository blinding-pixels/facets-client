CREATE TABLE quick_thoughts (
  thought_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(thought_id)) > 0),
  text TEXT NOT NULL,
  created_at TEXT NOT NULL CHECK (length(trim(created_at)) > 0),
  dismissed_at TEXT CHECK (dismissed_at IS NULL OR length(trim(dismissed_at)) > 0),
  CHECK ((dismissed_at IS NULL) = (length(trim(text)) > 0))
) STRICT;

DELETE FROM read_items WHERE item_kind = 'thought';
