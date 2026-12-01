use std::collections::BTreeMap;

use facets_crypto::{FileContentKey, FILE_CONTENT_KEY_BYTES};
use facets_store::StoreError;
use facets_sync::{LengthPrefixedFieldError, LengthPrefixedFieldReader, LengthPrefixedFieldWriter};

pub(crate) struct CarriedBaselineKey {
    pub file_id: String,
    pub revision_id: String,
    pub(super) content_key: FileContentKey,
}

pub(crate) fn write_operation_content_key(
    writer: &mut LengthPrefixedFieldWriter,
    content_key: Option<&FileContentKey>,
) {
    match content_key {
        Some(content_key) => {
            writer.push_u8(1);
            writer.push_exact(content_key.expose_bytes());
        }
        None => writer.push_u8(0),
    }
}

pub(crate) fn read_operation_content_key(
    reader: &mut LengthPrefixedFieldReader<'_>,
) -> Result<Option<FileContentKey>, LengthPrefixedFieldError> {
    match reader.read_u8()? {
        0 => Ok(None),
        1 => read_content_key(reader).map(Some),
        _ => Err(LengthPrefixedFieldError),
    }
}

pub(crate) fn write_baseline_key_map(
    writer: &mut LengthPrefixedFieldWriter,
    keys: &[CarriedBaselineKey],
) {
    writer.push_u64(keys.len() as u64);
    for key in keys {
        writer.push_field(key.file_id.as_bytes());
        writer.push_field(key.revision_id.as_bytes());
        writer.push_exact(key.content_key.expose_bytes());
    }
}

pub(crate) fn read_baseline_key_map(
    reader: &mut LengthPrefixedFieldReader<'_>,
) -> Result<BTreeMap<(String, String), FileContentKey>, StoreError> {
    let mut keys = BTreeMap::new();
    for _ in 0..reader.read_u64()? {
        let file_id = reader.read_text()?;
        let revision_id = reader.read_text()?;
        let content_key = read_content_key(reader)?;
        if keys.insert((file_id, revision_id), content_key).is_some() {
            return Err(StoreError::InvalidEnvelope {
                cause: facets_store::StoreEnvelopeCause::Direct,
            });
        }
    }
    Ok(keys)
}

fn read_content_key(
    reader: &mut LengthPrefixedFieldReader<'_>,
) -> Result<FileContentKey, LengthPrefixedFieldError> {
    FileContentKey::from_slice(reader.read_exact(FILE_CONTENT_KEY_BYTES)?)
        .ok_or(LengthPrefixedFieldError)
}

pub(crate) fn content_key_matches_commitment(
    content_key: &FileContentKey,
    space_id: &facets_sync::SpaceId,
    revision_id: &str,
    key_commitment: &str,
) -> bool {
    content_key
        .commitment(space_id, revision_id)
        .matches_hex(key_commitment)
}
