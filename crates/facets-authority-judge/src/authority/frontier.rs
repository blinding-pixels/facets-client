use std::collections::BTreeMap;

use facets_crypto::{
    relay_sealed_author_signature_message, verify_openmls_device_authority, EnvelopeKind,
};

use facets_sync::{
    KnownAuthorityFrontier, RelaySignedHeader, SyncAuthorityError, SyncAuthorityState,
    SyncDeviceAuthority, SyncDeviceState, SyncEnvelope, SyncMemberState, SyncParticipantAuthority,
    SyncParticipantPublishAuthority, SyncProtectionProfile,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnvelopeAuthorSignature {
    SealedInBody {
        plaintext_body_sha256: [u8; 32],
        signature: Vec<u8>,
    },
    AuthenticatedSender {
        signing_public_key: Vec<u8>,
    },
    Unauthenticated,
}

impl EnvelopeAuthorSignature {
    pub fn sealed_in(
        opened: &facets_crypto::OpenedProjectDocumentEpochBody,
    ) -> Result<Self, SyncAuthorityError> {
        Ok(Self::SealedInBody {
            plaintext_body_sha256: facets_crypto::project_document_epoch_body_sha256(&opened.body)
                .map_err(|error| {
                    match error {
                    facets_crypto::DocumentEpochEnvelopeError::InvalidCoordinates
                    | facets_crypto::DocumentEpochEnvelopeError::InvalidBody
                    | facets_crypto::DocumentEpochEnvelopeError::InvalidBodyUtf8InvalidSequence
                    | facets_crypto::DocumentEpochEnvelopeError::InvalidBodyUtf8IncompleteSequence
                    | facets_crypto::DocumentEpochEnvelopeError::KeyDerivationFailed
                    | facets_crypto::DocumentEpochEnvelopeError::EncryptionFailed
                    | facets_crypto::DocumentEpochEnvelopeError::AuthenticationFailed
                    | facets_crypto::DocumentEpochEnvelopeError::NonceMismatch
                    | facets_crypto::DocumentEpochEnvelopeError::MalformedPadding => {
                        SyncAuthorityError::InvalidPublicData
                    }
                }
                })?,
            signature: opened.author_signature.to_vec(),
        })
    }
}

pub(super) enum AuthorSignatureCheck<'a> {
    Signature {
        message: Vec<u8>,
        signature: &'a [u8],
    },
    SenderKey(&'a [u8]),
}

pub(super) fn author_signature_check<'a>(
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
    author: &'a EnvelopeAuthorSignature,
) -> Result<AuthorSignatureCheck<'a>, SyncAuthorityError> {
    match (envelope.protection_profile(), author) {
        (
            SyncProtectionProfile::SpaceDocumentEpoch,
            EnvelopeAuthorSignature::SealedInBody {
                plaintext_body_sha256,
                signature,
            },
        ) if !signature.is_empty() => Ok(AuthorSignatureCheck::Signature {
            message: relay_sealed_author_signature_message(
                &envelope.scope_id,
                &envelope.stream_id,
                envelope.epoch,
                envelope.lane_sequence,
                envelope.protection_profile().as_str(),
                envelope.kind.as_str(),
                &public_data.author_participant_id,
                &public_data.author_device_id,
                &public_data.authority_frontier_id,
                public_data.frontier_epoch,
                plaintext_body_sha256,
            ),
            signature,
        }),
        (
            SyncProtectionProfile::OpenMlsPrivateMessage,
            EnvelopeAuthorSignature::AuthenticatedSender { signing_public_key },
        ) if !signing_public_key.is_empty() => {
            Ok(AuthorSignatureCheck::SenderKey(signing_public_key))
        }
        _ => Err(SyncAuthorityError::MissingAuthorDeviceSignature),
    }
}

use super::reasons::AuthorityCheckMode;

pub fn parse_relay_signed_header(
    envelope: &SyncEnvelope,
) -> Result<RelaySignedHeader, SyncAuthorityError> {
    let public_data = serde_json::from_str::<RelaySignedHeader>(&envelope.relay_signed_header_json)
        .map_err(|error| match error.classify() {
            serde_json::error::Category::Io => SyncAuthorityError::PublicDataJsonIo,
            serde_json::error::Category::Syntax => SyncAuthorityError::PublicDataJsonSyntax,
            serde_json::error::Category::Data => SyncAuthorityError::PublicDataJsonData,
            serde_json::error::Category::Eof => SyncAuthorityError::PublicDataJsonEof,
        })?;

    if public_data.author_participant_id.trim().is_empty() {
        return Err(SyncAuthorityError::MissingAuthorParticipantId);
    }
    if public_data.author_device_id.trim().is_empty() {
        return Err(SyncAuthorityError::MissingAuthorDeviceId);
    }
    if public_data.authority_frontier_id.trim().is_empty() {
        return Err(SyncAuthorityError::MissingAuthorityFrontierId);
    }
    if facets_crypto::Sha256Hex::parse(&public_data.authority_frontier_id).is_err() {
        return Err(SyncAuthorityError::MalformedAuthorityFrontierId);
    }
    if envelope.protection_profile() == SyncProtectionProfile::SpaceDocumentEpoch
        && (public_data.head_attestation_digest.is_some() || public_data.commit_sha256.is_some())
    {
        return Err(SyncAuthorityError::InvalidPublicData);
    }
    if public_data
        .commit_sha256
        .as_deref()
        .is_some_and(|commit_sha256| facets_crypto::Sha256Hex::parse(commit_sha256).is_err())
    {
        return Err(SyncAuthorityError::InvalidPublicData);
    }
    if public_data.signed_epoch != envelope.epoch
        || public_data.lane_sequence != envelope.lane_sequence
        || public_data.protection_profile != envelope.protection_profile()
    {
        return Err(SyncAuthorityError::DeviceSignatureMismatch);
    }
    if public_data.lane_sequence == 0
        || public_data
            .head_attestation_digest
            .as_deref()
            .is_some_and(|digest| facets_crypto::Sha256Hex::parse(digest).is_err())
    {
        return Err(SyncAuthorityError::InvalidPublicData);
    }

    Ok(public_data)
}

pub(crate) fn validate_frontier_binding(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
    mode: AuthorityCheckMode,
) -> Result<KnownAuthorityFrontier, SyncAuthorityError> {
    let known_frontier = authority
        .known_frontiers
        .iter()
        .find(|frontier| frontier.authority_frontier_id == public_data.authority_frontier_id)
        .ok_or(SyncAuthorityError::UnknownAuthorityFrontier)?;

    if known_frontier.frontier_epoch != public_data.frontier_epoch
        || envelope.epoch != known_frontier.frontier_epoch
    {
        return Err(SyncAuthorityError::FrontierEpochMismatch);
    }
    if matches!(mode, AuthorityCheckMode::Publish)
        && !known_frontier.is_current()
        && envelope.kind != EnvelopeKind::Control
    {
        return Err(SyncAuthorityError::AuthorityFrontierMismatch);
    }

    Ok(known_frontier.clone())
}

pub(crate) fn validate_participant_and_device(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
    author: &EnvelopeAuthorSignature,
) -> Result<(), SyncAuthorityError> {
    let participants = authority_participants(&authority.participants, authority.accepted_epoch)?;
    validate_authority_devices(&authority.devices, &participants, authority.accepted_epoch)?;

    let participant = participants
        .get(public_data.author_participant_id.as_str())
        .ok_or(SyncAuthorityError::ParticipantNotGranted)?;
    if participant.granted_at_epoch > public_data.frontier_epoch {
        return Err(SyncAuthorityError::ParticipantNotGranted);
    }
    let participant_removed = participant
        .removed_at_epoch
        .is_some_and(|epoch| public_data.frontier_epoch >= epoch);
    let participant_publish_denied = participant.publish_authority
        == SyncParticipantPublishAuthority::Denied
        && participant
            .publish_denied_at_epoch
            .is_some_and(|epoch| public_data.frontier_epoch >= epoch);

    let matching_devices = authority
        .devices
        .iter()
        .filter(|device| {
            device.device_id == public_data.author_device_id
                && device.participant_id == public_data.author_participant_id
        })
        .collect::<Vec<_>>();
    let verification_devices = if participant_removed {
        matching_devices
            .iter()
            .copied()
            .filter(|device| device.granted_at_epoch <= public_data.frontier_epoch)
            .collect::<Vec<_>>()
    } else {
        matching_devices
            .iter()
            .copied()
            .filter(|device| device_grant_is_valid_at(device, public_data.frontier_epoch))
            .collect::<Vec<_>>()
    };
    if verification_devices.is_empty() {
        return Err(
            if matching_devices.iter().any(|device| {
                device
                    .revoked_at_epoch
                    .is_some_and(|epoch| public_data.frontier_epoch >= epoch)
            }) {
                SyncAuthorityError::DeviceRevoked
            } else {
                SyncAuthorityError::DeviceNotGranted
            },
        );
    }
    if !participant_removed && verification_devices.len() != 1 {
        return Err(SyncAuthorityError::InvalidAuthorityState);
    }
    let check = author_signature_check(envelope, public_data, author)?;
    let signature_is_valid = verification_devices
        .iter()
        .any(|device| device_signature_matches(device, &check));
    if !signature_is_valid {
        return Err(SyncAuthorityError::DeviceSignatureMismatch);
    }
    if participant_removed {
        return Err(SyncAuthorityError::ParticipantRemoved);
    }
    if participant_publish_denied && envelope.kind != EnvelopeKind::Control {
        return Err(SyncAuthorityError::ParticipantPublishDenied);
    }

    Ok(())
}

pub(super) fn authenticate_retained_participant_and_device(
    authority: &SyncAuthorityState,
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
    author: &EnvelopeAuthorSignature,
) -> Result<SyncDeviceAuthority, SyncAuthorityError> {
    let participants = authority_participants(&authority.participants, authority.accepted_epoch)?;
    validate_authority_devices(&authority.devices, &participants, authority.accepted_epoch)?;

    let participant = participants
        .get(public_data.author_participant_id.as_str())
        .ok_or(SyncAuthorityError::ParticipantNotGranted)?;
    if participant.granted_at_epoch > public_data.frontier_epoch {
        return Err(SyncAuthorityError::ParticipantNotGranted);
    }

    let check = author_signature_check(envelope, public_data, author)?;
    authority
        .devices
        .iter()
        .filter(|device| {
            device.device_id == public_data.author_device_id
                && device.participant_id == public_data.author_participant_id
                && device.granted_at_epoch <= public_data.frontier_epoch
                && device_signature_matches(device, &check)
        })
        .max_by_key(|device| device.granted_at_epoch)
        .cloned()
        .ok_or(SyncAuthorityError::DeviceSignatureMismatch)
}

pub fn relay_signed_header_is_signed_by_device(
    envelope: &SyncEnvelope,
    public_data: &RelaySignedHeader,
    device: &SyncDeviceAuthority,
    author: &EnvelopeAuthorSignature,
) -> Result<(), SyncAuthorityError> {
    let check = author_signature_check(envelope, public_data, author)?;
    if device_signature_matches(device, &check) {
        Ok(())
    } else {
        Err(SyncAuthorityError::DeviceSignatureMismatch)
    }
}

fn device_signature_matches(
    device: &SyncDeviceAuthority,
    check: &AuthorSignatureCheck<'_>,
) -> bool {
    if device.signing_public_key.is_empty() {
        return false;
    }
    match check {
        AuthorSignatureCheck::Signature { message, signature } => {
            verify_openmls_device_authority(&device.signing_public_key, message, signature).is_ok()
        }
        AuthorSignatureCheck::SenderKey(signing_public_key) => {
            device.signing_public_key.as_slice() == *signing_public_key
        }
    }
}

fn authority_participants(
    participants: &[SyncParticipantAuthority],
    accepted_epoch: u64,
) -> Result<BTreeMap<&str, &SyncParticipantAuthority>, SyncAuthorityError> {
    let mut by_id = BTreeMap::new();
    for participant in participants {
        if participant.granted_at_epoch == 0
            || participant.account_subject.trim().is_empty()
            || matches!(
                (participant.member_state, participant.removed_at_epoch),
                (SyncMemberState::Active, Some(_)) | (SyncMemberState::Removed, None)
            )
            || matches!(
                (
                    participant.publish_authority,
                    participant.publish_denied_at_epoch
                ),
                (SyncParticipantPublishAuthority::Allowed, Some(_))
                    | (SyncParticipantPublishAuthority::Denied, None)
            )
            || participant
                .removed_at_epoch
                .is_some_and(|epoch| epoch < participant.granted_at_epoch)
            || participant
                .publish_denied_at_epoch
                .is_some_and(|epoch| epoch < participant.granted_at_epoch || epoch > accepted_epoch)
            || by_id
                .insert(participant.participant_id.as_str(), participant)
                .is_some()
        {
            return Err(SyncAuthorityError::InvalidAuthorityState);
        }
    }

    Ok(by_id)
}

pub fn device_grant_is_valid_at(device: &SyncDeviceAuthority, frontier_epoch: u64) -> bool {
    device.granted_at_epoch <= frontier_epoch
        && device
            .revoked_at_epoch
            .is_none_or(|epoch| frontier_epoch < epoch)
}

fn validate_authority_devices(
    devices: &[SyncDeviceAuthority],
    participants: &BTreeMap<&str, &SyncParticipantAuthority>,
    accepted_epoch: u64,
) -> Result<(), SyncAuthorityError> {
    let mut grant_keys = BTreeMap::new();
    let mut device_identities = BTreeMap::new();
    let mut intervals_by_device_id = BTreeMap::<&str, Vec<(u64, Option<u64>)>>::new();
    let mut intervals_by_binding = BTreeMap::<&str, Vec<(u64, Option<u64>)>>::new();
    let mut intervals_by_signing_key = BTreeMap::<&[u8], Vec<(u64, Option<u64>)>>::new();
    for device in devices {
        let Some(participant) = participants.get(device.participant_id.as_str()) else {
            return Err(SyncAuthorityError::InvalidAuthorityState);
        };
        if device.granted_at_epoch == 0
            || device.granted_at_epoch > accepted_epoch
            || device.device_binding_id.trim().is_empty()
            || device.signing_public_key.is_empty()
            || matches!(
                (device.device_state, device.revoked_at_epoch),
                (SyncDeviceState::Active, Some(_)) | (SyncDeviceState::Revoked, None)
            )
            || device
                .revoked_at_epoch
                .is_some_and(|epoch| epoch < device.granted_at_epoch || epoch > accepted_epoch)
            || grant_keys
                .insert(
                    (
                        device.participant_id.as_str(),
                        device.device_id.as_str(),
                        device.granted_at_epoch,
                    ),
                    (),
                )
                .is_some()
        {
            return Err(SyncAuthorityError::InvalidAuthorityState);
        }
        match device_identities.insert(
            device.device_id.as_str(),
            (
                participant.account_subject.as_str(),
                device.device_binding_id.as_str(),
            ),
        ) {
            Some((account_subject, device_binding_id))
                if account_subject != participant.account_subject
                    || device_binding_id != device.device_binding_id =>
            {
                return Err(SyncAuthorityError::InvalidAuthorityState);
            }
            _ => {}
        }
        intervals_by_device_id
            .entry(device.device_id.as_str())
            .or_default()
            .push((device.granted_at_epoch, device.revoked_at_epoch));
        intervals_by_binding
            .entry(device.device_binding_id.as_str())
            .or_default()
            .push((device.granted_at_epoch, device.revoked_at_epoch));
        intervals_by_signing_key
            .entry(device.signing_public_key.as_slice())
            .or_default()
            .push((device.granted_at_epoch, device.revoked_at_epoch));
    }

    if !device_grant_intervals_are_disjoint(intervals_by_device_id.values())
        || !device_grant_intervals_are_disjoint(intervals_by_binding.values())
        || !device_grant_intervals_are_disjoint(intervals_by_signing_key.values())
    {
        return Err(SyncAuthorityError::InvalidAuthorityState);
    }

    Ok(())
}

pub fn device_grant_intervals_are_disjoint<'a>(
    interval_groups: impl Iterator<Item = &'a Vec<(u64, Option<u64>)>>,
) -> bool {
    interval_groups.into_iter().all(|intervals| {
        let mut intervals = intervals.clone();
        intervals.sort_by_key(|(granted_at_epoch, _)| *granted_at_epoch);
        intervals.windows(2).all(|window| {
            let (_, previous_revoked_at_epoch) = window[0];
            let (next_granted_at_epoch, _) = window[1];
            previous_revoked_at_epoch
                .is_some_and(|revoked_at_epoch| revoked_at_epoch <= next_granted_at_epoch)
        })
    })
}
