CREATE TABLE facets_schema_migrations (
version INTEGER PRIMARY KEY CHECK (version > 0),
name TEXT NOT NULL UNIQUE CHECK (length(trim(name)) > 0),
sha256 TEXT NOT NULL CHECK (
length(sha256) = 64
AND sha256 NOT GLOB '*[^0-9a-f]*'
)
);

CREATE TABLE vault_bootstrap_profile (
  singleton_id INTEGER PRIMARY KEY CHECK (singleton_id = 1),
  schema_version INTEGER NOT NULL,
  main_store_locator TEXT NOT NULL,
  lifecycle TEXT NOT NULL,
  committed_generation INTEGER NOT NULL,
  pending_generation INTEGER,
  main_store_applied_generation INTEGER,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE vault_bootstrap_manifests (
  generation INTEGER PRIMARY KEY,
  status TEXT NOT NULL,
  lifecycle TEXT NOT NULL,
  vault_id TEXT NOT NULL,
  account_subject TEXT NOT NULL,
  device_binding_id TEXT NOT NULL,
  lineage_id TEXT NOT NULL,
  revoked INTEGER NOT NULL,
  created_at_unix_ms INTEGER NOT NULL,
  committed_at_unix_ms INTEGER
);

CREATE TABLE vault_root_wraps (
  manifest_generation INTEGER NOT NULL
    REFERENCES vault_bootstrap_manifests(generation) ON DELETE CASCADE,
  wrap_id TEXT NOT NULL,
  vault_id TEXT NOT NULL,
  provider_kind TEXT NOT NULL,
  portability_class TEXT NOT NULL,
  root_generation INTEGER NOT NULL,
  wrapped_root_ciphertext BLOB NOT NULL,
  recovery_root_binding_mac BLOB,
  public_metadata_json TEXT NOT NULL,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  PRIMARY KEY (manifest_generation, wrap_id)
);

CREATE INDEX idx_bootstrap_wraps_manifest_generation
  ON vault_root_wraps(manifest_generation);
