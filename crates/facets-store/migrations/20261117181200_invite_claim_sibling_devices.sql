-- The invited person's other devices, added in the same admission commit as the claimed device
-- (RFC 9420 §12.4.3.1): one key package per device, each with its own Space device label.
CREATE TABLE invite_claim_sibling_devices (
  invite_id TEXT NOT NULL REFERENCES invite_authority (invite_id) ON DELETE CASCADE,
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  device_binding_id TEXT NOT NULL CHECK (length(trim(device_binding_id)) > 0),
  signing_public_key BLOB NOT NULL CHECK (length(signing_public_key) > 0),
  key_package_bytes BLOB NOT NULL CHECK (length(key_package_bytes) > 0),
  PRIMARY KEY (invite_id, device_id)
) STRICT;
