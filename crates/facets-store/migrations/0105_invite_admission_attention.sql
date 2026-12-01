ALTER TABLE invite_authority ADD COLUMN admission_attention_unix_ms INTEGER
  CHECK (admission_attention_unix_ms IS NULL OR admission_attention_unix_ms > 0);
UPDATE invite_authority
SET admission_attention_unix_ms = updated_at_unix_ms
WHERE invite_state IN ('claimed', 'pre-admitted');
CREATE INDEX idx_invite_authority_admission_attention
  ON invite_authority(space_id, admission_attention_unix_ms)
  WHERE admission_attention_unix_ms IS NOT NULL;
