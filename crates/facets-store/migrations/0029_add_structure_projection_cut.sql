ALTER TABLE sync_stream_authority
ADD COLUMN structure_projection_applied_through_sequence INTEGER
CHECK (
  structure_projection_applied_through_sequence IS NULL
  OR structure_projection_applied_through_sequence > 0
);
