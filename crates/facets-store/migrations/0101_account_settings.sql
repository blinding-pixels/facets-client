CREATE TABLE account_settings (
  setting TEXT PRIMARY KEY NOT NULL CHECK (length(trim(setting)) > 0),
  value_json TEXT NOT NULL CHECK (json_valid(value_json)),
  updated_at_unix_ms INTEGER NOT NULL CHECK (updated_at_unix_ms > 0)
) STRICT;
