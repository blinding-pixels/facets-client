ALTER TABLE space_membership_reconciliation_outbox
  ADD COLUMN sealed_invite_welcome BLOB
    CHECK (
      sealed_invite_welcome IS NULL
      OR (invite_envelope_id IS NOT NULL AND length(sealed_invite_welcome) > 0)
    );

ALTER TABLE space_membership_reconciliation_outbox
  ADD COLUMN admission_mailbox_capability TEXT
    CHECK (
      (admission_mailbox_capability IS NULL AND sealed_invite_welcome IS NULL)
      OR (
        sealed_invite_welcome IS NOT NULL
        AND length(admission_mailbox_capability) = 64
        AND admission_mailbox_capability NOT GLOB '*[^0-9a-f]*'
      )
    );

ALTER TABLE delivered_invite_relay_material
  ADD COLUMN sealed_admission_welcome BLOB
    CHECK (sealed_admission_welcome IS NULL OR length(sealed_admission_welcome) > 0);

ALTER TABLE delivered_invite_relay_material
  ADD COLUMN admission_completed_at_unix_ms INTEGER
    CHECK (admission_completed_at_unix_ms IS NULL OR admission_completed_at_unix_ms > 0);
