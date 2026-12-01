ALTER TABLE file_manifest_rows ADD COLUMN key_commitment TEXT NOT NULL DEFAULT '' CHECK (
  key_commitment = '' OR (
    length(key_commitment) = 64 AND key_commitment NOT GLOB '*[^0-9a-f]*'
  )
);

ALTER TABLE file_manifest_rows ADD COLUMN ciphertext_sha256 TEXT NOT NULL DEFAULT '' CHECK (
  ciphertext_sha256 = '' OR (
    length(ciphertext_sha256) = 64 AND ciphertext_sha256 NOT GLOB '*[^0-9a-f]*'
  )
);
