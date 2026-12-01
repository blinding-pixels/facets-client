-- Stored recovery-phrase ciphertext is now sealed with AEAD associated data binding it to its
-- account and vault. Rows sealed before that carry no binding, and re-sealing needs the local
-- root, which SQL never holds. The four recovery-phrase columns form one all-or-none group
-- (baseline CHECK), so the whole group is cleared: the runtime then reports
-- `recovery-phrase-unavailable` instead of opening unbound ciphertext.
UPDATE local_account_bootstrap
SET
  recovery_phrase_ciphertext = NULL,
  recovery_phrase_nonce = NULL,
  recovery_phrase_verifier_salt = NULL,
  recovery_phrase_verifier_hash = NULL
WHERE recovery_phrase_ciphertext IS NOT NULL;
