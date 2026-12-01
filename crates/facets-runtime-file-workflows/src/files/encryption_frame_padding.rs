use super::MAX_CLOUD_FILE_REVISION_BYTES;
use facets_sync::relay::transport::object_broker::{
    encrypted_file_revision_size, file_encryption_record_count, file_encryption_record_layout,
    padded_file_encryption_frame_size,
    FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES as SHARED_AEAD_TAG_BYTES,
    FILE_ENCRYPTION_FRAME_NONCE_BYTES as SHARED_NONCE_BYTES,
    FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES as SHARED_PLAINTEXT_BYTES,
};

pub(crate) const FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES: usize = SHARED_AEAD_TAG_BYTES as usize;
pub(crate) const FILE_ENCRYPTION_FRAME_NONCE_BYTES: usize = SHARED_NONCE_BYTES as usize;
pub(crate) const FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES: usize = SHARED_PLAINTEXT_BYTES as usize;

pub(crate) fn pad_plaintext_frame(
    file_plaintext_size_bytes: u64,
    is_final_frame: bool,
    plaintext_frame: &mut Vec<u8>,
) -> Option<usize> {
    let padded_size = padded_plaintext_frame_size(
        file_plaintext_size_bytes,
        plaintext_frame.len(),
        is_final_frame,
    )?;
    plaintext_frame.resize(padded_size, 0);
    Some(padded_size)
}

pub(crate) fn unpadded_plaintext_frame(
    file_plaintext_size_bytes: u64,
    frame_plaintext_size_bytes: u64,
    is_last_frame: bool,
    decrypted_frame: &[u8],
) -> Option<&[u8]> {
    let plaintext_size = usize::try_from(frame_plaintext_size_bytes)
        .map_or_else(|std::num::TryFromIntError { .. }| None, Some)?;
    let uses_final_encryption_frame_padding =
        plaintext_size < FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES;
    if uses_final_encryption_frame_padding && !is_last_frame {
        return None;
    }
    let padded_size = padded_plaintext_frame_size(
        file_plaintext_size_bytes,
        plaintext_size,
        uses_final_encryption_frame_padding,
    )?;
    if decrypted_frame.len() != padded_size
        || decrypted_frame
            .get(plaintext_size..)?
            .iter()
            .any(|byte| *byte != 0)
    {
        return None;
    }
    decrypted_frame.get(..plaintext_size)
}

pub(crate) fn estimated_encrypted_file_size(file_plaintext_size_bytes: u64) -> Option<u64> {
    encrypted_file_revision_size(file_plaintext_size_bytes)
}

pub(crate) fn file_encryption_frame_count(file_plaintext_size_bytes: u64) -> Option<u64> {
    file_encryption_record_count(file_plaintext_size_bytes)
}

pub(crate) fn file_encryption_frame_layout(
    file_plaintext_size_bytes: u64,
    frame_index: u64,
) -> Option<(u64, u64, u64)> {
    file_encryption_record_layout(file_plaintext_size_bytes, frame_index)
}

pub(crate) fn file_fits_cloud_revision_limit(file_plaintext_size_bytes: u64) -> bool {
    estimated_encrypted_file_size(file_plaintext_size_bytes)
        .is_some_and(|size| size <= MAX_CLOUD_FILE_REVISION_BYTES as u64)
}

fn padded_plaintext_frame_size(
    file_plaintext_size_bytes: u64,
    frame_plaintext_size_bytes: usize,
    is_final_frame: bool,
) -> Option<usize> {
    usize::try_from(padded_file_encryption_frame_size(
        file_plaintext_size_bytes,
        u64::try_from(frame_plaintext_size_bytes)
            .map_or_else(|std::num::TryFromIntError { .. }| None, Some)?,
        is_final_frame,
    )?)
    .map_or_else(|std::num::TryFromIntError { .. }| None, Some)
}
