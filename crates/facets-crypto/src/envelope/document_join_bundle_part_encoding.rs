use crate::envelope::document_epoch::{append_field, read_field};
use crate::envelope::document_join_bundle::{
    DocumentJoinBundleError, DocumentJoinBundlePartHeader, SealedDocumentJoinBundlePart,
};

pub const DOCUMENT_JOIN_BUNDLE_PART_ENCODING_VERSION: u8 = 3;

const SCOPE_ID_FIELD: u8 = 1;
const TARGET_EPOCH_FIELD: u8 = 2;
const BUNDLE_ID_FIELD: u8 = 3;
const PART_INDEX_FIELD: u8 = 4;
const PART_COUNT_FIELD: u8 = 5;
const AUTHOR_DEVICE_ID_FIELD: u8 = 6;
const SEALED_BODY_SHA256_FIELD: u8 = 7;
const SEALED_BODY_FIELD: u8 = 8;

pub fn encode_document_join_bundle_part(part: &SealedDocumentJoinBundlePart) -> Vec<u8> {
    let header = &part.header;
    let mut encoded = vec![DOCUMENT_JOIN_BUNDLE_PART_ENCODING_VERSION];
    append_tagged_field(&mut encoded, SCOPE_ID_FIELD, header.scope_id.as_bytes());
    append_tagged_field(
        &mut encoded,
        TARGET_EPOCH_FIELD,
        &header.target_epoch.to_be_bytes(),
    );
    append_tagged_field(&mut encoded, BUNDLE_ID_FIELD, &header.bundle_id);
    append_tagged_field(
        &mut encoded,
        PART_INDEX_FIELD,
        &header.part_index.to_be_bytes(),
    );
    append_tagged_field(
        &mut encoded,
        PART_COUNT_FIELD,
        &header.part_count.to_be_bytes(),
    );
    append_tagged_field(
        &mut encoded,
        AUTHOR_DEVICE_ID_FIELD,
        header.author_device_id.as_bytes(),
    );
    append_tagged_field(&mut encoded, SEALED_BODY_SHA256_FIELD, &header.part_sha256);
    append_tagged_field(&mut encoded, SEALED_BODY_FIELD, &part.sealed_body);
    encoded
}

pub fn decode_document_join_bundle_part(
    encoded: &[u8],
) -> Result<SealedDocumentJoinBundlePart, DocumentJoinBundleError> {
    let (&version, fields) = encoded
        .split_first()
        .ok_or(DocumentJoinBundleError::InvalidPartEncoding)?;
    if version != DOCUMENT_JOIN_BUNDLE_PART_ENCODING_VERSION {
        return Err(DocumentJoinBundleError::InvalidPartEncoding);
    }
    let mut cursor = 0_usize;
    let scope_id =
        String::from_utf8(read_tagged_field(fields, &mut cursor, SCOPE_ID_FIELD)?.to_vec())
            .map_err(|error| match error.utf8_error().error_len() {
                Some(_) => DocumentJoinBundleError::PartScopeUtf8InvalidSequence,
                None => DocumentJoinBundleError::PartScopeUtf8IncompleteSequence,
            })?;
    let target_epoch =
        u64::from_be_bytes(read_fixed_field(fields, &mut cursor, TARGET_EPOCH_FIELD)?);
    let bundle_id = read_fixed_field(fields, &mut cursor, BUNDLE_ID_FIELD)?;
    let part_index = u64::from_be_bytes(read_fixed_field(fields, &mut cursor, PART_INDEX_FIELD)?);
    let part_count = u64::from_be_bytes(read_fixed_field(fields, &mut cursor, PART_COUNT_FIELD)?);
    let author_device_id =
        String::from_utf8(read_tagged_field(fields, &mut cursor, AUTHOR_DEVICE_ID_FIELD)?.to_vec())
            .map_err(|error| match error.utf8_error().error_len() {
                Some(_) => DocumentJoinBundleError::PartAuthorUtf8InvalidSequence,
                None => DocumentJoinBundleError::PartAuthorUtf8IncompleteSequence,
            })?;
    let part_sha256 = read_fixed_field(fields, &mut cursor, SEALED_BODY_SHA256_FIELD)?;
    let sealed_body = read_tagged_field(fields, &mut cursor, SEALED_BODY_FIELD)?.to_vec();
    if cursor != fields.len() {
        return Err(DocumentJoinBundleError::InvalidPartEncoding);
    }
    Ok(SealedDocumentJoinBundlePart {
        header: DocumentJoinBundlePartHeader {
            scope_id,
            target_epoch,
            bundle_id,
            part_index,
            part_count,
            author_device_id,
            part_sha256,
        },
        sealed_body,
    })
}

fn append_tagged_field(encoded: &mut Vec<u8>, field: u8, value: &[u8]) {
    encoded.push(field);
    append_field(encoded, value);
}

fn read_tagged_field<'a>(
    fields: &'a [u8],
    cursor: &mut usize,
    field: u8,
) -> Result<&'a [u8], DocumentJoinBundleError> {
    if fields.get(*cursor) != Some(&field) {
        return Err(DocumentJoinBundleError::InvalidPartEncoding);
    }
    *cursor += 1;
    read_field(fields, cursor).map_err(DocumentJoinBundleError::PartFieldRead)
}

fn read_fixed_field<const N: usize>(
    fields: &[u8],
    cursor: &mut usize,
    field: u8,
) -> Result<[u8; N], DocumentJoinBundleError> {
    read_tagged_field(fields, cursor, field)?
        .try_into()
        .map_err(|std::array::TryFromSliceError { .. }| {
            DocumentJoinBundleError::InvalidPartEncoding
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::envelope::document_epoch::SpaceDocumentEpochKey;
    use crate::{
        generate_openmls_device_signing_key_pair, open_document_join_bundle,
        seal_document_join_bundle, space_admission_document_part_sha256,
        verify_document_join_bundle_part, DocumentJoinBundleBody,
    };

    const SCOPE: &str = "space-a";
    const EPOCH: u64 = 7;
    const AUTHOR: &str = "device-alice";

    fn key() -> SpaceDocumentEpochKey {
        SpaceDocumentEpochKey::derive_from_exporter_secret(
            b"shared Space epoch exporter output",
            SCOPE,
            EPOCH,
        )
        .expect("document epoch key should derive")
    }

    fn body() -> DocumentJoinBundleBody {
        DocumentJoinBundleBody {
            document_id: "project-document-a".to_string(),
            full_state: (0..400).map(|offset| (offset % 251) as u8).collect(),
        }
    }

    fn tagged_fields(encoded: &[u8]) -> Vec<Vec<u8>> {
        let mut fields = Vec::new();
        let mut cursor = 1;
        while cursor < encoded.len() {
            let length_start = cursor + 1;
            let length = u64::from_be_bytes(
                encoded[length_start..length_start + 8]
                    .try_into()
                    .expect("length prefix"),
            ) as usize;
            let end = length_start + 8 + length;
            fields.push(encoded[cursor..end].to_vec());
            cursor = end;
        }
        fields
    }

    #[test]
    fn only_the_canonical_part_encoding_decodes_and_it_round_trips_to_a_verifiable_bundle() {
        let signer = generate_openmls_device_signing_key_pair().expect("signer");
        let parts = seal_document_join_bundle(&key(), &signer, AUTHOR, SCOPE, EPOCH, 768, &body())
            .expect("bundle should seal");
        assert!(parts.len() >= 2);
        let decoded = parts
            .iter()
            .map(|part| decode_document_join_bundle_part(&encode_document_join_bundle_part(part)))
            .collect::<Result<Vec<_>, _>>()
            .expect("canonical encodings should decode");
        assert_eq!(decoded, parts);
        for part in &decoded {
            assert_eq!(
                verify_document_join_bundle_part(&key(), signer.public_key(), part),
                Ok(())
            );
        }
        assert_eq!(
            open_document_join_bundle(&key(), SCOPE, EPOCH, &decoded),
            Ok(body())
        );

        let encoded = encode_document_join_bundle_part(&parts[0]);
        let fields = tagged_fields(&encoded);
        assert_eq!(fields.len(), 8);
        let field_starts = fields
            .iter()
            .scan(1_usize, |position, field| {
                let start = *position;
                *position += field.len();
                Some(start)
            })
            .collect::<Vec<_>>();
        for length in 0..encoded.len() {
            let expected = if length == 0 || field_starts.contains(&length) {
                DocumentJoinBundleError::InvalidPartEncoding
            } else {
                DocumentJoinBundleError::PartFieldRead(
                    crate::DocumentEpochEnvelopeError::InvalidBody,
                )
            };
            assert_eq!(
                decode_document_join_bundle_part(&encoded[..length]),
                Err(expected),
                "truncated to {length} bytes must not decode to a part",
            );
        }
        let mut refused = Vec::new();
        for version in [0, DOCUMENT_JOIN_BUNDLE_PART_ENCODING_VERSION + 1] {
            let mut other_version = encoded.clone();
            other_version[0] = version;
            refused.push((format!("version {version}"), other_version));
        }
        for (case, suffix) in [
            ("one trailing byte", vec![0]),
            ("a repeated sealed body field", fields[7].clone()),
        ] {
            refused.push((case.to_string(), [encoded.as_slice(), &suffix].concat()));
        }
        for first in 0..fields.len() {
            for second in first + 1..fields.len() {
                let mut reordered = fields.clone();
                reordered.swap(first, second);
                refused.push((
                    format!("fields {} and {} swapped", first + 1, second + 1),
                    [
                        vec![DOCUMENT_JOIN_BUNDLE_PART_ENCODING_VERSION],
                        reordered.concat(),
                    ]
                    .concat(),
                ));
            }
        }
        for (case, bytes) in refused {
            assert_eq!(
                decode_document_join_bundle_part(&bytes),
                Err(DocumentJoinBundleError::InvalidPartEncoding),
                "{case} must not decode to a part",
            );
        }
    }

    #[test]
    fn relay_digest_covers_the_whole_encoded_part_and_each_author_seals_its_own_body() {
        let alice = generate_openmls_device_signing_key_pair().expect("alice signer");
        let carol = generate_openmls_device_signing_key_pair().expect("carol signer");
        let seal = |author_device_id, signer| {
            seal_document_join_bundle(&key(), signer, author_device_id, SCOPE, EPOCH, 768, &body())
                .expect("bundle should seal")
        };
        let from_alice = seal(AUTHOR, &alice);
        let alice_retry = seal(AUTHOR, &alice);
        let from_carol = seal("device-carol", &carol);
        for ((alice_part, retry_part), carol_part) in
            from_alice.iter().zip(&alice_retry).zip(&from_carol)
        {
            let relay_digest = |part| {
                space_admission_document_part_sha256(&encode_document_join_bundle_part(part))
            };
            assert_eq!(
                relay_digest(alice_part),
                relay_digest(retry_part),
                "an uploader's retry must reproduce the relay digest so the relay stores one row",
            );
            assert_eq!(alice_part.header.part_sha256, retry_part.header.part_sha256);
            assert_ne!(
                alice_part.header.part_sha256, carol_part.header.part_sha256,
                "the sealed body carries its author's signature, so each author's copy differs",
            );
            assert_ne!(
                relay_digest(alice_part),
                relay_digest(carol_part),
                "the relay digest binds the signer, so a second signer's copy is its own row",
            );
        }
    }
}
