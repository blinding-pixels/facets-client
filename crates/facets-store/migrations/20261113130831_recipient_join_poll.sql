CREATE TABLE recipient_join_poll (
  poll_id INTEGER PRIMARY KEY CHECK (poll_id = 1),
  last_attempt_unix_ms INTEGER CHECK (last_attempt_unix_ms IS NULL OR last_attempt_unix_ms > 0),
  next_attempt_unix_ms INTEGER CHECK (next_attempt_unix_ms IS NULL OR next_attempt_unix_ms > 0)
) STRICT;
