use facets_crypto::DocumentEpochCoordinates;

use crate::RelaySignedHeader;

pub fn space_document_epoch_coordinates(
    scope_id: &str,
    document_lane_id: &str,
    header: &RelaySignedHeader,
) -> DocumentEpochCoordinates {
    DocumentEpochCoordinates {
        scope_id: scope_id.to_string(),
        document_lane_id: document_lane_id.to_string(),
        epoch: header.signed_epoch,
        author_participant_id: header.author_participant_id.clone(),
        author_device_id: header.author_device_id.clone(),
        authority_frontier_id: header.authority_frontier_id.clone(),
        frontier_epoch: header.frontier_epoch,
        lane_sequence: header.lane_sequence,
    }
}

pub fn relay_header_authenticated_data(
    scope_id: &str,
    stream_id: &str,
    epoch: u64,
    lane_sequence: u64,
    kind: facets_crypto::EnvelopeKind,
    header: &RelaySignedHeader,
) -> facets_crypto::OpenMlsRelayHeaderAuthenticatedData {
    facets_crypto::OpenMlsRelayHeaderAuthenticatedData {
        scope_id: scope_id.to_string(),
        stream_id: stream_id.to_string(),
        epoch,
        lane_sequence,
        kind: kind.as_str().to_string(),
        protection_profile: header.protection_profile.as_str().to_string(),
        author_participant_id: header.author_participant_id.clone(),
        author_device_id: header.author_device_id.clone(),
        signed_epoch: header.signed_epoch,
        header_lane_sequence: header.lane_sequence,
        has_head_attestation_digest: header.head_attestation_digest.is_some(),
        head_attestation_digest: header.head_attestation_digest.clone().unwrap_or_default(),
        has_commit_sha256: header.commit_sha256.is_some(),
        commit_sha256: header.commit_sha256.clone().unwrap_or_default(),
        authority_frontier_id: header.authority_frontier_id.clone(),
        frontier_epoch: header.frontier_epoch,
    }
}
