use crate::digest::sha256;
use crate::envelope::document_epoch::{
    append_field, open_under_document_epoch_key, read_field, seal_under_document_epoch_key,
    DocumentEpochEnvelopeError, SpaceDocumentEpochKey, AES_GCM_TAG_BYTES,
    SPACE_DOCUMENT_NONCE_BYTES,
};
use crate::envelope::document_join_bundle_part_encoding::encode_document_join_bundle_part;
use crate::{
    sign_openmls_device_authority, space_document_relay_label, validate_sync_scope_id,
    validate_sync_stream_id, verify_openmls_device_authority, OpenMlsDeviceSigningKeyPair,
    MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES,
};

const DOCUMENT_JOIN_BUNDLE_BODY_DOMAIN: &[u8] = b"facets.space-document.join-bundle.body.v2";
const DOCUMENT_JOIN_BUNDLE_ID_RELAY_LABEL_DOMAIN: &[u8] =
    b"facets.space-document.join-bundle.id.relay-label.v2";
const DOCUMENT_JOIN_BUNDLE_AAD_DOMAIN: &[u8] = b"facets.space-document.join-bundle.aad.v2";
const DOCUMENT_JOIN_BUNDLE_NONCE_DOMAIN: &[u8] = b"facets.space-document.join-bundle.nonce.v2";
const DOCUMENT_JOIN_BUNDLE_SIGNATURE_DOMAIN: &[u8] =
    b"facets.space-document.join-bundle.device-signature.v3";
pub const DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES: usize = 64;
const DOCUMENT_JOIN_BUNDLE_PART_SEAL_OVERHEAD_BYTES: usize =
    SPACE_DOCUMENT_NONCE_BYTES + DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES + AES_GCM_TAG_BYTES;

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentJoinBundleBody {
    pub document_id: String,
    pub full_state: Vec<u8>,
}

impl std::fmt::Debug for DocumentJoinBundleBody {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentJoinBundleBody")
            .field("document_id", &self.document_id)
            .field("full_state", &"redacted")
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentJoinBundlePartHeader {
    pub scope_id: String,
    pub target_epoch: u64,
    pub bundle_id: [u8; 32],
    pub part_index: u64,
    pub part_count: u64,
    pub author_device_id: String,
    pub part_sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedDocumentJoinBundlePart {
    pub header: DocumentJoinBundlePartHeader,
    pub sealed_body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentJoinBundleError {
    InvalidCoordinates,
    InvalidBody,
    InvalidPartSet,
    InvalidPartEncoding,
    PartDigestMismatch,
    BundleIdMismatch,
    KeyDerivationFailed,
    EncryptionFailed,
    AuthenticationFailed,
    NonceMismatch,
    MalformedPadding,
    DeviceSigningFailed,
    DeviceSignatureMismatch,
    BodyUtf8InvalidSequence,
    BodyUtf8IncompleteSequence,
    PartScopeUtf8InvalidSequence,
    PartScopeUtf8IncompleteSequence,
    PartAuthorUtf8InvalidSequence,
    PartAuthorUtf8IncompleteSequence,
    PartFieldRead(DocumentEpochEnvelopeError),
    DeviceSigningCause(crate::EnvelopeCryptoError),
    DeviceSignatureCause(crate::EnvelopeCryptoError),
}

impl DocumentJoinBundleError {
    pub fn public_projection(&self) -> Self {
        match self {
            Self::BodyUtf8InvalidSequence | Self::BodyUtf8IncompleteSequence => Self::InvalidBody,
            Self::PartScopeUtf8InvalidSequence
            | Self::PartScopeUtf8IncompleteSequence
            | Self::PartAuthorUtf8InvalidSequence
            | Self::PartAuthorUtf8IncompleteSequence
            | Self::PartFieldRead(_) => Self::InvalidPartEncoding,
            Self::DeviceSigningCause(_) => Self::DeviceSigningFailed,
            Self::DeviceSignatureCause(_) => Self::DeviceSignatureMismatch,
            Self::InvalidCoordinates
            | Self::InvalidBody
            | Self::InvalidPartSet
            | Self::InvalidPartEncoding
            | Self::PartDigestMismatch
            | Self::BundleIdMismatch
            | Self::KeyDerivationFailed
            | Self::EncryptionFailed
            | Self::AuthenticationFailed
            | Self::NonceMismatch
            | Self::MalformedPadding
            | Self::DeviceSigningFailed
            | Self::DeviceSignatureMismatch => self.clone(),
        }
    }
}

impl From<DocumentEpochEnvelopeError> for DocumentJoinBundleError {
    fn from(error: DocumentEpochEnvelopeError) -> Self {
        match error {
            DocumentEpochEnvelopeError::InvalidCoordinates => Self::InvalidCoordinates,
            DocumentEpochEnvelopeError::InvalidBody => Self::InvalidBody,
            DocumentEpochEnvelopeError::InvalidBodyUtf8InvalidSequence => {
                Self::BodyUtf8InvalidSequence
            }
            DocumentEpochEnvelopeError::InvalidBodyUtf8IncompleteSequence => {
                Self::BodyUtf8IncompleteSequence
            }
            DocumentEpochEnvelopeError::KeyDerivationFailed => Self::KeyDerivationFailed,
            DocumentEpochEnvelopeError::EncryptionFailed => Self::EncryptionFailed,
            DocumentEpochEnvelopeError::AuthenticationFailed => Self::AuthenticationFailed,
            DocumentEpochEnvelopeError::NonceMismatch => Self::NonceMismatch,
            DocumentEpochEnvelopeError::MalformedPadding => Self::MalformedPadding,
        }
    }
}

pub fn seal_document_join_bundle(
    key: &SpaceDocumentEpochKey,
    signer: &OpenMlsDeviceSigningKeyPair,
    author_device_id: &str,
    scope_id: &str,
    target_epoch: u64,
    max_encoded_part_bytes: usize,
    body: &DocumentJoinBundleBody,
) -> Result<Vec<SealedDocumentJoinBundlePart>, DocumentJoinBundleError> {
    validate_bundle_coordinates(scope_id, target_epoch)?;
    validate_author_device_id(author_device_id)?;
    let max_chunk_bytes = max_encoded_part_bytes
        .checked_sub(encoded_part_overhead_bytes(scope_id))
        .filter(|bytes| *bytes > 0)
        .ok_or(DocumentJoinBundleError::InvalidCoordinates)?;
    let content = crate::padme_padding::padme_pad(&encode_bundle_body(body)?)
        .map_err(DocumentEpochEnvelopeError::from)?;
    let chunks = content.chunks(max_chunk_bytes).collect::<Vec<_>>();
    let chunk_sha256s = chunks.iter().map(|chunk| sha256(chunk)).collect::<Vec<_>>();
    let bundle_id = document_join_bundle_id(key, target_epoch, body, &chunk_sha256s)?;
    let part_count = chunks.len() as u64;
    (1_u64..)
        .zip(chunks)
        .map(|(part_index, chunk)| {
            let coordinates = PartCoordinates {
                scope_id,
                target_epoch,
                bundle_id: &bundle_id,
                part_index,
                part_count,
                author_device_id,
            };
            let aad = coordinates.encode(DOCUMENT_JOIN_BUNDLE_AAD_DOMAIN);
            let author_device_signature: [u8; DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES] =
                sign_openmls_device_authority(
                    signer,
                    &part_signature_message(&aad, &sha256(chunk)),
                )
                .map_err(DocumentJoinBundleError::DeviceSigningCause)?
                .try_into()
                .map_err(|Vec { .. }| DocumentJoinBundleError::DeviceSigningFailed)?;
            let plaintext = [chunk, author_device_signature.as_slice()].concat();
            let encrypted = seal_under_document_epoch_key(
                key,
                coordinates.encode(DOCUMENT_JOIN_BUNDLE_NONCE_DOMAIN),
                &aad,
                &plaintext,
            )?;
            let mut sealed_body = encrypted.nonce.to_vec();
            sealed_body.extend_from_slice(&encrypted.ciphertext);
            let part_sha256 = sha256(&sealed_body);
            Ok(SealedDocumentJoinBundlePart {
                header: DocumentJoinBundlePartHeader {
                    scope_id: scope_id.to_string(),
                    target_epoch,
                    bundle_id,
                    part_index,
                    part_count,
                    author_device_id: author_device_id.to_string(),
                    part_sha256,
                },
                sealed_body,
            })
        })
        .collect()
}

fn open_document_join_bundle_part(
    key: &SpaceDocumentEpochKey,
    part: &SealedDocumentJoinBundlePart,
) -> Result<(Vec<u8>, [u8; DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES]), DocumentJoinBundleError> {
    if sha256(&part.sealed_body) != part.header.part_sha256 {
        return Err(DocumentJoinBundleError::PartDigestMismatch);
    }
    let (nonce, ciphertext) = part
        .sealed_body
        .split_first_chunk::<SPACE_DOCUMENT_NONCE_BYTES>()
        .ok_or(DocumentJoinBundleError::AuthenticationFailed)?;
    let coordinates = PartCoordinates::from_header(&part.header);
    let mut plaintext = open_under_document_epoch_key(
        key,
        coordinates.encode(DOCUMENT_JOIN_BUNDLE_NONCE_DOMAIN),
        &coordinates.encode(DOCUMENT_JOIN_BUNDLE_AAD_DOMAIN),
        nonce,
        ciphertext,
    )?;
    let signature_start = plaintext
        .len()
        .checked_sub(DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES)
        .filter(|start| *start > 0)
        .ok_or(DocumentJoinBundleError::InvalidBody)?;
    let signature = *plaintext[signature_start..]
        .as_array::<DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES>()
        .ok_or(DocumentJoinBundleError::InvalidBody)?;
    plaintext.truncate(signature_start);
    Ok((plaintext, signature))
}

pub fn verify_document_join_bundle_part(
    key: &SpaceDocumentEpochKey,
    author_device_signing_public_key: &[u8],
    part: &SealedDocumentJoinBundlePart,
) -> Result<(), DocumentJoinBundleError> {
    let header = &part.header;
    validate_bundle_coordinates(&header.scope_id, header.target_epoch)?;
    validate_author_device_id(&header.author_device_id)?;
    if header.part_count == 0 || header.part_index == 0 || header.part_index > header.part_count {
        return Err(DocumentJoinBundleError::InvalidPartSet);
    }
    let (chunk, signature) = open_document_join_bundle_part(key, part)?;
    let aad = PartCoordinates::from_header(header).encode(DOCUMENT_JOIN_BUNDLE_AAD_DOMAIN);
    verify_openmls_device_authority(
        author_device_signing_public_key,
        &part_signature_message(&aad, &sha256(&chunk)),
        &signature,
    )
    .map_err(DocumentJoinBundleError::DeviceSignatureCause)
}

pub fn open_document_join_bundle(
    key: &SpaceDocumentEpochKey,
    scope_id: &str,
    target_epoch: u64,
    parts: &[SealedDocumentJoinBundlePart],
) -> Result<DocumentJoinBundleBody, DocumentJoinBundleError> {
    validate_bundle_coordinates(scope_id, target_epoch)?;
    let first = parts
        .first()
        .ok_or(DocumentJoinBundleError::InvalidPartSet)?;
    let bundle_id = first.header.bundle_id;
    let part_count = first.header.part_count;
    if u64::try_from(parts.len()).map_or_else(|std::num::TryFromIntError { .. }| None, Some)
        != Some(part_count)
    {
        return Err(DocumentJoinBundleError::InvalidPartSet);
    }
    let mut ordered: Vec<Option<&SealedDocumentJoinBundlePart>> = vec![None; parts.len()];
    for part in parts {
        let header = &part.header;
        if header.scope_id != scope_id
            || header.target_epoch != target_epoch
            || header.bundle_id != bundle_id
            || header.part_count != part_count
        {
            return Err(DocumentJoinBundleError::InvalidPartSet);
        }
        let slot = header
            .part_index
            .checked_sub(1)
            .and_then(|offset| {
                usize::try_from(offset).map_or_else(|std::num::TryFromIntError { .. }| None, Some)
            })
            .and_then(|offset| ordered.get_mut(offset))
            .ok_or(DocumentJoinBundleError::InvalidPartSet)?;
        if slot.replace(part).is_some() {
            return Err(DocumentJoinBundleError::InvalidPartSet);
        }
    }
    let mut content = Vec::new();
    let mut chunk_sha256s = Vec::with_capacity(ordered.len());
    for part in ordered.into_iter().flatten() {
        let (chunk, _) = open_document_join_bundle_part(key, part)?;
        chunk_sha256s.push(sha256(&chunk));
        content.extend_from_slice(&chunk);
    }
    let body = decode_bundle_body(
        crate::padme_padding::padme_unpad(&content).map_err(DocumentEpochEnvelopeError::from)?,
    )?;
    if document_join_bundle_id(key, target_epoch, &body, &chunk_sha256s)? != bundle_id {
        return Err(DocumentJoinBundleError::BundleIdMismatch);
    }
    Ok(body)
}

struct PartCoordinates<'a> {
    scope_id: &'a str,
    target_epoch: u64,
    bundle_id: &'a [u8; 32],
    part_index: u64,
    part_count: u64,
    author_device_id: &'a str,
}

impl<'a> PartCoordinates<'a> {
    fn from_header(header: &'a DocumentJoinBundlePartHeader) -> Self {
        Self {
            scope_id: &header.scope_id,
            target_epoch: header.target_epoch,
            bundle_id: &header.bundle_id,
            part_index: header.part_index,
            part_count: header.part_count,
            author_device_id: &header.author_device_id,
        }
    }

    fn encode(&self, domain: &[u8]) -> Vec<u8> {
        let mut encoded = Vec::new();
        append_field(&mut encoded, domain);
        append_field(&mut encoded, self.scope_id.as_bytes());
        append_field(&mut encoded, &self.target_epoch.to_be_bytes());
        append_field(&mut encoded, self.bundle_id);
        append_field(&mut encoded, &self.part_index.to_be_bytes());
        append_field(&mut encoded, &self.part_count.to_be_bytes());
        append_field(&mut encoded, self.author_device_id.as_bytes());
        encoded
    }
}

fn encoded_part_overhead_bytes(scope_id: &str) -> usize {
    let content_free_part = SealedDocumentJoinBundlePart {
        header: DocumentJoinBundlePartHeader {
            scope_id: scope_id.to_string(),
            target_epoch: 0,
            bundle_id: [0; 32],
            part_index: 0,
            part_count: 0,
            author_device_id: "d".repeat(MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES),
            part_sha256: [0; 32],
        },
        sealed_body: Vec::new(),
    };
    encode_document_join_bundle_part(&content_free_part).len()
        + DOCUMENT_JOIN_BUNDLE_PART_SEAL_OVERHEAD_BYTES
}

fn part_signature_message(aad: &[u8], chunk_sha256: &[u8; 32]) -> Vec<u8> {
    let mut message = Vec::new();
    append_field(&mut message, DOCUMENT_JOIN_BUNDLE_SIGNATURE_DOMAIN);
    append_field(&mut message, aad);
    append_field(&mut message, chunk_sha256);
    message
}

fn document_join_bundle_id(
    key: &SpaceDocumentEpochKey,
    target_epoch: u64,
    body: &DocumentJoinBundleBody,
    chunk_sha256s: &[[u8; 32]],
) -> Result<[u8; 32], DocumentJoinBundleError> {
    let target_epoch = target_epoch.to_be_bytes();
    let inputs = [target_epoch.as_slice(), body.document_id.as_bytes()]
        .into_iter()
        .chain(
            chunk_sha256s
                .iter()
                .map(|chunk_sha256| chunk_sha256.as_slice()),
        )
        .collect::<Vec<_>>();
    Ok(space_document_relay_label(
        key,
        DOCUMENT_JOIN_BUNDLE_ID_RELAY_LABEL_DOMAIN,
        &inputs,
    )?)
}

fn validate_bundle_coordinates(
    scope_id: &str,
    target_epoch: u64,
) -> Result<(), DocumentJoinBundleError> {
    if validate_sync_scope_id(scope_id).is_err() || target_epoch == 0 {
        return Err(DocumentJoinBundleError::InvalidCoordinates);
    }
    Ok(())
}

fn validate_author_device_id(author_device_id: &str) -> Result<(), DocumentJoinBundleError> {
    if author_device_id.trim().is_empty()
        || author_device_id.len() > MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES
    {
        return Err(DocumentJoinBundleError::InvalidCoordinates);
    }
    Ok(())
}

fn validate_bundle_body(body: &DocumentJoinBundleBody) -> Result<(), DocumentJoinBundleError> {
    if validate_sync_stream_id(&body.document_id).is_err() || body.full_state.is_empty() {
        return Err(DocumentJoinBundleError::InvalidBody);
    }
    Ok(())
}

fn encode_bundle_body(body: &DocumentJoinBundleBody) -> Result<Vec<u8>, DocumentJoinBundleError> {
    validate_bundle_body(body)?;
    let mut encoded = Vec::new();
    append_field(&mut encoded, DOCUMENT_JOIN_BUNDLE_BODY_DOMAIN);
    append_field(&mut encoded, body.document_id.as_bytes());
    append_field(&mut encoded, &body.full_state);
    Ok(encoded)
}

fn decode_bundle_body(encoded: &[u8]) -> Result<DocumentJoinBundleBody, DocumentJoinBundleError> {
    let mut cursor = 0_usize;
    if read_field(encoded, &mut cursor)? != DOCUMENT_JOIN_BUNDLE_BODY_DOMAIN {
        return Err(DocumentJoinBundleError::InvalidBody);
    }
    let document_id = String::from_utf8(read_field(encoded, &mut cursor)?.to_vec()).map_err(
        |error| match error.utf8_error().error_len() {
            Some(_) => DocumentJoinBundleError::BodyUtf8InvalidSequence,
            None => DocumentJoinBundleError::BodyUtf8IncompleteSequence,
        },
    )?;
    let full_state = read_field(encoded, &mut cursor)?.to_vec();
    if cursor != encoded.len() {
        return Err(DocumentJoinBundleError::InvalidBody);
    }
    let body = DocumentJoinBundleBody {
        document_id,
        full_state,
    };
    validate_bundle_body(&body)?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_openmls_device_signing_key_pair;

    const SCOPE: &str = "space-a";
    const EPOCH: u64 = 7;
    const AUTHOR: &str = "device-alice";

    fn small_part_bytes() -> usize {
        encoded_part_overhead_bytes(SCOPE) + 64
    }

    fn epoch_key(exporter_secret: &[u8], epoch: u64) -> SpaceDocumentEpochKey {
        SpaceDocumentEpochKey::derive_from_exporter_secret(exporter_secret, SCOPE, epoch)
            .expect("document epoch key should derive")
    }

    fn key() -> SpaceDocumentEpochKey {
        epoch_key(b"shared Space epoch exporter output", EPOCH)
    }

    fn body(document_id: &str, full_state: Vec<u8>) -> DocumentJoinBundleBody {
        DocumentJoinBundleBody {
            document_id: document_id.to_string(),
            full_state,
        }
    }

    fn state(length: usize) -> Vec<u8> {
        (0..length).map(|offset| (offset % 251) as u8).collect()
    }

    fn seal(
        signer: &OpenMlsDeviceSigningKeyPair,
        body: &DocumentJoinBundleBody,
    ) -> Vec<SealedDocumentJoinBundlePart> {
        seal_as(AUTHOR, signer, body)
    }

    fn seal_as(
        author_device_id: &str,
        signer: &OpenMlsDeviceSigningKeyPair,
        body: &DocumentJoinBundleBody,
    ) -> Vec<SealedDocumentJoinBundlePart> {
        seal_document_join_bundle(
            &key(),
            signer,
            author_device_id,
            SCOPE,
            EPOCH,
            small_part_bytes(),
            body,
        )
        .expect("bundle should seal")
    }

    #[test]
    fn bundle_round_trips_across_part_boundaries_and_reseals_to_identical_bytes() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let longest_author = "d".repeat(MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES);
        for (author, length) in [AUTHOR, longest_author.as_str()]
            .into_iter()
            .flat_map(|author| (1..=130).chain([1_000]).map(move |length| (author, length)))
        {
            let original = body("project-document-a", state(length));
            let parts = seal_as(author, &signer, &original);
            assert!(
                parts
                    .iter()
                    .all(|part| encode_document_join_bundle_part(part).len() <= small_part_bytes()),
                "an encoded part must fit the part limit at length {length} for a {}-byte author",
                author.len(),
            );
            assert_eq!(
                seal_as(author, &signer, &original),
                parts,
                "a retry must reproduce identical bytes so the relay dedupes it at length {length}",
            );
            let mut shuffled = parts.clone();
            shuffled.reverse();
            assert_eq!(
                open_document_join_bundle(&key(), SCOPE, EPOCH, &shuffled),
                Ok(original),
                "parts in any arrival order must reassemble at length {length}",
            );
        }
        assert!(seal(&signer, &body("project-document-a", state(1_000))).len() > 1);
        assert_eq!(
            seal_document_join_bundle(
                &key(),
                &signer,
                AUTHOR,
                SCOPE,
                EPOCH,
                encoded_part_overhead_bytes(SCOPE),
                &body("project-document-a", state(8)),
            ),
            Err(DocumentJoinBundleError::InvalidCoordinates),
            "a part limit with no room for content must refuse rather than cut empty parts",
        );
    }

    #[test]
    fn authors_of_any_valid_id_length_cut_identically_and_verify_only_as_their_embedded_author() {
        let short = generate_openmls_device_signing_key_pair().expect("short-id signer");
        let medium = generate_openmls_device_signing_key_pair().expect("medium-id signer");
        let longest = generate_openmls_device_signing_key_pair().expect("longest-id signer");
        let mallory = generate_openmls_device_signing_key_pair().expect("mallory signer");
        let longest_id = "d".repeat(MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES);
        let authority = [
            ("a", &short),
            ("device-carol-laptop", &medium),
            (longest_id.as_str(), &longest),
            ("device-mallory", &mallory),
        ];
        let resolve = |author_device_id: &str| {
            authority
                .iter()
                .find(|(device_id, _)| *device_id == author_device_id)
                .map(|(_, signer)| signer.public_key())
                .expect("the author device must resolve through authority")
        };
        let original = body("project-document-a", state(200));
        let sealed_by_author = authority[..3]
            .iter()
            .map(|(device_id, signer)| seal_as(device_id, signer, &original))
            .collect::<Vec<_>>();
        let reference = &sealed_by_author[0];
        for (sealed, (device_id, _)) in sealed_by_author.iter().zip(&authority) {
            assert_eq!(
                sealed.len(),
                reference.len(),
                "a {}-byte author must cut into the same parts",
                device_id.len(),
            );
            for (part, reference_part) in sealed.iter().zip(reference) {
                assert_eq!(part.header.bundle_id, reference_part.header.bundle_id);
                assert_eq!(
                    part.sealed_body.len(),
                    reference_part.sealed_body.len(),
                    "a {}-byte author must cut parts of the same sealed length",
                    device_id.len(),
                );
                assert_eq!(part.header.author_device_id, *device_id);
            }
        }
        assert!(reference.len() >= 3);
        let mixed = (0..reference.len())
            .map(|part_index| sealed_by_author[part_index % 3][part_index].clone())
            .collect::<Vec<_>>();
        for part in &mixed {
            assert_eq!(
                verify_document_join_bundle_part(
                    &key(),
                    resolve(&part.header.author_device_id),
                    part
                ),
                Ok(()),
                "every part must verify against the key its own header names",
            );
            for (device_id, signer) in authority {
                if device_id != part.header.author_device_id {
                    assert_eq!(
                        verify_document_join_bundle_part(&key(), signer.public_key(), part),
                        Err(DocumentJoinBundleError::DeviceSignatureCause(
                            crate::EnvelopeCryptoError::MlsSignatureMismatch(
                                crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningVerify.rejection(
                                    crate::mls::openmls_diagnostic_codes::OpenMlsCryptoFailure::InvalidSignature,
                                ),
                            ),
                        )),
                        "a part must not verify under a {}-byte device that did not sign it",
                        device_id.len(),
                    );
                }
            }
        }
        assert_eq!(
            open_document_join_bundle(&key(), SCOPE, EPOCH, &mixed),
            Ok(original.clone()),
            "a bundle finished from parts by short, medium and maximum-length authors must open",
        );

        let mut claimed = reference[0].clone();
        claimed.header.author_device_id = "device-mallory".to_string();
        for (device_id, signer) in authority {
            assert_eq!(
                verify_document_join_bundle_part(&key(), signer.public_key(), &claimed),
                Err(DocumentJoinBundleError::AuthenticationFailed),
                "a rewritten author must not open under a {}-byte device",
                device_id.len(),
            );
        }
        assert_eq!(
            seal_document_join_bundle(
                &key(),
                &short,
                &"d".repeat(MAX_HEAD_ATTESTATION_DEVICE_ID_BYTES + 1),
                SCOPE,
                EPOCH,
                small_part_bytes(),
                &original,
            ),
            Err(DocumentJoinBundleError::InvalidCoordinates),
            "an author id above the device id bound would break the reserved header allowance",
        );
    }

    #[test]
    fn wrong_epoch_key_fails_to_open() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let parts = seal(&signer, &body("project-document-a", state(200)));
        for (case, wrong_key) in [
            (
                "other exporter secret",
                epoch_key(b"different Space epoch exporter output", EPOCH),
            ),
            (
                "next epoch key",
                epoch_key(b"shared Space epoch exporter output", EPOCH + 1),
            ),
        ] {
            assert_eq!(
                open_document_join_bundle(&wrong_key, SCOPE, EPOCH, &parts),
                Err(DocumentJoinBundleError::AuthenticationFailed),
                "{case} must not release plaintext",
            );
        }
    }

    #[test]
    fn same_bundle_under_a_different_epoch_key_yields_a_different_bundle_id_and_part_digests() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let original = body("project-document-a", state(200));
        let parts = seal(&signer, &original);
        for (case, other_key) in [
            (
                "other exporter secret",
                epoch_key(b"different Space epoch exporter output", EPOCH),
            ),
            (
                "next epoch key",
                epoch_key(b"shared Space epoch exporter output", EPOCH + 1),
            ),
        ] {
            let under_other_key = seal_document_join_bundle(
                &other_key,
                &signer,
                AUTHOR,
                SCOPE,
                EPOCH,
                small_part_bytes(),
                &original,
            )
            .expect("bundle should seal under the other key");
            assert_ne!(
                under_other_key[0].header.bundle_id, parts[0].header.bundle_id,
                "{case}: the bundle id must depend on the epoch key, not only on the plaintext",
            );
            for part in &under_other_key {
                assert!(
                    parts
                        .iter()
                        .all(|original_part| original_part.header.part_sha256
                            != part.header.part_sha256),
                    "{case}: no part digest may be reproducible without the epoch key",
                );
            }
        }
    }

    #[test]
    fn every_authenticated_header_field_rejects_substitution_at_open_and_at_signature_check() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let parts = seal(&signer, &body("project-document-a", state(150)));
        assert!(parts.len() >= 3);
        let other_bundle_id = seal(&signer, &body("project-document-b", state(150)))[0]
            .header
            .bundle_id;

        let mut variants = Vec::new();
        let mut scope = parts.clone();
        scope
            .iter_mut()
            .for_each(|part| part.header.scope_id = "space-b".to_string());
        variants.push(("scope id", "space-b", EPOCH, scope));
        let mut epoch = parts.clone();
        epoch
            .iter_mut()
            .for_each(|part| part.header.target_epoch = EPOCH + 1);
        variants.push(("target epoch", SCOPE, EPOCH + 1, epoch));
        let mut bundle_id = parts.clone();
        bundle_id
            .iter_mut()
            .for_each(|part| part.header.bundle_id = other_bundle_id);
        variants.push(("bundle id", SCOPE, EPOCH, bundle_id));
        let mut part_index = parts.clone();
        part_index[0].header.part_index = 2;
        part_index[1].header.part_index = 1;
        variants.push(("part index", SCOPE, EPOCH, part_index));
        let mut part_count = parts[..parts.len() - 1].to_vec();
        let shortened_count = part_count.len() as u64;
        part_count
            .iter_mut()
            .for_each(|part| part.header.part_count = shortened_count);
        variants.push(("part count", SCOPE, EPOCH, part_count));

        for (case, open_scope, open_epoch, variant) in variants {
            assert_eq!(
                open_document_join_bundle(&key(), open_scope, open_epoch, &variant),
                Err(DocumentJoinBundleError::AuthenticationFailed),
                "{case} substitution must fail authentication, not a structural check",
            );
            for tampered in &variant {
                let original = parts
                    .iter()
                    .find(|part| part.sealed_body == tampered.sealed_body)
                    .expect("variant keeps the sealed body");
                if original.header != tampered.header {
                    assert_eq!(
                        verify_document_join_bundle_part(&key(), signer.public_key(), tampered),
                        Err(DocumentJoinBundleError::AuthenticationFailed),
                        "{case} substitution must fail the part's authenticated open",
                    );
                }
            }
        }
    }

    #[test]
    fn part_digest_mismatch_is_refused_and_recomputing_the_digest_does_not_help() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let parts = seal(&signer, &body("project-document-a", state(150)));
        let mut tampered = parts.clone();
        tampered[1].sealed_body[SPACE_DOCUMENT_NONCE_BYTES] ^= 1;
        assert_eq!(
            verify_document_join_bundle_part(&key(), signer.public_key(), &tampered[1]),
            Err(DocumentJoinBundleError::PartDigestMismatch),
        );
        assert_eq!(
            open_document_join_bundle(&key(), SCOPE, EPOCH, &tampered),
            Err(DocumentJoinBundleError::PartDigestMismatch),
        );

        tampered[1].header.part_sha256 = sha256(&tampered[1].sealed_body);
        assert_eq!(
            verify_document_join_bundle_part(&key(), signer.public_key(), &tampered[1]),
            Err(DocumentJoinBundleError::AuthenticationFailed),
            "the sealed body is authenticated, so a recomputed digest must not open",
        );
        assert_eq!(
            open_document_join_bundle(&key(), SCOPE, EPOCH, &tampered),
            Err(DocumentJoinBundleError::AuthenticationFailed),
        );
    }

    #[test]
    fn incomplete_duplicated_or_cross_bundle_part_sets_are_refused() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let parts = seal(&signer, &body("project-document-a", state(150)));
        let other = seal(&signer, &body("project-document-b", state(150)));
        let edited_state = state(150).iter().map(|byte| byte ^ 1).collect();
        let other_version = seal(&signer, &body("project-document-a", edited_state));
        assert_eq!(parts.len(), other.len());
        assert_eq!(parts.len(), other_version.len());

        let missing = vec![parts[0].clone(), parts[2].clone()];
        let duplicated = vec![parts[0].clone(), parts[0].clone(), parts[2].clone()];
        let mut crossed = parts.clone();
        crossed[1] = other[1].clone();
        let mut mixed_versions = parts.clone();
        mixed_versions[1] = other_version[1].clone();
        for (case, set) in [
            ("empty", Vec::new()),
            ("missing part", missing),
            ("duplicated part", duplicated),
            ("part from another bundle", crossed),
            (
                "part from another version of the same document",
                mixed_versions,
            ),
        ] {
            assert_eq!(
                open_document_join_bundle(&key(), SCOPE, EPOCH, &set),
                Err(DocumentJoinBundleError::InvalidPartSet),
                "{case} must not open",
            );
        }
    }

    #[test]
    fn two_documents_with_identical_text_never_share_a_bundle_id_or_part_digest() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let first = seal(&signer, &body("project-document-a", state(150)));
        let second = seal(&signer, &body("project-document-b", state(150)));
        assert_ne!(first[0].header.bundle_id, second[0].header.bundle_id);
        for part in &first {
            assert!(second
                .iter()
                .all(|other| other.header.part_sha256 != part.header.part_sha256));
        }
    }

    fn reseal_last_part_chunk(
        parts: &[SealedDocumentJoinBundlePart],
        edit: impl FnOnce(&mut Vec<u8>),
    ) -> Vec<SealedDocumentJoinBundlePart> {
        let mut resealed = parts.to_vec();
        let last = resealed.last_mut().expect("bundle has a last part");
        let coordinates = PartCoordinates::from_header(&last.header);
        let (nonce, ciphertext) = last
            .sealed_body
            .split_first_chunk::<SPACE_DOCUMENT_NONCE_BYTES>()
            .expect("sealed body carries a nonce");
        let mut chunk = open_under_document_epoch_key(
            &key(),
            coordinates.encode(DOCUMENT_JOIN_BUNDLE_NONCE_DOMAIN),
            &coordinates.encode(DOCUMENT_JOIN_BUNDLE_AAD_DOMAIN),
            nonce,
            ciphertext,
        )
        .expect("last part should open");
        let signature = chunk.split_off(chunk.len() - DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES);
        edit(&mut chunk);
        chunk.extend_from_slice(&signature);
        let encrypted = seal_under_document_epoch_key(
            &key(),
            coordinates.encode(DOCUMENT_JOIN_BUNDLE_NONCE_DOMAIN),
            &coordinates.encode(DOCUMENT_JOIN_BUNDLE_AAD_DOMAIN),
            &chunk,
        )
        .expect("edited chunk should seal");
        last.sealed_body = encrypted.nonce.to_vec();
        last.sealed_body.extend_from_slice(&encrypted.ciphertext);
        last.header.part_sha256 = sha256(&last.sealed_body);
        resealed
    }

    #[test]
    fn last_part_is_padded_so_small_documents_seal_to_identical_part_sizes() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let part_sizes = |length: usize| {
            seal(&signer, &body("project-document-a", state(length)))
                .iter()
                .map(|part| part.sealed_body.len())
                .collect::<Vec<_>>()
        };
        let smallest = part_sizes(1);
        assert_eq!(
            smallest,
            vec![12 + 64 + DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES + 16; 4]
        );
        for length in [2, 64, 130, 150, 170] {
            assert_eq!(
                part_sizes(length),
                smallest,
                "a {length}-byte document must not change any part size the relay sees",
            );
        }
        let larger = part_sizes(1_000);
        assert_eq!(larger.len(), 17);
        assert!(larger
            .iter()
            .all(|size| *size == 12 + 64 + DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES + 16));
    }

    #[test]
    fn fixed_single_part_bundle_vector_binds_padded_content() {
        let seed = ed25519_dalek::SigningKey::from_bytes(&[5; 32]);
        let signer = crate::openmls_device_signing_key_pair_from_bytes(
            zeroize::Zeroizing::new(seed.to_bytes().to_vec()),
            seed.verifying_key().to_bytes().to_vec(),
        )
        .expect("fixed signer");
        let parts = seal_document_join_bundle(
            &key(),
            &signer,
            AUTHOR,
            SCOPE,
            EPOCH,
            encoded_part_overhead_bytes(SCOPE) + 4_096,
            &body("project-document-a", state(40)),
        )
        .expect("bundle should seal");
        assert_eq!(parts.len(), 1);
        assert_eq!(
            parts[0].sealed_body.len(),
            12 + 256 + DOCUMENT_JOIN_BUNDLE_PART_SIGNATURE_BYTES + 16
        );
        assert_eq!(
            hex(&parts[0].header.bundle_id),
            "ad3c1dc913a95189a061abf0aee2420b80be45f8c784eb558e93278f9f7abd9a"
        );
        assert_eq!(
            hex(&parts[0].header.part_sha256),
            "6c061be9c818a62acf0e8855312b8de49c366fda5536b7ae16c5b4792eecd654"
        );
        assert_eq!(
            open_document_join_bundle(&key(), SCOPE, EPOCH, &parts),
            Ok(body("project-document-a", state(40))),
        );
    }

    #[test]
    fn authentic_last_part_with_malformed_padding_is_refused_before_decoding() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let parts = seal(&signer, &body("project-document-a", state(150)));
        assert_eq!(
            open_document_join_bundle(
                &key(),
                SCOPE,
                EPOCH,
                &reseal_last_part_chunk(&parts, |_| {})
            ),
            Ok(body("project-document-a", state(150))),
            "re-sealing the unchanged chunk must still open, so each refusal below is the padding",
        );
        let cases: [(&str, Box<dyn FnOnce(&mut Vec<u8>)>); 4] = [
            (
                "non-zero padding byte",
                Box::new(|chunk: &mut Vec<u8>| {
                    *chunk.last_mut().expect("chunk has bytes") = 1;
                }),
            ),
            (
                "truncated padding",
                Box::new(|chunk: &mut Vec<u8>| chunk.truncate(chunk.len() - 8)),
            ),
            (
                "extended padding",
                Box::new(|chunk: &mut Vec<u8>| chunk.extend_from_slice(&[0; 16])),
            ),
            (
                "padding stripped",
                Box::new(|chunk: &mut Vec<u8>| {
                    let marker = chunk
                        .iter()
                        .rposition(|byte| *byte == 0x80)
                        .expect("last chunk holds the padding marker");
                    chunk.truncate(marker);
                }),
            ),
        ];
        for (case, edit) in cases {
            assert_eq!(
                open_document_join_bundle(
                    &key(),
                    SCOPE,
                    EPOCH,
                    &reseal_last_part_chunk(&parts, edit)
                ),
                Err(DocumentJoinBundleError::MalformedPadding),
                "{case} must be refused",
            );
        }
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn bundle_body_debug_never_renders_document_state() {
        let rendered = format!("{:?}", body("project-document-a", vec![0, 1, 2, 250]));
        assert!(
            !rendered.contains("250") && !rendered.contains('['),
            "document plaintext must never reach a Debug rendering: {rendered}",
        );
    }
}
