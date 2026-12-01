ALTER TABLE delivered_invite_relay_material
  ADD COLUMN pre_admitted INTEGER NOT NULL DEFAULT 0
    CHECK (pre_admitted IN (0, 1));
