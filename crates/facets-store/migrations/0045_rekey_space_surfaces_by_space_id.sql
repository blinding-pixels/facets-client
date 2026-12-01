-- Space surfaces are keyed by the Space id itself; the derived `workspace-<suffix>` twin is
-- retired. Production Space ids are always `space-client-<hex>`, so the old forward map
-- `space-client-X -> workspace-client-X` is inverted exactly. Any other value is outside the
-- Home-or-Space key domain and aborts the whole migration before a single row is rewritten.
CREATE TEMP TABLE space_surface_key_rogue_rows (rogue_row_count INTEGER NOT NULL);

CREATE TEMP TRIGGER space_surface_key_rogue_rows_abort
BEFORE INSERT ON space_surface_key_rogue_rows
WHEN NEW.rogue_row_count <> 0
BEGIN
  SELECT RAISE(ABORT, 'workspace_id outside the Home-or-Space key domain');
END;

INSERT INTO space_surface_key_rogue_rows (rogue_row_count)
SELECT
  (
    SELECT count(*) FROM read_model_generations
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM read_items
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM read_notifications
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM shell_mutation_ledger
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM search_metadata_rows
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM document_plaintext_search_rows
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM file_search_rows
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM file_manifest_rows
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM background_cleanup_markers
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM background_notification_journal
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM background_reminder_intents
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  )
  + (
    SELECT count(*) FROM background_reminder_schedule_registrations
    WHERE workspace_id IS NOT NULL
      AND workspace_id <> 'workspace-home-demo'
      AND NOT (substr(workspace_id, 1, 17) = 'workspace-client-' AND length(workspace_id) > 17)
      AND NOT (substr(workspace_id, 1, 13) = 'space-client-' AND length(workspace_id) > 13)
  );

DROP TRIGGER space_surface_key_rogue_rows_abort;
DROP TABLE space_surface_key_rogue_rows;

UPDATE read_model_generations
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE read_items
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE read_notifications
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE shell_mutation_ledger
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE search_metadata_rows
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE document_plaintext_search_rows
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE file_search_rows
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE file_manifest_rows
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE background_cleanup_markers
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE background_notification_journal
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE background_reminder_intents
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';

UPDATE background_reminder_schedule_registrations
SET workspace_id = 'space-client-' || substr(workspace_id, 18)
WHERE substr(workspace_id, 1, 17) = 'workspace-client-';
