pub const MAX_ENCRYPTED_FILE_FRAME_BYTES: u64 = 8 * 1024 * 1024;
pub const FILE_ENCRYPTION_FRAME_NONCE_BYTES: u64 = 12;
pub const FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES: u64 = 16;
pub const FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES: u64 = MAX_ENCRYPTED_FILE_FRAME_BYTES - (64 * 1024);
pub const FULL_FILE_ENCRYPTION_RECORD_BYTES: u64 = FILE_ENCRYPTION_FRAME_NONCE_BYTES
    + FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES
    + FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES;
const SMALL_FILE_MINIMUM_BYTES: u64 = 4 * 1024;
const SMALL_FILE_BUCKET_BYTES: u64 = 4 * 1024;
const LARGE_FILE_BUCKET_BYTES: u64 = 64 * 1024;

pub fn file_encryption_record_range_from_object_size(
    object_size_bytes: u64,
    frame_index: u32,
) -> Option<(u64, u64)> {
    let range_start_bytes =
        u64::from(frame_index).checked_mul(FULL_FILE_ENCRYPTION_RECORD_BYTES)?;
    let remaining = object_size_bytes.checked_sub(range_start_bytes)?;
    if remaining <= FILE_ENCRYPTION_FRAME_NONCE_BYTES + FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES {
        return None;
    }
    Some((
        range_start_bytes,
        remaining.min(FULL_FILE_ENCRYPTION_RECORD_BYTES),
    ))
}

pub fn file_encryption_record_count(file_plaintext_size_bytes: u64) -> Option<u64> {
    (file_plaintext_size_bytes > 0)
        .then(|| file_plaintext_size_bytes.div_ceil(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES))
}

fn padded_file_encryption_frame_size(
    file_plaintext_size_bytes: u64,
    frame_plaintext_size_bytes: u64,
    is_final_frame: bool,
) -> Option<u64> {
    if file_plaintext_size_bytes == 0
        || frame_plaintext_size_bytes == 0
        || frame_plaintext_size_bytes > FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES
        || (!is_final_frame && frame_plaintext_size_bytes != FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES)
    {
        return None;
    }
    let padded_size = if is_final_frame {
        let bucket_bytes = if file_plaintext_size_bytes < SMALL_FILE_MINIMUM_BYTES {
            SMALL_FILE_MINIMUM_BYTES
        } else if file_plaintext_size_bytes < LARGE_FILE_BUCKET_BYTES {
            SMALL_FILE_BUCKET_BYTES
        } else {
            LARGE_FILE_BUCKET_BYTES
        };
        round_up(frame_plaintext_size_bytes, bucket_bytes)?
    } else {
        frame_plaintext_size_bytes
    };
    padded_size
        .checked_add(FILE_ENCRYPTION_FRAME_NONCE_BYTES)?
        .checked_add(FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES)?
        .le(&MAX_ENCRYPTED_FILE_FRAME_BYTES)
        .then_some(padded_size)
}

pub fn file_encryption_record_layout(
    file_plaintext_size_bytes: u64,
    frame_index: u64,
) -> Option<(u64, u64, u64)> {
    let frame_count = file_encryption_record_count(file_plaintext_size_bytes)?;
    if frame_index >= frame_count {
        return None;
    }
    let plaintext_offset_bytes = frame_index.checked_mul(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES)?;
    let plaintext_size_bytes = file_plaintext_size_bytes
        .checked_sub(plaintext_offset_bytes)?
        .min(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES);
    let padded_plaintext_size_bytes = padded_file_encryption_frame_size(
        file_plaintext_size_bytes,
        plaintext_size_bytes,
        plaintext_size_bytes < FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
    )?;
    let record_offset_bytes = frame_index.checked_mul(FULL_FILE_ENCRYPTION_RECORD_BYTES)?;
    let record_size_bytes = FILE_ENCRYPTION_FRAME_NONCE_BYTES
        .checked_add(padded_plaintext_size_bytes)?
        .checked_add(FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES)?;
    Some((plaintext_size_bytes, record_offset_bytes, record_size_bytes))
}

pub fn encrypted_file_revision_size(file_plaintext_size_bytes: u64) -> Option<u64> {
    let frame_count = file_encryption_record_count(file_plaintext_size_bytes)?;
    let (_, final_offset_bytes, final_record_size_bytes) =
        file_encryption_record_layout(file_plaintext_size_bytes, frame_count.checked_sub(1)?)?;
    final_offset_bytes.checked_add(final_record_size_bytes)
}

pub fn pad_plaintext_frame(
    file_plaintext_size_bytes: u64,
    is_final_frame: bool,
    plaintext_frame: &mut Vec<u8>,
) -> Option<u64> {
    let padded_size = padded_file_encryption_frame_size(
        file_plaintext_size_bytes,
        plaintext_frame.len() as u64,
        is_final_frame,
    )?;
    plaintext_frame.resize(usize_from(padded_size)?, 0);
    Some(padded_size)
}

pub fn unpadded_plaintext_frame(
    file_plaintext_size_bytes: u64,
    frame_plaintext_size_bytes: u64,
    is_last_frame: bool,
    decrypted_frame: &[u8],
) -> Option<&[u8]> {
    let uses_final_encryption_frame_padding =
        frame_plaintext_size_bytes < FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES;
    if uses_final_encryption_frame_padding && !is_last_frame {
        return None;
    }
    let padded_size = padded_file_encryption_frame_size(
        file_plaintext_size_bytes,
        frame_plaintext_size_bytes,
        uses_final_encryption_frame_padding,
    )?;
    let (plaintext, padding) =
        decrypted_frame.split_at_checked(usize_from(frame_plaintext_size_bytes)?)?;
    (decrypted_frame.len() as u64 == padded_size && padding.iter().all(|byte| *byte == 0))
        .then_some(plaintext)
}

fn usize_from(value: u64) -> Option<usize> {
    usize::try_from(value).map_or_else(|std::num::TryFromIntError { .. }| None, Some)
}

fn round_up(value: u64, boundary: u64) -> Option<u64> {
    value
        .checked_add(boundary.checked_sub(1)?)?
        .checked_div(boundary)?
        .checked_mul(boundary)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_inline_record_layout_boundary_matrix() {
        let framing_bytes =
            FILE_ENCRYPTION_FRAME_NONCE_BYTES + FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES;
        let cases = [
            (0, None, None, None),
            (
                1,
                Some(1),
                Some((1, 0, 4_096 + framing_bytes)),
                Some(4_096 + framing_bytes),
            ),
            (
                4_097,
                Some(1),
                Some((4_097, 0, 8_192 + framing_bytes)),
                Some(8_192 + framing_bytes),
            ),
            (
                65_535,
                Some(1),
                Some((65_535, 0, 65_536 + framing_bytes)),
                Some(65_536 + framing_bytes),
            ),
            (
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                Some(1),
                Some((
                    FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                    0,
                    FULL_FILE_ENCRYPTION_RECORD_BYTES,
                )),
                Some(FULL_FILE_ENCRYPTION_RECORD_BYTES),
            ),
            (
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES + 1,
                Some(2),
                Some((1, FULL_FILE_ENCRYPTION_RECORD_BYTES, 65_536 + framing_bytes)),
                Some(FULL_FILE_ENCRYPTION_RECORD_BYTES + 65_536 + framing_bytes),
            ),
            (
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES * 2,
                Some(2),
                Some((
                    FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                    FULL_FILE_ENCRYPTION_RECORD_BYTES,
                    FULL_FILE_ENCRYPTION_RECORD_BYTES,
                )),
                Some(FULL_FILE_ENCRYPTION_RECORD_BYTES * 2),
            ),
        ];

        for (plaintext_size, expected_count, expected_final_layout, expected_object_size) in cases {
            assert_eq!(
                file_encryption_record_count(plaintext_size),
                expected_count,
                "record count for plaintext size {plaintext_size}"
            );
            assert_eq!(
                expected_count
                    .and_then(|count| { file_encryption_record_layout(plaintext_size, count - 1) }),
                expected_final_layout,
                "final record layout for plaintext size {plaintext_size}"
            );
            assert_eq!(
                encrypted_file_revision_size(plaintext_size),
                expected_object_size,
                "encoded object size for plaintext size {plaintext_size}"
            );
        }

        assert_eq!(
            file_encryption_record_layout(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES + 1, 0),
            Some((
                FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
                0,
                FULL_FILE_ENCRYPTION_RECORD_BYTES,
            ))
        );
        assert_eq!(
            file_encryption_record_layout(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES + 1, 2),
            None
        );
        assert_eq!(encrypted_file_revision_size(u64::MAX), None);
    }

    #[test]
    fn the_padding_table_is_pinned_for_every_bucket_and_refuses_bad_frames() {
        assert_eq!(MAX_ENCRYPTED_FILE_FRAME_BYTES, 8_388_608);
        assert_eq!(FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES, 8_323_072);
        assert_eq!(FULL_FILE_ENCRYPTION_RECORD_BYTES, 8_323_100);
        let full = FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES;
        for (file_size, frame_size, is_final, padded) in [
            (1, 1, true, Some(4_096)),
            (4_095, 4_095, true, Some(4_096)),
            (4_096, 4_096, true, Some(4_096)),
            (4_097, 4_097, true, Some(8_192)),
            (8_193, 8_193, true, Some(12_288)),
            (65_535, 65_535, true, Some(65_536)),
            (65_536, 65_536, true, Some(65_536)),
            (65_537, 65_537, true, Some(131_072)),
            (full - 1, full - 1, true, Some(full)),
            (full, full, true, Some(full)),
            (full, full, false, Some(full)),
            (full + 1, 1, true, Some(65_536)),
            (full + 65_537, 65_537, true, Some(131_072)),
            (0, 1, true, None),
            (1, 0, true, None),
            (full + 1, full + 1, true, None),
            (full + 1, full - 1, false, None),
        ] {
            assert_eq!(
                padded_file_encryption_frame_size(file_size, frame_size, is_final),
                padded,
                "file {file_size}, frame {frame_size}, final {is_final}"
            );
        }
    }

    #[test]
    fn padding_round_trips_and_the_check_refuses_nonzero_or_misplaced_padding() {
        let mut frame = vec![7_u8; 5];
        assert_eq!(pad_plaintext_frame(5, true, &mut frame), Some(4_096));
        assert_eq!(frame.len(), 4_096);
        assert_eq!(
            unpadded_plaintext_frame(5, 5, true, &frame),
            Some(&[7_u8; 5][..])
        );
        assert_eq!(unpadded_plaintext_frame(5, 5, false, &frame), None);
        assert_eq!(unpadded_plaintext_frame(5, 5, true, &frame[..4_095]), None);
        let mut tampered = frame.clone();
        tampered[4_095] = 1;
        assert_eq!(unpadded_plaintext_frame(5, 5, true, &tampered), None);
    }
}
