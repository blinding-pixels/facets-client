use facets_sync::{
    decode_files_tree_payload, files_tree_stream_id, AcceptedFilesTreeEnvelope,
    FilesTreeAdmissionAuthority, FilesTreeAdmissionError, RelaySignedHeader, SyncAuthorityState,
    VerifiedEnvelopePayload,
};

pub fn admit_verified_files_tree_payload(
    authority: &SyncAuthorityState,
    public_data: &RelaySignedHeader,
    relay_sequence: u64,
    verified_payload: &VerifiedEnvelopePayload,
) -> Result<AcceptedFilesTreeEnvelope, FilesTreeAdmissionError> {
    validate_files_tree_authority_scope(authority)?;
    if relay_sequence == 0 {
        return Err(FilesTreeAdmissionError::InvalidRelaySequence);
    }
    if verified_payload.scope_id != authority.scope_id
        || verified_payload.stream_id != authority.stream_id
        || verified_payload.sequence == 0
    {
        return Err(FilesTreeAdmissionError::PayloadEnvelopeMismatch);
    }
    let decoded = decode_files_tree_payload(&verified_payload.payload_bytes)?;
    if decoded.envelope_kind.transport_kind() != verified_payload.kind {
        return Err(FilesTreeAdmissionError::EnvelopeKindMismatch);
    }

    Ok(AcceptedFilesTreeEnvelope {
        space_id: authority.space_id.clone(),
        scope_id: verified_payload.scope_id.clone(),
        stream_id: verified_payload.stream_id.clone(),
        epoch: verified_payload.epoch,
        envelope_sequence: verified_payload.sequence,
        relay_sequence,
        envelope_kind: decoded.envelope_kind,
        admission: FilesTreeAdmissionAuthority {
            author_participant_id: public_data.author_participant_id.clone(),
            author_device_id: public_data.author_device_id.clone(),
            authority_frontier_id: public_data.authority_frontier_id.clone(),
            frontier_epoch: public_data.frontier_epoch,
            admission_accepted_epoch: authority.accepted_epoch,
        },
        opaque_payload_bytes: decoded.opaque_payload_bytes,
    })
}

fn validate_files_tree_authority_scope(
    authority: &SyncAuthorityState,
) -> Result<(), FilesTreeAdmissionError> {
    if authority.space_id.trim().is_empty() || authority.scope_id.trim().is_empty() {
        return Err(FilesTreeAdmissionError::InvalidFilesTreeScope);
    }
    if authority.stream_id != files_tree_stream_id(&authority.space_id) {
        return Err(FilesTreeAdmissionError::InvalidFilesTreeScope);
    }

    Ok(())
}
