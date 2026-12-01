pub(crate) struct InviteEnvelopeOwnerKeyring {
    key: facets_crypto::InviteEnvelopeOwnerKey,
}

impl InviteEnvelopeOwnerKeyring {
    pub(crate) fn from_local_root(local_root: &facets_crypto::LocalRootSecret) -> Self {
        Self {
            key: facets_crypto::invite_envelope_owner_key(local_root),
        }
    }

    pub(crate) fn owner_secret(&self, envelope_id: &str) -> crate::InviteEnvelopeOwnerSecret {
        crate::InviteEnvelopeOwnerSecret::from_secret_bytes(self.key.owner_secret(envelope_id))
    }
}
