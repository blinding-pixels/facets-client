ALTER TABLE local_surface_bindings
  ADD COLUMN provenance TEXT NOT NULL DEFAULT 'received'
  CHECK (provenance IN ('authored-here', 'received'));
