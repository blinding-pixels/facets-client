const DOCUMENT_UPDATE_PART_DOMAIN: &[u8] = b"facets.space-document.update-part.v1";
const DOCUMENT_UPDATE_PART_VERSION: u8 = 1;

pub(crate) const DOCUMENT_UPDATE_PART_MAX_CHUNK_BYTES: usize =
    facets_sync::MAX_DOCUMENT_LANE_PAYLOAD_BYTES
        - ((8 + DOCUMENT_UPDATE_PART_DOMAIN.len()) + 1 + (8 + 32) + 8 + 8 + 8);
pub const DOCUMENT_UPDATE_MAX_BYTES: usize =
    DOCUMENT_UPDATE_PART_MAX_CHUNK_BYTES * facets_store::DOCUMENT_UPDATE_PART_MAX_COUNT as usize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DocumentUpdatePartFrame {
    pub(super) group_digest: [u8; 32],
    pub(super) part_index: u64,
    pub(super) part_count: u64,
    pub(super) chunk: Vec<u8>,
}

pub(crate) fn encode_document_update_part(
    group_digest: &[u8; 32],
    part_index: u64,
    part_count: u64,
    chunk: &[u8],
) -> Vec<u8> {
    let mut writer = facets_sync::LengthPrefixedFieldWriter::new();
    writer.push_field(DOCUMENT_UPDATE_PART_DOMAIN);
    writer.push_u8(DOCUMENT_UPDATE_PART_VERSION);
    writer.push_field(group_digest);
    writer.push_u64(part_index);
    writer.push_u64(part_count);
    writer.push_field(chunk);
    writer.into_bytes()
}

pub(super) fn decode_document_update_part(
    encoded: &[u8],
) -> Result<DocumentUpdatePartFrame, crate::SyncGateRefusal> {
    let mut reader = facets_sync::LengthPrefixedFieldReader::new(encoded);
    if reader
        .read_field()
        .map_err(document_update_part_frame_refusal)?
        != DOCUMENT_UPDATE_PART_DOMAIN
        || reader
            .read_u8()
            .map_err(document_update_part_frame_refusal)?
            != DOCUMENT_UPDATE_PART_VERSION
    {
        return Err(crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid);
    }
    let group_digest = reader
        .read_field()
        .map_err(document_update_part_frame_refusal)?
        .try_into()
        .map_err(|_| crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid)?;
    let part_index = reader
        .read_u64()
        .map_err(document_update_part_frame_refusal)?;
    let part_count = reader
        .read_u64()
        .map_err(document_update_part_frame_refusal)?;
    if part_count > facets_store::DOCUMENT_UPDATE_PART_MAX_COUNT {
        return Err(crate::SyncGateRefusal::DocumentLaneUpdatePartCountInvalid);
    }
    let chunk = reader
        .read_field()
        .map_err(document_update_part_frame_refusal)?
        .to_vec();
    reader
        .finish()
        .map_err(document_update_part_frame_refusal)?;
    if chunk.is_empty()
        || chunk.len() > facets_sync::RELAY_MAX_ENVELOPE_BYTES
        || part_index == 0
        || part_index > part_count
    {
        return Err(crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid);
    }
    Ok(DocumentUpdatePartFrame {
        group_digest,
        part_index,
        part_count,
        chunk,
    })
}

fn document_update_part_frame_refusal(
    _: facets_sync::LengthPrefixedFieldError,
) -> crate::SyncGateRefusal {
    crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid
}
