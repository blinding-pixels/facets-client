CREATE TABLE recovery_published_identity_assertion (
    singleton_id INTEGER PRIMARY KEY CHECK (singleton_id = 1),
    account_subject TEXT NOT NULL CHECK (account_subject <> ''),
    assertion_bytes BLOB NOT NULL CHECK (length(assertion_bytes) > 0)
);
