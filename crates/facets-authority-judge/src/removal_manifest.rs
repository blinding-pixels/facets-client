use facets_sync::{ScopeFrozenRelayHead, StoredMlsArtifact};

pub struct RemovalManifestAuthority {
    pub space_id: facets_sync::SpaceId,
    pub accepted_epoch: u64,
    pub devices: Vec<facets_sync::SyncDeviceAuthority>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemovalManifestError {
    Unexpected,
    AuthorityEpoch,
    Missing,
    NumericRange,
    BindingInvalid,
    SenderInvalid,
    SignatureInvalid,
    SignatureVerification(facets_crypto::EnvelopeCryptoError),
}

pub fn removal_manifest_requires_authority(
    artifact: &StoredMlsArtifact,
    removals: &[facets_crypto::OpenMlsRemovalProposal],
    closure: Option<&facets_crypto::OpenMlsAuthenticatedSpaceClosure>,
) -> Result<bool, RemovalManifestError> {
    if removals.is_empty() && closure.is_none() {
        if artifact.removal_manifest.is_some() {
            return Err(RemovalManifestError::Unexpected);
        }
        return Ok(false);
    }
    Ok(true)
}

pub fn validate_removal_manifest(
    authority: &RemovalManifestAuthority,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    previous_epoch: u64,
    artifact: &StoredMlsArtifact,
    removals: &[facets_crypto::OpenMlsRemovalProposal],
    closure: Option<&facets_crypto::OpenMlsAuthenticatedSpaceClosure>,
    authorship: Option<&facets_sync::RemovalManifestAuthorship>,
) -> Result<Vec<ScopeFrozenRelayHead>, RemovalManifestError> {
    if !removal_manifest_requires_authority(artifact, removals, closure)? {
        return Ok(Vec::new());
    }
    let manifest = artifact.removal_manifest.as_ref();
    if authority.accepted_epoch != previous_epoch {
        return Err(RemovalManifestError::AuthorityEpoch);
    }
    let participant_for_key = |key: &[u8]| {
        let mut devices = authority
            .devices
            .iter()
            .filter(|device| device.signing_public_key.as_slice() == key);
        match (devices.next(), devices.next()) {
            (Some(device), None) => Some(device),
            _ => None,
        }
    };
    if closure.is_none()
        && removals.iter().all(|removal| {
            match (
                participant_for_key(&removal.sender_mls_signature_key),
                participant_for_key(&removal.removed_mls_signature_key),
            ) {
                (Some(sender), Some(removed)) => {
                    sender.participant_id == removed.participant_id
                        && sender.device_id != removed.device_id
                }
                _ => false,
            }
        })
    {
        return if manifest.is_none() {
            Ok(Vec::new())
        } else {
            Err(RemovalManifestError::Unexpected)
        };
    }
    let manifest = manifest.ok_or(RemovalManifestError::Missing)?;
    let authorship = authorship.ok_or(RemovalManifestError::SignatureInvalid)?;
    let removal_epoch = previous_epoch
        .checked_add(1)
        .ok_or(RemovalManifestError::NumericRange)?;
    let [native_stream_id, document_stream_id] = [
        stream_id.to_string(),
        facets_sync::space_document_lane_stream_id(&authority.space_id),
    ];
    if manifest.scope_id != *scope_id
        || manifest.removal_epoch != removal_epoch
        || manifest.commit_identity != facets_crypto::mls_commit_sha256_hex(&artifact.payload)
        || authorship.remover_device_id.trim().is_empty()
        || manifest.frozen_heads.len() != 2
        || manifest.frozen_heads[0].stream_id != native_stream_id
        || manifest.frozen_heads[1].stream_id != document_stream_id
    {
        return Err(RemovalManifestError::BindingInvalid);
    }
    let mut sender_keys = removals
        .iter()
        .map(|removal| removal.sender_mls_signature_key.as_slice())
        .collect::<Vec<_>>();
    sender_keys.sort_unstable();
    sender_keys.dedup();
    let [sender_key] = sender_keys.as_slice() else {
        return Err(RemovalManifestError::SenderInvalid);
    };
    let sender_devices = authority
        .devices
        .iter()
        .filter(|device| device.signing_public_key.as_slice() == *sender_key)
        .collect::<Vec<_>>();
    let [sender_device] = sender_devices.as_slice() else {
        return Err(RemovalManifestError::SenderInvalid);
    };
    if sender_device.device_id != authorship.remover_device_id
        || sender_device.device_state != facets_sync::SyncDeviceState::Active
        || !crate::device_grant_is_valid_at(sender_device, previous_epoch)
    {
        return Err(RemovalManifestError::SenderInvalid);
    }
    let message = crate::removal_manifest_signed_message(manifest, &authorship.remover_device_id);
    facets_crypto::verify_openmls_device_authority(
        &sender_device.signing_public_key,
        &message,
        &authorship.signature,
    )
    .map_err(RemovalManifestError::SignatureVerification)?;
    Ok(manifest.frozen_heads.clone())
}
