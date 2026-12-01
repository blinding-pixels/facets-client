use crate::RelayClientDiagnosticClass as SourceClass;
use facets_crypto::{
    document_epoch_max_payload_bytes, validate_sync_locator_ids,
    MAX_MLS_SYNC_APPLICATION_SEAL_OVERHEAD_BYTES, MAX_PUBLIC_DATA_JSON_BYTES,
    MAX_SYNC_LOCATOR_ID_BYTES, U64_MAX_DECIMAL_DIGITS,
};

use crate::{PublishEnvelopeRequest, RelayClientError, SyncEnvelope};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayPayloadLimits {
    pub max_envelope_bytes: usize,
    pub max_response_bytes: usize,
}

pub const RELAY_MAX_ENVELOPE_BYTES: usize = 1024 * 1024;
pub const RELAY_MAX_REQUEST_BYTES: usize = 2 * RELAY_MAX_ENVELOPE_BYTES;
pub const RELAY_MAX_RESPONSE_BYTES: usize = 8 * RELAY_MAX_ENVELOPE_BYTES;
const WORST_CASE_PUBLISH_REQUEST_SKELETON: &str = r#"{"envelope":{"scopeId":"","streamId":"","epoch":,"laneSequence":,"kind":"snapshot","protectedBody":{"profile":"spaceDocumentEpoch","nonce":"AAAAAAAAAAAAAAAA","ciphertext":""},"relaySignedHeaderJson":""}}"#;
pub(crate) const JSON_QUOTE_ESCAPE_BYTES: usize = "\\\"".len();
const WORST_CASE_PUBLISH_REQUEST_OVERHEAD_BYTES: usize = WORST_CASE_PUBLISH_REQUEST_SKELETON.len()
    + 2 * JSON_QUOTE_ESCAPE_BYTES * MAX_SYNC_LOCATOR_ID_BYTES
    + 2 * U64_MAX_DECIMAL_DIGITS
    + JSON_QUOTE_ESCAPE_BYTES * MAX_PUBLIC_DATA_JSON_BYTES;
pub const MAX_SEALED_BODY_BYTES: usize =
    (RELAY_MAX_ENVELOPE_BYTES - WORST_CASE_PUBLISH_REQUEST_OVERHEAD_BYTES) / 4 * 3;
pub const MAX_MLS_APPLICATION_PAYLOAD_BYTES: usize =
    MAX_SEALED_BODY_BYTES - MAX_MLS_SYNC_APPLICATION_SEAL_OVERHEAD_BYTES;
pub const MAX_DOCUMENT_LANE_PAYLOAD_BYTES: usize =
    document_epoch_max_payload_bytes(MAX_SEALED_BODY_BYTES);
pub const RELAY_MAX_MEMBERSHIP_RECONCILIATION_REQUEST_BYTES: usize = 16 * RELAY_MAX_ENVELOPE_BYTES;
pub const RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_REQUEST: usize =
    RELAY_MAX_RESPONSE_BYTES / RELAY_MAX_ENVELOPE_BYTES - 1;
pub const RELAY_ADMISSION_DOCUMENT_PART_LIST_PAGE_SIZE: usize = 1024;
pub const RELAY_MAX_ADMISSION_DOCUMENT_PART_BYTES_PER_TARGET_EPOCH: u64 = 1024 * 1024 * 1024;
pub const RELAY_MAX_ADMISSION_DOCUMENT_PARTS_PER_TARGET_EPOCH: u64 = 64 * 1024;

impl Default for RelayPayloadLimits {
    fn default() -> Self {
        Self {
            max_envelope_bytes: RELAY_MAX_ENVELOPE_BYTES,
            max_response_bytes: RELAY_MAX_RESPONSE_BYTES,
        }
    }
}

pub fn envelope_size(envelope: &SyncEnvelope) -> usize {
    envelope_size_with_body_bytes(
        envelope,
        envelope
            .protected_body
            .try_canonical_bytes()
            .map(|bytes| bytes.len())
            .map_or_else(|std::num::TryFromIntError { .. }| None, Some),
    )
}

pub(crate) fn envelope_size_with_body_bytes(
    envelope: &SyncEnvelope,
    body_bytes: Option<usize>,
) -> usize {
    envelope
        .scope_id
        .len()
        .saturating_add(envelope.stream_id.len())
        .saturating_add(body_bytes.unwrap_or(usize::MAX))
        .saturating_add(envelope.relay_signed_header_json.len())
        .saturating_add(std::mem::size_of_val(&envelope.epoch))
        .saturating_add(std::mem::size_of_val(&envelope.lane_sequence))
}

pub fn validate_envelope_limit(
    envelope: &SyncEnvelope,
    limits: RelayPayloadLimits,
) -> Result<(), RelayClientError> {
    envelope.validate_shape().map_err(|error| {
        RelayClientError::InvalidEnvelope
            .with_source_diagnostic(SourceClass::SourcePayloadEnvelopeShape(error))
    })?;
    validate_sync_locator_ids(&envelope.scope_id, &envelope.stream_id).map_err(|error| {
        RelayClientError::InvalidEnvelope
            .with_source_diagnostic(SourceClass::SourcePayloadEnvelopeLocator(error))
    })?;
    if envelope_size(envelope) > limits.max_envelope_bytes {
        return Err(RelayClientError::PayloadTooLarge);
    }

    Ok(())
}

pub fn validate_response_limit(
    response_bytes: usize,
    limits: RelayPayloadLimits,
) -> Result<(), RelayClientError> {
    if response_bytes > limits.max_response_bytes {
        return Err(RelayClientError::PayloadTooLarge);
    }

    Ok(())
}

pub fn validate_request_limit(
    request_bytes: usize,
    limits: RelayPayloadLimits,
) -> Result<(), RelayClientError> {
    if request_bytes > limits.max_envelope_bytes {
        return Err(RelayClientError::PayloadTooLarge);
    }

    Ok(())
}

pub fn encode_publish_request_within_limit(
    request: &PublishEnvelopeRequest,
    limits: RelayPayloadLimits,
) -> Result<Vec<u8>, RelayClientError> {
    validate_envelope_limit(&request.envelope, limits)?;
    let body =
        serde_json::to_vec(request).map_err(|error| RelayClientError::Decode(error.into()))?;
    validate_request_limit(body.len(), limits)?;
    Ok(body)
}

pub fn validate_membership_reconciliation_request_limit(
    request_bytes: usize,
) -> Result<(), RelayClientError> {
    if request_bytes > RELAY_MAX_MEMBERSHIP_RECONCILIATION_REQUEST_BYTES {
        return Err(RelayClientError::PayloadTooLarge);
    }

    Ok(())
}
