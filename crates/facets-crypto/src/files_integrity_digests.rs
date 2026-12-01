use crate::digest::{purpose_sha256_hasher, sha256, sha256_hex};
use crate::length_prefixed::append_length_prefixed;

const CONTENT_ADDRESSED_FILE_ID_DOMAIN: &[u8] = b"facets-file-id-v3";

pub struct FileContentIdentity<'a> {
    pub space_id: &'a str,
    pub revision_id: &'a str,
    pub uploader_account_id: &'a str,
    pub key_commitment_sha256: &'a str,
    pub ciphertext_sha256: &'a str,
    pub plaintext_size_bytes: u64,
    pub declared_media_type: Option<&'a str>,
    pub extension_hint: Option<&'a str>,
    pub source_project_id: Option<&'a str>,
    pub origin_project_id: Option<&'a str>,
    pub content_facts: &'a [u8],
    pub preview: Option<FilePreviewIdentity<'a>>,
}

pub struct FilePreviewIdentity<'a> {
    pub pixel_width: u32,
    pub pixel_height: u32,
    pub plaintext_size_bytes: u64,
    pub ciphertext_sha256: &'a str,
}

pub fn content_addressed_file_id(identity: &FileContentIdentity<'_>) -> String {
    let mut preimage = Vec::new();
    for field in [
        CONTENT_ADDRESSED_FILE_ID_DOMAIN,
        identity.space_id.as_bytes(),
        identity.revision_id.as_bytes(),
        identity.uploader_account_id.as_bytes(),
        identity.key_commitment_sha256.as_bytes(),
        identity.ciphertext_sha256.as_bytes(),
        &identity.plaintext_size_bytes.to_be_bytes(),
    ] {
        append_length_prefixed(&mut preimage, field);
    }
    for optional in [
        identity.declared_media_type,
        identity.extension_hint,
        identity.source_project_id,
        identity.origin_project_id,
    ] {
        match optional {
            Some(value) => {
                append_length_prefixed(&mut preimage, &[1]);
                append_length_prefixed(&mut preimage, value.as_bytes());
            }
            None => append_length_prefixed(&mut preimage, &[0]),
        }
    }
    append_length_prefixed(&mut preimage, identity.content_facts);
    match &identity.preview {
        Some(preview) => {
            append_length_prefixed(&mut preimage, &[1]);
            for field in [
                preview.pixel_width.to_be_bytes().as_slice(),
                preview.pixel_height.to_be_bytes().as_slice(),
                preview.plaintext_size_bytes.to_be_bytes().as_slice(),
                preview.ciphertext_sha256.as_bytes(),
            ] {
                append_length_prefixed(&mut preimage, field);
            }
        }
        None => append_length_prefixed(&mut preimage, &[0]),
    }
    sha256_hex(&preimage)
}

pub fn file_content_sha256_hex(content: &[u8]) -> String {
    sha256_hex(content)
}

purpose_sha256_hasher!(FileContentHasher);

pub fn object_edge_request_body_sha256_hex(body: &[u8]) -> String {
    sha256_hex(body)
}

pub fn files_tree_snapshot_sha256(bytes: &[u8]) -> [u8; 32] {
    sha256(bytes)
}

pub fn file_storage_path_segment_sha256_hex(identifier: &str) -> String {
    sha256_hex(identifier.as_bytes())
}

pub fn file_tree_identifier_sha256_hex(coordinates: &str) -> String {
    sha256_hex(coordinates.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity<'a>(
        fields: [&'a str; 5],
        optional: [Option<&'a str>; 4],
    ) -> FileContentIdentity<'a> {
        FileContentIdentity {
            space_id: fields[0],
            revision_id: fields[1],
            uploader_account_id: fields[2],
            key_commitment_sha256: fields[3],
            ciphertext_sha256: fields[4],
            plaintext_size_bytes: 4096,
            declared_media_type: optional[0],
            extension_hint: optional[1],
            source_project_id: optional[2],
            origin_project_id: optional[3],
            content_facts:
                br#"{"kind":"image","format":"jpeg","pixelWidth":4000,"pixelHeight":3000}"#,
            preview: Some(FilePreviewIdentity {
                pixel_width: 2048,
                pixel_height: 1536,
                plaintext_size_bytes: 400_000,
                ciphertext_sha256: PREVIEW_CIPHERTEXT_SHA256,
            }),
        }
    }

    const PREVIEW_CIPHERTEXT_SHA256: &str =
        "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc";

    #[test]
    fn content_addressed_file_id_matches_the_length_prefixed_vector_and_binds_every_creation_fact()
    {
        let commitment = "a".repeat(64);
        let ciphertext = "b".repeat(64);
        let fields = [
            "space-a",
            "revision-a",
            "account-a",
            &commitment,
            &ciphertext,
        ];
        let optional = [Some("text/plain"), Some("txt"), None, Some("project-a")];
        let honest = content_addressed_file_id(&identity(fields, optional));
        assert_eq!(
            honest,
            "cb938bd9d8195e5c0ed8a9e13a06a0154f7d8566d803d7253cd41896ee73b0d6"
        );
        for index in 0..fields.len() {
            let mut changed = fields;
            let replaced = format!("{}x", fields[index]);
            changed[index] = &replaced;
            assert_ne!(
                content_addressed_file_id(&identity(changed, optional)),
                honest,
                "field {index} must be bound"
            );
        }
        for index in 0..optional.len() {
            for replacement in [None, Some(""), Some("other")] {
                let mut changed = optional;
                changed[index] = replacement;
                if changed == optional {
                    continue;
                }
                assert_ne!(
                    content_addressed_file_id(&identity(fields, changed)),
                    honest,
                    "creation fact {index} must be bound, including absent against empty"
                );
            }
        }
        let mut resized = identity(fields, optional);
        resized.plaintext_size_bytes = 4097;
        assert_ne!(
            content_addressed_file_id(&resized),
            honest,
            "the plaintext size must be bound"
        );
        assert_ne!(
            content_addressed_file_id(&identity(
                [
                    "space-ar",
                    "evision-a",
                    "account-a",
                    &commitment,
                    &ciphertext
                ],
                optional
            )),
            honest,
            "field boundaries must be unambiguous"
        );
        let mut other_content = identity(fields, optional);
        other_content.content_facts = br#"{"kind":"other"}"#;
        assert_ne!(
            content_addressed_file_id(&other_content),
            honest,
            "the received content facts must be bound so a relay cannot raise or lower the kind"
        );
        let mut without_preview = identity(fields, optional);
        without_preview.preview = None;
        assert_ne!(
            content_addressed_file_id(&without_preview),
            honest,
            "stripping the preview must change the file id"
        );
        let tampered_previews = [
            (1, 1536, 400_000, PREVIEW_CIPHERTEXT_SHA256),
            (2048, 1, 400_000, PREVIEW_CIPHERTEXT_SHA256),
            (2048, 1536, 400_001, PREVIEW_CIPHERTEXT_SHA256),
            (2048, 1536, 400_000, ciphertext.as_str()),
        ];
        for (pixel_width, pixel_height, plaintext_size_bytes, ciphertext_sha256) in
            tampered_previews
        {
            let mut tampered = identity(fields, optional);
            tampered.preview = Some(FilePreviewIdentity {
                pixel_width,
                pixel_height,
                plaintext_size_bytes,
                ciphertext_sha256,
            });
            assert_ne!(
                content_addressed_file_id(&tampered),
                honest,
                "every preview fact must be bound"
            );
        }
    }
}
