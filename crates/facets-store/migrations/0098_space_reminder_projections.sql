ALTER TABLE background_reminder_intents ADD COLUMN recurrence_json TEXT;
CREATE TABLE background_reminder_projections (
  space_id TEXT PRIMARY KEY NOT NULL,
  source_sequence INTEGER NOT NULL,
  client_mutation_id TEXT NOT NULL
);
