use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{EnvelopeCryptoError, EnvelopeShapeError};

pub const MAX_SYNC_LOCATOR_ID_BYTES: usize = 256;
pub const MAX_PUBLIC_DATA_JSON_BYTES: usize = 64 * 1024;
pub const MAX_HEAD_ATTESTATION_ENTRIES: usize = 64;
pub const MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES: usize = 256;
pub const U64_MAX_DECIMAL_DIGITS: usize = (u64::MAX.ilog10() + 1) as usize;

pub fn validate_sync_scope_id(scope_id: &str) -> Result<(), EnvelopeShapeError> {
    if scope_id.trim().is_empty() {
        return Err(EnvelopeShapeError::EmptyScopeId);
    }
    if scope_id.len() > MAX_SYNC_LOCATOR_ID_BYTES {
        return Err(EnvelopeShapeError::ScopeIdTooLong);
    }
    if has_invalid_locator_shape(scope_id) {
        return Err(EnvelopeShapeError::InvalidScopeId);
    }

    Ok(())
}

pub fn validate_sync_stream_id(stream_id: &str) -> Result<(), EnvelopeShapeError> {
    if stream_id.trim().is_empty() {
        return Err(EnvelopeShapeError::EmptyStreamId);
    }
    if stream_id.len() > MAX_SYNC_LOCATOR_ID_BYTES {
        return Err(EnvelopeShapeError::StreamIdTooLong);
    }
    if has_invalid_locator_shape(stream_id) {
        return Err(EnvelopeShapeError::InvalidStreamId);
    }

    Ok(())
}

pub fn validate_sync_locator_ids(
    scope_id: &str,
    stream_id: &str,
) -> Result<(), EnvelopeShapeError> {
    validate_sync_scope_id(scope_id)?;
    validate_sync_stream_id(stream_id)
}

pub fn is_valid_relay_path_id(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= MAX_SYNC_LOCATOR_ID_BYTES
        && !has_invalid_locator_shape(value)
}

fn has_invalid_locator_shape(value: &str) -> bool {
    value.contains("..")
        || value.bytes().any(|byte| {
            matches!(byte, b'/' | b'\\' | b'\0' | b'%' | b'?' | b'#' | b' ')
                || byte.is_ascii_control()
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EnvelopeKind {
    Snapshot,
    Update,
    Control,
}

impl EnvelopeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Snapshot => "snapshot",
            Self::Update => "update",
            Self::Control => "control",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnvelopeHeadAttestation {
    pub highest_seen: BTreeMap<String, u64>,
    pub contiguous_frontier: BTreeMap<String, u64>,
}

impl EnvelopeHeadAttestation {
    pub fn validate(&self) -> Result<(), EnvelopeCryptoError> {
        let device_count = self
            .highest_seen
            .keys()
            .chain(self.contiguous_frontier.keys())
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        if self.highest_seen.is_empty() || device_count > MAX_HEAD_ATTESTATION_ENTRIES {
            return Err(EnvelopeCryptoError::InvalidHeadAttestation);
        }
        if self.highest_seen.iter().any(|(device_id, sequence)| {
            device_id.trim().is_empty()
                || device_id.len() > MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES
                || *sequence == 0
        }) {
            return Err(EnvelopeCryptoError::InvalidHeadAttestation);
        }
        if self
            .contiguous_frontier
            .iter()
            .any(|(device_id, sequence)| {
                device_id.trim().is_empty()
                    || device_id.len() > MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES
                    || *sequence == 0
            })
        {
            return Err(EnvelopeCryptoError::InvalidHeadAttestation);
        }

        Ok(())
    }

    pub fn digest(&self) -> Result<String, EnvelopeCryptoError> {
        self.validate()?;
        json_sha256_hex(self).map_err(|error| match error.classify() {
            serde_json::error::Category::Io => EnvelopeCryptoError::HeadAttestationJsonIo,
            serde_json::error::Category::Syntax => EnvelopeCryptoError::HeadAttestationJsonSyntax,
            serde_json::error::Category::Data => EnvelopeCryptoError::HeadAttestationJsonData,
            serde_json::error::Category::Eof => EnvelopeCryptoError::HeadAttestationJsonEof,
        })
    }
}

fn json_sha256_hex(value: &impl Serialize) -> Result<String, serde_json::Error> {
    let bytes = serde_json::to_vec(value)?;
    Ok(crate::digest::sha256_hex(&bytes))
}
