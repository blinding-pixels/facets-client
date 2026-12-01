CREATE TABLE member_account_pictures (
  account_id TEXT NOT NULL PRIMARY KEY CHECK (length(trim(account_id)) > 0),
  relay_version TEXT CHECK (relay_version IS NULL OR length(relay_version) = 64),
  jpeg_bytes BLOB CHECK (
    jpeg_bytes IS NULL
    OR (relay_version IS NOT NULL AND length(jpeg_bytes) BETWEEN 1 AND 524288)
  )
);
