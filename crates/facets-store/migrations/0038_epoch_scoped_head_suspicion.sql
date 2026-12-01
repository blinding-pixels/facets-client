ALTER TABLE sync_stream_head_attestation_suspicion
  RENAME TO sync_stream_head_attestation_suspicion_global_epoch;

CREATE TABLE sync_stream_head_attestation_suspicion (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  source_device_id TEXT NOT NULL CHECK (length(trim(source_device_id)) > 0),
  reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, epoch, source_device_id)
);

INSERT INTO sync_stream_head_attestation_suspicion (
  scope_id, stream_id, epoch, source_device_id, reason, created_at_unix_ms
)
SELECT
  old.scope_id,
  old.stream_id,
  COALESCE((
    SELECT authority.accepted_epoch
    FROM sync_stream_authority authority
    WHERE authority.scope_id = old.scope_id AND authority.stream_id = old.stream_id
  ), 1),
  old.source_device_id,
  old.reason,
  old.created_at_unix_ms
FROM sync_stream_head_attestation_suspicion_global_epoch old;

DROP TABLE sync_stream_head_attestation_suspicion_global_epoch;
