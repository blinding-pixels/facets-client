CREATE TABLE opaque_update_mutation_ledger_v2 (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  update_sha256_hex TEXT NOT NULL CHECK (
    length(update_sha256_hex) = 64
    AND update_sha256_hex = lower(update_sha256_hex)
  ),
  sequence INTEGER CHECK (sequence IS NULL OR sequence > 0),
  checkpoint_id TEXT CHECK (checkpoint_id IS NULL OR length(trim(checkpoint_id)) > 0),
  committed_at_unix_ms INTEGER NOT NULL CHECK (committed_at_unix_ms > 0),
  CHECK ((sequence IS NULL) = (checkpoint_id IS NULL)),
  PRIMARY KEY (scope_id, stream_id, client_mutation_id),
  FOREIGN KEY (scope_id, stream_id, sequence)
    REFERENCES opaque_updates (scope_id, stream_id, sequence)
);

INSERT INTO opaque_update_mutation_ledger_v2
  (scope_id, stream_id, client_mutation_id, update_sha256_hex, sequence, checkpoint_id,
   committed_at_unix_ms)
SELECT scope_id, stream_id, client_mutation_id, update_sha256_hex, sequence, checkpoint_id,
       committed_at_unix_ms
FROM opaque_update_mutation_ledger;

DROP TABLE opaque_update_mutation_ledger;
ALTER TABLE opaque_update_mutation_ledger_v2 RENAME TO opaque_update_mutation_ledger;

CREATE INDEX opaque_update_mutation_ledger_stream_idx
  ON opaque_update_mutation_ledger (scope_id, stream_id, sequence);
