CREATE TABLE space_document_join_installs (
  scope_id TEXT NOT NULL PRIMARY KEY CHECK (length(trim(scope_id)) > 0),
  admission_epoch INTEGER NOT NULL CHECK (admission_epoch > 0),
  recorded_at_unix_ms INTEGER NOT NULL CHECK (recorded_at_unix_ms > 0),
  next_attempt_unix_ms INTEGER NOT NULL CHECK (next_attempt_unix_ms > 0),
  missing_requested_at_unix_ms INTEGER CHECK (
    missing_requested_at_unix_ms IS NULL OR missing_requested_at_unix_ms > 0
  )
);

CREATE TABLE space_document_join_arrivals (
  scope_id TEXT NOT NULL REFERENCES space_document_join_installs(scope_id) ON DELETE CASCADE,
  document_id TEXT NOT NULL CHECK (length(trim(document_id)) > 0),
  installed_at_unix_ms INTEGER CHECK (installed_at_unix_ms IS NULL OR installed_at_unix_ms > 0),
  PRIMARY KEY (scope_id, document_id)
);

CREATE TABLE space_document_join_bundle_parts (
  scope_id TEXT NOT NULL REFERENCES space_document_join_installs(scope_id) ON DELETE CASCADE,
  relay_part_sha256 BLOB NOT NULL CHECK (length(relay_part_sha256) = 32),
  disposition TEXT NOT NULL CHECK (
    disposition IN ('staged', 'refused', 'redundant', 'installed')
  ),
  bundle_id BLOB CHECK (bundle_id IS NULL OR length(bundle_id) = 32),
  part_index INTEGER CHECK (part_index IS NULL OR part_index > 0),
  part_count INTEGER CHECK (part_count IS NULL OR part_count > 0),
  encoded_part BLOB,
  recorded_at_unix_ms INTEGER NOT NULL CHECK (recorded_at_unix_ms > 0),
  PRIMARY KEY (scope_id, relay_part_sha256),
  CHECK (
    (disposition = 'staged' AND encoded_part IS NOT NULL AND bundle_id IS NOT NULL
      AND part_index IS NOT NULL AND part_count IS NOT NULL AND part_index <= part_count)
    OR (disposition != 'staged' AND encoded_part IS NULL)
  )
);

CREATE INDEX space_document_join_bundle_parts_bundle_idx
  ON space_document_join_bundle_parts(scope_id, bundle_id, part_index);
