CREATE TABLE sync_removed_device_row_cutoffs (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  lane_kind TEXT NOT NULL CHECK (lane_kind IN ('native', 'document')),
  lane_generation TEXT NOT NULL CHECK (length(trim(lane_generation)) > 0),
  accepted_lane_sequence INTEGER NOT NULL CHECK (accepted_lane_sequence >= 0),
  removal_epoch INTEGER NOT NULL CHECK (removal_epoch > 0),
  recorded_at_unix_ms INTEGER NOT NULL CHECK (recorded_at_unix_ms > 0),
  PRIMARY KEY (scope_id, lane_id, author_device_id, lane_kind, lane_generation)
);
