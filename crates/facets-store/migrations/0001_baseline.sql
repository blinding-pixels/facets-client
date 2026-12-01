CREATE TABLE facets_schema_migrations (
version INTEGER PRIMARY KEY CHECK (version > 0),
name TEXT NOT NULL UNIQUE CHECK (length(trim(name)) > 0),
sha256 TEXT NOT NULL CHECK (
length(sha256) = 64
AND sha256 NOT GLOB '*[^0-9a-f]*'
)
);

CREATE TABLE authority_grant_provenance (
  provenance_id INTEGER PRIMARY KEY AUTOINCREMENT,
  source_kind TEXT NOT NULL,
  source_record_id TEXT NOT NULL,
  source_authority_event_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  minted_account_subject TEXT NOT NULL,
  minted_participant_id TEXT,
  minted_device_id TEXT,
  authorized_by_participant_id TEXT NOT NULL,
  authorized_by_device_id TEXT NOT NULL,
  accepted_epoch INTEGER NOT NULL,
  authority_frontier_id TEXT,
  device_sequence_frontier TEXT,
  created_at_unix_ms INTEGER NOT NULL, claim_authority_event_id TEXT, trust_pin_entry_id TEXT, trust_grade_at_approval TEXT, authority_generation_at_approval INTEGER CHECK (authority_generation_at_approval > 0),
  UNIQUE (source_kind, source_record_id),
  FOREIGN KEY (space_id) REFERENCES space_authority(space_id) ON DELETE CASCADE
);

CREATE TABLE background_cleanup_markers (
  marker_id TEXT NOT NULL CHECK (length(trim(marker_id)) > 0),
  marker_kind TEXT NOT NULL CHECK (
    marker_kind IN ('file-provider-session', 'notification-session', 'reminder-registration')
  ),
  workspace_id TEXT,
  resource_id TEXT NOT NULL CHECK (length(trim(resource_id)) > 0),
  cleanup_reason TEXT NOT NULL CHECK (length(trim(cleanup_reason)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (marker_id)
);

CREATE TABLE background_notification_journal (
  notification_id TEXT NOT NULL CHECK (length(trim(notification_id)) > 0),
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  reminder_id TEXT,
  space_id TEXT,
  route_path TEXT,
  notification_state TEXT NOT NULL CHECK (
    notification_state IN ('pending', 'delivered', 'dismissed', 'clicked', 'cancelled')
  ),
  delivered_at TEXT,
  dismissed_at TEXT,
  clicked_at TEXT,
  cancelled_at TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0), source_project_id TEXT,
  CHECK (
    (notification_state != 'pending' OR (
      delivered_at IS NULL AND
      dismissed_at IS NULL AND
      clicked_at IS NULL AND
      cancelled_at IS NULL
    )) AND
    (notification_state != 'delivered' OR (
      delivered_at IS NOT NULL AND
      dismissed_at IS NULL AND
      clicked_at IS NULL AND
      cancelled_at IS NULL
    )) AND
    (notification_state != 'dismissed' OR (
      dismissed_at IS NOT NULL AND
      clicked_at IS NULL AND
      cancelled_at IS NULL
    )) AND
    (notification_state != 'clicked' OR (
      clicked_at IS NOT NULL AND
      dismissed_at IS NULL AND
      cancelled_at IS NULL
    )) AND
    (notification_state != 'cancelled' OR (
      cancelled_at IS NOT NULL AND
      dismissed_at IS NULL AND
      clicked_at IS NULL
    ))
  ),
  PRIMARY KEY (notification_id)
);

CREATE TABLE background_reminder_intents (
  intent_id TEXT NOT NULL CHECK (length(trim(intent_id)) > 0),
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  reminder_id TEXT NOT NULL CHECK (length(trim(reminder_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT,
  title TEXT NOT NULL CHECK (length(trim(title)) > 0),
  body TEXT NOT NULL CHECK (length(trim(body)) > 0),
  remind_at TEXT NOT NULL CHECK (length(trim(remind_at)) > 0),
  schedule_generation TEXT NOT NULL CHECK (length(trim(schedule_generation)) > 0),
  intent_generation TEXT NOT NULL CHECK (length(trim(intent_generation)) > 0),
  grant_epoch INTEGER NOT NULL CHECK (grant_epoch > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (intent_id)
);

CREATE TABLE background_reminder_schedule_registrations (
  registration_id TEXT NOT NULL CHECK (length(trim(registration_id)) > 0),
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  reminder_id TEXT NOT NULL CHECK (length(trim(reminder_id)) > 0),
  notification_id TEXT NOT NULL CHECK (length(trim(notification_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT,
  route_path TEXT NOT NULL CHECK (length(trim(route_path)) > 0),
  remind_at TEXT NOT NULL CHECK (length(trim(remind_at)) > 0),
  schedule_generation TEXT NOT NULL CHECK (length(trim(schedule_generation)) > 0),
  grant_epoch INTEGER NOT NULL CHECK (grant_epoch > 0),
  read_model_generation TEXT NOT NULL CHECK (length(trim(read_model_generation)) > 0),
  registration_state TEXT NOT NULL CHECK (
    registration_state IN ('scheduled', 'delivered', 'dismissed', 'clicked', 'cancelled')
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (registration_id)
);

CREATE TABLE clerk_key_history_entries (
  entry_id TEXT PRIMARY KEY CHECK (length(trim(entry_id)) > 0),
  issuer_url TEXT NOT NULL CHECK (length(trim(issuer_url)) > 0),
  jwks_snapshot_bytes BLOB NOT NULL CHECK (length(jwks_snapshot_bytes) > 0),
  jwks_snapshot_sha256 TEXT NOT NULL CHECK (
    length(jwks_snapshot_sha256) = 64
    AND jwks_snapshot_sha256 = lower(jwks_snapshot_sha256)
    AND jwks_snapshot_sha256 NOT GLOB '*[^0-9a-f]*'
  ),
  captured_at_unix_ms INTEGER NOT NULL CHECK (captured_at_unix_ms > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0)
);

CREATE TABLE deleted_surface_streams (
    scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
    stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
    binding_key TEXT NOT NULL CHECK (length(trim(binding_key)) > 0),
    display_id TEXT NOT NULL CHECK (length(trim(display_id)) > 0),
    deleted_at_unix_ms INTEGER NOT NULL CHECK (deleted_at_unix_ms > 0),
    PRIMARY KEY (scope_id, stream_id)
);

CREATE TABLE delivered_invite_relay_material (
  invite_id TEXT PRIMARY KEY NOT NULL,
  recipient_claim_handle TEXT NOT NULL,
  space_display_name TEXT NOT NULL CHECK (length(trim(space_display_name)) > 0),
  inviter_display_name TEXT CHECK (inviter_display_name IS NULL OR length(trim(inviter_display_name)) > 0),
  package_sha256 TEXT NOT NULL,
  package_bytes BLOB NOT NULL,
  uploaded_at_unix_ms INTEGER NOT NULL,
  consumed_at_unix_ms INTEGER,
  materialized_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  FOREIGN KEY (invite_id) REFERENCES invite_authority(invite_id) ON DELETE CASCADE
);

CREATE TABLE device_admission_approval (
  approval_id TEXT PRIMARY KEY,
  request_id TEXT NOT NULL UNIQUE,
  space_id TEXT NOT NULL,
  approved_account_subject TEXT NOT NULL,
  new_device_id TEXT NOT NULL,
  new_device_binding_id TEXT NOT NULL,
  new_device_signing_public_key BLOB NOT NULL
    CHECK (length(new_device_signing_public_key) > 0),
  approved_device_sequence_frontier TEXT,
  approver_participant_id TEXT NOT NULL,
  approver_device_id TEXT NOT NULL,
  approver_device_binding_id TEXT NOT NULL,
  accepted_epoch INTEGER NOT NULL,
  authority_event_id TEXT NOT NULL UNIQUE,
  canonical_payload_hash TEXT NOT NULL,
  actor_participant_id TEXT,
  actor_device_id TEXT,
  actor_device_binding_id TEXT,
  actor_account_subject TEXT,
  delegation_authority_event_id TEXT,
  admission_state TEXT NOT NULL,
  approved_at_unix_ms INTEGER,
  expires_at_unix_ms INTEGER NOT NULL,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  FOREIGN KEY (request_id) REFERENCES device_admission_request(request_id) ON DELETE CASCADE,
  FOREIGN KEY (space_id) REFERENCES space_authority(space_id) ON DELETE CASCADE
);

CREATE TABLE device_admission_request (
  request_id TEXT PRIMARY KEY,
  space_id TEXT NOT NULL,
  requesting_account_subject TEXT NOT NULL,
  new_device_id TEXT NOT NULL,
  new_device_binding_id TEXT NOT NULL,
  new_device_signing_public_key BLOB NOT NULL
    CHECK (length(new_device_signing_public_key) > 0),
  key_package_bytes BLOB NOT NULL
    CHECK (length(key_package_bytes) > 0),
  last_known_device_sequence_frontier TEXT,
  accepted_epoch INTEGER NOT NULL,
  authority_event_id TEXT NOT NULL UNIQUE,
  canonical_payload_hash TEXT NOT NULL,
  admission_state TEXT NOT NULL,
  expires_at_unix_ms INTEGER NOT NULL,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  FOREIGN KEY (space_id) REFERENCES space_authority(space_id) ON DELETE CASCADE
);

CREATE TABLE direct_clerk_jwk_trust (
  key_history_entry_id TEXT NOT NULL
    REFERENCES clerk_key_history_entries(entry_id) ON DELETE CASCADE,
  issuer_url TEXT NOT NULL CHECK (length(trim(issuer_url)) > 0),
  jwks_snapshot_sha256 TEXT NOT NULL CHECK (
    length(jwks_snapshot_sha256) = 64
    AND jwks_snapshot_sha256 = lower(jwks_snapshot_sha256)
    AND jwks_snapshot_sha256 NOT GLOB '*[^0-9a-f]*'
  ),
  kid TEXT NOT NULL CHECK (length(trim(kid)) > 0),
  directly_fetched_jwk_json BLOB NOT NULL CHECK (length(directly_fetched_jwk_json) > 0),
  trusted_at_unix_ms INTEGER NOT NULL CHECK (trusted_at_unix_ms > 0),
  PRIMARY KEY (key_history_entry_id, kid)
);

CREATE TABLE document_plaintext_search_rows (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  search_row_id TEXT NOT NULL CHECK (length(trim(search_row_id)) > 0),
  document_id TEXT NOT NULL CHECK (length(trim(document_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT NOT NULL CHECK (length(trim(source_project_id)) > 0),
  title TEXT NOT NULL,
  body TEXT NOT NULL,
  updated_at TEXT,
  document_version TEXT,
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  generation TEXT NOT NULL CHECK (length(trim(generation)) > 0),
  content_role TEXT NOT NULL CHECK (length(trim(content_role)) > 0),
  extraction_policy TEXT NOT NULL CHECK (length(trim(extraction_policy)) > 0),
  PRIMARY KEY (workspace_id, search_row_id)
);

CREATE VIRTUAL TABLE document_plaintext_search_rows_fts USING fts5(
  title,
  body,
  content='document_plaintext_search_rows',
  tokenize='unicode61'
);

CREATE TABLE file_access_sessions (
  session_id TEXT PRIMARY KEY,
  file_id TEXT NOT NULL,
  revision_id TEXT NOT NULL,
  scope_id TEXT NOT NULL,
  session_kind TEXT NOT NULL CHECK (
    session_kind IN ('materialization', 'preview_grant', 'file_provider')
  ),
  session_state TEXT NOT NULL CHECK (
    session_state IN ('active', 'cleanup_pending', 'closed')
  ),
  relative_artifact_path TEXT NOT NULL,
  closure_reason TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0)
);

CREATE TABLE file_authority_state (
  file_id TEXT PRIMARY KEY,
  revision_id TEXT NOT NULL,
  vault_id TEXT NOT NULL,
  account_subject TEXT NOT NULL,
  device_binding_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  accepted_epoch INTEGER NOT NULL CHECK (accepted_epoch > 0),
  authority_state TEXT NOT NULL CHECK (
    authority_state IN (
      'active',
      'cleanup_pending',
      'unlock_required',
      'workspace_grant_revoked',
      'member_revoked',
      'device_revoked',
      'provider_unavailable',
      'restore_pending_revalidation'
    )
  ),
  cleanup_reason TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0)
);

CREATE TABLE file_encryption_frames (
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  revision_id TEXT NOT NULL CHECK (length(trim(revision_id)) > 0),
  frame_index INTEGER NOT NULL CHECK (frame_index >= 0),
  ciphertext_bytes BLOB NOT NULL CHECK (length(ciphertext_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0),
  PRIMARY KEY (file_id, revision_id, frame_index)
);

CREATE TABLE file_folder_nodes (
  folder_id TEXT PRIMARY KEY CHECK (length(trim(folder_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  parent_folder_id TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  FOREIGN KEY (parent_folder_id) REFERENCES file_folder_nodes(folder_id) ON DELETE RESTRICT
);

CREATE TABLE file_key_wrap_records (
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  revision_id TEXT NOT NULL CHECK (length(trim(revision_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  wrap_epoch INTEGER NOT NULL CHECK (wrap_epoch > 0),
  wrap_generation INTEGER NOT NULL CHECK (wrap_generation > 0),
  authority_frontier_id TEXT NOT NULL CHECK (length(trim(authority_frontier_id)) > 0),
  wrap_algorithm TEXT NOT NULL CHECK (wrap_algorithm = 'aes-256-gcm'),
  key_algorithm TEXT NOT NULL CHECK (key_algorithm = 'aes-256-gcm'),
  nonce_bytes BLOB NOT NULL CHECK (length(nonce_bytes) = 12),
  wrapped_key_bytes BLOB NOT NULL CHECK (length(wrapped_key_bytes) = 48),
  key_commitment_sha256 TEXT NOT NULL CHECK (length(trim(key_commitment_sha256)) = 64),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0),
  PRIMARY KEY (file_id, revision_id)
);

CREATE TABLE file_manifest_rows (
  file_id TEXT PRIMARY KEY,
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT,
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  revision_id TEXT NOT NULL CHECK (length(trim(revision_id)) > 0),
  display_name TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
  declared_media_type TEXT,
  extension_hint TEXT,
  plaintext_size_bytes INTEGER NOT NULL CHECK (plaintext_size_bytes > 0),
  encryption_frame_count INTEGER NOT NULL CHECK (encryption_frame_count > 0),
  manifest_generation INTEGER NOT NULL CHECK (manifest_generation > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0)
, origin_project_id TEXT, parent_folder_id TEXT NOT NULL DEFAULT '__missing_file_root_folder__', delete_authority_account_id TEXT NOT NULL DEFAULT '__missing_delete_authority__');

CREATE TABLE "file_manifest_tombstones" (
  file_id TEXT PRIMARY KEY CHECK (length(trim(file_id)) > 0),
  tombstone_id TEXT NOT NULL UNIQUE CHECK (length(trim(tombstone_id)) > 0),
  revision_id TEXT NOT NULL CHECK (length(trim(revision_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  encrypted_size_bytes INTEGER NOT NULL CHECK (encrypted_size_bytes > 0),
  plaintext_size_bytes INTEGER NOT NULL CHECK (plaintext_size_bytes > 0),
  manifest_generation INTEGER NOT NULL CHECK (manifest_generation > 0),
  reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
  retry_count INTEGER NOT NULL DEFAULT 0 CHECK (retry_count >= 0),
  next_retry_after_unix_ms INTEGER CHECK (
    next_retry_after_unix_ms IS NULL OR next_retry_after_unix_ms > 0
  ),
  last_failure TEXT,
  state TEXT NOT NULL CHECK (
    state IN ('delete_pending', 'gc_ready', 'delete_completed', 'delete_failed')
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0)
);

CREATE TABLE "file_materialization_journal" (
  file_id TEXT PRIMARY KEY,
  revision_id TEXT NOT NULL,
  scope_id TEXT NOT NULL,
  operation_kind TEXT NOT NULL CHECK (operation_kind IN ('ingest', 'download')),
  stage TEXT NOT NULL CHECK (stage IN ('staging', 'framing_or_encrypting', 'uploading', 'requested', 'lease_acquired', 'fetching_ciphertext', 'verifying', 'materializing', 'materialized', 'evicting', 'failed')),
  staged_relative_path TEXT,
  materialized_relative_path TEXT,
  plaintext_size_bytes INTEGER CHECK (plaintext_size_bytes IS NULL OR plaintext_size_bytes > 0),
  failure_reason TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0),
  CHECK (
    (operation_kind = 'ingest' AND stage IN ('staging', 'framing_or_encrypting', 'uploading', 'failed'))
    OR
    (operation_kind = 'download' AND stage IN ('requested', 'lease_acquired', 'fetching_ciphertext', 'verifying', 'materializing', 'materialized', 'evicting', 'failed'))
  )
);

CREATE TABLE file_materialization_metadata (
  file_id TEXT PRIMARY KEY,
  revision_id TEXT NOT NULL,
  scope_id TEXT NOT NULL,
  declared_media_type TEXT,
  extension_hint TEXT,
  materialization_state TEXT NOT NULL CHECK (materialization_state IN ('not_materialized', 'materialized', 'eviction_pending', 'revoked')),
  plaintext_size_bytes INTEGER CHECK (plaintext_size_bytes IS NULL OR plaintext_size_bytes > 0),
  materialization_digest_sha256 TEXT,
  materialized_relative_path TEXT,
  materialization_generation INTEGER NOT NULL CHECK (materialization_generation > 0),
  stale_after_unix_ms INTEGER CHECK (stale_after_unix_ms IS NULL OR stale_after_unix_ms >= 0),
  revoked_at_unix_ms INTEGER CHECK (revoked_at_unix_ms IS NULL OR revoked_at_unix_ms >= 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0),
  CHECK (
    (materialization_state = 'not_materialized' AND materialized_relative_path IS NULL)
    OR
    (materialization_state IN ('materialized', 'eviction_pending', 'revoked') AND materialized_relative_path IS NOT NULL)
  ),
  CHECK (
    (materialized_relative_path IS NULL AND materialization_digest_sha256 IS NULL)
    OR
    (materialized_relative_path IS NOT NULL AND materialization_digest_sha256 IS NOT NULL)
  )
);

CREATE TABLE file_project_associations (
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  project_id TEXT NOT NULL CHECK (length(trim(project_id)) > 0),
  associated_by TEXT NOT NULL CHECK (length(trim(associated_by)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (file_id, project_id),
  FOREIGN KEY (file_id) REFERENCES file_manifest_rows(file_id) ON DELETE CASCADE
);

CREATE TABLE file_restore_state (
  file_id TEXT PRIMARY KEY,
  revision_id TEXT NOT NULL,
  restore_reference TEXT NOT NULL,
  restore_state TEXT NOT NULL CHECK (
    restore_state IN ('restore_hold', 'pending_revalidation')
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0)
, vault_id TEXT, account_subject TEXT, device_binding_id TEXT, space_id TEXT, scope_id TEXT, stream_id TEXT, accepted_epoch INTEGER CHECK (accepted_epoch IS NULL OR accepted_epoch > 0));

CREATE TABLE file_search_rows (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  search_row_id TEXT NOT NULL CHECK (length(trim(search_row_id)) > 0),
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT,
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  updated_at TEXT,
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  generation TEXT NOT NULL CHECK (length(trim(generation)) > 0),
  PRIMARY KEY (workspace_id, search_row_id)
);

CREATE VIRTUAL TABLE file_search_rows_fts USING fts5(
  title,
  body,
  content='file_search_rows',
  tokenize='unicode61'
);

CREATE TABLE file_tree_compaction_watermarks (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  acknowledged_sequence INTEGER NOT NULL CHECK (acknowledged_sequence >= 0),
  highest_received_actor_id TEXT NOT NULL CHECK (length(trim(highest_received_actor_id)) > 0),
  highest_received_counter INTEGER NOT NULL CHECK (highest_received_counter >= 0),
  received_prefix_contiguous INTEGER NOT NULL CHECK (received_prefix_contiguous IN (0, 1)),
  local_emission_seal_actor_id TEXT NOT NULL CHECK (length(trim(local_emission_seal_actor_id)) > 0),
  local_emission_seal_counter INTEGER NOT NULL CHECK (local_emission_seal_counter >= 0),
  acknowledged_epoch INTEGER NOT NULL CHECK (acknowledged_epoch > 0),
  membership_state TEXT NOT NULL CHECK (membership_state IN ('active', 'removed')),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (space_id, stream_id, device_id)
);

CREATE TABLE file_tree_file_node_mappings (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  node_id TEXT NOT NULL CHECK (length(trim(node_id)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (space_id, file_id),
  UNIQUE (space_id, node_id)
);

CREATE TABLE file_tree_local_cursors (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  local_applied_sequence INTEGER NOT NULL CHECK (local_applied_sequence >= 0),
  local_snapshot_sequence INTEGER NOT NULL CHECK (local_snapshot_sequence >= 0),
  max_compacted_actor_id TEXT NOT NULL CHECK (length(trim(max_compacted_actor_id)) > 0),
  max_compacted_counter INTEGER NOT NULL CHECK (max_compacted_counter > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (space_id, stream_id)
);

CREATE TABLE file_tree_nodes (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  node_id TEXT NOT NULL CHECK (length(trim(node_id)) > 0),
  parent_node_id TEXT,
  node_kind TEXT NOT NULL CHECK (node_kind IN ('space_root', 'folder', 'file', 'trash')),
  file_id TEXT,
  legacy_folder_id TEXT,
  display_name TEXT NOT NULL CHECK (length(trim(display_name)) > 0),
  sibling_order_key TEXT NOT NULL CHECK (length(trim(sibling_order_key)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (space_id, node_id),
  CHECK ((node_kind = 'file' AND file_id IS NOT NULL AND legacy_folder_id IS NULL AND parent_node_id IS NOT NULL)
      OR (node_kind = 'folder' AND file_id IS NULL AND parent_node_id IS NOT NULL)
      OR (node_kind = 'space_root' AND file_id IS NULL AND parent_node_id IS NULL)
      OR (node_kind = 'trash' AND file_id IS NULL AND legacy_folder_id IS NULL AND parent_node_id IS NULL)),
  CHECK (parent_node_id IS NULL OR parent_node_id != node_id),
  CHECK ((node_kind = 'space_root' AND parent_node_id IS NULL)
      OR node_kind != 'space_root')
);

CREATE TABLE file_tree_operations (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  operation_id TEXT NOT NULL CHECK (length(trim(operation_id)) > 0),
  actor_id TEXT NOT NULL CHECK (length(trim(actor_id)) > 0),
  lamport_counter INTEGER NOT NULL CHECK (lamport_counter > 0),
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  admission_status TEXT NOT NULL CHECK (admission_status IN ('local', 'received', 'migrated')),
  admitted_at_unix_ms INTEGER NOT NULL CHECK (admitted_at_unix_ms > 0),
  parent_node_id TEXT NOT NULL CHECK (length(trim(parent_node_id)) > 0),
  child_node_id TEXT NOT NULL CHECK (length(trim(child_node_id)) > 0),
  metadata_kind TEXT NOT NULL CHECK (metadata_kind IN ('space_root', 'folder', 'file', 'trash')),
  metadata_display_name TEXT NOT NULL CHECK (length(trim(metadata_display_name)) > 0),
  metadata_sibling_order_key TEXT NOT NULL CHECK (length(trim(metadata_sibling_order_key)) > 0),
  metadata_bytes BLOB NOT NULL,
  envelope_sequence INTEGER CHECK (envelope_sequence IS NULL OR envelope_sequence > 0),
  applied_at_unix_ms INTEGER NOT NULL CHECK (applied_at_unix_ms > 0),
  PRIMARY KEY (space_id, stream_id, operation_id),
  UNIQUE (space_id, stream_id, actor_id, lamport_counter),
  CHECK (parent_node_id != child_node_id)
);

CREATE TABLE file_tree_snapshot_publications (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  frontier_actor_id TEXT NOT NULL CHECK (length(trim(frontier_actor_id)) > 0),
  frontier_counter INTEGER NOT NULL CHECK (frontier_counter > 0),
  active_device_set_hash TEXT NOT NULL CHECK (length(trim(active_device_set_hash)) > 0),
  publisher_device_id TEXT NOT NULL CHECK (length(trim(publisher_device_id)) > 0),
  publisher_authority_generation INTEGER NOT NULL CHECK (publisher_authority_generation > 0),
  snapshot_payload_hash BLOB NOT NULL CHECK (length(snapshot_payload_hash) > 0),
  commitment_hash BLOB NOT NULL CHECK (length(commitment_hash) > 0),
  snapshot_bytes BLOB NOT NULL CHECK (length(snapshot_bytes) > 0),
  commitment_bytes BLOB NOT NULL CHECK (length(commitment_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (
    space_id,
    stream_id,
    frontier_actor_id,
    frontier_counter,
    active_device_set_hash
  )
);

CREATE TABLE file_tree_snapshots (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  snapshot_id TEXT NOT NULL CHECK (length(trim(snapshot_id)) > 0),
  snapshot_sequence INTEGER NOT NULL CHECK (snapshot_sequence > 0),
  compacted_through_sequence INTEGER NOT NULL CHECK (compacted_through_sequence > 0),
  max_compacted_actor_id TEXT NOT NULL CHECK (length(trim(max_compacted_actor_id)) > 0),
  max_compacted_counter INTEGER NOT NULL CHECK (max_compacted_counter > 0),
  active_device_set_hash TEXT NOT NULL CHECK (length(trim(active_device_set_hash)) > 0),
  snapshot_bytes BLOB NOT NULL CHECK (length(snapshot_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (space_id, stream_id, snapshot_id),
  UNIQUE (space_id, stream_id, snapshot_sequence)
);

CREATE TABLE "file_upload_jobs" (
  job_id TEXT PRIMARY KEY CHECK (length(trim(job_id)) > 0),
  file_id TEXT NOT NULL CHECK (length(trim(file_id)) > 0),
  revision_id TEXT NOT NULL CHECK (length(trim(revision_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  relay_upload_session_id TEXT CHECK (
    relay_upload_session_id IS NULL OR length(trim(relay_upload_session_id)) > 0
  ),
  authority_epoch INTEGER NOT NULL CHECK (authority_epoch > 0),
  authority_frontier_id TEXT NOT NULL CHECK (length(trim(authority_frontier_id)) > 0),
  retry_count INTEGER NOT NULL CHECK (retry_count >= 0),
  next_retry_after_unix_ms INTEGER CHECK (
    next_retry_after_unix_ms IS NULL OR next_retry_after_unix_ms >= 0
  ),
  last_failure TEXT,
  state TEXT NOT NULL CHECK (state IN (
    'pending_quota_reservation',
    'uploading',
    'finalizing',
    'completed',
    'failed_retryable',
    'failed_closed'
  )),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= 0)
);

CREATE TABLE fresh_rejoin_preparations (
  vault_id TEXT NOT NULL,
  invite_id TEXT NOT NULL,
  space_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  admitted_at_epoch INTEGER NOT NULL CHECK (admitted_at_epoch > 0),
  prepared_at_unix_ms INTEGER NOT NULL CHECK (prepared_at_unix_ms > 0),
  PRIMARY KEY (vault_id, invite_id),
  UNIQUE (space_id, participant_id, admitted_at_epoch)
);

CREATE TABLE host_project_structure (
  project_id TEXT PRIMARY KEY,
  space_id TEXT NOT NULL,
  display_name TEXT NOT NULL,
  is_pinned INTEGER NOT NULL CHECK (is_pinned IN (0, 1)),
  is_accessible INTEGER NOT NULL CHECK (is_accessible IN (0, 1)),
  visible_order INTEGER NOT NULL CHECK (visible_order >= 0),
  is_visible INTEGER NOT NULL CHECK (is_visible IN (0, 1)),
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  FOREIGN KEY (space_id) REFERENCES host_space_structure(space_id) ON DELETE CASCADE
);

CREATE TABLE host_space_structure (
  space_id TEXT PRIMARY KEY,
  display_name TEXT NOT NULL,
  color_tone TEXT NOT NULL,
  is_visible INTEGER NOT NULL CHECK (is_visible IN (0, 1)),
  owner_account_subject TEXT NOT NULL,
  last_captured_at_unix_ms INTEGER,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  FOREIGN KEY (space_id) REFERENCES space_authority(space_id) ON DELETE CASCADE
);

CREATE TABLE identity_assertion_publication_state (
  account_subject TEXT PRIMARY KEY CHECK (length(trim(account_subject)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  status TEXT NOT NULL CHECK (status IN ('pending', 'published', 'failed')),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  last_error_reason TEXT CHECK (last_error_reason IS NULL OR length(trim(last_error_reason)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  published_at_unix_ms INTEGER CHECK (published_at_unix_ms IS NULL OR published_at_unix_ms >= created_at_unix_ms),
  CHECK (
    (status = 'published' AND published_at_unix_ms IS NOT NULL AND last_error_reason IS NULL)
    OR (status = 'failed' AND published_at_unix_ms IS NULL AND last_error_reason IS NOT NULL)
    OR (status = 'pending' AND published_at_unix_ms IS NULL)
  )
);

CREATE TABLE invite_authority (
  invite_id TEXT PRIMARY KEY,
  space_id TEXT NOT NULL,
  invite_role TEXT NOT NULL DEFAULT 'member'
    CHECK (invite_role IN ('admin', 'member', 'viewer')),
  accepted_epoch INTEGER NOT NULL,
  authority_event_id TEXT NOT NULL UNIQUE,
  canonical_payload_hash TEXT NOT NULL,
  invite_state TEXT NOT NULL,
  inviter_participant_id TEXT NOT NULL,
  inviter_device_id TEXT NOT NULL,
  inviter_device_binding_id TEXT NOT NULL,
  inviter_account_subject TEXT NOT NULL,
  actor_participant_id TEXT,
  actor_device_id TEXT,
  actor_device_binding_id TEXT,
  actor_account_subject TEXT,
  delegation_authority_event_id TEXT,
  intended_recipient_account_subject TEXT,
  intended_recipient_claim_handle TEXT,
  expires_at_unix_ms INTEGER NOT NULL,
  claimed_at_unix_ms INTEGER,
  claimed_by_participant_id TEXT,
  claimed_by_device_id TEXT,
  claimed_by_device_binding_id TEXT,
  claimed_by_device_signing_public_key BLOB
    CHECK (
      claimed_by_device_signing_public_key IS NULL
      OR length(claimed_by_device_signing_public_key) > 0
    ),
  key_package_bytes BLOB
    CHECK (
      key_package_bytes IS NULL
      OR length(key_package_bytes) > 0
    ),
  claimant_identity_assertion_bytes BLOB
    CHECK (
      claimant_identity_assertion_bytes IS NULL
      OR length(claimant_identity_assertion_bytes) > 0
    ),
  expected_joiner_bootstrap_control_event_id TEXT
    CHECK (
      expected_joiner_bootstrap_control_event_id IS NULL
      OR length(trim(expected_joiner_bootstrap_control_event_id)) > 0
    ),
  membership_active_observed_at_unix_ms INTEGER
    CHECK (
      membership_active_observed_at_unix_ms IS NULL
      OR membership_active_observed_at_unix_ms > 0
    ),
  retained_material_prune_outcome TEXT,
  pruned_key_package_bytes_sha256 TEXT,
  pruned_claimant_identity_assertion_bytes_sha256 TEXT,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE invite_relay_package_upload_outbox (
  upload_id TEXT PRIMARY KEY CHECK (length(trim(upload_id)) > 0),
  package_kind TEXT NOT NULL CHECK (
    package_kind IN ('envelope', 'claim', 'device-admission-request')
  ),
  invite_id TEXT NOT NULL CHECK (length(trim(invite_id)) > 0),
  recipient_claim_handle TEXT CHECK (
    recipient_claim_handle IS NULL OR length(trim(recipient_claim_handle)) > 0
  ),
  inviter_display_name TEXT CHECK (
    inviter_display_name IS NULL OR length(trim(inviter_display_name)) > 0
  ),
  package_sha256 TEXT NOT NULL CHECK (length(trim(package_sha256)) = 64),
  package_bytes BLOB NOT NULL CHECK (length(package_bytes) > 0),
  status TEXT NOT NULL CHECK (
    status IN ('pending', 'publishing', 'accepted', 'failed-retryable', 'failed-terminal')
  ),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_error_class TEXT CHECK (last_error_class IS NULL OR length(trim(last_error_class)) > 0),
  relay_claim_package_id INTEGER CHECK (
    relay_claim_package_id IS NULL OR relay_claim_package_id > 0
  ),
  accepted_at_unix_ms INTEGER CHECK (accepted_at_unix_ms IS NULL OR accepted_at_unix_ms > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  CHECK (
    (package_kind = 'envelope' AND recipient_claim_handle IS NOT NULL)
    OR (package_kind IN ('claim', 'device-admission-request') AND recipient_claim_handle IS NULL)
  )
);

CREATE TABLE local_account_authority_generation (
  account_subject TEXT PRIMARY KEY CHECK (length(trim(account_subject)) > 0),
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  account_binding_public_key BLOB CHECK (account_binding_public_key IS NULL OR length(account_binding_public_key) > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0)
);

CREATE TABLE local_account_bootstrap (
  facets_account_id TEXT PRIMARY KEY CHECK (length(trim(facets_account_id)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  vault_id TEXT NOT NULL CHECK (length(trim(vault_id)) > 0),
  bootstrap_state TEXT NOT NULL CHECK (bootstrap_state IN (
    'uninitialized',
    'creating-local-account',
    'binding-passkey',
    'generating-recovery-phrase',
    'confirming-recovery-phrase',
    'bootstrap-complete',
    'bootstrap-failed'
  )),
  profile_first_name TEXT CHECK (profile_first_name IS NULL OR length(trim(profile_first_name)) > 0),
  profile_last_name TEXT CHECK (profile_last_name IS NULL OR length(trim(profile_last_name)) > 0),
  profile_email TEXT CHECK (profile_email IS NULL OR length(trim(profile_email)) > 0),
  profile_picture_ref TEXT CHECK (profile_picture_ref IS NULL OR length(trim(profile_picture_ref)) > 0),
  vault_lineage_id TEXT CHECK (vault_lineage_id IS NULL OR length(trim(vault_lineage_id)) > 0),
  passkey_credential_fingerprint TEXT CHECK (passkey_credential_fingerprint IS NULL OR length(trim(passkey_credential_fingerprint)) > 0),
  passkey_seed_commitment TEXT CHECK (passkey_seed_commitment IS NULL OR length(trim(passkey_seed_commitment)) > 0),
  binding_public_key_base64 TEXT CHECK (binding_public_key_base64 IS NULL OR length(trim(binding_public_key_base64)) > 0),
  binding_payload_base64 TEXT CHECK (binding_payload_base64 IS NULL OR length(trim(binding_payload_base64)) > 0),
  binding_signature_base64 TEXT CHECK (binding_signature_base64 IS NULL OR length(trim(binding_signature_base64)) > 0),
  binding_created_at_unix_ms INTEGER,
  recovery_phrase_ciphertext BLOB,
  recovery_phrase_nonce BLOB,
  recovery_phrase_verifier_salt BLOB,
  recovery_phrase_verifier_hash BLOB,
  recovery_phrase_revealed_at_unix_ms INTEGER,
  recovery_phrase_confirmed_at_unix_ms INTEGER,
  onboarding_completed_at_unix_ms INTEGER,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  CHECK (
    (binding_public_key_base64 IS NULL AND binding_payload_base64 IS NULL AND binding_signature_base64 IS NULL AND binding_created_at_unix_ms IS NULL)
    OR
    (binding_public_key_base64 IS NOT NULL AND binding_payload_base64 IS NOT NULL AND binding_signature_base64 IS NOT NULL AND binding_created_at_unix_ms IS NOT NULL)
  ),
  CHECK (
    (recovery_phrase_ciphertext IS NULL AND recovery_phrase_nonce IS NULL AND recovery_phrase_verifier_salt IS NULL AND recovery_phrase_verifier_hash IS NULL)
    OR
    (recovery_phrase_ciphertext IS NOT NULL AND recovery_phrase_nonce IS NOT NULL AND recovery_phrase_verifier_salt IS NOT NULL AND recovery_phrase_verifier_hash IS NOT NULL)
  ),
  CHECK (
    recovery_phrase_confirmed_at_unix_ms IS NULL
    OR (
      recovery_phrase_revealed_at_unix_ms IS NOT NULL
      AND recovery_phrase_confirmed_at_unix_ms >= recovery_phrase_revealed_at_unix_ms
    )
  ),
  CHECK (
    onboarding_completed_at_unix_ms IS NULL
    OR (
      recovery_phrase_confirmed_at_unix_ms IS NOT NULL
      AND onboarding_completed_at_unix_ms >= recovery_phrase_confirmed_at_unix_ms
    )
  )
);

CREATE TABLE local_device_authority_keys (
  account_subject TEXT NOT NULL,
  device_id TEXT NOT NULL,
  device_binding_id TEXT NOT NULL,
  signing_public_key BLOB NOT NULL
    CHECK (length(signing_public_key) > 0),
  signing_private_key BLOB NOT NULL
    CHECK (length(signing_private_key) > 0),
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  PRIMARY KEY (account_subject, device_id, device_binding_id)
);

CREATE TABLE local_device_identity_certificates (
  account_subject TEXT NOT NULL CHECK (length(trim(account_subject)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  device_binding_id TEXT NOT NULL CHECK (length(trim(device_binding_id)) > 0),
  account_binding_public_key BLOB NOT NULL CHECK (length(account_binding_public_key) > 0),
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  device_identity_public_key BLOB NOT NULL CHECK (length(device_identity_public_key) > 0),
  device_identity_private_key BLOB NOT NULL CHECK (length(device_identity_private_key) > 0),
  device_identity_certificate_bytes BLOB NOT NULL CHECK (length(device_identity_certificate_bytes) > 0),
  mls_leaf_signing_public_key BLOB NOT NULL CHECK (length(mls_leaf_signing_public_key) > 0),
  mls_leaf_signing_private_key BLOB NOT NULL CHECK (length(mls_leaf_signing_private_key) > 0),
  mls_leaf_certificate_bytes BLOB NOT NULL CHECK (length(mls_leaf_certificate_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  PRIMARY KEY (account_subject, device_id, device_binding_id)
);

CREATE TABLE local_openmls_key_package_state (
  key_package_sha256 TEXT PRIMARY KEY CHECK (length(trim(key_package_sha256)) > 0),
  account_subject TEXT NOT NULL CHECK (length(trim(account_subject)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  device_binding_id TEXT NOT NULL CHECK (length(trim(device_binding_id)) > 0),
  mls_leaf_signing_public_key BLOB NOT NULL CHECK (length(mls_leaf_signing_public_key) > 0),
  key_package_bytes BLOB NOT NULL CHECK (length(key_package_bytes) > 0),
  provider_state_bytes BLOB NOT NULL CHECK (length(provider_state_bytes) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  used_at_unix_ms INTEGER CHECK (used_at_unix_ms IS NULL OR used_at_unix_ms >= created_at_unix_ms)
);

CREATE TABLE local_profile_avatar_assets (
  account_id TEXT PRIMARY KEY,
  asset_id TEXT NOT NULL,
  revision INTEGER NOT NULL CHECK (revision > 0),
  original_media_type TEXT NOT NULL,
  original_bytes BLOB NOT NULL CHECK (length(original_bytes) > 0),
  normalized_media_type TEXT NOT NULL,
  normalized_bytes BLOB NOT NULL CHECK (length(normalized_bytes) > 0),
  normalized_sha256_hex TEXT NOT NULL,
  crop_x_bps INTEGER NOT NULL CHECK (crop_x_bps BETWEEN 0 AND 10000),
  crop_y_bps INTEGER NOT NULL CHECK (crop_y_bps BETWEEN 0 AND 10000),
  crop_size_bps INTEGER NOT NULL CHECK (crop_size_bps BETWEEN 1 AND 10000),
  share_with_collaborators INTEGER NOT NULL CHECK (share_with_collaborators IN (0, 1)),
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE local_profile_avatar_revision_state (
  account_id TEXT PRIMARY KEY,
  latest_revision INTEGER NOT NULL CHECK (latest_revision > 0),
  avatar_present INTEGER NOT NULL CHECK (avatar_present IN (0, 1)),
  share_with_collaborators INTEGER NOT NULL CHECK (share_with_collaborators IN (0, 1)),
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE local_surface_bindings (
    scope_id TEXT NOT NULL,
    binding_key TEXT NOT NULL,
    stream_id TEXT NOT NULL,
    display_id TEXT NOT NULL,
    updated_at_unix_ms INTEGER NOT NULL,
    PRIMARY KEY (scope_id, binding_key)
);

CREATE TABLE membership_lifecycle_evidence (
  space_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  admitted_at_epoch INTEGER NOT NULL CHECK (admitted_at_epoch > 0),
  observer_role TEXT NOT NULL CHECK (observer_role IN ('inviter', 'recipient')),
  completed_milestones INTEGER NOT NULL CHECK (
    completed_milestones > 0
    -- Twelve defined milestone bits (0 through 11); reject unknown future bits
    -- until their read/write semantics are deliberately added.
    AND completed_milestones <= 4095
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (
    updated_at_unix_ms >= created_at_unix_ms
  ),
  PRIMARY KEY (space_id, participant_id, admitted_at_epoch)
);

CREATE TABLE opaque_update_mutation_ledger (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  update_sha256_hex TEXT NOT NULL CHECK (
    length(update_sha256_hex) = 64
    AND update_sha256_hex = lower(update_sha256_hex)
  ),
  sequence INTEGER NOT NULL CHECK (sequence > 0),
  checkpoint_id TEXT NOT NULL CHECK (length(trim(checkpoint_id)) > 0),
  committed_at_unix_ms INTEGER NOT NULL CHECK (committed_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, client_mutation_id),
  FOREIGN KEY (scope_id, stream_id, sequence)
    REFERENCES opaque_updates (scope_id, stream_id, sequence)
);

CREATE TABLE opaque_updates (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  sequence INTEGER NOT NULL CHECK (sequence > 0),
  update_bytes BLOB NOT NULL CHECK (length(update_bytes) > 0),
  origin_id TEXT,
  stored_at_unix_ms INTEGER NOT NULL CHECK (stored_at_unix_ms > 0),
  checkpoint_id TEXT NOT NULL CHECK (length(trim(checkpoint_id)) > 0),
  UNIQUE (scope_id, stream_id, sequence)
);

CREATE TABLE read_items (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  item_id TEXT NOT NULL CHECK (length(trim(item_id)) > 0),
  item_kind TEXT NOT NULL CHECK (length(trim(item_kind)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  source_project_id TEXT,
  title TEXT NOT NULL,
  created_by TEXT,
  created_at TEXT,
  updated_at TEXT NOT NULL CHECK (length(trim(updated_at)) > 0),
  archived_at TEXT,
  parent_item_id TEXT,
  grant_epoch INTEGER NOT NULL CHECK (grant_epoch > 0),
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  read_model_generation TEXT NOT NULL CHECK (length(trim(read_model_generation)) > 0),
  PRIMARY KEY (workspace_id, item_id)
);

CREATE TABLE read_model_generations (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  model_name TEXT NOT NULL CHECK (length(trim(model_name)) > 0),
  grant_epoch INTEGER NOT NULL CHECK (grant_epoch > 0),
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  read_model_generation TEXT NOT NULL CHECK (length(trim(read_model_generation)) > 0),
  replaced_at_unix_ms INTEGER NOT NULL CHECK (replaced_at_unix_ms > 0),
  PRIMARY KEY (workspace_id, model_name)
);

CREATE TABLE read_notifications (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  notification_id TEXT NOT NULL CHECK (length(trim(notification_id)) > 0),
  space_id TEXT,
  user_scope_id TEXT NOT NULL CHECK (length(trim(user_scope_id)) > 0),
  reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
  entity_kind TEXT,
  entity_id TEXT,
  summary_json TEXT NOT NULL CHECK (json_valid(summary_json)),
  notification_scope TEXT NOT NULL CHECK (notification_scope IN ('local', 'network')),
  read_at TEXT,
  created_at TEXT NOT NULL CHECK (length(trim(created_at)) > 0),
  grant_epoch INTEGER NOT NULL CHECK (grant_epoch > 0),
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  read_model_generation TEXT NOT NULL CHECK (length(trim(read_model_generation)) > 0),
  PRIMARY KEY (workspace_id, notification_id)
);

CREATE TABLE search_metadata_rows (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  search_id TEXT NOT NULL CHECK (length(trim(search_id)) > 0),
  entity_kind TEXT NOT NULL CHECK (length(trim(entity_kind)) > 0),
  entity_id TEXT NOT NULL CHECK (length(trim(entity_id)) > 0),
  space_id TEXT,
  source_project_id TEXT,
  title TEXT NOT NULL DEFAULT '',
  body TEXT NOT NULL DEFAULT '',
  updated_at TEXT,
  grant_epoch INTEGER NOT NULL CHECK (grant_epoch > 0),
  projection_version INTEGER NOT NULL CHECK (projection_version > 0),
  read_model_generation TEXT NOT NULL CHECK (length(trim(read_model_generation)) > 0),
  PRIMARY KEY (workspace_id, search_id)
);

CREATE VIRTUAL TABLE search_metadata_rows_fts USING fts5(
  title,
  body,
  content='search_metadata_rows',
  tokenize='unicode61'
);

CREATE TABLE shell_mutation_ledger (
  workspace_id TEXT NOT NULL CHECK (length(trim(workspace_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  mutation_kind TEXT NOT NULL CHECK (length(trim(mutation_kind)) > 0),
  shell_state_generation INTEGER NOT NULL CHECK (shell_state_generation > 0),
  response_envelope_json TEXT NOT NULL CHECK (json_valid(response_envelope_json)),
  committed_at_unix_ms INTEGER NOT NULL CHECK (committed_at_unix_ms > 0),
  acknowledged_at_unix_ms INTEGER CHECK (acknowledged_at_unix_ms IS NULL OR acknowledged_at_unix_ms > 0),
  PRIMARY KEY (workspace_id, client_mutation_id)
);

CREATE TABLE "space_admission_snapshot_status" (
          space_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(space_id)) > 0),
          status TEXT NOT NULL CHECK (status IN ('success', 'pending', 'failure')),
          failure_reason TEXT CHECK (
            failure_reason IS NULL OR length(trim(failure_reason)) > 0
          ),
          updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
          CHECK (
            (status = 'success' AND failure_reason IS NULL)
            OR (status IN ('pending', 'failure') AND failure_reason IS NOT NULL)
          )
        );

CREATE TABLE space_authority (
  space_id TEXT PRIMARY KEY,
  authority_state TEXT NOT NULL,
  current_epoch INTEGER NOT NULL,
  accepted_epoch INTEGER NOT NULL,
  sync_scope_id TEXT NOT NULL,
  sync_stream_id TEXT NOT NULL,
  last_authority_event_id TEXT,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE space_device_authority (
              space_id TEXT NOT NULL,
              participant_id TEXT NOT NULL,
              device_id TEXT NOT NULL,
              account_subject TEXT NOT NULL,
              device_binding_id TEXT NOT NULL,
              signing_public_key BLOB NOT NULL,
              key_package_bytes BLOB NOT NULL DEFAULT X'',
              device_state TEXT NOT NULL,
              admitted_at_epoch INTEGER NOT NULL,
              revoked_at_epoch INTEGER,
              created_at_unix_ms INTEGER NOT NULL,
              updated_at_unix_ms INTEGER NOT NULL,
              PRIMARY KEY (space_id, participant_id, device_id, admitted_at_epoch),
              FOREIGN KEY (space_id, participant_id)
                REFERENCES space_member_authority(space_id, participant_id)
                ON DELETE CASCADE
            );

CREATE TABLE space_device_recovery_events (
  event_id TEXT PRIMARY KEY CHECK (length(trim(event_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  recovery_epoch INTEGER NOT NULL CHECK (recovery_epoch > 0),
  account_subject TEXT NOT NULL CHECK (length(trim(account_subject)) > 0),
  participant_id TEXT NOT NULL CHECK (length(trim(participant_id)) > 0),
  prior_device_id TEXT NOT NULL CHECK (length(trim(prior_device_id)) > 0),
  replacement_device_id TEXT NOT NULL CHECK (length(trim(replacement_device_id)) > 0),
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  prior_leaf_signing_key_sha256 TEXT NOT NULL CHECK (length(prior_leaf_signing_key_sha256) = 64),
  replacement_leaf_signing_key_sha256 TEXT NOT NULL CHECK (length(replacement_leaf_signing_key_sha256) = 64),
  prior_leaf_hpke_key_sha256 TEXT NOT NULL CHECK (length(prior_leaf_hpke_key_sha256) = 64),
  replacement_leaf_hpke_key_sha256 TEXT NOT NULL CHECK (length(replacement_leaf_hpke_key_sha256) = 64),
  observed_at_unix_ms INTEGER NOT NULL CHECK (observed_at_unix_ms > 0),
  canonical_relay_sequence INTEGER CHECK (canonical_relay_sequence > 0),
  canonical_observed_at_unix_ms INTEGER CHECK (canonical_observed_at_unix_ms > 0),
  UNIQUE (space_id, recovery_epoch, replacement_device_id),
  CHECK (prior_device_id <> replacement_device_id),
  CHECK (prior_leaf_signing_key_sha256 <> replacement_leaf_signing_key_sha256),
  CHECK (prior_leaf_hpke_key_sha256 <> replacement_leaf_hpke_key_sha256),
  CHECK ((canonical_relay_sequence IS NULL) = (canonical_observed_at_unix_ms IS NULL))
);

CREATE TABLE space_member_authority (
  space_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  account_subject TEXT NOT NULL,
  membership_state TEXT NOT NULL,
  granted_at_epoch INTEGER NOT NULL,
  revoked_at_epoch INTEGER,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL, role_label TEXT NOT NULL DEFAULT 'member' CHECK (role_label IN ('owner', 'admin', 'member', 'viewer')), billing_state TEXT NOT NULL DEFAULT 'active' CHECK (billing_state IN ('active', 'frozen')), publish_denied_at_epoch INTEGER CHECK (publish_denied_at_epoch IS NULL OR publish_denied_at_epoch > 0),
  PRIMARY KEY (space_id, participant_id),
  FOREIGN KEY (space_id) REFERENCES space_authority(space_id) ON DELETE CASCADE
);

CREATE TABLE space_member_display_profiles (
  space_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  account_subject TEXT NOT NULL,
  account_binding_public_key_sha256_base64url TEXT NOT NULL,
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  profile_revision INTEGER NOT NULL DEFAULT 1 CHECK (profile_revision > 0),
  display_name TEXT,
  avatar_reference_json TEXT,
  verified_email TEXT NOT NULL,
  evidence_sha256_base64url TEXT NOT NULL,
  member_display_assertion_bytes BLOB NOT NULL DEFAULT X'',
  identity_assertion_bytes BLOB NOT NULL DEFAULT X'',
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  PRIMARY KEY (space_id, participant_id)
);

CREATE TABLE space_membership_reconciliation_candidate_artifacts (
  job_id TEXT NOT NULL,
  upload_id TEXT NOT NULL CHECK (length(trim(upload_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  commit_bytes BLOB NOT NULL CHECK (length(commit_bytes) > 0),
  welcome_target_device_id TEXT,
  welcome_bytes BLOB,
  ratchet_tree_bytes BLOB, removal_head_manifest BLOB
  CHECK (removal_head_manifest IS NULL OR length(removal_head_manifest) > 0),
  PRIMARY KEY (job_id, upload_id),
  FOREIGN KEY (job_id)
    REFERENCES space_membership_reconciliation_candidates(job_id)
    ON DELETE CASCADE
);

CREATE TABLE space_membership_reconciliation_candidate_devices (
  job_id TEXT NOT NULL,
  participant_id TEXT NOT NULL CHECK (length(trim(participant_id)) > 0),
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  account_subject TEXT NOT NULL CHECK (length(trim(account_subject)) > 0),
  device_binding_id TEXT NOT NULL CHECK (length(trim(device_binding_id)) > 0),
  signing_public_key BLOB NOT NULL CHECK (length(signing_public_key) > 0),
  key_package_bytes BLOB NOT NULL,
  device_state TEXT NOT NULL CHECK (device_state IN ('active', 'revoked')),
  admitted_at_epoch INTEGER NOT NULL CHECK (admitted_at_epoch > 0),
  revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
  PRIMARY KEY (job_id, participant_id, device_id),
  FOREIGN KEY (job_id)
    REFERENCES space_membership_reconciliation_candidates(job_id)
    ON DELETE CASCADE
);

CREATE TABLE space_membership_reconciliation_candidates (
  job_id TEXT PRIMARY KEY,
  expected_base_authority_event_id TEXT,
  previous_epoch INTEGER NOT NULL CHECK (previous_epoch > 0),
  keying_scope_id TEXT NOT NULL CHECK (length(trim(keying_scope_id)) > 0),
  keying_stream_id TEXT NOT NULL CHECK (length(trim(keying_stream_id)) > 0),
  resulting_epoch INTEGER NOT NULL CHECK (resulting_epoch = previous_epoch + 1),
  serialized_group_state BLOB NOT NULL CHECK (length(serialized_group_state) > 0),
  exporter_secret BLOB NOT NULL CHECK (length(exporter_secret) > 0),
  sync_authority_json BLOB NOT NULL CHECK (length(sync_authority_json) > 0),
  control_envelope_json BLOB NOT NULL CHECK (length(control_envelope_json) > 0),
  control_author_device_id TEXT NOT NULL CHECK (length(trim(control_author_device_id)) > 0),
  control_lane_sequence INTEGER NOT NULL CHECK (control_lane_sequence > 0),
  pending_payload_bytes BLOB,
  authority_state TEXT NOT NULL CHECK (authority_state IN ('active', 'paused', 'revoked', 'denied', 'unavailable')),
  authority_last_event_id TEXT NOT NULL CHECK (length(trim(authority_last_event_id)) > 0),
  member_participant_id TEXT NOT NULL CHECK (length(trim(member_participant_id)) > 0),
  member_account_subject TEXT NOT NULL CHECK (length(trim(member_account_subject)) > 0),
  member_role TEXT NOT NULL CHECK (member_role IN ('owner', 'admin', 'member', 'viewer')),
  member_billing_state TEXT NOT NULL CHECK (member_billing_state IN ('active', 'frozen')),
  member_state TEXT NOT NULL CHECK (member_state IN ('active', 'revoked')),
  member_granted_at_epoch INTEGER NOT NULL CHECK (member_granted_at_epoch > 0),
  member_publish_denied_at_epoch INTEGER CHECK (member_publish_denied_at_epoch IS NULL OR member_publish_denied_at_epoch > 0),
  member_revoked_at_epoch INTEGER CHECK (member_revoked_at_epoch IS NULL OR member_revoked_at_epoch > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  FOREIGN KEY (job_id)
    REFERENCES space_membership_reconciliation_outbox(job_id)
    ON DELETE CASCADE
);

CREATE TABLE space_membership_reconciliation_outbox (
  job_id TEXT PRIMARY KEY CHECK (length(trim(job_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  authority_event_id TEXT NOT NULL CHECK (length(trim(authority_event_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  operation TEXT NOT NULL CHECK (operation IN ('advance-epoch', 'remove-member', 'update-member-role')),
  actor_account_id TEXT NOT NULL CHECK (length(trim(actor_account_id)) > 0),
  actor_device_id TEXT NOT NULL CHECK (length(trim(actor_device_id)) > 0),
  actor_member_id TEXT NOT NULL CHECK (length(trim(actor_member_id)) > 0),
  target_member_id TEXT NOT NULL CHECK (length(trim(target_member_id)) > 0),
  target_account_id TEXT NOT NULL CHECK (length(trim(target_account_id)) > 0),
  target_account_subject TEXT NOT NULL CHECK (length(trim(target_account_subject)) > 0),
  from_role TEXT NOT NULL CHECK (from_role IN ('owner', 'admin', 'member', 'viewer')),
  to_role TEXT NOT NULL CHECK (to_role IN ('owner', 'admin', 'member', 'viewer')),
  target_state TEXT NOT NULL CHECK (target_state IN ('active', 'revoked')),
  granted_at_epoch INTEGER NOT NULL CHECK (granted_at_epoch > 0),
  publish_denied_at_epoch INTEGER CHECK (publish_denied_at_epoch IS NULL OR publish_denied_at_epoch > 0),
  revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
  base_epoch INTEGER NOT NULL CHECK (base_epoch > 0),
  resulting_epoch INTEGER NOT NULL CHECK (resulting_epoch > 0),
  status TEXT NOT NULL CHECK (status IN ('pending', 'publishing', 'accepted', 'failed-retryable', 'failed-terminal')),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_error_class TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  accepted_at_unix_ms INTEGER CHECK (accepted_at_unix_ms IS NULL OR accepted_at_unix_ms > 0),
  CHECK (
    (status = 'accepted' AND accepted_at_unix_ms IS NOT NULL)
    OR (status <> 'accepted' AND accepted_at_unix_ms IS NULL)
  ),
  CHECK (
    (status = 'failed-retryable' AND next_retry_unix_ms IS NOT NULL)
    OR status <> 'failed-retryable'
  ),
  CHECK (base_epoch <= resulting_epoch),
  CHECK (
    (operation = 'advance-epoch' AND target_state = 'active' AND revoked_at_epoch IS NULL)
    OR (operation = 'remove-member' AND target_state = 'revoked' AND revoked_at_epoch IS NOT NULL)
    OR (operation = 'update-member-role' AND target_state = 'active' AND revoked_at_epoch IS NULL)
  ),
  UNIQUE (space_id, authority_event_id),
  UNIQUE (space_id, client_mutation_id)
);

CREATE TABLE space_membership_relay_roster_members (
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  member_id TEXT NOT NULL CHECK (length(trim(member_id)) > 0),
  facets_account_id TEXT NOT NULL CHECK (length(trim(facets_account_id)) > 0),
  account_subject TEXT NOT NULL CHECK (length(trim(account_subject)) > 0),
  role TEXT NOT NULL CHECK (role IN ('owner', 'admin', 'member', 'viewer')),
  member_state TEXT NOT NULL CHECK (member_state IN ('active', 'revoked')),
  granted_at_epoch INTEGER NOT NULL CHECK (granted_at_epoch > 0),
  publish_denied_at_epoch INTEGER CHECK (publish_denied_at_epoch IS NULL OR publish_denied_at_epoch > 0),
  revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (space_id, member_id),
  FOREIGN KEY (space_id)
    REFERENCES space_membership_relay_roster_state(space_id)
    ON DELETE CASCADE
);

CREATE TABLE space_membership_relay_roster_state (
  space_id TEXT PRIMARY KEY CHECK (length(trim(space_id)) > 0),
  accepted_epoch INTEGER NOT NULL CHECK (accepted_epoch > 0),
  current_epoch INTEGER NOT NULL CHECK (current_epoch > 0),
  refreshed_at_unix_ms INTEGER NOT NULL CHECK (refreshed_at_unix_ms > 0),
  CHECK (accepted_epoch <= current_epoch)
);

CREATE TABLE sync_device_authority (
              scope_id TEXT NOT NULL,
              stream_id TEXT NOT NULL,
              device_id TEXT NOT NULL,
              device_binding_id TEXT NOT NULL,
              participant_id TEXT NOT NULL,
              signing_public_key BLOB NOT NULL CHECK (length(signing_public_key) > 0),
              device_state TEXT NOT NULL CHECK (device_state IN ('active', 'revoked')),
              granted_at_epoch INTEGER NOT NULL CHECK (granted_at_epoch > 0),
              revoked_at_epoch INTEGER CHECK (revoked_at_epoch IS NULL OR revoked_at_epoch > 0),
              updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
              PRIMARY KEY (
                scope_id, stream_id, participant_id, device_id, granted_at_epoch
              )
            );

CREATE TABLE sync_document_historical_pending_updates (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  author_participant_id TEXT NOT NULL CHECK (length(trim(author_participant_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  device_admission_epoch INTEGER NOT NULL CHECK (device_admission_epoch > 0),
  authority_epoch INTEGER NOT NULL CHECK (authority_epoch >= device_admission_epoch),
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  predecessor_update_identity TEXT CHECK (
    predecessor_update_identity IS NULL OR length(predecessor_update_identity) = 64
  ),
  update_identity TEXT NOT NULL CHECK (length(update_identity) = 64),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  logical_document_id TEXT NOT NULL CHECK (length(trim(logical_document_id)) > 0),
  document_sequence INTEGER NOT NULL CHECK (document_sequence > 0),
  update_bytes BLOB NOT NULL CHECK (length(update_bytes) > 0),
  protected_body_bytes INTEGER NOT NULL CHECK (protected_body_bytes > 0),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  received_at_unix_ms INTEGER NOT NULL CHECK (received_at_unix_ms > 0),
  PRIMARY KEY (
    scope_id,
    lane_id,
    author_device_id,
    device_admission_epoch,
    update_identity
  ),
  UNIQUE (scope_id, lane_id, relay_sequence)
);

CREATE TABLE sync_document_lane_receive_receipts (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  relay_sequence INTEGER CHECK (relay_sequence IS NULL OR relay_sequence > 0),
  received_at_unix_ms INTEGER NOT NULL CHECK (received_at_unix_ms > 0), author_participant_id TEXT
  CHECK (
    author_participant_id IS NULL
    OR length(trim(author_participant_id)) > 0
  ), device_admission_epoch INTEGER
  CHECK (device_admission_epoch IS NULL OR device_admission_epoch > 0), authority_epoch INTEGER
  CHECK (authority_epoch IS NULL OR authority_epoch > 0), predecessor_update_identity TEXT
  CHECK (
    predecessor_update_identity IS NULL
    OR length(predecessor_update_identity) = 64
  ), update_identity TEXT
  CHECK (update_identity IS NULL OR length(update_identity) = 64),
  PRIMARY KEY (scope_id, lane_id, author_device_id, lane_sequence),
  UNIQUE (scope_id, lane_id, relay_sequence)
);

CREATE TABLE sync_document_receive_receipts (
  scope_id TEXT NOT NULL,
  logical_document_id TEXT NOT NULL,
  author_device_id TEXT NOT NULL,
  document_sequence INTEGER NOT NULL CHECK (document_sequence > 0),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  protected_body_bytes INTEGER NOT NULL CHECK (protected_body_bytes > 0),
  applied INTEGER NOT NULL CHECK (applied IN (0, 1)),
  received_at_unix_ms INTEGER NOT NULL CHECK (received_at_unix_ms > 0),
  PRIMARY KEY (scope_id, logical_document_id, author_device_id, document_sequence),
  FOREIGN KEY (scope_id, logical_document_id, author_device_id)
    REFERENCES sync_document_receive_state (
      scope_id,
      logical_document_id,
      author_device_id
    )
    ON DELETE CASCADE
);

CREATE TABLE sync_document_receive_state (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  logical_document_id TEXT NOT NULL CHECK (length(trim(logical_document_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  contiguous_sequence INTEGER NOT NULL DEFAULT 0 CHECK (contiguous_sequence >= 0),
  sparse_row_count INTEGER NOT NULL DEFAULT 0 CHECK (
    sparse_row_count >= 0 AND sparse_row_count <= 1000
  ),
  sparse_byte_count INTEGER NOT NULL DEFAULT 0 CHECK (
    sparse_byte_count >= 0 AND sparse_byte_count <= 8388608
  ),
  snapshot_covered_through_sequence INTEGER CHECK (
    snapshot_covered_through_sequence IS NULL
    OR snapshot_covered_through_sequence > 0
  ),
  snapshot_body_identity TEXT CHECK (
    snapshot_body_identity IS NULL OR length(snapshot_body_identity) = 64
  ),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  CHECK (
    snapshot_covered_through_sequence IS NULL
    OR snapshot_covered_through_sequence <= contiguous_sequence
  ),
  CHECK (
    (snapshot_covered_through_sequence IS NULL AND snapshot_body_identity IS NULL)
    OR (snapshot_covered_through_sequence IS NOT NULL AND snapshot_body_identity IS NOT NULL)
  ),
  PRIMARY KEY (scope_id, logical_document_id, author_device_id)
);

CREATE TABLE sync_document_received_update_heads (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  author_participant_id TEXT NOT NULL CHECK (length(trim(author_participant_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  device_admission_epoch INTEGER NOT NULL CHECK (device_admission_epoch > 0),
  head_lane_sequence INTEGER NOT NULL CHECK (head_lane_sequence > 0),
  head_update_identity TEXT NOT NULL CHECK (length(head_update_identity) = 64),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (
    scope_id,
    lane_id,
    author_device_id,
    device_admission_epoch
  )
);

CREATE TABLE sync_document_removal_update_heads (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  removed_participant_id TEXT NOT NULL CHECK (length(trim(removed_participant_id)) > 0),
  removed_device_id TEXT NOT NULL CHECK (length(trim(removed_device_id)) > 0),
  device_admission_epoch INTEGER NOT NULL CHECK (device_admission_epoch > 0),
  removal_epoch INTEGER NOT NULL CHECK (removal_epoch > device_admission_epoch),
  endpoint_lane_sequence INTEGER CHECK (
    endpoint_lane_sequence IS NULL OR endpoint_lane_sequence > 0
  ),
  endpoint_update_identity TEXT CHECK (
    endpoint_update_identity IS NULL OR length(endpoint_update_identity) = 64
  ),
  recorded_at_unix_ms INTEGER NOT NULL CHECK (recorded_at_unix_ms > 0), manifest_lane_sequence INTEGER CHECK (manifest_lane_sequence IS NULL OR manifest_lane_sequence >= 0),
  CHECK (
    (endpoint_lane_sequence IS NULL AND endpoint_update_identity IS NULL)
    OR (endpoint_lane_sequence IS NOT NULL AND endpoint_update_identity IS NOT NULL)
  ),
  PRIMARY KEY (
    scope_id,
    lane_id,
    removed_device_id,
    device_admission_epoch,
    removal_epoch
  )
);

CREATE TABLE sync_document_sender_state (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  logical_document_id TEXT NOT NULL CHECK (length(trim(logical_document_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  highest_allocated_sequence INTEGER NOT NULL CHECK (highest_allocated_sequence > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (scope_id, logical_document_id, author_device_id)
);

CREATE TABLE sync_keying_epochs (
              scope_id TEXT NOT NULL,
              stream_id TEXT NOT NULL,
              epoch INTEGER NOT NULL CHECK (epoch > 0),
              exporter_secret BLOB NOT NULL CHECK (length(exporter_secret) > 0),
              created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
              PRIMARY KEY (scope_id, stream_id, epoch)
            );

CREATE TABLE sync_lane_publication_receipts (
  scope_id TEXT NOT NULL,
  lane_id TEXT NOT NULL,
  protection_profile TEXT NOT NULL,
  author_device_id TEXT NOT NULL,
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  confirmed_at_unix_ms INTEGER NOT NULL CHECK (confirmed_at_unix_ms > 0),
  PRIMARY KEY (
    scope_id,
    lane_id,
    protection_profile,
    author_device_id,
    lane_sequence
  ),
  UNIQUE (scope_id, lane_id, relay_sequence),
  FOREIGN KEY (scope_id, lane_id, protection_profile, author_device_id)
    REFERENCES sync_lane_sender_state (
      scope_id,
      lane_id,
      protection_profile,
      author_device_id
    )
    ON DELETE CASCADE
);

CREATE TABLE sync_lane_sender_state (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  protection_profile TEXT NOT NULL CHECK (
    protection_profile IN ('openmls-private-message', 'space-document-epoch')
  ),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  highest_allocated_sequence INTEGER NOT NULL CHECK (highest_allocated_sequence > 0),
  confirmed_sequence INTEGER NOT NULL DEFAULT 0 CHECK (confirmed_sequence >= 0),
  confirmed_relay_sequence INTEGER CHECK (
    (confirmed_sequence = 0 AND confirmed_relay_sequence IS NULL)
    OR (confirmed_sequence > 0 AND confirmed_relay_sequence > 0)
  ),
  confirmed_body_identity TEXT CHECK (
    (confirmed_sequence = 0 AND confirmed_body_identity IS NULL)
    OR (confirmed_sequence > 0 AND length(confirmed_body_identity) = 64)
  ),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0), authored_update_lane_sequence INTEGER
  CHECK (authored_update_lane_sequence IS NULL OR authored_update_lane_sequence > 0), authored_update_identity TEXT
  CHECK (authored_update_identity IS NULL OR length(authored_update_identity) = 64),
  CHECK (confirmed_sequence <= highest_allocated_sequence),
  PRIMARY KEY (scope_id, lane_id, protection_profile, author_device_id)
);

CREATE TABLE sync_mls_artifact_upload_outbox (
  upload_id TEXT PRIMARY KEY CHECK (length(trim(upload_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  commit_bytes BLOB NOT NULL CHECK (length(commit_bytes) > 0),
  welcome_target_device_id TEXT CHECK (
    welcome_target_device_id IS NULL OR length(trim(welcome_target_device_id)) > 0
  ),
  welcome_bytes BLOB CHECK (welcome_bytes IS NULL OR length(welcome_bytes) > 0),
  ratchet_tree_bytes BLOB CHECK (ratchet_tree_bytes IS NULL OR length(ratchet_tree_bytes) > 0),
  status TEXT NOT NULL CHECK (
    status IN ('pending', 'publishing', 'accepted', 'failed-retryable', 'failed-terminal')
  ),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_error_class TEXT CHECK (last_error_class IS NULL OR length(trim(last_error_class)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  accepted_at_unix_ms INTEGER CHECK (accepted_at_unix_ms IS NULL OR accepted_at_unix_ms >= created_at_unix_ms), removal_head_manifest BLOB
  CHECK (removal_head_manifest IS NULL OR length(removal_head_manifest) > 0),
  CHECK (
    (welcome_target_device_id IS NULL AND welcome_bytes IS NULL AND ratchet_tree_bytes IS NULL)
    OR (welcome_target_device_id IS NOT NULL AND welcome_bytes IS NOT NULL AND ratchet_tree_bytes IS NOT NULL)
  )
);

CREATE TABLE sync_mls_group_epochs (
  scope_id TEXT NOT NULL,
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  serialized_group_state BLOB NOT NULL CHECK (length(serialized_group_state) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (scope_id, epoch)
);

CREATE TABLE sync_mls_processed_commit_evidence (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  epoch INTEGER NOT NULL CHECK (epoch > 0),
  update_path_present INTEGER NOT NULL CHECK (update_path_present IN (0, 1)),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, epoch)
);

CREATE TABLE sync_native_receive_frontiers (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  lane_id TEXT NOT NULL CHECK (length(trim(lane_id)) > 0),
  author_device_id TEXT NOT NULL CHECK (length(trim(author_device_id)) > 0),
  contiguous_sequence INTEGER NOT NULL CHECK (contiguous_sequence >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0), highest_observed_sequence INTEGER NOT NULL DEFAULT 0
CHECK (highest_observed_sequence >= 0),
  PRIMARY KEY (scope_id, lane_id, author_device_id)
);

CREATE TABLE sync_native_receive_receipts (
  scope_id TEXT NOT NULL,
  lane_id TEXT NOT NULL,
  author_device_id TEXT NOT NULL,
  lane_sequence INTEGER NOT NULL CHECK (lane_sequence > 0),
  body_identity TEXT NOT NULL CHECK (length(body_identity) = 64),
  relay_sequence INTEGER NOT NULL CHECK (relay_sequence > 0),
  applied_at_unix_ms INTEGER NOT NULL CHECK (applied_at_unix_ms > 0),
  PRIMARY KEY (scope_id, lane_id, author_device_id, lane_sequence),
  UNIQUE (scope_id, lane_id, relay_sequence),
  FOREIGN KEY (scope_id, lane_id, author_device_id)
    REFERENCES sync_native_receive_frontiers (scope_id, lane_id, author_device_id)
    ON DELETE CASCADE
);

CREATE TABLE sync_outbox (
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
  document_sequence INTEGER CHECK (document_sequence IS NULL OR document_sequence > 0),
  local_update_sequence INTEGER CHECK (
    local_update_sequence IS NULL OR local_update_sequence > 0
  ),
  pending_payload BLOB CHECK (pending_payload IS NULL OR length(pending_payload) > 0),
  status TEXT NOT NULL CHECK (
    status IN ('pending', 'publishing', 'published', 'failed-retryable', 'failed')
  ),
  attempt_count INTEGER NOT NULL DEFAULT 0 CHECK (attempt_count >= 0),
  next_retry_unix_ms INTEGER CHECK (next_retry_unix_ms IS NULL OR next_retry_unix_ms > 0),
  last_error_class TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  published_at_unix_ms INTEGER CHECK (published_at_unix_ms IS NULL OR published_at_unix_ms > 0),
  published_relay_sequence INTEGER CHECK (
    published_relay_sequence IS NULL OR (
      published_relay_sequence > 0
      AND status = 'published'
    )
  ),
  claim_owner_id TEXT CHECK (
    claim_owner_id IS NULL OR (
      length(trim(claim_owner_id)) > 0
      AND length(CAST(claim_owner_id AS BLOB)) <= 128
      AND claim_owner_id NOT GLOB '*[^A-Za-z0-9._:-]*'
    )
  ), document_predecessor_update_identity TEXT
  CHECK (
    document_predecessor_update_identity IS NULL
    OR length(document_predecessor_update_identity) = 64
  ), document_update_identity TEXT
  CHECK (document_update_identity IS NULL OR length(document_update_identity) = 64),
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
      AND document_sequence IS NULL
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
      AND document_sequence IS NOT NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NULL
      AND envelope_kind IN ('snapshot', 'update')
    )
    OR (
      protection_profile = 'openmls-private-message'
      AND status != 'published'
      AND protected_body IS NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NULL
      AND native_logical_stream_id IS NOT NULL
      AND native_logical_kind IS NOT NULL
      AND logical_document_id IS NULL
      AND document_sequence IS NULL
      AND local_update_sequence IS NOT NULL
      AND pending_payload IS NOT NULL
    )
    OR (
      protection_profile = 'space-document-epoch'
      AND status != 'published'
      AND protected_body IS NULL
      AND document_nonce IS NULL
      AND relay_signed_header_json IS NULL
      AND author_device_id IS NOT NULL
      AND native_logical_stream_id IS NULL
      AND native_logical_kind IS NULL
      AND logical_document_id IS NOT NULL
      AND document_sequence IS NOT NULL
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
      AND document_sequence IS NULL
      AND envelope_kind IN ('control', 'snapshot', 'update')
      AND (
        (
          protected_body IS NOT NULL
          AND relay_signed_header_json IS NOT NULL
          AND author_device_id IS NOT NULL
          AND pending_payload IS NULL
        )
        OR (
          status != 'published'
          AND protected_body IS NULL
          AND relay_signed_header_json IS NULL
          AND author_device_id IS NULL
          AND local_update_sequence IS NOT NULL
          AND pending_payload IS NOT NULL
        )
      )
    )
  ),
  CHECK (envelope_kind != 'control' OR local_update_sequence IS NULL)
);

CREATE TABLE sync_participant_authority (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  removed_at_epoch INTEGER CHECK (removed_at_epoch IS NULL OR removed_at_epoch > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0), account_subject TEXT, member_state TEXT CHECK (member_state IS NULL OR member_state IN ('active', 'removed')), granted_at_epoch INTEGER CHECK (granted_at_epoch IS NULL OR granted_at_epoch > 0), role_label TEXT NOT NULL DEFAULT 'member' CHECK (role_label IN ('owner', 'admin', 'member', 'viewer')), role_history_json TEXT NOT NULL DEFAULT '[]', publish_authority TEXT NOT NULL DEFAULT 'allowed' CHECK (publish_authority IN ('allowed', 'denied')), publish_denied_at_epoch INTEGER CHECK (publish_denied_at_epoch IS NULL OR publish_denied_at_epoch > 0),
  PRIMARY KEY (scope_id, stream_id, participant_id)
);

CREATE TABLE sync_relay_history (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  history_generation TEXT NOT NULL CHECK (length(history_generation) > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id)
);

CREATE TABLE sync_stream_authority (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  accepted_epoch INTEGER NOT NULL CHECK (accepted_epoch > 0),
  active_snapshot_sequence INTEGER CHECK (active_snapshot_sequence IS NULL OR active_snapshot_sequence > 0),
  accepted_cursor_sequence INTEGER CHECK (accepted_cursor_sequence IS NULL OR accepted_cursor_sequence > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0), space_id TEXT, authority_frontier_id TEXT, frontier_epoch INTEGER CHECK (frontier_epoch IS NULL OR frontier_epoch > 0), snapshot_activation_sequence INTEGER CHECK (snapshot_activation_sequence IS NULL OR snapshot_activation_sequence > 0), snapshot_activated_frontier_id TEXT, snapshot_activated_frontier_epoch INTEGER CHECK (snapshot_activated_frontier_epoch IS NULL OR snapshot_activated_frontier_epoch > 0), native_repair_anchor_relay_sequence INTEGER
CHECK (
  native_repair_anchor_relay_sequence IS NULL
  OR native_repair_anchor_relay_sequence >= 0
), native_repair_accepted_cursor_sequence INTEGER
CHECK (
  native_repair_accepted_cursor_sequence IS NULL
  OR native_repair_accepted_cursor_sequence > 0
), native_repair_attempted_at_unix_ms INTEGER
CHECK (
  native_repair_attempted_at_unix_ms IS NULL
  OR native_repair_attempted_at_unix_ms > 0
), native_repair_retry_after_unix_ms INTEGER
CHECK (
  native_repair_retry_after_unix_ms IS NULL
  OR native_repair_retry_after_unix_ms > native_repair_attempted_at_unix_ms
), native_repair_diagnostic_state TEXT
CHECK (
  (
    native_repair_diagnostic_state IS NULL
    AND native_repair_anchor_relay_sequence IS NULL
    AND native_repair_accepted_cursor_sequence IS NULL
    AND native_repair_attempted_at_unix_ms IS NULL
    AND native_repair_retry_after_unix_ms IS NULL
  )
  OR (
    native_repair_diagnostic_state = 'no-progress'
    AND native_repair_anchor_relay_sequence IS NOT NULL
    AND native_repair_accepted_cursor_sequence IS NOT NULL
    AND native_repair_attempted_at_unix_ms IS NOT NULL
    AND native_repair_retry_after_unix_ms IS NOT NULL
  )
), lane_bootstrap_scan_epoch INTEGER
CHECK (lane_bootstrap_scan_epoch IS NULL OR lane_bootstrap_scan_epoch > 0), lane_bootstrap_scan_after_relay_sequence INTEGER
CHECK (
  lane_bootstrap_scan_after_relay_sequence IS NULL
  OR lane_bootstrap_scan_after_relay_sequence > 0
), lane_bootstrap_candidate_relay_sequence INTEGER
CHECK (
  lane_bootstrap_candidate_relay_sequence IS NULL
  OR lane_bootstrap_candidate_relay_sequence > 0
), native_repair_no_progress_count INTEGER
CHECK (
  native_repair_no_progress_count IS NULL
  OR native_repair_no_progress_count > 0
), lane_bootstrap_saw_pre_admission_epoch_row INTEGER
CHECK (
  lane_bootstrap_saw_pre_admission_epoch_row IS NULL
  OR lane_bootstrap_saw_pre_admission_epoch_row IN (0, 1)
), document_bootstrap_admission_epoch INTEGER
CHECK (
  document_bootstrap_admission_epoch IS NULL
  OR document_bootstrap_admission_epoch > 0
), document_bootstrap_required_native_relay_sequence INTEGER
CHECK (
  document_bootstrap_required_native_relay_sequence IS NULL
  OR document_bootstrap_required_native_relay_sequence > 0
), document_bootstrap_completed_artifact_identity TEXT
CHECK (
  document_bootstrap_completed_artifact_identity IS NULL
  OR length(document_bootstrap_completed_artifact_identity) = 64
), CHECK (
  (document_bootstrap_admission_epoch IS NULL)
  = (document_bootstrap_required_native_relay_sequence IS NULL)
), CHECK (
  document_bootstrap_completed_artifact_identity IS NULL
  OR document_bootstrap_required_native_relay_sequence IS NOT NULL
),
  PRIMARY KEY (scope_id, stream_id)
);

CREATE TABLE sync_stream_compromise_policy (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  revocation_policy_kind TEXT NOT NULL
    CHECK (revocation_policy_kind IN ('normal_removal', 'compromise_revocation')),
  compromise_handling_mode TEXT NOT NULL
    CHECK (compromise_handling_mode IN ('deny', 'quarantine')),
  compromised_participant_id TEXT,
  compromised_device_id TEXT,
  compromise_frontier_id TEXT,
  compromise_frontier_epoch INTEGER
    CHECK (compromise_frontier_epoch IS NULL OR compromise_frontier_epoch > 0),
  device_sequence_frontier_device_id TEXT,
  device_sequence_frontier_frontier_id TEXT,
  device_sequence_frontier_frontier_epoch INTEGER
    CHECK (
      device_sequence_frontier_frontier_epoch IS NULL
      OR device_sequence_frontier_frontier_epoch > 0
    ),
  device_sequence_frontier_last_allowed_sequence INTEGER
    CHECK (
      device_sequence_frontier_last_allowed_sequence IS NULL
      OR device_sequence_frontier_last_allowed_sequence > 0
    ),
  quarantined_participant_id TEXT,
  quarantined_device_id TEXT,
  quarantined_authority_frontier_id TEXT,
  quarantined_frontier_epoch INTEGER
    CHECK (quarantined_frontier_epoch IS NULL OR quarantined_frontier_epoch > 0),
  quarantined_sequence INTEGER
    CHECK (quarantined_sequence IS NULL OR quarantined_sequence > 0),
  quarantined_recorded_at_unix_ms INTEGER
    CHECK (
      quarantined_recorded_at_unix_ms IS NULL
      OR quarantined_recorded_at_unix_ms > 0
    ),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  CHECK (
    (compromised_participant_id IS NULL AND compromised_device_id IS NULL
      AND compromise_frontier_id IS NULL AND compromise_frontier_epoch IS NULL)
    OR
    (compromised_participant_id IS NOT NULL AND compromised_device_id IS NOT NULL
      AND compromise_frontier_id IS NOT NULL AND compromise_frontier_epoch IS NOT NULL)
  ),
  CHECK (
    (device_sequence_frontier_device_id IS NULL AND device_sequence_frontier_frontier_id IS NULL
      AND device_sequence_frontier_frontier_epoch IS NULL
      AND device_sequence_frontier_last_allowed_sequence IS NULL)
    OR
    (device_sequence_frontier_device_id IS NOT NULL
      AND device_sequence_frontier_frontier_id IS NOT NULL
      AND device_sequence_frontier_frontier_epoch IS NOT NULL
      AND device_sequence_frontier_last_allowed_sequence IS NOT NULL)
  ),
  CHECK (
    (quarantined_participant_id IS NULL AND quarantined_device_id IS NULL
      AND quarantined_authority_frontier_id IS NULL AND quarantined_frontier_epoch IS NULL
      AND quarantined_sequence IS NULL AND quarantined_recorded_at_unix_ms IS NULL)
    OR
    (quarantined_participant_id IS NOT NULL AND quarantined_device_id IS NOT NULL
      AND quarantined_authority_frontier_id IS NOT NULL AND quarantined_frontier_epoch IS NOT NULL
      AND quarantined_sequence IS NOT NULL AND quarantined_recorded_at_unix_ms IS NOT NULL)
  ),
  FOREIGN KEY (scope_id, stream_id)
    REFERENCES sync_stream_authority(scope_id, stream_id)
    ON DELETE CASCADE,
  PRIMARY KEY (scope_id, stream_id)
);

CREATE TABLE sync_stream_head_attestation_suspicion (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  source_device_id TEXT NOT NULL CHECK (length(trim(source_device_id)) > 0),
  reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, source_device_id)
);

CREATE TABLE sync_stream_head_observation (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  source_device_id TEXT NOT NULL CHECK (length(trim(source_device_id)) > 0),
  observed_device_id TEXT NOT NULL CHECK (length(trim(observed_device_id)) > 0),
  highest_seen_sequence INTEGER NOT NULL CHECK (highest_seen_sequence > 0),
  contiguous_frontier_sequence INTEGER NOT NULL CHECK (contiguous_frontier_sequence >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, source_device_id, observed_device_id)
);

CREATE TABLE sync_stream_head_vector (
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  device_id TEXT NOT NULL CHECK (length(trim(device_id)) > 0),
  highest_seen_sequence INTEGER NOT NULL CHECK (highest_seen_sequence > 0),
  contiguous_frontier_sequence INTEGER NOT NULL CHECK (contiguous_frontier_sequence >= 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (scope_id, stream_id, device_id)
);

CREATE TABLE trust_pin_alarm_events (
  alarm_id TEXT PRIMARY KEY CHECK (length(trim(alarm_id)) > 0),
  owner_account_subject TEXT NOT NULL CHECK (length(trim(owner_account_subject)) > 0),
  subject_account_id TEXT NOT NULL CHECK (length(trim(subject_account_id)) > 0),
  active_entry_id TEXT NOT NULL CHECK (length(trim(active_entry_id)) > 0),
  quarantine_entry_id TEXT NOT NULL CHECK (length(trim(quarantine_entry_id)) > 0),
  alarm_kind TEXT NOT NULL CHECK (alarm_kind IN ('conflicting-binding-key-quarantined')),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  CHECK (active_entry_id <> quarantine_entry_id)
);

CREATE TABLE trust_pin_entries (
  append_sequence INTEGER PRIMARY KEY AUTOINCREMENT,
  entry_id TEXT NOT NULL UNIQUE CHECK (length(trim(entry_id)) > 0),
  owner_account_subject TEXT NOT NULL CHECK (length(trim(owner_account_subject)) > 0),
  subject_account_id TEXT NOT NULL CHECK (length(trim(subject_account_id)) > 0),
  subject_clerk_subject_id TEXT NOT NULL CHECK (length(trim(subject_clerk_subject_id)) > 0),
  account_binding_public_key BLOB NOT NULL CHECK (length(account_binding_public_key) > 0),
  last_accepted_authority_generation INTEGER NOT NULL CHECK (last_accepted_authority_generation > 0),
  trust_source TEXT NOT NULL CHECK (trust_source IN ('provider-asserted', 'member-vouched', 'manually-verified')),
  status TEXT NOT NULL CHECK (status IN ('active', 'quarantined')),
  event_kind TEXT NOT NULL CHECK (event_kind IN ('introduced', 'confirmed', 'recovery-observed', 'conflict-quarantined', 'reapproved')),
  supersedes_entry_id TEXT,
  conflict_with_entry_id TEXT,
  provenance_timestamp_unix_ms INTEGER NOT NULL CHECK (provenance_timestamp_unix_ms > 0),
  originating_flow TEXT NOT NULL CHECK (length(trim(originating_flow)) > 0),
  evidence_artifact BLOB NOT NULL CHECK (length(evidence_artifact) > 0),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  CHECK (
    (status = 'quarantined' AND conflict_with_entry_id IS NOT NULL AND length(trim(conflict_with_entry_id)) > 0)
    OR (status = 'active')
  )
);

CREATE TABLE trust_recovery_notices (
  notice_id TEXT PRIMARY KEY,
  owner_account_subject TEXT NOT NULL,
  subject_account_id TEXT NOT NULL,
  notice_kind TEXT NOT NULL CHECK (
    notice_kind IN (
      'shared-group-owner-recovery-observed',
      'own-account-uninitiated-generation-bump',
      'degraded-trust-rapid-successive-bumps'
    )
  ),
  authority_generation INTEGER NOT NULL CHECK (authority_generation > 0),
  recovery_pin_entry_id TEXT NOT NULL REFERENCES trust_pin_entries(entry_id),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0)
);

CREATE TABLE vault_account_binding (
  vault_id TEXT PRIMARY KEY REFERENCES vault_metadata(vault_id) ON DELETE CASCADE,
  account_subject TEXT NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE vault_backup_configuration (
  vault_lineage_id TEXT PRIMARY KEY CHECK (length(trim(vault_lineage_id)) > 0),
  account_binding_id TEXT NOT NULL CHECK (length(trim(account_binding_id)) > 0),
  root_generation INTEGER NOT NULL CHECK (root_generation > 0),
  vault_root_wrap_json TEXT NOT NULL CHECK (json_valid(vault_root_wrap_json)),
  phrase_recovery_wrap_json TEXT NOT NULL CHECK (json_valid(phrase_recovery_wrap_json)),
  next_backup_generation INTEGER NOT NULL CHECK (next_backup_generation > 0),
  enabled_at_unix_ms INTEGER NOT NULL CHECK (enabled_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= enabled_at_unix_ms)
);

CREATE TABLE vault_backup_generation_request_aliases (
  request_backup_id TEXT PRIMARY KEY CHECK (length(trim(request_backup_id)) > 0),
  canonical_backup_id TEXT NOT NULL REFERENCES vault_backup_generations(backup_id) ON UPDATE CASCADE ON DELETE CASCADE,
  vault_lineage_id TEXT NOT NULL CHECK (length(trim(vault_lineage_id)) > 0),
  request_kind TEXT NOT NULL CHECK (request_kind IN ('automatic', 'manual', 'backup-now')),
  notification_id TEXT NOT NULL CHECK (length(trim(notification_id)) > 0)
);

CREATE TABLE vault_backup_generations (
  backup_id TEXT PRIMARY KEY CHECK (length(trim(backup_id)) > 0),
  vault_lineage_id TEXT NOT NULL REFERENCES vault_backup_configuration(vault_lineage_id) ON DELETE CASCADE,
  backup_generation INTEGER NOT NULL CHECK (backup_generation > 0),
  request_kind TEXT NOT NULL CHECK (request_kind IN ('automatic', 'manual', 'backup-now')),
  lifecycle_state TEXT NOT NULL CHECK (lifecycle_state IN (
    'requested',
    'waiting-for-settle',
    'capturing',
    'interrupted-needs-unlock',
    'sealed-local',
    'upload-authorized',
    'uploading',
    'provider-verified',
    'active',
    'quota-blocked',
    'failed'
  )),
  notification_id TEXT NOT NULL UNIQUE CHECK (length(trim(notification_id)) > 0),
  protected_through_unix_ms INTEGER CHECK (protected_through_unix_ms IS NULL OR protected_through_unix_ms > 0),
  sealed_envelope BLOB,
  sealed_size_bytes INTEGER CHECK (sealed_size_bytes IS NULL OR sealed_size_bytes > 0),
  sealed_sha256 TEXT CHECK (sealed_sha256 IS NULL OR length(sealed_sha256) = 64),
  public_reason TEXT,
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms >= created_at_unix_ms),
  UNIQUE (vault_lineage_id, backup_generation),
  CHECK (
    (lifecycle_state IN ('sealed-local', 'upload-authorized', 'uploading', 'provider-verified', 'active', 'quota-blocked')
      AND sealed_envelope IS NOT NULL
      AND sealed_size_bytes = length(sealed_envelope)
      AND sealed_sha256 IS NOT NULL
      AND protected_through_unix_ms IS NOT NULL)
    OR
    (lifecycle_state NOT IN ('sealed-local', 'upload-authorized', 'uploading', 'provider-verified', 'active', 'quota-blocked')
      AND sealed_envelope IS NULL
      AND sealed_size_bytes IS NULL
      AND sealed_sha256 IS NULL)
  )
);

CREATE TABLE vault_backup_recovery_journal (
  recovery_attempt_id TEXT PRIMARY KEY CHECK (length(trim(recovery_attempt_id)) > 0),
  prior_device_id TEXT NOT NULL CHECK (length(trim(prior_device_id)) > 0),
  replacement_request_json TEXT NOT NULL CHECK (length(trim(replacement_request_json)) > 0),
  space_frontiers_json TEXT NOT NULL CHECK (length(trim(space_frontiers_json)) > 0),
  recovery_link_continuation_json TEXT,
  lifecycle_state TEXT NOT NULL CHECK (
    lifecycle_state IN ('replacement-prepared', 'credential-installed', 'settling', 'complete')
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  CHECK (
    (lifecycle_state = 'replacement-prepared'
      AND recovery_link_continuation_json IS NOT NULL
      AND length(trim(recovery_link_continuation_json)) > 0)
    OR
    (lifecycle_state <> 'replacement-prepared'
      AND recovery_link_continuation_json IS NULL)
  )
);

CREATE TABLE vault_backup_recovery_pending_updates (
  recovery_attempt_id TEXT NOT NULL CHECK (length(trim(recovery_attempt_id)) > 0),
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  stream_id TEXT NOT NULL CHECK (length(trim(stream_id)) > 0),
  applied_sequence INTEGER NOT NULL CHECK (applied_sequence > 0),
  authored_envelope_json TEXT NOT NULL CHECK (length(trim(authored_envelope_json)) > 0),
  opaque_update_sha256 TEXT NOT NULL CHECK (length(opaque_update_sha256) = 64),
  PRIMARY KEY (recovery_attempt_id, scope_id, stream_id, applied_sequence)
);

CREATE TABLE vault_backup_recovery_preparation (
  recovery_attempt_id TEXT PRIMARY KEY CHECK (length(trim(recovery_attempt_id)) > 0),
  prior_device_id TEXT NOT NULL CHECK (length(trim(prior_device_id)) > 0),
  space_frontiers_json TEXT NOT NULL CHECK (length(trim(space_frontiers_json)) > 0),
  recovery_link_continuation_json TEXT NOT NULL CHECK (
    length(trim(recovery_link_continuation_json)) > 0
  ),
  created_at_unix_ms INTEGER NOT NULL CHECK (created_at_unix_ms > 0)
);

CREATE TABLE vault_backup_recovery_space_journal (
  recovery_attempt_id TEXT NOT NULL,
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  recovery_state TEXT NOT NULL CHECK (
    recovery_state IN (
      'pending', 'ordinary-admission-required', 'recovery-commit-pending',
      'current', 'denied', 'history-unavailable', 'unavailable'
    )
  ),
  request_id TEXT,
  public_reason TEXT,
  recovery_epoch INTEGER CHECK (recovery_epoch IS NULL OR recovery_epoch > 0),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0),
  PRIMARY KEY (recovery_attempt_id, space_id),
  FOREIGN KEY (recovery_attempt_id)
    REFERENCES vault_backup_recovery_journal(recovery_attempt_id)
    ON DELETE CASCADE,
  CHECK (request_id IS NULL OR length(trim(request_id)) > 0),
  CHECK (public_reason IS NULL OR length(trim(public_reason)) > 0)
);

CREATE TABLE vault_backup_space_frontiers (
  backup_id TEXT NOT NULL REFERENCES vault_backup_generations(backup_id) ON DELETE CASCADE,
  space_id TEXT NOT NULL CHECK (length(trim(space_id)) > 0),
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  authority_epoch INTEGER NOT NULL CHECK (authority_epoch > 0),
  accepted_epoch INTEGER NOT NULL CHECK (accepted_epoch > 0),
  accepted_cursor_sequence INTEGER NOT NULL CHECK (accepted_cursor_sequence >= 0),
  relay_history_generation TEXT NOT NULL CHECK (length(trim(relay_history_generation)) > 0),
  freshness_state TEXT NOT NULL CHECK (freshness_state IN ('current', 'stale')),
  stale_at_unix_ms INTEGER,
  PRIMARY KEY (backup_id, space_id),
  CHECK (accepted_epoch <= authority_epoch),
  CHECK ((freshness_state = 'current' AND stale_at_unix_ms IS NULL)
    OR (freshness_state = 'stale' AND stale_at_unix_ms IS NOT NULL))
);

CREATE TABLE vault_bootstrap_manifest_state (
  vault_id TEXT PRIMARY KEY REFERENCES vault_metadata(vault_id) ON DELETE CASCADE,
  manifest_generation INTEGER NOT NULL,
  lineage_id TEXT NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE vault_device_binding (
  vault_id TEXT PRIMARY KEY REFERENCES vault_metadata(vault_id) ON DELETE CASCADE,
  device_binding_id TEXT NOT NULL,
  provider_kind TEXT NOT NULL,
  portability_class TEXT NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE vault_metadata (
  vault_id TEXT PRIMARY KEY,
  schema_version INTEGER NOT NULL,
  created_at_unix_ms INTEGER NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE vault_session_checkpoints (
  vault_id TEXT PRIMARY KEY REFERENCES vault_metadata(vault_id) ON DELETE CASCADE,
  lock_state TEXT NOT NULL,
  last_unlock_at_unix_ms INTEGER,
  last_lock_reason TEXT,
  updated_at_unix_ms INTEGER NOT NULL
);

CREATE TABLE vault_workspace_grants (
  vault_id TEXT NOT NULL REFERENCES vault_metadata(vault_id) ON DELETE CASCADE,
  space_id TEXT,
  scope_id TEXT NOT NULL,
  stream_id TEXT NOT NULL,
  account_subject TEXT NOT NULL,
  participant_id TEXT NOT NULL,
  device_id TEXT NOT NULL,
  accepted_epoch INTEGER NOT NULL,
  grant_epoch INTEGER NOT NULL,
  grant_state TEXT NOT NULL,
  updated_at_unix_ms INTEGER NOT NULL,
  PRIMARY KEY (vault_id, scope_id, stream_id)
);

CREATE INDEX background_cleanup_marker_kind_idx
  ON background_cleanup_markers (marker_kind, resource_id);

CREATE INDEX background_notification_workspace_state_idx
  ON background_notification_journal (workspace_id, notification_state, notification_id);

CREATE INDEX background_reminder_intent_workspace_due_idx
  ON background_reminder_intents (workspace_id, remind_at, intent_id);

CREATE INDEX background_reminder_intent_workspace_reminder_idx
  ON background_reminder_intents (workspace_id, reminder_id, schedule_generation);

CREATE UNIQUE INDEX background_reminder_schedule_notification_idx
  ON background_reminder_schedule_registrations (notification_id);

CREATE INDEX background_reminder_schedule_workspace_idx
  ON background_reminder_schedule_registrations (workspace_id, reminder_id, registration_state);

CREATE UNIQUE INDEX clerk_key_history_entries_hash_idx
  ON clerk_key_history_entries(issuer_url, jwks_snapshot_sha256);

CREATE INDEX clerk_key_history_entries_issuer_idx
  ON clerk_key_history_entries(issuer_url, captured_at_unix_ms, entry_id);

CREATE INDEX direct_clerk_jwk_trust_issuer_idx
  ON direct_clerk_jwk_trust(issuer_url, kid, trusted_at_unix_ms, key_history_entry_id);

CREATE INDEX document_plaintext_rows_document_idx
  ON document_plaintext_search_rows (workspace_id, document_id);

CREATE INDEX document_plaintext_rows_scope_idx
  ON document_plaintext_search_rows (workspace_id, space_id, source_project_id);

CREATE INDEX idx_authority_grant_provenance_space
  ON authority_grant_provenance(space_id, provenance_id);

CREATE INDEX idx_deleted_surface_streams_binding
    ON deleted_surface_streams(scope_id, binding_key);

CREATE INDEX idx_delivered_invite_relay_material_claim_handle
  ON delivered_invite_relay_material(recipient_claim_handle, materialized_at_unix_ms, invite_id);

CREATE INDEX idx_device_admission_approval_space
  ON device_admission_approval(space_id, approval_id);

CREATE INDEX idx_device_admission_request_space
  ON device_admission_request(space_id, request_id);

CREATE INDEX idx_file_access_sessions_file_id
  ON file_access_sessions (file_id);

CREATE INDEX idx_file_encryption_frames_revision_index
  ON file_encryption_frames (file_id, revision_id, frame_index);

CREATE INDEX idx_file_folder_nodes_space_parent
  ON file_folder_nodes(space_id, parent_folder_id);

CREATE UNIQUE INDEX idx_file_folder_nodes_space_root
  ON file_folder_nodes(space_id)
  WHERE parent_folder_id IS NULL;

CREATE INDEX idx_file_key_wrap_records_scope_epoch
  ON file_key_wrap_records (scope_id, wrap_epoch, wrap_generation);

CREATE INDEX idx_file_manifest_rows_space_folder
         ON file_manifest_rows(space_id, parent_folder_id, updated_at_unix_ms DESC, file_id);

CREATE INDEX idx_file_manifest_rows_workspace_scope
  ON file_manifest_rows (workspace_id, space_id, source_project_id);

CREATE INDEX idx_file_manifest_tombstones_state
  ON file_manifest_tombstones (state, next_retry_after_unix_ms, updated_at_unix_ms);

CREATE INDEX idx_file_project_associations_file
  ON file_project_associations(file_id, project_id);

CREATE INDEX idx_file_project_associations_space_project
  ON file_project_associations(space_id, project_id, file_id);

CREATE INDEX idx_file_search_rows_file
  ON file_search_rows (workspace_id, file_id);

CREATE INDEX idx_file_search_rows_scope_file
  ON file_search_rows (scope_id, file_id);

CREATE INDEX idx_file_search_rows_workspace_scope
  ON file_search_rows (workspace_id, space_id, source_project_id);

CREATE UNIQUE INDEX idx_file_tree_file_node_mappings_node
  ON file_tree_file_node_mappings(node_id);

CREATE UNIQUE INDEX idx_file_tree_nodes_node_id
  ON file_tree_nodes(node_id);

CREATE INDEX idx_file_tree_nodes_parent
  ON file_tree_nodes(space_id, parent_node_id, node_id);

CREATE UNIQUE INDEX idx_file_tree_nodes_space_file
  ON file_tree_nodes(space_id, file_id)
  WHERE file_id IS NOT NULL;

CREATE UNIQUE INDEX idx_file_tree_nodes_space_folder
  ON file_tree_nodes(space_id, legacy_folder_id)
  WHERE legacy_folder_id IS NOT NULL;

CREATE UNIQUE INDEX idx_file_tree_nodes_space_root
  ON file_tree_nodes(space_id)
  WHERE node_kind = 'space_root';

CREATE UNIQUE INDEX idx_file_tree_nodes_space_trash
  ON file_tree_nodes(space_id)
  WHERE node_kind = 'trash';

CREATE INDEX idx_file_tree_operations_stream_sequence
  ON file_tree_operations(space_id, stream_id, envelope_sequence, admitted_at_unix_ms);

CREATE INDEX idx_file_tree_snapshot_publications_stream_frontier
  ON file_tree_snapshot_publications(space_id, stream_id, frontier_counter, frontier_actor_id);

CREATE INDEX idx_file_tree_snapshots_latest
  ON file_tree_snapshots(space_id, stream_id, snapshot_sequence DESC);

CREATE INDEX idx_file_upload_jobs_file_revision
  ON file_upload_jobs (file_id, revision_id);

CREATE INDEX idx_file_upload_jobs_state
  ON file_upload_jobs (state, updated_at_unix_ms);

CREATE INDEX idx_host_project_structure_space_order
  ON host_project_structure(space_id, visible_order, project_id);

CREATE INDEX idx_host_space_structure_visible
  ON host_space_structure(is_visible, space_id);

CREATE INDEX idx_invite_authority_pending_claim_handle
  ON invite_authority(invite_state, intended_recipient_claim_handle, expires_at_unix_ms);

CREATE INDEX idx_invite_authority_space
  ON invite_authority(space_id, invite_id);

CREATE INDEX idx_invite_relay_package_upload_outbox_claim
  ON invite_relay_package_upload_outbox(status, next_retry_unix_ms, created_at_unix_ms, upload_id);

CREATE INDEX idx_invite_relay_package_upload_outbox_invite
  ON invite_relay_package_upload_outbox(invite_id, package_kind, status, created_at_unix_ms);

CREATE INDEX idx_local_openmls_key_package_state_device
  ON local_openmls_key_package_state(account_subject, device_id, device_binding_id);

CREATE INDEX idx_local_surface_bindings_stream
    ON local_surface_bindings(scope_id, stream_id);

CREATE INDEX idx_membership_lifecycle_evidence_stalled
  ON membership_lifecycle_evidence(updated_at_unix_ms)
  WHERE (completed_milestones & 2048) = 0;

CREATE INDEX idx_search_metadata_rows_workspace_scope
  ON search_metadata_rows (workspace_id, entity_kind, space_id, source_project_id);

CREATE UNIQUE INDEX idx_space_authority_sync_locator
  ON space_authority(sync_scope_id, sync_stream_id);

CREATE INDEX idx_space_device_authority_space
          ON space_device_authority(space_id, device_id);

CREATE UNIQUE INDEX idx_space_device_binding_uniqueness
          ON space_device_authority(space_id, device_binding_id)
          WHERE device_state = 'active';

CREATE UNIQUE INDEX idx_space_device_live_device
          ON space_device_authority(space_id, device_id)
          WHERE device_state = 'active';

CREATE UNIQUE INDEX idx_space_device_recovery_events_one_pending_per_space
  ON space_device_recovery_events(space_id)
  WHERE canonical_relay_sequence IS NULL;

CREATE INDEX idx_space_device_recovery_events_space_epoch
  ON space_device_recovery_events(space_id, recovery_epoch DESC);

CREATE INDEX idx_space_member_authority_space
  ON space_member_authority(space_id, participant_id);

CREATE INDEX idx_space_member_display_profiles_account
  ON space_member_display_profiles(space_id, account_subject);

CREATE UNIQUE INDEX idx_space_signing_key_uniqueness
          ON space_device_authority(space_id, signing_public_key)
          WHERE device_state = 'active';

CREATE UNIQUE INDEX idx_sync_device_authority_live_binding
          ON sync_device_authority(scope_id, stream_id, device_binding_id)
          WHERE device_state = 'active';

CREATE UNIQUE INDEX idx_sync_device_authority_live_device
          ON sync_device_authority(scope_id, stream_id, device_id)
          WHERE device_state = 'active';

CREATE UNIQUE INDEX idx_sync_device_authority_live_signing_key
          ON sync_device_authority(scope_id, stream_id, signing_public_key)
          WHERE device_state = 'active';

CREATE INDEX idx_sync_device_authority_scope_stream
          ON sync_device_authority(scope_id, stream_id);

CREATE INDEX idx_sync_keying_epochs_scope_stream_epoch
              ON sync_keying_epochs(scope_id, stream_id, epoch DESC);

CREATE INDEX idx_sync_mls_artifact_upload_outbox_claim
  ON sync_mls_artifact_upload_outbox(space_id, status, next_retry_unix_ms, created_at_unix_ms);

CREATE INDEX idx_sync_mls_artifact_upload_outbox_stream_epoch
  ON sync_mls_artifact_upload_outbox(scope_id, stream_id, epoch);

CREATE INDEX idx_sync_mls_group_epochs_scope_epoch
  ON sync_mls_group_epochs(scope_id, epoch DESC);

CREATE INDEX idx_sync_participant_authority_scope_stream
  ON sync_participant_authority(scope_id, stream_id);

CREATE INDEX idx_sync_stream_authority_scope_stream
  ON sync_stream_authority(scope_id, stream_id);

CREATE INDEX idx_sync_stream_compromise_policy_scope_stream
  ON sync_stream_compromise_policy(scope_id, stream_id);

CREATE INDEX idx_sync_stream_head_observation_scope_stream
  ON sync_stream_head_observation(scope_id, stream_id);

CREATE INDEX idx_sync_stream_head_vector_scope_stream
  ON sync_stream_head_vector(scope_id, stream_id);

CREATE INDEX idx_trust_recovery_notices_subject
  ON trust_recovery_notices(owner_account_subject, subject_account_id, created_at_unix_ms);

CREATE INDEX idx_vault_backup_generation_request_aliases_canonical
  ON vault_backup_generation_request_aliases(canonical_backup_id);

CREATE INDEX idx_vault_backup_generations_lineage_state
  ON vault_backup_generations(vault_lineage_id, lifecycle_state, backup_generation DESC);

CREATE INDEX idx_vault_workspace_grants_space_scope_state
  ON vault_workspace_grants(space_id, scope_id, grant_state);

CREATE INDEX idx_vault_workspace_grants_vault_scope_stream
  ON vault_workspace_grants(vault_id, scope_id, stream_id);

CREATE UNIQUE INDEX local_device_authority_keys_public_key_idx
  ON local_device_authority_keys(signing_public_key);

CREATE UNIQUE INDEX local_device_identity_certificates_identity_key_idx
  ON local_device_identity_certificates(device_identity_public_key);

CREATE UNIQUE INDEX local_device_identity_certificates_leaf_key_idx
  ON local_device_identity_certificates(mls_leaf_signing_public_key);

CREATE INDEX opaque_update_mutation_ledger_stream_idx
  ON opaque_update_mutation_ledger (scope_id, stream_id, sequence);

CREATE UNIQUE INDEX opaque_updates_one_document_baseline_manifest_per_epoch
ON opaque_updates (
  scope_id,
  stream_id,
  substr(
    origin_id,
    1,
    length('space-document-baseline-artifact:')
      + instr(
          substr(origin_id, length('space-document-baseline-artifact:') + 1),
          ':'
        )
  )
)
WHERE origin_id LIKE 'space-document-baseline-artifact:%:%:0';

CREATE INDEX opaque_updates_replay_idx
  ON opaque_updates (scope_id, stream_id, sequence);

CREATE INDEX read_items_parent_idx
  ON read_items (workspace_id, parent_item_id);

CREATE INDEX read_items_project_idx
  ON read_items (workspace_id, space_id, source_project_id);

CREATE INDEX read_items_space_kind_updated_idx
  ON read_items (workspace_id, space_id, item_kind, updated_at DESC);

CREATE INDEX read_notifications_user_unread_idx
  ON read_notifications (workspace_id, user_scope_id, read_at, created_at DESC);

CREATE INDEX shell_mutation_ledger_ack_idx
  ON shell_mutation_ledger (acknowledged_at_unix_ms, committed_at_unix_ms);

CREATE INDEX space_membership_reconciliation_outbox_ready_idx
  ON space_membership_reconciliation_outbox (status, next_retry_unix_ms, created_at_unix_ms);

CREATE INDEX space_membership_reconciliation_outbox_space_idx
  ON space_membership_reconciliation_outbox (space_id, status, resulting_epoch);

CREATE INDEX space_membership_relay_roster_members_space_idx
  ON space_membership_relay_roster_members (space_id, role, member_state);

CREATE UNIQUE INDEX sync_document_historical_pending_lane_sequence_unique_idx
         ON sync_document_historical_pending_updates (
           scope_id,
           lane_id,
           author_device_id,
           device_admission_epoch,
           lane_sequence
         );

CREATE UNIQUE INDEX sync_document_historical_pending_predecessor_unique_idx
  ON sync_document_historical_pending_updates (
    scope_id,
    lane_id,
    author_device_id,
    device_admission_epoch,
    predecessor_update_identity
  )
  WHERE predecessor_update_identity IS NOT NULL;

CREATE UNIQUE INDEX sync_document_historical_pending_root_unique_idx
  ON sync_document_historical_pending_updates (
    scope_id,
    lane_id,
    author_device_id,
    device_admission_epoch
  )
  WHERE predecessor_update_identity IS NULL;

CREATE UNIQUE INDEX sync_document_lane_receive_update_identity_unique_idx
  ON sync_document_lane_receive_receipts (
    scope_id,
    lane_id,
    author_device_id,
    device_admission_epoch,
    update_identity
  )
  WHERE update_identity IS NOT NULL;

CREATE UNIQUE INDEX sync_document_lane_receive_update_predecessor_unique_idx
  ON sync_document_lane_receive_receipts (
    scope_id,
    lane_id,
    author_device_id,
    device_admission_epoch,
    predecessor_update_identity
  )
  WHERE predecessor_update_identity IS NOT NULL;

CREATE UNIQUE INDEX sync_document_lane_receive_update_root_unique_idx
  ON sync_document_lane_receive_receipts (
    scope_id,
    lane_id,
    author_device_id,
    device_admission_epoch
  )
  WHERE update_identity IS NOT NULL
    AND predecessor_update_identity IS NULL;

CREATE INDEX sync_document_receive_state_lane_idx
  ON sync_document_receive_state (scope_id, lane_id, logical_document_id);

CREATE UNIQUE INDEX sync_outbox_authored_lane_sequence_unique_idx
  ON sync_outbox (
    scope_id,
    stream_id,
    protection_profile,
    author_device_id,
    lane_sequence
  )
  WHERE author_device_id IS NOT NULL;

CREATE INDEX sync_outbox_claim_owner_idx
  ON sync_outbox (claim_owner_id, status, id);

CREATE INDEX sync_outbox_control_predecessor_idx
  ON sync_outbox (scope_id, envelope_kind, status, id);

CREATE UNIQUE INDEX sync_outbox_document_sequence_unique_idx
  ON sync_outbox (scope_id, logical_document_id, author_device_id, document_sequence)
  WHERE logical_document_id IS NOT NULL;

CREATE UNIQUE INDEX sync_outbox_local_update_unique_idx
  ON sync_outbox (
    scope_id,
    COALESCE(native_logical_stream_id, stream_id),
    COALESCE(logical_document_id, ''),
    local_update_sequence
  )
  WHERE local_update_sequence IS NOT NULL;

CREATE INDEX sync_outbox_logical_document_idx
  ON sync_outbox (scope_id, logical_document_id, id)
  WHERE logical_document_id IS NOT NULL;

CREATE INDEX sync_outbox_published_lane_pacing_idx
  ON sync_outbox (scope_id, stream_id, protection_profile, author_device_id, lane_sequence)
  WHERE status = 'published';

CREATE INDEX sync_outbox_published_prune_idx
  ON sync_outbox (status, published_at_unix_ms, id);

CREATE INDEX sync_outbox_ready_idx
  ON sync_outbox (status, next_retry_unix_ms, id);

CREATE UNIQUE INDEX sync_outbox_relay_receipt_unique_idx
  ON sync_outbox (scope_id, stream_id, published_relay_sequence)
  WHERE published_relay_sequence IS NOT NULL;

CREATE INDEX sync_outbox_stream_idx
  ON sync_outbox (scope_id, stream_id, epoch, lane_sequence);

CREATE INDEX sync_outbox_terminal_prune_idx
  ON sync_outbox (status, updated_at_unix_ms, id);

CREATE INDEX trust_pin_alarm_events_subject_idx
  ON trust_pin_alarm_events(owner_account_subject, subject_account_id, created_at_unix_ms, alarm_id);

CREATE INDEX trust_pin_entries_status_idx
  ON trust_pin_entries(owner_account_subject, subject_account_id, status, append_sequence);

CREATE INDEX trust_pin_entries_subject_idx
  ON trust_pin_entries(owner_account_subject, subject_account_id, append_sequence);

CREATE INDEX vault_backup_recovery_pending_updates_space_idx
  ON vault_backup_recovery_pending_updates (recovery_attempt_id, space_id);

CREATE TRIGGER sync_outbox_published_requires_authored_insert
BEFORE INSERT ON sync_outbox
WHEN NEW.status = 'published' AND (
  NEW.protected_body IS NULL
  OR NEW.relay_signed_header_json IS NULL
  OR NEW.author_device_id IS NULL
  OR NEW.pending_payload IS NOT NULL
)
BEGIN
  SELECT RAISE(ABORT, 'published sync_outbox rows require an exact authored protected body');
END;

CREATE TRIGGER sync_outbox_published_requires_authored_update
BEFORE UPDATE ON sync_outbox
WHEN NEW.status = 'published' AND (
  NEW.protected_body IS NULL
  OR NEW.relay_signed_header_json IS NULL
  OR NEW.author_device_id IS NULL
  OR NEW.pending_payload IS NOT NULL
)
BEGIN
  SELECT RAISE(ABORT, 'published sync_outbox rows require an exact authored protected body');
END;

CREATE TRIGGER sync_stream_authority_lane_bootstrap_scan_insert_guard
BEFORE INSERT ON sync_stream_authority
WHEN NOT (
  (
    NEW.lane_bootstrap_scan_epoch IS NULL
    AND NEW.lane_bootstrap_scan_after_relay_sequence IS NULL
    AND NEW.lane_bootstrap_candidate_relay_sequence IS NULL
    AND NEW.lane_bootstrap_saw_pre_admission_epoch_row IS NULL
  )
  OR (
    NEW.lane_bootstrap_scan_epoch = NEW.accepted_epoch
    AND NEW.lane_bootstrap_scan_after_relay_sequence IS NOT NULL
    AND NEW.lane_bootstrap_saw_pre_admission_epoch_row IS NOT NULL
    AND (
      NEW.lane_bootstrap_candidate_relay_sequence IS NULL
      OR NEW.lane_bootstrap_candidate_relay_sequence
         <= NEW.lane_bootstrap_scan_after_relay_sequence
    )
  )
)
BEGIN
  SELECT RAISE(ABORT, 'invalid lane bootstrap scan state');
END;

CREATE TRIGGER sync_stream_authority_lane_bootstrap_scan_update_guard
BEFORE UPDATE ON sync_stream_authority
WHEN NOT (
  (
    NEW.lane_bootstrap_scan_epoch IS NULL
    AND NEW.lane_bootstrap_scan_after_relay_sequence IS NULL
    AND NEW.lane_bootstrap_candidate_relay_sequence IS NULL
    AND NEW.lane_bootstrap_saw_pre_admission_epoch_row IS NULL
  )
  OR (
    NEW.lane_bootstrap_scan_epoch = NEW.accepted_epoch
    AND NEW.lane_bootstrap_scan_after_relay_sequence IS NOT NULL
    AND NEW.lane_bootstrap_saw_pre_admission_epoch_row IS NOT NULL
    AND (
      NEW.lane_bootstrap_candidate_relay_sequence IS NULL
      OR NEW.lane_bootstrap_candidate_relay_sequence
         <= NEW.lane_bootstrap_scan_after_relay_sequence
    )
  )
)
BEGIN
  SELECT RAISE(ABORT, 'invalid lane bootstrap scan state');
END;

CREATE TRIGGER sync_stream_authority_native_repair_count_insert_guard
BEFORE INSERT ON sync_stream_authority
WHEN NOT (
  (NEW.native_repair_diagnostic_state IS NULL
   AND NEW.native_repair_no_progress_count IS NULL)
  OR
  (NEW.native_repair_diagnostic_state = 'no-progress'
   AND NEW.native_repair_no_progress_count > 0)
)
BEGIN
  SELECT RAISE(ABORT, 'invalid native lane repair count');
END;
CREATE TRIGGER sync_stream_authority_native_repair_count_update_guard
BEFORE UPDATE ON sync_stream_authority
WHEN NOT (
  (NEW.native_repair_diagnostic_state IS NULL
   AND NEW.native_repair_no_progress_count IS NULL)
  OR
  (NEW.native_repair_diagnostic_state = 'no-progress'
   AND NEW.native_repair_no_progress_count > 0)
)
BEGIN
  SELECT RAISE(ABORT, 'invalid native lane repair count');
END;
