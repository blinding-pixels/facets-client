ALTER TABLE local_openmls_key_package_state
  ADD COLUMN published_at_unix_ms INTEGER;

ALTER TABLE local_openmls_key_package_state
  ADD COLUMN relay_consumed_at_unix_ms INTEGER;

CREATE INDEX idx_local_openmls_key_package_state_pool_unconsumed
  ON local_openmls_key_package_state(account_subject, device_id, published_at_unix_ms)
  WHERE published_at_unix_ms IS NOT NULL AND relay_consumed_at_unix_ms IS NULL;
