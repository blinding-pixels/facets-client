mod relay_wire_live_frames;
mod relay_wire_membership_admission;
mod relay_wire_paid_space_billing;
mod relay_wire_space_member_request;

pub use relay_wire_live_frames::*;
pub use relay_wire_membership_admission::*;
pub use relay_wire_paid_space_billing::*;
pub use relay_wire_space_member_request::*;

use facets_crypto::{
    validate_sync_locator_ids, EnvelopeCryptoError, EnvelopeKind, EnvelopeShapeError,
    SyncEnvelopeContentIdentityHasher, SyncProtectedBodyHasher, MAX_PUBLIC_DATA_JSON_BYTES,
};
use serde::{Deserialize, Serialize};

use crate::ScopeId;

const SYNC_CONTENT_IDENTITY_DOMAIN_V3: &[u8] = b"facets.sync-envelope.content-identity.v3";
const PROTECTED_BODY_DIGEST_DOMAIN_V1: &[u8] = b"facets.sync-envelope.protected-body.v1";
pub const MAX_PROTECTED_BODY_BYTES: usize = crate::RELAY_MAX_ENVELOPE_BYTES;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SyncProtectionProfile {
    OpenMlsPrivateMessage,
    SpaceDocumentEpoch,
}

impl SyncProtectionProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenMlsPrivateMessage => "openmls-private-message",
            Self::SpaceDocumentEpoch => "space-document-epoch",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "profile", rename_all = "camelCase", deny_unknown_fields)]
pub enum ProtectedSyncBody {
    OpenMlsPrivateMessage {
        #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
        bytes: Vec<u8>,
    },
    SpaceDocumentEpoch {
        #[serde(with = "crate::wire_byte_encoding::base64_byte_array")]
        nonce: [u8; 12],
        #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
        ciphertext: Vec<u8>,
    },
}

impl ProtectedSyncBody {
    pub fn profile(&self) -> SyncProtectionProfile {
        match self {
            Self::OpenMlsPrivateMessage { .. } => SyncProtectionProfile::OpenMlsPrivateMessage,
            Self::SpaceDocumentEpoch { .. } => SyncProtectionProfile::SpaceDocumentEpoch,
        }
    }

    pub fn openmls_private_message_bytes(&self) -> Option<&[u8]> {
        match self {
            Self::OpenMlsPrivateMessage { bytes } => Some(bytes),
            Self::SpaceDocumentEpoch { .. } => None,
        }
    }

    pub fn openmls_private_message_bytes_mut(&mut self) -> Option<&mut Vec<u8>> {
        match self {
            Self::OpenMlsPrivateMessage { bytes } => Some(bytes),
            Self::SpaceDocumentEpoch { .. } => None,
        }
    }

    pub fn canonical_bytes(&self) -> Result<Vec<u8>, EnvelopeCryptoError> {
        self.try_canonical_bytes()
            .map_err(|std::num::TryFromIntError { .. }| EnvelopeCryptoError::InvalidPublicData)
    }

    pub(crate) fn try_canonical_bytes(&self) -> Result<Vec<u8>, std::num::TryFromIntError> {
        let mut encoded = Vec::new();
        match self {
            Self::OpenMlsPrivateMessage { bytes } => {
                try_update_encoded_field(&mut encoded, 1, bytes)?;
            }
            Self::SpaceDocumentEpoch { nonce, ciphertext } => {
                try_update_encoded_field(&mut encoded, 2, nonce)?;
                try_update_encoded_field(&mut encoded, 3, ciphertext)?;
            }
        }
        Ok(encoded)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SyncEnvelope {
    pub scope_id: ScopeId,
    pub stream_id: String,
    pub epoch: u64,
    pub lane_sequence: u64,
    pub kind: EnvelopeKind,
    pub protected_body: ProtectedSyncBody,
    pub relay_signed_header_json: String,
}

impl SyncEnvelope {
    pub fn founds_space(&self) -> bool {
        self.stream_id == crate::SPACE_AUTHORITY_STREAM_ID
            && self.epoch == 1
            && self.lane_sequence == 1
            && self.kind == EnvelopeKind::Control
    }

    pub fn validate_shape(&self) -> Result<(), EnvelopeShapeError> {
        validate_sync_locator_ids(&self.scope_id, &self.stream_id)?;
        if self.epoch == 0 {
            return Err(EnvelopeShapeError::InvalidEpoch);
        }
        if self.lane_sequence == 0 {
            return Err(EnvelopeShapeError::InvalidSequence);
        }
        let body_len = match &self.protected_body {
            ProtectedSyncBody::OpenMlsPrivateMessage { bytes } => {
                if bytes.is_empty() {
                    return Err(EnvelopeShapeError::EmptyProtectedBody);
                }
                bytes.len()
            }
            ProtectedSyncBody::SpaceDocumentEpoch { ciphertext, .. } => {
                if self.kind == EnvelopeKind::Control || ciphertext.len() < 16 {
                    return Err(EnvelopeShapeError::EmptyProtectedBody);
                }
                ciphertext.len() + 12
            }
        };
        if body_len > MAX_PROTECTED_BODY_BYTES {
            return Err(EnvelopeShapeError::ProtectedBodyTooLong);
        }
        if self.relay_signed_header_json.trim().is_empty() {
            return Err(EnvelopeShapeError::EmptyPublicData);
        }
        if self.relay_signed_header_json.len() > MAX_PUBLIC_DATA_JSON_BYTES {
            return Err(EnvelopeShapeError::PublicDataTooLong);
        }
        Ok(())
    }

    pub fn content_identity(&self) -> Result<String, EnvelopeCryptoError> {
        self.validate_shape()
            .map_err(EnvelopeCryptoError::InvalidEnvelopeShape)?;
        let mut digest = SyncEnvelopeContentIdentityHasher::new();
        digest.update(SYNC_CONTENT_IDENTITY_DOMAIN_V3);
        update_content_identity_field(&mut digest, 1, self.scope_id.as_bytes())?;
        update_content_identity_field(&mut digest, 2, self.stream_id.as_bytes())?;
        update_content_identity_u64(&mut digest, 3, self.epoch);
        update_content_identity_u64(&mut digest, 4, self.lane_sequence);
        update_content_identity_field(&mut digest, 5, self.kind.as_str().as_bytes())?;
        update_content_identity_field(
            &mut digest,
            6,
            self.protection_profile().as_str().as_bytes(),
        )?;
        update_content_identity_field(&mut digest, 7, &self.protected_body.canonical_bytes()?)?;
        update_content_identity_field(
            &mut digest,
            8,
            &canonical_relay_signed_header_bytes(&self.relay_signed_header_json)?,
        )?;
        Ok(digest.finalize_hex())
    }

    pub fn protection_profile(&self) -> SyncProtectionProfile {
        self.protected_body.profile()
    }

    pub fn relay_row_identity(&self) -> Result<String, EnvelopeCryptoError> {
        let mut digest = SyncProtectedBodyHasher::new();
        digest.update(PROTECTED_BODY_DIGEST_DOMAIN_V1);
        digest.update(self.protected_body.canonical_bytes()?);
        Ok(digest.finalize_hex())
    }
}

fn update_encoded_field(
    encoded: &mut Vec<u8>,
    tag: u8,
    value: &[u8],
) -> Result<(), EnvelopeCryptoError> {
    try_update_encoded_field(encoded, tag, value)
        .map_err(|std::num::TryFromIntError { .. }| EnvelopeCryptoError::InvalidPublicData)
}

fn try_update_encoded_field(
    encoded: &mut Vec<u8>,
    tag: u8,
    value: &[u8],
) -> Result<(), std::num::TryFromIntError> {
    let length = u64::try_from(value.len())?;
    encoded.push(tag);
    encoded.extend_from_slice(&length.to_be_bytes());
    encoded.extend_from_slice(value);
    Ok(())
}

fn update_content_identity_field(
    digest: &mut SyncEnvelopeContentIdentityHasher,
    tag: u8,
    value: &[u8],
) -> Result<(), EnvelopeCryptoError> {
    let length = u64::try_from(value.len())
        .map_err(|std::num::TryFromIntError { .. }| EnvelopeCryptoError::InvalidPublicData)?;
    digest.update([tag]);
    digest.update(length.to_be_bytes());
    digest.update(value);
    Ok(())
}

fn update_content_identity_u64(
    digest: &mut SyncEnvelopeContentIdentityHasher,
    tag: u8,
    value: u64,
) {
    digest.update([tag]);
    digest.update(value.to_be_bytes());
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelaySignedHeader {
    pub author_participant_id: String,
    pub author_device_id: String,
    pub signed_epoch: u64,
    pub lane_sequence: u64,
    pub protection_profile: SyncProtectionProfile,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_attestation_digest: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit_sha256: Option<String>,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
}

fn canonical_relay_signed_header_bytes(
    relay_signed_header_json: &str,
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    let header = serde_json::from_str::<RelaySignedHeader>(relay_signed_header_json)
        .map_err(|serde_json::Error { .. }| EnvelopeCryptoError::InvalidPublicData)?;
    let mut encoded = Vec::new();
    update_encoded_field(&mut encoded, 1, header.author_participant_id.as_bytes())?;
    update_encoded_field(&mut encoded, 2, header.author_device_id.as_bytes())?;
    update_encoded_field(&mut encoded, 4, &header.signed_epoch.to_be_bytes())?;
    update_encoded_field(&mut encoded, 5, &header.lane_sequence.to_be_bytes())?;
    update_encoded_field(
        &mut encoded,
        6,
        header.protection_profile.as_str().as_bytes(),
    )?;
    let head_attestation_digest = match header.head_attestation_digest {
        Some(digest) => {
            let mut present = Vec::with_capacity(digest.len() + 1);
            present.push(1);
            present.extend_from_slice(digest.as_bytes());
            present
        }
        None => vec![0],
    };
    update_encoded_field(&mut encoded, 7, &head_attestation_digest)?;
    update_encoded_field(&mut encoded, 8, header.authority_frontier_id.as_bytes())?;
    update_encoded_field(&mut encoded, 9, &header.frontier_epoch.to_be_bytes())?;
    if let Some(commit_sha256) = header.commit_sha256 {
        update_encoded_field(&mut encoded, 12, commit_sha256.as_bytes())?;
    }
    Ok(encoded)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishEnvelopeRequest {
    pub envelope: SyncEnvelope,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublishEnvelopeResponse {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub relay_sequence: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplayRequest {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub epoch: Option<u64>,
    pub after_relay_sequence: Option<u64>,
    pub accepted_relay_sequence: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accepted_epoch: Option<u64>,
    pub limit: Option<u64>,
    #[serde(skip)]
    pub device_label: Option<String>,
}

impl ReplayRequest {
    pub fn new(
        scope_id: crate::ScopeId,
        stream_id: impl Into<String>,
        epoch: Option<u64>,
        after_relay_sequence: Option<u64>,
        accepted_relay_sequence: Option<u64>,
        limit: Option<u64>,
    ) -> Self {
        Self {
            scope_id,
            stream_id: stream_id.into(),
            epoch,
            after_relay_sequence,
            accepted_relay_sequence,
            accepted_epoch: None,
            limit,
            device_label: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayResponse {
    pub envelopes: Vec<SyncEnvelope>,
    pub relay_sequences: Vec<u64>,
    pub has_more: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after_row_identity: Option<String>,
}

impl ReplayResponse {
    #[cfg(any(test, feature = "test-support"))]
    pub fn new(envelopes: Vec<SyncEnvelope>) -> Self {
        let relay_sequences = envelopes
            .iter()
            .map(|envelope| envelope.lane_sequence)
            .collect();
        Self {
            envelopes,
            relay_sequences,
            has_more: false,
            after_row_identity: None,
        }
    }

    pub fn relay_sequence_at(&self, index: usize) -> Option<u64> {
        self.relay_sequences.get(index).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamHeadRequest {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    #[serde(skip)]
    pub device_label: Option<String>,
}

impl StreamHeadRequest {
    pub fn new(scope_id: crate::ScopeId, stream_id: impl Into<String>) -> Self {
        Self {
            scope_id,
            stream_id: stream_id.into(),
            device_label: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnsureRelayHistoryGenerationRequest {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub client_mutation_id: String,
}

impl EnsureRelayHistoryGenerationRequest {
    pub fn new(scope_id: crate::ScopeId, stream_id: impl Into<String>) -> Self {
        let stream_id = stream_id.into();
        let client_mutation_id = format!(
            "relay-history-generation:v1:{}:{scope_id}:{}:{stream_id}",
            scope_id.len(),
            stream_id.len()
        );
        Self {
            scope_id,
            stream_id,
            client_mutation_id,
        }
    }

    pub fn is_canonical(&self) -> bool {
        crate::SyncWireLane::of_stream_id(&self.stream_id) == Some(crate::SyncWireLane::Document)
            && self.client_mutation_id
                == Self::new(self.scope_id.clone(), self.stream_id.clone()).client_mutation_id
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamHeadResponse {
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub epoch: Option<u64>,
    pub relay_sequence: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub restore_announcement: Option<RelayHistoryRestoreAnnouncement>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelayHistoryRestoreAnnouncement {
    pub restored_from_generation: String,
    pub restored_head_relay_sequence: u64,
}
