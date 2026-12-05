DROP TABLE recovery_phrase_public_keys;

CREATE TABLE recovery_phrase_public_keys (
  account_subject TEXT PRIMARY KEY NOT NULL CHECK (length(trim(account_subject)) > 0),
  public_key BLOB NOT NULL CHECK (length(public_key) = 1216)
) STRICT;
