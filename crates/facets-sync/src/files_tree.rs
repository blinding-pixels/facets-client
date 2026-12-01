use crate::SyncAuthorityError;
use facets_crypto::EnvelopeKind;

pub(crate) const OPAQUE_FILES_TREE_OP_V1: &str = "opaque-files-tree-op-v1";

const FILES_TREE_PAYLOAD_PREFIX: &[u8] = b"facets-files-tree-envelope-v1\0";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesTreeEnvelopeKind {
    OperationV1,
}

impl FilesTreeEnvelopeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OperationV1 => OPAQUE_FILES_TREE_OP_V1,
        }
    }

    pub fn from_label(value: &str) -> Option<Self> {
        match value {
            OPAQUE_FILES_TREE_OP_V1 => Some(Self::OperationV1),
            _ => None,
        }
    }

    pub fn transport_kind(self) -> EnvelopeKind {
        match self {
            Self::OperationV1 => EnvelopeKind::Update,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DecodedFilesTreePayload {
    pub envelope_kind: FilesTreeEnvelopeKind,
    pub opaque_payload_bytes: Vec<u8>,
}

impl std::fmt::Debug for DecodedFilesTreePayload {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DecodedFilesTreePayload")
            .field("envelope_kind", &self.envelope_kind)
            .field(
                "opaque_payload_bytes",
                &format_args!("<redacted:{} bytes>", self.opaque_payload_bytes.len()),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilesTreeAdmissionAuthority {
    pub author_participant_id: String,
    pub author_device_id: String,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub admission_accepted_epoch: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct AcceptedFilesTreeEnvelope {
    pub space_id: crate::SpaceId,
    pub scope_id: crate::ScopeId,
    pub stream_id: String,
    pub epoch: u64,
    pub envelope_sequence: u64,
    pub relay_sequence: u64,
    pub envelope_kind: FilesTreeEnvelopeKind,
    pub admission: FilesTreeAdmissionAuthority,
    pub opaque_payload_bytes: Vec<u8>,
}

impl std::fmt::Debug for AcceptedFilesTreeEnvelope {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AcceptedFilesTreeEnvelope")
            .field("space_id", &self.space_id)
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .field("envelope_sequence", &self.envelope_sequence)
            .field("relay_sequence", &self.relay_sequence)
            .field("envelope_kind", &self.envelope_kind)
            .field("admission", &self.admission)
            .field(
                "opaque_payload_bytes",
                &format_args!("<redacted:{} bytes>", self.opaque_payload_bytes.len()),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesTreeAdmissionError {
    InvalidFilesTreeScope,
    InvalidRelaySequence,
    EmptyOpaquePayload,
    MalformedFilesTreePayload,
    PayloadLabelUtf8Invalid,
    PayloadLabelUtf8Incomplete,
    UnknownFilesTreeEnvelopeKind,
    PayloadEnvelopeMismatch,
    EnvelopeKindMismatch,
    Authority(SyncAuthorityError),
}

impl From<SyncAuthorityError> for FilesTreeAdmissionError {
    fn from(error: SyncAuthorityError) -> Self {
        Self::Authority(error)
    }
}

pub fn encode_files_tree_payload(
    envelope_kind: FilesTreeEnvelopeKind,
    opaque_payload_bytes: &[u8],
) -> Result<Vec<u8>, FilesTreeAdmissionError> {
    if opaque_payload_bytes.is_empty() {
        return Err(FilesTreeAdmissionError::EmptyOpaquePayload);
    }

    let label = envelope_kind.as_str().as_bytes();
    let label_len = u8::try_from(label.len()).map_err(|std::num::TryFromIntError { .. }| {
        FilesTreeAdmissionError::MalformedFilesTreePayload
    })?;
    let mut encoded = Vec::with_capacity(
        FILES_TREE_PAYLOAD_PREFIX.len() + 1 + label.len() + opaque_payload_bytes.len(),
    );
    encoded.extend_from_slice(FILES_TREE_PAYLOAD_PREFIX);
    encoded.push(label_len);
    encoded.extend_from_slice(label);
    encoded.extend_from_slice(opaque_payload_bytes);
    Ok(encoded)
}

pub fn decode_files_tree_payload(
    payload_bytes: &[u8],
) -> Result<DecodedFilesTreePayload, FilesTreeAdmissionError> {
    let Some(rest) = payload_bytes.strip_prefix(FILES_TREE_PAYLOAD_PREFIX) else {
        return Err(FilesTreeAdmissionError::MalformedFilesTreePayload);
    };
    let Some((&label_len, rest)) = rest.split_first() else {
        return Err(FilesTreeAdmissionError::MalformedFilesTreePayload);
    };
    let label_len = usize::from(label_len);
    if rest.len() <= label_len {
        return Err(FilesTreeAdmissionError::MalformedFilesTreePayload);
    }
    let (label, opaque_payload_bytes) = rest.split_at(label_len);
    let label = std::str::from_utf8(label).map_err(|error| match error.error_len() {
        Some(..) => FilesTreeAdmissionError::PayloadLabelUtf8Invalid,
        None => FilesTreeAdmissionError::PayloadLabelUtf8Incomplete,
    })?;
    let envelope_kind = FilesTreeEnvelopeKind::from_label(label)
        .ok_or(FilesTreeAdmissionError::UnknownFilesTreeEnvelopeKind)?;
    if opaque_payload_bytes.is_empty() {
        return Err(FilesTreeAdmissionError::EmptyOpaquePayload);
    }

    Ok(DecodedFilesTreePayload {
        envelope_kind,
        opaque_payload_bytes: opaque_payload_bytes.to_vec(),
    })
}
