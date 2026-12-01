pub(super) fn return_recipient_for_epoch(
    epoch: &facets_crypto::OpenMlsPersistedEpoch,
) -> Result<facets_crypto::SpaceMemberReturnRecipient, facets_crypto::EnvelopeCryptoError> {
    facets_crypto::space_member_return_recipient_from_canonical_state(
        &facets_crypto::OpenMlsCanonicalGroupState::from_persisted_epoch(epoch),
    )
}
