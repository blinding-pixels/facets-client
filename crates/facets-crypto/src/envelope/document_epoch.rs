use crate::digest::{sha256, Sha256Hkdf, Sha256Hmac};
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use hmac::Mac;
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use zeroize::Zeroize;

use crate::validate_sync_locator_ids;

pub const SPACE_DOCUMENT_KEY_BYTES: usize = 32;
pub const SPACE_DOCUMENT_NONCE_BYTES: usize = 12;
const SPACE_DOCUMENT_KEY_SALT: &[u8] = b"facets.space-document.aead-key.v1";
const SPACE_DOCUMENT_NONCE_KEY_SALT: &[u8] = b"facets.space-document.nonce-key.v1";
const SPACE_DOCUMENT_RELAY_LABEL_KEY_SALT: &[u8] = b"facets.space-document.relay-label-key.v1";
const SPACE_DOCUMENT_KEY_DOMAIN: &[u8] = b"facets.space-document.epoch.v1";
const SPACE_DOCUMENT_RELAY_LABEL_KEY_DOMAIN: &[u8] = b"facets.space-document.relay-label.epoch.v1";
const SPACE_DOCUMENT_NONCE_DOMAIN: &[u8] = b"facets.space-document.nonce.v1";
const SPACE_DOCUMENT_AAD_DOMAIN: &[u8] = b"facets.space-document.aad.v1";
const SPACE_DOCUMENT_BODY_DOMAIN: &[u8] = b"facets.space-document.body.v4";
const SPACE_DOCUMENT_BODY_VERSION: u8 = 4;
pub const DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES: usize = 64;
pub(crate) const AES_GCM_TAG_BYTES: usize = 16;
const DOCUMENT_EPOCH_BODY_MAX_FRAMING_BYTES: usize = (8 + SPACE_DOCUMENT_BODY_DOMAIN.len())
    + 1
    + 1
    + (8 + crate::MAX_SYNC_LOCATOR_ID_BYTES)
    + 8
    + (8 + DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES);

pub const fn document_epoch_max_payload_bytes(max_ciphertext_bytes: usize) -> usize {
    crate::padme_padding::padme_max_content_len(
        max_ciphertext_bytes.saturating_sub(AES_GCM_TAG_BYTES),
    )
    .saturating_sub(DOCUMENT_EPOCH_BODY_MAX_FRAMING_BYTES)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProjectDocumentBodyKind {
    Update,
    UpdatePart,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ProjectDocumentEpochBody {
    pub document_id: String,
    pub kind: ProjectDocumentBodyKind,
    pub yjs_bytes: Vec<u8>,
}

impl ProjectDocumentEpochBody {
    pub fn for_kind(
        kind: ProjectDocumentBodyKind,
        document_id: String,
        payload_bytes: Vec<u8>,
    ) -> Self {
        Self {
            document_id,
            kind,
            yjs_bytes: payload_bytes,
        }
    }
}

impl std::fmt::Debug for ProjectDocumentEpochBody {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProjectDocumentEpochBody")
            .field("document_id", &self.document_id)
            .field("kind", &self.kind)
            .field("yjs_bytes", &"redacted")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentEpochCoordinates {
    pub scope_id: String,
    pub document_lane_id: String,
    pub epoch: u64,
    pub author_participant_id: String,
    pub author_device_id: String,
    pub authority_frontier_id: String,
    pub frontier_epoch: u64,
    pub lane_sequence: u64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct OpenedProjectDocumentEpochBody {
    pub body: ProjectDocumentEpochBody,
    pub author_signature: [u8; DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES],
}

impl std::fmt::Debug for OpenedProjectDocumentEpochBody {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenedProjectDocumentEpochBody")
            .field("body", &self.body)
            .finish_non_exhaustive()
    }
}

pub fn project_document_epoch_body_sha256(
    body: &ProjectDocumentEpochBody,
) -> Result<[u8; 32], DocumentEpochEnvelopeError> {
    Ok(sha256(&encode_document_body(body)?))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EncryptedDocumentEpochBody {
    pub nonce: [u8; SPACE_DOCUMENT_NONCE_BYTES],
    pub ciphertext: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentEpochEnvelopeError {
    InvalidCoordinates,
    InvalidBody,
    InvalidBodyUtf8InvalidSequence,
    InvalidBodyUtf8IncompleteSequence,
    KeyDerivationFailed,
    EncryptionFailed,
    AuthenticationFailed,
    NonceMismatch,
    MalformedPadding,
}

impl DocumentEpochEnvelopeError {
    pub fn public_projection(&self) -> Self {
        match self {
            Self::InvalidBodyUtf8InvalidSequence | Self::InvalidBodyUtf8IncompleteSequence => {
                Self::InvalidBody
            }
            Self::InvalidCoordinates
            | Self::InvalidBody
            | Self::KeyDerivationFailed
            | Self::EncryptionFailed
            | Self::AuthenticationFailed
            | Self::NonceMismatch
            | Self::MalformedPadding => *self,
        }
    }
}

impl From<crate::padme_padding::PadmePaddingError> for DocumentEpochEnvelopeError {
    fn from(error: crate::padme_padding::PadmePaddingError) -> Self {
        match error {
            crate::padme_padding::PadmePaddingError::LengthOverflow => Self::InvalidBody,
            crate::padme_padding::PadmePaddingError::MalformedPadding => Self::MalformedPadding,
        }
    }
}

pub struct SpaceDocumentEpochKey {
    aead_key: [u8; SPACE_DOCUMENT_KEY_BYTES],
    nonce_key: [u8; SPACE_DOCUMENT_KEY_BYTES],
    relay_label_key: [u8; SPACE_DOCUMENT_KEY_BYTES],
}

impl SpaceDocumentEpochKey {
    pub(crate) fn derive_from_exporter_secret(
        exporter_secret: &[u8],
        scope_id: &str,
        epoch: u64,
    ) -> Result<Self, DocumentEpochEnvelopeError> {
        if exporter_secret.is_empty()
            || epoch == 0
            || crate::validate_sync_scope_id(scope_id).is_err()
        {
            return Err(DocumentEpochEnvelopeError::InvalidCoordinates);
        }
        let mut info = Vec::new();
        append_field(&mut info, SPACE_DOCUMENT_KEY_DOMAIN);
        append_field(&mut info, scope_id.as_bytes());
        append_field(&mut info, &epoch.to_be_bytes());
        let mut relay_label_info = Vec::new();
        append_field(&mut relay_label_info, SPACE_DOCUMENT_RELAY_LABEL_KEY_DOMAIN);
        append_field(&mut relay_label_info, scope_id.as_bytes());
        append_field(&mut relay_label_info, &epoch.to_be_bytes());
        let mut key = Self {
            aead_key: [0_u8; SPACE_DOCUMENT_KEY_BYTES],
            nonce_key: [0_u8; SPACE_DOCUMENT_KEY_BYTES],
            relay_label_key: [0_u8; SPACE_DOCUMENT_KEY_BYTES],
        };
        Sha256Hkdf::new(Some(SPACE_DOCUMENT_KEY_SALT), exporter_secret)
            .expand(&info, &mut key.aead_key)
            .map_err(|hkdf::InvalidLength| DocumentEpochEnvelopeError::KeyDerivationFailed)?;
        Sha256Hkdf::new(Some(SPACE_DOCUMENT_NONCE_KEY_SALT), exporter_secret)
            .expand(&info, &mut key.nonce_key)
            .map_err(|hkdf::InvalidLength| DocumentEpochEnvelopeError::KeyDerivationFailed)?;
        Sha256Hkdf::new(Some(SPACE_DOCUMENT_RELAY_LABEL_KEY_SALT), exporter_secret)
            .expand(&relay_label_info, &mut key.relay_label_key)
            .map_err(|hkdf::InvalidLength| DocumentEpochEnvelopeError::KeyDerivationFailed)?;
        Ok(key)
    }

    pub fn constant_time_eq(&self, other: &Self) -> bool {
        bool::from(
            self.aead_key.ct_eq(&other.aead_key)
                & self.nonce_key.ct_eq(&other.nonce_key)
                & self.relay_label_key.ct_eq(&other.relay_label_key),
        )
    }

    pub(crate) fn relay_label_key(&self) -> &[u8; SPACE_DOCUMENT_KEY_BYTES] {
        &self.relay_label_key
    }

    #[cfg(test)]
    fn expose_for_vector(
        &self,
    ) -> (
        &[u8; SPACE_DOCUMENT_KEY_BYTES],
        &[u8; SPACE_DOCUMENT_KEY_BYTES],
    ) {
        (&self.aead_key, &self.nonce_key)
    }
}

impl Drop for SpaceDocumentEpochKey {
    fn drop(&mut self) {
        self.aead_key.zeroize();
        self.nonce_key.zeroize();
        self.relay_label_key.zeroize();
    }
}

impl std::fmt::Debug for SpaceDocumentEpochKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpaceDocumentEpochKey")
            .field("bytes", &"redacted")
            .finish()
    }
}

pub fn certified_device_signing_key_sha256(signing_public_key: &[u8]) -> [u8; 32] {
    sha256(signing_public_key)
}

fn canonical_nonce_for_plaintext(
    key: &SpaceDocumentEpochKey,
    mut nonce_input: Vec<u8>,
    plaintext: &[u8],
) -> Result<[u8; SPACE_DOCUMENT_NONCE_BYTES], DocumentEpochEnvelopeError> {
    append_field(&mut nonce_input, &sha256(plaintext));
    let mut mac = <Sha256Hmac as hmac::KeyInit>::new_from_slice(&key.nonce_key)
        .map_err(|hmac::digest::InvalidLength| DocumentEpochEnvelopeError::KeyDerivationFailed)?;
    mac.update(&nonce_input);
    let tag = mac.finalize().into_bytes();
    tag.as_slice()
        .first_chunk::<SPACE_DOCUMENT_NONCE_BYTES>()
        .copied()
        .ok_or(DocumentEpochEnvelopeError::KeyDerivationFailed)
}

pub(crate) fn seal_under_document_epoch_key(
    key: &SpaceDocumentEpochKey,
    nonce_coordinates: Vec<u8>,
    aad: &[u8],
    plaintext: &[u8],
) -> Result<EncryptedDocumentEpochBody, DocumentEpochEnvelopeError> {
    let nonce = canonical_nonce_for_plaintext(key, nonce_coordinates, plaintext)?;
    let cipher = Aes256Gcm::new_from_slice(&key.aead_key).map_err(
        |aes_gcm::aes::cipher::InvalidLength| DocumentEpochEnvelopeError::KeyDerivationFailed,
    )?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|aes_gcm::Error| DocumentEpochEnvelopeError::EncryptionFailed)?;
    Ok(EncryptedDocumentEpochBody { nonce, ciphertext })
}

pub(crate) fn open_under_document_epoch_key(
    key: &SpaceDocumentEpochKey,
    nonce_coordinates: Vec<u8>,
    aad: &[u8],
    nonce: &[u8; SPACE_DOCUMENT_NONCE_BYTES],
    ciphertext: &[u8],
) -> Result<Vec<u8>, DocumentEpochEnvelopeError> {
    let cipher = Aes256Gcm::new_from_slice(&key.aead_key).map_err(
        |aes_gcm::aes::cipher::InvalidLength| DocumentEpochEnvelopeError::KeyDerivationFailed,
    )?;
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|aes_gcm::Error| DocumentEpochEnvelopeError::AuthenticationFailed)?;
    let expected_nonce = canonical_nonce_for_plaintext(key, nonce_coordinates, &plaintext)?;
    if !bool::from(expected_nonce.ct_eq(nonce)) {
        return Err(DocumentEpochEnvelopeError::NonceMismatch);
    }
    Ok(plaintext)
}

const REMOVAL_AUTHORSHIP_AAD_DOMAIN: &[u8] = b"facets.space-removal-authorship.aad.v1";
const REMOVAL_AUTHORSHIP_NONCE_DOMAIN: &[u8] = b"facets.space-removal-authorship.nonce.v1";

fn removal_authorship_coordinates(domain: &[u8], public_fields: &[u8]) -> Vec<u8> {
    let mut encoded = Vec::new();
    append_field(&mut encoded, domain);
    append_field(&mut encoded, public_fields);
    encoded
}

pub fn seal_removal_manifest_authorship(
    pre_removal_epoch_key: &SpaceDocumentEpochKey,
    public_fields: &[u8],
    authorship: &[u8],
) -> Result<Vec<u8>, DocumentEpochEnvelopeError> {
    if public_fields.is_empty() || authorship.is_empty() {
        return Err(DocumentEpochEnvelopeError::InvalidBody);
    }
    let sealed = seal_under_document_epoch_key(
        pre_removal_epoch_key,
        removal_authorship_coordinates(REMOVAL_AUTHORSHIP_NONCE_DOMAIN, public_fields),
        &removal_authorship_coordinates(REMOVAL_AUTHORSHIP_AAD_DOMAIN, public_fields),
        authorship,
    )?;
    Ok([sealed.nonce.as_slice(), &sealed.ciphertext].concat())
}

pub fn open_removal_manifest_authorship(
    pre_removal_epoch_key: &SpaceDocumentEpochKey,
    public_fields: &[u8],
    sealed: &[u8],
) -> Result<Vec<u8>, DocumentEpochEnvelopeError> {
    let (nonce, ciphertext) = sealed
        .split_first_chunk::<SPACE_DOCUMENT_NONCE_BYTES>()
        .ok_or(DocumentEpochEnvelopeError::AuthenticationFailed)?;
    open_under_document_epoch_key(
        pre_removal_epoch_key,
        removal_authorship_coordinates(REMOVAL_AUTHORSHIP_NONCE_DOMAIN, public_fields),
        &removal_authorship_coordinates(REMOVAL_AUTHORSHIP_AAD_DOMAIN, public_fields),
        nonce,
        ciphertext,
    )
}

pub fn seal_project_document_epoch_body(
    key: &SpaceDocumentEpochKey,
    coordinates: &DocumentEpochCoordinates,
    body: &ProjectDocumentEpochBody,
    author_signature: &[u8; DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES],
) -> Result<EncryptedDocumentEpochBody, DocumentEpochEnvelopeError> {
    validate_coordinates(coordinates)?;
    let mut signed_body = encode_document_body(body)?;
    append_field(&mut signed_body, author_signature);
    let plaintext = crate::padme_padding::padme_pad(&signed_body)?;
    seal_under_document_epoch_key(
        key,
        canonical_coordinate_bytes(SPACE_DOCUMENT_NONCE_DOMAIN, coordinates),
        &canonical_coordinate_bytes(SPACE_DOCUMENT_AAD_DOMAIN, coordinates),
        &plaintext,
    )
}

pub fn open_project_document_epoch_body(
    key: &SpaceDocumentEpochKey,
    coordinates: &DocumentEpochCoordinates,
    encrypted: &EncryptedDocumentEpochBody,
) -> Result<OpenedProjectDocumentEpochBody, DocumentEpochEnvelopeError> {
    validate_coordinates(coordinates)?;
    let plaintext = open_under_document_epoch_key(
        key,
        canonical_coordinate_bytes(SPACE_DOCUMENT_NONCE_DOMAIN, coordinates),
        &canonical_coordinate_bytes(SPACE_DOCUMENT_AAD_DOMAIN, coordinates),
        &encrypted.nonce,
        &encrypted.ciphertext,
    )?;
    decode_document_body(crate::padme_padding::padme_unpad(&plaintext)?)
}

fn validate_coordinates(
    coordinates: &DocumentEpochCoordinates,
) -> Result<(), DocumentEpochEnvelopeError> {
    if validate_sync_locator_ids(&coordinates.scope_id, &coordinates.document_lane_id).is_err()
        || coordinates.epoch == 0
        || coordinates.lane_sequence == 0
        || coordinates.frontier_epoch == 0
        || coordinates.authority_frontier_id.trim().is_empty()
        || coordinates.author_participant_id.trim().is_empty()
        || coordinates.author_device_id.trim().is_empty()
    {
        return Err(DocumentEpochEnvelopeError::InvalidCoordinates);
    }
    Ok(())
}

fn canonical_coordinate_bytes(domain: &[u8], coordinates: &DocumentEpochCoordinates) -> Vec<u8> {
    let mut encoded = Vec::new();
    append_field(&mut encoded, domain);
    append_field(&mut encoded, coordinates.scope_id.as_bytes());
    append_field(&mut encoded, coordinates.document_lane_id.as_bytes());
    append_field(&mut encoded, &coordinates.epoch.to_be_bytes());
    append_field(&mut encoded, coordinates.author_participant_id.as_bytes());
    append_field(&mut encoded, coordinates.author_device_id.as_bytes());
    append_field(&mut encoded, coordinates.authority_frontier_id.as_bytes());
    append_field(&mut encoded, &coordinates.frontier_epoch.to_be_bytes());
    append_field(&mut encoded, &coordinates.lane_sequence.to_be_bytes());
    encoded
}

fn encode_document_body(
    body: &ProjectDocumentEpochBody,
) -> Result<Vec<u8>, DocumentEpochEnvelopeError> {
    if body.yjs_bytes.is_empty() || crate::validate_sync_stream_id(&body.document_id).is_err() {
        return Err(DocumentEpochEnvelopeError::InvalidBody);
    }
    let mut encoded = Vec::new();
    append_field(&mut encoded, SPACE_DOCUMENT_BODY_DOMAIN);
    encoded.push(SPACE_DOCUMENT_BODY_VERSION);
    encoded.push(match body.kind {
        ProjectDocumentBodyKind::Update => 1,
        ProjectDocumentBodyKind::UpdatePart => 4,
    });
    append_field(&mut encoded, body.document_id.as_bytes());
    append_field(&mut encoded, &body.yjs_bytes);
    Ok(encoded)
}

fn decode_document_body(
    encoded: &[u8],
) -> Result<OpenedProjectDocumentEpochBody, DocumentEpochEnvelopeError> {
    let mut cursor = 0_usize;
    let domain = read_field(encoded, &mut cursor)?;
    if domain != SPACE_DOCUMENT_BODY_DOMAIN {
        return Err(DocumentEpochEnvelopeError::InvalidBody);
    }
    let version = *encoded
        .get(cursor)
        .ok_or(DocumentEpochEnvelopeError::InvalidBody)?;
    cursor += 1;
    if version != SPACE_DOCUMENT_BODY_VERSION {
        return Err(DocumentEpochEnvelopeError::InvalidBody);
    }
    let kind = match encoded
        .get(cursor)
        .copied()
        .ok_or(DocumentEpochEnvelopeError::InvalidBody)?
    {
        1 => ProjectDocumentBodyKind::Update,
        4 => ProjectDocumentBodyKind::UpdatePart,
        _ => return Err(DocumentEpochEnvelopeError::InvalidBody),
    };
    cursor += 1;
    let document_id = String::from_utf8(read_field(encoded, &mut cursor)?.to_vec()).map_err(
        |error| match error.utf8_error().error_len() {
            Some(_) => DocumentEpochEnvelopeError::InvalidBodyUtf8InvalidSequence,
            None => DocumentEpochEnvelopeError::InvalidBodyUtf8IncompleteSequence,
        },
    )?;
    let yjs_bytes = read_field(encoded, &mut cursor)?.to_vec();
    let author_signature = *read_field(encoded, &mut cursor)?
        .as_array::<DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES>()
        .ok_or(DocumentEpochEnvelopeError::InvalidBody)?;
    if cursor != encoded.len() {
        return Err(DocumentEpochEnvelopeError::InvalidBody);
    }
    let body = ProjectDocumentEpochBody {
        document_id,
        kind,
        yjs_bytes,
    };
    encode_document_body(&body)?;
    Ok(OpenedProjectDocumentEpochBody {
        body,
        author_signature,
    })
}

pub(crate) fn append_field(output: &mut Vec<u8>, value: &[u8]) {
    output.extend_from_slice(&(value.len() as u64).to_be_bytes());
    output.extend_from_slice(value);
}

pub(crate) fn read_field<'a>(
    encoded: &'a [u8],
    cursor: &mut usize,
) -> Result<&'a [u8], DocumentEpochEnvelopeError> {
    let length_end = cursor
        .checked_add(8)
        .filter(|end| *end <= encoded.len())
        .ok_or(DocumentEpochEnvelopeError::InvalidBody)?;
    let length =
        u64::from_be_bytes(encoded[*cursor..length_end].try_into().map_err(
            |std::array::TryFromSliceError { .. }| DocumentEpochEnvelopeError::InvalidBody,
        )?);
    *cursor = length_end;
    let length = usize::try_from(length)
        .map_err(|std::num::TryFromIntError { .. }| DocumentEpochEnvelopeError::InvalidBody)?;
    let value_end = cursor
        .checked_add(length)
        .filter(|end| *end <= encoded.len())
        .ok_or(DocumentEpochEnvelopeError::InvalidBody)?;
    let value = &encoded[*cursor..value_end];
    *cursor = value_end;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coordinates() -> DocumentEpochCoordinates {
        DocumentEpochCoordinates {
            scope_id: "space-a".to_string(),
            document_lane_id: "space-document-lane".to_string(),
            epoch: 7,
            author_participant_id: "participant-a".to_string(),
            author_device_id: "device-a".to_string(),
            authority_frontier_id: "a".repeat(64),
            frontier_epoch: 7,
            lane_sequence: 19,
        }
    }

    fn signature() -> [u8; DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES] {
        [7; DOCUMENT_EPOCH_AUTHOR_SIGNATURE_BYTES]
    }

    fn opened(body: ProjectDocumentEpochBody) -> OpenedProjectDocumentEpochBody {
        OpenedProjectDocumentEpochBody {
            body,
            author_signature: signature(),
        }
    }

    fn body() -> ProjectDocumentEpochBody {
        ProjectDocumentEpochBody {
            document_id: "project-document-a".to_string(),
            kind: ProjectDocumentBodyKind::Update,
            yjs_bytes: vec![0, 1, 2, 3, 255],
        }
    }

    #[test]
    fn document_body_debug_never_renders_plaintext_yjs_bytes() {
        let rendered = format!("{:?}", body());
        assert!(
            !rendered.contains("255") && !rendered.contains('['),
            "document plaintext must never reach a Debug rendering: {rendered}"
        );
        assert!(rendered.contains("yjs_bytes: \"redacted\""));
    }

    #[test]
    fn fixed_document_epoch_vector_binds_key_nonce_aad_and_encrypted_identity() {
        let key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("document key should derive");
        let encrypted =
            seal_project_document_epoch_body(&key, &coordinates(), &body(), &signature())
                .expect("document body should seal");

        let (aead_key, nonce_key) = key.expose_for_vector();
        assert_eq!(
            hex(aead_key),
            "efb3cc2d1d3496391b3c84a21e590cc8930caba9f5856d47acdef30f01faf3c5"
        );
        assert_eq!(
            hex(nonce_key),
            "a0a5b10f32bf7ab3e28cb3a84bc943721196216c184dd89837460db688581d6f"
        );
        assert_eq!(hex(&encrypted.nonce), "cca0f8af01e19dba88aece9d");
        assert_eq!(
            hex(&encrypted.ciphertext),
            "325e2fa89f420f749301ebb7c16e955f1f7fea9dc66f34487d5e19110139924977d4ca233bce2f27cf45a2fe3d25b83d5b54cf3ae1311fb886b5da0433c9b4adbe54dc9a1f21253da726f06b5f91b4e3b4e567b957cf97a147d593f3a4959c1ddcb19f9000dc5fc15ad803681e43fb43ccf3d77505acb6a16f75e3fcba9fd31d3a882171892a5fa2e3fa25a838c445b1ec4b18333da732664e3520dbffc7d8b6440d3c9353edc5e344f50ebf400ab28786d28e7cadcc9b6e78655cf8a4e66d1bf9df17ab4a050eb798e0d4d87cbe568362d7c2fc2f2206a069a31bf25023c441b43161e4079b6cffdc5aec1d0d7c1f99f1b00ec8d0e7d41455a5efd258748bcd46af539037848819aacff4c3103c1e2a"
        );
        assert_eq!(
            open_project_document_epoch_body(&key, &coordinates(), &encrypted),
            Ok(opened(body())),
        );
    }

    #[test]
    fn authenticated_coordinate_matrix_rejects_cross_tuple_substitution() {
        let key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("document key should derive");
        let baseline_coordinates = coordinates();
        let encrypted =
            seal_project_document_epoch_body(&key, &baseline_coordinates, &body(), &signature())
                .expect("document body should seal");

        let mut variants = Vec::new();
        let mut participant = baseline_coordinates.clone();
        participant.author_participant_id = "participant-b".to_string();
        variants.push(("participant", participant));
        let mut device = baseline_coordinates.clone();
        device.author_device_id = "device-b".to_string();
        variants.push(("device", device));
        let mut frontier = baseline_coordinates.clone();
        frontier.authority_frontier_id = "b".repeat(64);
        variants.push(("authority frontier", frontier));
        let mut frontier_epoch = baseline_coordinates.clone();
        frontier_epoch.frontier_epoch += 1;
        variants.push(("frontier epoch", frontier_epoch));
        let mut lane_sequence = baseline_coordinates.clone();
        lane_sequence.lane_sequence += 1;
        variants.push(("lane sequence", lane_sequence));
        let mut lane = baseline_coordinates.clone();
        lane.document_lane_id = "other-document-lane".to_string();
        variants.push(("lane", lane));
        let mut space_scope = baseline_coordinates.clone();
        space_scope.scope_id = "space-scope-b".to_string();
        variants.push(("Space scope", space_scope));
        let mut epoch = baseline_coordinates.clone();
        epoch.epoch += 1;
        variants.push(("epoch", epoch));

        for (case, variant) in variants {
            assert_ne!(
                encrypted.nonce,
                seal_project_document_epoch_body(&key, &variant, &body(), &signature())
                    .expect("variant coordinates should seal")
                    .nonce,
                "{case} must change the deterministic nonce input",
            );
            assert_eq!(
                open_project_document_epoch_body(&key, &variant, &encrypted),
                Err(DocumentEpochEnvelopeError::AuthenticationFailed),
                "{case} substitution must fail before plaintext release",
            );
        }

        let wrong_key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"different Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("wrong document key should derive");
        assert_eq!(
            open_project_document_epoch_body(&wrong_key, &baseline_coordinates, &encrypted),
            Err(DocumentEpochEnvelopeError::AuthenticationFailed),
            "a different epoch key must not authenticate the document body",
        );
    }

    #[test]
    fn envelope_holder_without_the_epoch_key_cannot_reproduce_the_nonce_to_confirm_a_guess() {
        let key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("document key should derive");
        let sealed = seal_project_document_epoch_body(&key, &coordinates(), &body(), &signature())
            .expect("document body should seal");

        let other_epoch_secret = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"different Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("other document key should derive");
        assert_ne!(
            seal_project_document_epoch_body(
                &other_epoch_secret,
                &coordinates(),
                &body(),
                &signature(),
            )
            .expect("document body should seal under the other key")
            .nonce,
            sealed.nonce,
            "the nonce must depend on the epoch exporter secret, not only on public inputs",
        );
    }

    #[test]
    fn open_rejects_an_authentic_body_sealed_under_a_non_canonical_nonce() {
        let key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("document key should derive");
        let (aead_key, _) = key.expose_for_vector();
        let pre_keyed_nonce = [
            0x4a, 0xd5, 0x44, 0x76, 0x3c, 0x15, 0x2d, 0x26, 0xdd, 0xb7, 0xf5, 0x46,
        ];
        let mut plaintext = encode_document_body(&body()).expect("body should encode");
        append_field(&mut plaintext, &signature());
        let aad = canonical_coordinate_bytes(SPACE_DOCUMENT_AAD_DOMAIN, &coordinates());
        let ciphertext = Aes256Gcm::new_from_slice(aead_key)
            .expect("AEAD key should load")
            .encrypt(
                Nonce::from_slice(&pre_keyed_nonce),
                Payload {
                    msg: &plaintext,
                    aad: &aad,
                },
            )
            .expect("non-canonical body should seal");
        let non_canonical = EncryptedDocumentEpochBody {
            nonce: pre_keyed_nonce,
            ciphertext,
        };

        assert_eq!(
            open_project_document_epoch_body(&key, &coordinates(), &non_canonical),
            Err(DocumentEpochEnvelopeError::NonceMismatch),
        );
    }

    #[test]
    fn repeated_seal_is_byte_identical_and_same_lane_different_body_uses_a_fresh_nonce() {
        let key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("document key should derive");
        let first = seal_project_document_epoch_body(&key, &coordinates(), &body(), &signature())
            .expect("first authorship should seal");
        let repeated =
            seal_project_document_epoch_body(&key, &coordinates(), &body(), &signature())
                .expect("repeated deterministic authorship should seal");
        assert_eq!(first, repeated);

        let mut changed_body = body();
        changed_body.yjs_bytes.push(4);
        let changed =
            seal_project_document_epoch_body(&key, &coordinates(), &changed_body, &signature())
                .expect("changed body must seal without reusing the AES-GCM nonce");
        assert_ne!(first.nonce, changed.nonce);
        assert_ne!(first.ciphertext, changed.ciphertext);
        assert_eq!(
            open_project_document_epoch_body(&key, &coordinates(), &changed),
            Ok(opened(changed_body)),
        );

        let mut tampered = first.clone();
        tampered.ciphertext[0] ^= 1;
        assert_eq!(
            open_project_document_epoch_body(&key, &coordinates(), &tampered),
            Err(DocumentEpochEnvelopeError::AuthenticationFailed),
        );
    }

    fn seal_raw_plaintext(
        key: &SpaceDocumentEpochKey,
        plaintext: &[u8],
    ) -> EncryptedDocumentEpochBody {
        seal_under_document_epoch_key(
            key,
            canonical_coordinate_bytes(SPACE_DOCUMENT_NONCE_DOMAIN, &coordinates()),
            &canonical_coordinate_bytes(SPACE_DOCUMENT_AAD_DOMAIN, &coordinates()),
            plaintext,
        )
        .expect("raw plaintext should seal")
    }

    #[test]
    fn small_edits_of_different_lengths_seal_to_one_ciphertext_size() {
        let key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("document key should derive");
        let sealed_len = |length: usize| {
            let mut edit = body();
            edit.yjs_bytes = vec![9; length];
            seal_project_document_epoch_body(&key, &coordinates(), &edit, &signature())
                .expect("edit should seal")
                .ciphertext
                .len()
        };
        for length in [1, 20, 60, 100] {
            assert_eq!(sealed_len(length), 256 + 16, "a {length}-byte edit");
        }
        assert_eq!(sealed_len(150), 304 + 16);
        assert_eq!(sealed_len(1_000), 1_152 + 16);
        assert_eq!(
            document_epoch_max_payload_bytes(1_088 + 16),
            1_087 - DOCUMENT_EPOCH_BODY_MAX_FRAMING_BYTES,
        );
    }

    #[test]
    fn authentic_body_with_malformed_padding_is_refused_before_decoding() {
        let key = SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            "space-a",
            7,
        )
        .expect("document key should derive");
        let mut encoded = encode_document_body(&body()).expect("body should encode");
        append_field(&mut encoded, &signature());
        let padded = crate::padme_padding::padme_pad(&encoded).expect("body should pad");
        assert_eq!(
            open_project_document_epoch_body(
                &key,
                &coordinates(),
                &seal_raw_plaintext(&key, &padded)
            ),
            Ok(opened(body())),
            "a correctly padded raw seal must open, so each refusal below is the padding",
        );
        let mut non_zero_padding = padded.to_vec();
        *non_zero_padding.last_mut().expect("padded body has bytes") = 1;
        let mut extended = padded.to_vec();
        extended.extend_from_slice(&[0; 16]);
        for (case, plaintext) in [
            ("unpadded body", encoded.clone()),
            ("non-zero padding byte", non_zero_padding),
            ("truncated padding", padded[..padded.len() - 8].to_vec()),
            ("extended padding", extended),
            ("all-zero plaintext", vec![0; 256]),
        ] {
            assert_eq!(
                open_project_document_epoch_body(
                    &key,
                    &coordinates(),
                    &seal_raw_plaintext(&key, &plaintext),
                ),
                Err(DocumentEpochEnvelopeError::MalformedPadding),
                "{case} must be refused",
            );
        }
        let mut truncated_ciphertext = seal_raw_plaintext(&key, &padded);
        truncated_ciphertext.ciphertext.truncate(200);
        assert_eq!(
            open_project_document_epoch_body(&key, &coordinates(), &truncated_ciphertext),
            Err(DocumentEpochEnvelopeError::AuthenticationFailed),
        );
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}
