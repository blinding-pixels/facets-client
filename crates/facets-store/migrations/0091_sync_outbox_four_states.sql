CREATE TABLE sync_outbox_file_links_carry AS
SELECT outbox_id, file_id, link FROM sync_outbox_file_links;

DELETE FROM sync_outbox
WHERE status = 'failed'
  AND last_error_class IN ('sync-epoch-superseded', 'space-closed');

CREATE TABLE sync_outbox_four_states (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  envelope_kind TEXT NOT NULL CHECK (envelope_kind IN ('snapshot', 'update', 'control')),
  protection_profile TEXT NOT NULL CHECK (
    protection_profile IN ('openmls-private-message', 'space-document-epoch')
  ),
  protected_body BLOB CHECK (protected_body IS NULL OR length(protected_body) > 0),
  document_nonce BLOB CHECK (document_nonce IS NULL OR length(document_nonce) = 12),
  relay_signed_header_json TEXT CHECK (
    relay_signed_header_json IS NULL OR length(trim(relay_signed_header_json)) > 0
  ),
  author_device_id TEXT CHECK (
    author_device_id IS NULL OR length(trim(author_device_id)) > 0
  ),
  native_logical_stream_id TEXT CHECK (
    native_logical_stream_id IS NULL OR length(trim(native_logical_stream_id)) > 0
  ),
  native_logical_kind TEXT CHECK (
    native_logical_kind IS NULL OR native_logical_kind IN ('snapshot', 'update', 'control')
  ),
  logical_document_id TEXT CHECK (
    logical_document_id IS NULL OR length(trim(logical_document_id)) > 0
  ),
  local_update_sequence INTEGER CHECK (
    local_update_sequence IS NULL OR local_update_sequence > 0
  ),
  pending_payload BLOB CHECK (pending_payload IS NULL OR length(pending_payload) > 0),
  status TEXT NOT NULL CHECK (status IN ('waiting', 'in-flight', 'sent', 'acknowledged')),
  wait_cause TEXT CHECK (
    wait_cause IS NULL OR wait_cause IN (
      'ready', 'relay-unreachable', 'account-not-ready', 'coordinate-conflict',
      'sealed-for-old-epoch', 'space-frozen-for-membership', 'relay-refused', 'too-large',
      'window-full', 'awaiting-epoch-install', 'authority-catching-up',
      'authority-unavailable', 'sealing-failed', 'relay-history-broken', 'author-removed',
      'author-lost-publish'
    )
  ),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  published_at_unix_ms INTEGER CHECK (published_at_unix_ms IS NULL OR published_at_unix_ms > 0),
  published_relay_sequence INTEGER CHECK (
    published_relay_sequence IS NULL OR (
      published_relay_sequence > 0
      AND status = 'acknowledged'
    )
  ),
  claim_owner_id TEXT CHECK (
    claim_owner_id IS NULL OR (
      length(trim(claim_owner_id)) > 0
      AND length(CAST(claim_owner_id AS BLOB)) <= 128
      AND claim_owner_id NOT GLOB '*[^A-Za-z0-9._:-]*'
    )
  ),
  document_part_group_digest BLOB,
  document_part_index INTEGER,
  document_part_count INTEGER,
  local_update_sequence_through INTEGER CHECK (
    local_update_sequence_through IS NULL
    OR local_update_sequence_through > local_update_sequence
  ),
  CHECK (
    (
      protection_profile = 'openmls-private-message'
      AND protected_body IS NOT NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NOT NULL
      AND author_device_id IS NOT NULL
      AND native_logical_stream_id IS NOT NULL
      AND native_logical_kind IS NOT NULL
      AND logical_document_id IS NULL
      AND pending_payload IS NULL
    )
    OR (
      protection_profile = 'space-document-epoch'
      AND protected_body IS NOT NULL
      AND length(protected_body) >= 16
      AND document_nonce IS NOT NULL
      AND relay_signed_header_json IS NOT NULL
      AND author_device_id IS NOT NULL
      AND native_logical_stream_id IS NULL
      AND native_logical_kind IS NULL
      AND logical_document_id IS NOT NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NULL
      AND envelope_kind IN ('snapshot', 'update')
    )
    OR (
      protection_profile = 'openmls-private-message'
      AND status != 'acknowledged'
      AND protected_body IS NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NULL
      AND native_logical_stream_id IS NOT NULL
      AND native_logical_kind IS NOT NULL
      AND logical_document_id IS NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NOT NULL
    )
    OR (
      protection_profile = 'space-document-epoch'
      AND status != 'acknowledged'
      AND protected_body IS NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NULL
      AND author_device_id IS NOT NULL
      AND native_logical_stream_id IS NULL
      AND native_logical_kind IS NULL
      AND logical_document_id IS NOT NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NOT NULL
      AND envelope_kind IN ('snapshot', 'update')
    )
    OR (
      protection_profile = 'openmls-private-message'
      AND document_nonce IS NULL
      AND native_logical_stream_id IS NULL
      AND native_logical_kind IS NULL
      AND logical_document_id IS NULL
      AND envelope_kind IN ('control', 'snapshot', 'update')
      AND (
        (
          protected_body IS NOT NULL
          AND relay_signed_header_json IS NOT NULL
          AND author_device_id IS NOT NULL
          AND pending_payload IS NULL
        )
        OR (
          status != 'acknowledged'
          AND protected_body IS NULL
          AND relay_signed_header_json IS NULL
          AND author_device_id IS NULL
          AND local_update_sequence IS NOT NULL
          AND pending_payload IS NOT NULL
        )
      )
    )
  ),
  CHECK (status != 'acknowledged' OR published_relay_sequence IS NOT NULL),
  CHECK (status != 'sent' OR (protected_body IS NOT NULL AND pending_payload IS NULL)),
  CHECK (status != 'waiting' OR wait_cause IS NOT NULL),
  CHECK (status IN ('waiting', 'sent') OR wait_cause IS NULL),
  CHECK (envelope_kind != 'control' OR local_update_sequence IS NULL)
);

INSERT INTO sync_outbox_four_states (
  id, scope_id, stream_id, epoch, lane_sequence, envelope_kind, protection_profile,
  protected_body, document_nonce, relay_signed_header_json, author_device_id,
  native_logical_stream_id, native_logical_kind, logical_document_id, local_update_sequence,
  pending_payload, status, wait_cause, attempt_count, next_retry_unix_ms, created_at_unix_ms,
  updated_at_unix_ms, published_at_unix_ms, published_relay_sequence, claim_owner_id,
  document_part_group_digest, document_part_index, document_part_count,
  local_update_sequence_through
)
SELECT
  id, scope_id, stream_id, epoch, lane_sequence, envelope_kind, protection_profile,
  protected_body, document_nonce, relay_signed_header_json, author_device_id,
  native_logical_stream_id, native_logical_kind, logical_document_id, local_update_sequence,
  pending_payload,
  CASE status
    WHEN 'publishing' THEN 'in-flight'
    WHEN 'sent' THEN 'sent'
    WHEN 'published' THEN 'acknowledged'
    ELSE 'waiting'
  END,
  CASE
    WHEN status IN ('publishing', 'published') THEN NULL
    WHEN status = 'failed' AND last_error_class = 'membership-revoked' THEN 'author-removed'
    WHEN status = 'failed' THEN 'author-lost-publish'
    WHEN last_error_class IS NULL THEN CASE WHEN status = 'sent' THEN NULL ELSE 'ready' END
    WHEN last_error_class IN ('sync-epoch-superseded', 'sync-openmls-group-state-advanced')
      THEN 'sealed-for-old-epoch'
    WHEN last_error_class = 'relay-conflict' THEN 'coordinate-conflict'
    WHEN last_error_class IN ('admission-frozen', 'epoch-reservation-head-moved')
      THEN 'space-frozen-for-membership'
    WHEN last_error_class IN (
      'cloud-session-expired', 'device-relink-required', 'account-verification-required',
      'relay-entitlement-denied', 'seat-overage', 'storage-overage', 'subscription-lapsed',
      'entitlement-expired', 'entitlement-unavailable', 'entitlement-pending',
      'member-limit-exceeded', 'relay-limit-rejected', 'account-reconciliation-required',
      'membership-proof-required', 'sync-link-expired'
    ) THEN 'account-not-ready'
    WHEN last_error_class = 'sync-payload-too-large' THEN 'too-large'
    WHEN last_error_class = 'sync-lane-window-exhausted' THEN 'window-full'
    WHEN last_error_class = 'sync-outbox-epoch-ahead-of-grant' THEN 'awaiting-epoch-install'
    WHEN last_error_class IN ('sync-participant-not-granted', 'sync-device-not-granted')
      THEN 'authority-unavailable'
    WHEN last_error_class IN (
      'sync-openmls-message-invalid', 'sync-openmls-expected-epoch-missing'
    ) THEN 'sealing-failed'
    WHEN last_error_class GLOB 'relay-*' THEN 'relay-unreachable'
    ELSE 'ready'
  END,
  attempt_count,
  CASE WHEN status = 'failed' THEN NULL ELSE next_retry_unix_ms END,
  created_at_unix_ms, updated_at_unix_ms, published_at_unix_ms, published_relay_sequence,
  CASE WHEN status = 'failed' THEN NULL ELSE claim_owner_id END,
  document_part_group_digest, document_part_index, document_part_count,
  local_update_sequence_through
FROM sync_outbox;

DROP TABLE sync_outbox;
ALTER TABLE sync_outbox_four_states RENAME TO sync_outbox;

INSERT INTO sync_outbox_file_links (outbox_id, file_id, link)
SELECT carry.outbox_id, carry.file_id, carry.link
FROM sync_outbox_file_links_carry AS carry
WHERE EXISTS (SELECT 1 FROM sync_outbox WHERE sync_outbox.id = carry.outbox_id);

DROP TABLE sync_outbox_file_links_carry;

CREATE UNIQUE INDEX sync_outbox_authored_lane_sequence_unique_idx
  ON sync_outbox (
    scope_id, stream_id, epoch, protection_profile, author_device_id, lane_sequence
  )
  WHERE author_device_id IS NOT NULL;

CREATE INDEX sync_outbox_claim_owner_idx
  ON sync_outbox (claim_owner_id, status, id);

CREATE INDEX sync_outbox_control_predecessor_idx
  ON sync_outbox (scope_id, envelope_kind, status, id);

CREATE UNIQUE INDEX sync_outbox_local_update_unique_idx
  ON sync_outbox (
    scope_id, COALESCE(native_logical_stream_id, stream_id),
    COALESCE(logical_document_id, ''), local_update_sequence, lane_sequence
  )
  WHERE local_update_sequence IS NOT NULL;

CREATE INDEX sync_outbox_logical_document_idx
  ON sync_outbox (scope_id, logical_document_id, id)
  WHERE logical_document_id IS NOT NULL;

CREATE INDEX sync_outbox_acknowledged_lane_pacing_idx
  ON sync_outbox (
    scope_id, stream_id, epoch, protection_profile, author_device_id, lane_sequence
  )
  WHERE status = 'acknowledged';

CREATE INDEX sync_outbox_acknowledged_prune_idx
  ON sync_outbox (status, published_at_unix_ms, id);

CREATE INDEX sync_outbox_ready_idx
  ON sync_outbox (status, next_retry_unix_ms, id);

CREATE UNIQUE INDEX sync_outbox_relay_receipt_unique_idx
  ON sync_outbox (scope_id, stream_id, published_relay_sequence)
  WHERE published_relay_sequence IS NOT NULL;

CREATE INDEX sync_outbox_stream_idx
  ON sync_outbox (scope_id, stream_id, epoch, lane_sequence);

CREATE INDEX sync_outbox_wait_cause_idx
  ON sync_outbox (status, wait_cause, updated_at_unix_ms, id);

CREATE INDEX sync_outbox_unresolved_lane_idx
  ON sync_outbox (
    scope_id, stream_id, id, envelope_kind, status, wait_cause,
    logical_document_id, native_logical_stream_id, local_update_sequence
  )
  WHERE status <> 'acknowledged';

CREATE INDEX sync_outbox_unresolved_profile_idx
  ON sync_outbox (protection_profile, scope_id, id)
  WHERE status <> 'acknowledged';

CREATE INDEX sync_outbox_unreceipted_native_local_update_idx
  ON sync_outbox (
    scope_id, COALESCE(native_logical_stream_id, stream_id), local_update_sequence
  )
  WHERE local_update_sequence IS NOT NULL AND status <> 'acknowledged';

CREATE INDEX sync_outbox_unreceipted_document_local_update_idx
  ON sync_outbox (scope_id, logical_document_id, local_update_sequence)
  WHERE logical_document_id IS NOT NULL
    AND local_update_sequence IS NOT NULL
    AND status <> 'acknowledged';

CREATE TRIGGER sync_outbox_acknowledged_requires_authored_insert
BEFORE INSERT ON sync_outbox
WHEN NEW.status = 'acknowledged' AND (
  NEW.protected_body IS NULL
  OR NEW.relay_signed_header_json IS NULL
  OR NEW.author_device_id IS NULL
  OR NEW.pending_payload IS NOT NULL
)
BEGIN
  SELECT RAISE(ABORT, 'acknowledged sync_outbox rows require an exact authored protected body');
END;

CREATE TRIGGER sync_outbox_acknowledged_requires_authored_update
BEFORE UPDATE ON sync_outbox
WHEN NEW.status = 'acknowledged' AND (
  NEW.protected_body IS NULL
  OR NEW.relay_signed_header_json IS NULL
  OR NEW.author_device_id IS NULL
  OR NEW.pending_payload IS NOT NULL
)
BEGIN
  SELECT RAISE(ABORT, 'acknowledged sync_outbox rows require an exact authored protected body');
END;
