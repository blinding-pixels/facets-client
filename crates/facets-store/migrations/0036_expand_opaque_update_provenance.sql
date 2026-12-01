CREATE TABLE opaque_update_provenance_v2 (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  sequence INTEGER NOT NULL CHECK (sequence > 0),
  origin_id TEXT NOT NULL CHECK (length(trim(origin_id)) > 0),
  PRIMARY KEY (scope_id, stream_id, sequence, origin_id),
  FOREIGN KEY (scope_id, stream_id, sequence)
    REFERENCES opaque_updates (scope_id, stream_id, sequence)
    ON DELETE CASCADE
);

INSERT INTO opaque_update_provenance_v2 (scope_id, stream_id, sequence, origin_id)
SELECT scope_id, stream_id, sequence, origin_id
FROM opaque_update_provenance;

INSERT OR IGNORE INTO opaque_update_provenance_v2
  (scope_id, stream_id, sequence, origin_id)
SELECT scope_id, stream_id, sequence, origin_id
FROM opaque_updates
WHERE origin_id IS NOT NULL;

DROP TABLE opaque_update_provenance;
ALTER TABLE opaque_update_provenance_v2 RENAME TO opaque_update_provenance;
