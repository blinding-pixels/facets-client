use std::collections::BTreeSet;

use facets_crypto::EnvelopeHeadAttestation;

use facets_sync::{RelaySignedHeader, SyncAuthorityState};

pub fn head_attestation_binding_matches(
    attestation: Option<&EnvelopeHeadAttestation>,
    public_data: Option<&RelaySignedHeader>,
    authority: Option<&SyncAuthorityState>,
    envelope_sequence: u64,
) -> Result<bool, facets_crypto::EnvelopeCryptoError> {
    if attestation.is_none()
        && public_data.is_none_or(|public_data| public_data.head_attestation_digest.is_none())
    {
        return Ok(true);
    }
    let (Some(attestation), Some(public_data), Some(authority)) =
        (attestation, public_data, authority)
    else {
        return Ok(false);
    };
    let lane_sequence = public_data.lane_sequence;
    let Some(digest) = public_data.head_attestation_digest.as_deref() else {
        return Ok(false);
    };
    let known_device_ids = authority
        .devices
        .iter()
        .map(|device| device.device_id.as_str())
        .collect::<BTreeSet<_>>();
    Ok(lane_sequence == envelope_sequence
        && attestation
            .highest_seen
            .get(&public_data.author_device_id)
            .copied()
            == Some(lane_sequence)
        && !attestation
            .highest_seen
            .keys()
            .chain(attestation.contiguous_frontier.keys())
            .any(|device_id| !known_device_ids.contains(device_id.as_str()))
        && attestation.digest()?.as_str() == digest)
}
