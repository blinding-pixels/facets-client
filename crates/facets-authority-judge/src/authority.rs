mod epoch;
mod frontier;
mod multi_space_scope;
mod publish_scope;
mod reasons;
mod replay_scope;

use facets_sync::SyncEnvelope;

use facets_sync::{RelaySignedHeader, SyncAuthorityError, SyncAuthorityState, SyncDeviceAuthority};

pub use frontier::device_grant_intervals_are_disjoint;

use self::{
    epoch::validate_epoch_state,
    frontier::{
        authenticate_retained_participant_and_device, validate_frontier_binding,
        validate_participant_and_device,
    },
    publish_scope::validate_publish_scope,
    reasons::AuthorityCheckMode,
    replay_scope::validate_replay_scope,
};

use facets_crypto::EnvelopeKind;

pub fn validate_current_replay_frontier(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
) -> Result<(), SyncAuthorityError> {
    validate_replay_scope(authority, envelope)?;
    validate_epoch_state(authority, envelope, public_data)?;
    let frontier =
        validate_frontier_binding(authority, envelope, public_data, AuthorityCheckMode::Replay)?;
    if !frontier.is_current()
        || frontier.authority_frontier_id != authority.authority_frontier_id
        || frontier.frontier_epoch != authority.frontier_epoch
    {
        return Err(SyncAuthorityError::AuthorityFrontierMismatch);
    }
    Ok(())
}

pub fn evaluate_publish_envelope(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    sent_retry: bool,
    author: &EnvelopeAuthorSignature,
) -> Result<RelaySignedHeader, SyncAuthorityError> {
    let public_data = frontier::parse_relay_signed_header(envelope)?;
    validate_publish_scope(authority, envelope)?;
    evaluate_envelope(
        authority,
        envelope,
        &public_data,
        if sent_retry {
            AuthorityCheckMode::SentRetry
        } else {
            AuthorityCheckMode::Publish
        },
        author,
    )
}

pub fn evaluate_replay_envelope(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    author: &EnvelopeAuthorSignature,
) -> Result<RelaySignedHeader, SyncAuthorityError> {
    let public_data = frontier::parse_relay_signed_header(envelope)?;
    validate_replay_scope(authority, envelope)?;
    evaluate_envelope(
        authority,
        envelope,
        &public_data,
        AuthorityCheckMode::Replay,
        author,
    )
}

pub fn authenticate_retained_replay_envelope_with_cursor(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
    author: &EnvelopeAuthorSignature,
) -> Result<(RelaySignedHeader, SyncDeviceAuthority), SyncAuthorityError> {
    if envelope.kind != EnvelopeKind::Update || relay_sequence == 0 {
        return Err(SyncAuthorityError::InvalidAuthorityState);
    }
    let public_data = frontier::parse_relay_signed_header(envelope)?;
    validate_replay_scope(authority, envelope)?;
    validate_epoch_state(authority, envelope, &public_data)?;
    validate_frontier_binding(
        authority,
        envelope,
        &public_data,
        AuthorityCheckMode::Replay,
    )?;
    let authenticated_device =
        authenticate_retained_participant_and_device(authority, envelope, &public_data, author)?;
    Ok((public_data, authenticated_device))
}

pub fn evaluate_historical_reauthor_source(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    author: &EnvelopeAuthorSignature,
) -> Result<RelaySignedHeader, SyncAuthorityError> {
    if envelope.kind != EnvelopeKind::Update || envelope.epoch >= authority.accepted_epoch {
        return Err(SyncAuthorityError::InvalidAuthorityState);
    }
    let public_data = frontier::parse_relay_signed_header(envelope)?;
    validate_publish_scope(authority, envelope)?;
    validate_epoch_state(authority, envelope, &public_data)?;
    validate_frontier_binding(
        authority,
        envelope,
        &public_data,
        AuthorityCheckMode::Replay,
    )?;
    validate_participant_and_device(authority, envelope, &public_data, author)?;

    validate_live_publication_source(authority, &public_data, AuthorityCheckMode::Publish)?;
    Ok(public_data)
}
pub fn authorize_epoch_ahead_control_envelope(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    author: &EnvelopeAuthorSignature,
) -> Result<RelaySignedHeader, SyncAuthorityError> {
    if envelope.kind != EnvelopeKind::Control {
        return Err(SyncAuthorityError::FrontierEpochMismatch);
    }
    if authority.accepted_epoch == 0
        || authority.frontier_epoch != authority.accepted_epoch
        || authority.authority_frontier_id.trim().is_empty()
        || authority.known_frontiers.is_empty()
    {
        return Err(SyncAuthorityError::MissingFrontierState);
    }
    if envelope.epoch != authority.accepted_epoch.saturating_add(1) {
        return Err(SyncAuthorityError::FrontierEpochMismatch);
    }

    let public_data = frontier::parse_relay_signed_header(envelope)?;
    validate_replay_scope(authority, envelope)?;
    let current_frontier = authority
        .known_frontiers
        .iter()
        .find(|frontier| frontier.authority_frontier_id == authority.authority_frontier_id)
        .ok_or(SyncAuthorityError::UnknownAuthorityFrontier)?;
    if !current_frontier.is_current()
        || current_frontier.frontier_epoch != authority.frontier_epoch
        || public_data.frontier_epoch != envelope.epoch
    {
        return Err(SyncAuthorityError::FrontierEpochMismatch);
    }

    validate_participant_and_device(authority, envelope, &public_data, author)?;
    Ok(public_data)
}

fn validate_live_publication_source(
    authority: &SyncAuthorityState,
    public_data: &RelaySignedHeader,
    mode: AuthorityCheckMode,
) -> Result<(), SyncAuthorityError> {
    let participant = authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == public_data.author_participant_id)
        .ok_or(SyncAuthorityError::ParticipantNotGranted)?;
    if participant.member_state != facets_sync::SyncMemberState::Active
        || participant.removed_at_epoch.is_some()
    {
        return Err(SyncAuthorityError::ParticipantRemoved);
    }
    if mode == AuthorityCheckMode::Publish
        && (participant.publish_authority != facets_sync::SyncParticipantPublishAuthority::Allowed
            || participant.publish_denied_at_epoch.is_some())
    {
        return Err(SyncAuthorityError::ParticipantPublishDenied);
    }
    let continuous_device_grant = authority.devices.iter().any(|device| {
        device.device_id == public_data.author_device_id
            && device.participant_id == public_data.author_participant_id
            && device.device_state == facets_sync::SyncDeviceState::Active
            && device.revoked_at_epoch.is_none()
            && device.granted_at_epoch <= public_data.frontier_epoch
    });
    if !continuous_device_grant {
        return Err(
            if authority.devices.iter().any(|device| {
                device.device_id == public_data.author_device_id
                    && device.participant_id == public_data.author_participant_id
            }) {
                SyncAuthorityError::DeviceRevoked
            } else {
                SyncAuthorityError::DeviceNotGranted
            },
        );
    }

    Ok(())
}

fn evaluate_envelope(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
    mode: AuthorityCheckMode,
    author: &EnvelopeAuthorSignature,
) -> Result<RelaySignedHeader, SyncAuthorityError> {
    validate_epoch_state(authority, envelope, public_data)?;
    validate_frontier_binding(authority, envelope, public_data, mode)?;
    validate_participant_and_device(authority, envelope, public_data, author)?;
    if mode == AuthorityCheckMode::SentRetry {
        validate_live_publication_source(authority, public_data, mode)?;
    }
    Ok(public_data.clone())
}

pub use frontier::{
    device_grant_is_valid_at, parse_relay_signed_header, relay_signed_header_is_signed_by_device,
    EnvelopeAuthorSignature,
};
