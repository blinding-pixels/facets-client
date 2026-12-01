ALTER TABLE local_surface_bindings
  ADD COLUMN pending_removal_structure_sequence INTEGER
  CHECK (pending_removal_structure_sequence IS NULL OR pending_removal_structure_sequence > 0);
