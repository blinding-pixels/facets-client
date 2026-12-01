CREATE TABLE account_notifications (
  notification_id TEXT PRIMARY KEY NOT NULL CHECK (length(trim(notification_id)) > 0),
  space_id TEXT,
  reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
  entity_kind TEXT,
  entity_id TEXT,
  summary_json TEXT NOT NULL CHECK (json_valid(summary_json)),
  notification_scope TEXT NOT NULL CHECK (notification_scope IN ('local', 'network')),
  read_at TEXT,
  created_at TEXT NOT NULL CHECK (length(trim(created_at)) > 0)
) STRICT;

INSERT INTO account_notifications
  (notification_id, space_id, reason, entity_kind, entity_id, summary_json,
   notification_scope, read_at, created_at)
SELECT notification_id, space_id, reason, entity_kind, entity_id, summary_json,
       notification_scope, read_at, created_at
FROM read_notifications
WHERE workspace_id = 'workspace-home-demo'
  AND COALESCE(entity_kind, '') <> 'vault-backup';

DROP TABLE read_notifications;
DROP TABLE read_items;
DROP TABLE read_model_generations;

DROP INDEX background_reminder_intent_workspace_due_idx;
DROP INDEX background_reminder_intent_workspace_reminder_idx;
DROP INDEX idx_background_reminder_intents_space_workspace;
ALTER TABLE background_reminder_intents DROP COLUMN workspace_id;
CREATE INDEX background_reminder_intent_due_idx
  ON background_reminder_intents (remind_at, intent_id);
CREATE INDEX background_reminder_intent_space_idx
  ON background_reminder_intents (space_id, reminder_id, schedule_generation);

DROP INDEX background_reminder_schedule_workspace_idx;
ALTER TABLE background_reminder_schedule_registrations DROP COLUMN workspace_id;
CREATE INDEX background_reminder_schedule_reminder_idx
  ON background_reminder_schedule_registrations (reminder_id, registration_state);

DROP INDEX background_notification_workspace_state_idx;
ALTER TABLE background_notification_journal DROP COLUMN workspace_id;
CREATE INDEX background_notification_state_idx
  ON background_notification_journal (notification_state, notification_id);

ALTER TABLE background_cleanup_markers DROP COLUMN workspace_id;

CREATE TABLE shell_mutation_ledger_scoped (
  scope_id TEXT NOT NULL CHECK (length(trim(scope_id)) > 0),
  client_mutation_id TEXT NOT NULL CHECK (length(trim(client_mutation_id)) > 0),
  mutation_kind TEXT NOT NULL CHECK (length(trim(mutation_kind)) > 0),
  request_sha256 TEXT NOT NULL CHECK (length(request_sha256) = 64),
  shell_state_generation INTEGER NOT NULL CHECK (shell_state_generation > 0),
  response_envelope_json TEXT NOT NULL CHECK (json_valid(response_envelope_json)),
  committed_at_unix_ms INTEGER NOT NULL CHECK (committed_at_unix_ms > 0),
  PRIMARY KEY (scope_id, client_mutation_id)
);

INSERT INTO shell_mutation_ledger_scoped
  (scope_id, client_mutation_id, mutation_kind, request_sha256, shell_state_generation,
   response_envelope_json, committed_at_unix_ms)
SELECT CASE workspace_id WHEN 'workspace-home-demo' THEN 'account' ELSE workspace_id END,
       client_mutation_id, mutation_kind, request_sha256, shell_state_generation,
       response_envelope_json, committed_at_unix_ms
FROM shell_mutation_ledger;

DROP TABLE shell_mutation_ledger;
ALTER TABLE shell_mutation_ledger_scoped RENAME TO shell_mutation_ledger;

ALTER TABLE search_metadata_rows DROP COLUMN grant_epoch;
ALTER TABLE search_metadata_rows DROP COLUMN projection_version;
ALTER TABLE search_metadata_rows DROP COLUMN read_model_generation;
