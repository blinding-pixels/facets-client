CREATE TABLE account_record_contents (
  record_kind TEXT PRIMARY KEY NOT NULL CHECK (length(trim(record_kind)) > 0),
  contents TEXT NOT NULL
) STRICT;

CREATE TABLE recovery_phrase_public_keys (
  account_subject TEXT PRIMARY KEY NOT NULL CHECK (length(trim(account_subject)) > 0),
  public_key BLOB NOT NULL CHECK (length(public_key) = 32)
) STRICT;
