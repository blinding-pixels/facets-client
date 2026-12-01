CREATE TABLE add_draft (
  singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
  kind TEXT NOT NULL CHECK (kind IN ('task', 'event', 'reminder', 'thought')),
  sentence TEXT NOT NULL CHECK (sentence <> '')
) STRICT;
