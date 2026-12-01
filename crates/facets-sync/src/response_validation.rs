use crate::RelayClientDiagnosticClass as SourceClass;
use std::collections::BTreeSet;

use facets_crypto::validate_sync_locator_ids;

use crate::{
    MlsArtifactKind, PublishEnvelopeRequest, PublishEnvelopeResponse,
    ReadMlsArtifactsForDeviceResponse, RelayClientError, RelayPushEvent, ReplayResponse,
    SpaceMembershipRosterResponse, SpaceMembershipRosterState, StreamHeadResponse,
};

pub(crate) fn validate_publish_response(
    response: &PublishEnvelopeResponse,
    request: &PublishEnvelopeRequest,
) -> Result<(), RelayClientError> {
    validate_publish_response_coordinates(
        response,
        &request.envelope.scope_id,
        &request.envelope.stream_id,
    )
}

pub(crate) fn validate_publish_response_coordinates(
    response: &PublishEnvelopeResponse,
    expected_scope_id: &crate::ScopeId,
    expected_stream_id: &str,
) -> Result<(), RelayClientError> {
    if response.relay_sequence == 0
        || response.scope_id != *expected_scope_id
        || response.stream_id != expected_stream_id
    {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}

pub(crate) fn validate_relay_push_event(event: &RelayPushEvent) -> Result<(), RelayClientError> {
    validate_sync_locator_ids(&event.scope_id, &event.stream_id).map_err(|error| {
        RelayClientError::InvalidEnvelope
            .with_source_diagnostic(SourceClass::SourceResponsePushLocator(error))
    })?;
    validate_relay_locator_segment(&event.scope_id)?;
    validate_relay_locator_segment(&event.stream_id)?;
    if event.epoch == Some(0) || event.relay_sequence == Some(0) {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}

pub(crate) fn validate_replay_response(response: &ReplayResponse) -> Result<(), RelayClientError> {
    if response.envelopes.len() != response.relay_sequences.len() {
        return Err(RelayClientError::InvalidEnvelope);
    }
    if response.relay_sequences.contains(&0) {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}

pub(crate) fn validate_stream_head_response(
    response: &StreamHeadResponse,
) -> Result<(), RelayClientError> {
    if response.epoch == Some(0) || response.relay_sequence == Some(0) {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}
pub(crate) fn validate_read_mls_artifacts_response(
    response: &ReadMlsArtifactsForDeviceResponse,
) -> Result<(), RelayClientError> {
    validate_required(&response.scope_id)?;
    validate_required(&response.stream_id)?;
    validate_required(&response.target_device_id)?;
    for artifact in &response.artifacts {
        if artifact.epoch == 0 || artifact.payload.is_empty() {
            return Err(RelayClientError::InvalidEnvelope);
        }
        match artifact.kind {
            MlsArtifactKind::Welcome => {
                if artifact.target_device_id.as_deref() != Some(response.target_device_id.as_str())
                {
                    return Err(RelayClientError::InvalidEnvelope);
                }
            }
            MlsArtifactKind::Commit => {
                if artifact.target_device_id.is_some() {
                    return Err(RelayClientError::InvalidEnvelope);
                }
            }
        }
    }

    Ok(())
}

pub(crate) fn validate_membership_roster_response(
    roster: &SpaceMembershipRosterResponse,
) -> Result<(), RelayClientError> {
    validate_required(&roster.space_id)?;
    if roster.accepted_epoch == 0
        || roster.current_epoch == 0
        || roster.accepted_epoch > roster.current_epoch
    {
        return Err(RelayClientError::InvalidEnvelope);
    }

    let mut member_ids = BTreeSet::new();
    for member in &roster.members {
        validate_required(&member.member_id)?;
        if member.member_key_id.as_deref().is_some_and(str::is_empty) {
            return Err(RelayClientError::InvalidEnvelope);
        }
        if !member_ids.insert(member.member_id.as_str()) {
            return Err(RelayClientError::InvalidEnvelope);
        }
        if member.granted_at_epoch == 0 {
            return Err(RelayClientError::InvalidEnvelope);
        }
        if member.publish_denied_at_epoch == Some(0) || member.revoked_at_epoch == Some(0) {
            return Err(RelayClientError::InvalidEnvelope);
        }
        match member.state {
            SpaceMembershipRosterState::Active if member.revoked_at_epoch.is_some() => {
                return Err(RelayClientError::InvalidEnvelope);
            }
            SpaceMembershipRosterState::Revoked if member.revoked_at_epoch.is_none() => {
                return Err(RelayClientError::InvalidEnvelope);
            }
            _ => {}
        }
    }

    Ok(())
}

fn validate_required(value: &str) -> Result<(), RelayClientError> {
    if value.trim().is_empty() {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}

fn validate_relay_locator_segment(value: &str) -> Result<(), RelayClientError> {
    if value.bytes().any(|byte| {
        matches!(
            byte,
            b'/' | b'\\' | b'%' | b'?' | b'#' | b' ' | b'\t' | b'\r' | b'\n'
        )
    }) {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}
