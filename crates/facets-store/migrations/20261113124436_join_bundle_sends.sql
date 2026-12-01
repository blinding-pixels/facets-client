CREATE TABLE join_bundle_sends (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  target_epoch INTEGER NOT NULL CHECK (target_epoch >= 0),
  recipient TEXT CHECK (recipient IS NULL OR length(recipient) > 0),
  send_state TEXT NOT NULL CHECK (send_state IN ('pending', 'held', 'in-flight', 'done', 'ended')),
  attempt_count INTEGER NOT NULL CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  claimed_at_unix_ms INTEGER CHECK (claimed_at_unix_ms IS NULL OR claimed_at_unix_ms > 0),
  verified_at_unix_ms INTEGER CHECK (verified_at_unix_ms IS NULL OR verified_at_unix_ms > 0),
  refused_over_byte_cap INTEGER NOT NULL CHECK (refused_over_byte_cap IN (0, 1)),
  PRIMARY KEY (space_id, target_epoch),
  CHECK (send_state = 'pending' OR next_retry_unix_ms IS NULL),
  CHECK ((send_state = 'in-flight') = (claimed_at_unix_ms IS NOT NULL)),
  CHECK ((send_state = 'done') = (verified_at_unix_ms IS NOT NULL))
);
