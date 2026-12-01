use zeroize::Zeroizing;

pub(crate) const PADME_MINIMUM_PADDED_BYTES: usize = 256;
const PADME_PADDING_MARKER: u8 = 0x80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadmePaddingError {
    LengthOverflow,
    MalformedPadding,
}

const fn floor_log2(value: usize) -> u32 {
    usize::BITS - 1 - value.leading_zeros()
}

const fn padme_bucket_mask(length: usize) -> usize {
    let exponent = floor_log2(length);
    let mantissa_bits = u32::BITS - exponent.leading_zeros();
    (1_usize << (exponent - mantissa_bits)) - 1
}

const fn padme_bucket_at_least(length: usize) -> Option<usize> {
    if length <= PADME_MINIMUM_PADDED_BYTES {
        return Some(PADME_MINIMUM_PADDED_BYTES);
    }
    let mask = padme_bucket_mask(length);
    match length.checked_add(mask) {
        Some(rounded) => Some(rounded & !mask),
        None => None,
    }
}

pub(crate) const fn padme_padded_len(content_len: usize) -> Option<usize> {
    match content_len.checked_add(1) {
        Some(framed) => padme_bucket_at_least(framed),
        None => None,
    }
}

pub(crate) const fn padme_max_content_len(capacity: usize) -> usize {
    if capacity < PADME_MINIMUM_PADDED_BYTES {
        return 0;
    }
    (capacity & !padme_bucket_mask(capacity)) - 1
}

pub fn padme_pad(content: &[u8]) -> Result<Zeroizing<Vec<u8>>, PadmePaddingError> {
    let padded_len = padme_padded_len(content.len()).ok_or(PadmePaddingError::LengthOverflow)?;
    let mut padded = Zeroizing::new(Vec::with_capacity(padded_len));
    padded.extend_from_slice(content);
    padded.push(PADME_PADDING_MARKER);
    padded.resize(padded_len, 0);
    Ok(padded)
}

pub fn padme_unpad(padded: &[u8]) -> Result<&[u8], PadmePaddingError> {
    let marker_index = padded
        .iter()
        .rposition(|byte| *byte != 0)
        .ok_or(PadmePaddingError::MalformedPadding)?;
    if padded[marker_index] != PADME_PADDING_MARKER
        || padme_padded_len(marker_index) != Some(padded.len())
    {
        return Err(PadmePaddingError::MalformedPadding);
    }
    Ok(&padded[..marker_index])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padme_bucket_vectors_hold_small_edits_in_one_bucket_and_cap_overhead() {
        let vectors = [
            (0, 256),
            (1, 256),
            (130, 256),
            (255, 256),
            (256, 272),
            (300, 304),
            (1_000, 1_024),
            (1_023, 1_024),
            (1_024, 1_088),
            (5_000, 5_120),
            (100_000, 100_352),
            (770_047, 770_048),
            (1_048_575, 1_048_576),
            (1_048_576, 1_081_344),
            (100_000_000, 100_663_296),
        ];
        for (content_len, padded_len) in vectors {
            assert_eq!(
                padme_padded_len(content_len),
                Some(padded_len),
                "content length {content_len}",
            );
        }
        for content_len in (PADME_MINIMUM_PADDED_BYTES..4_000_000).step_by(997) {
            let padded_len = padme_padded_len(content_len).expect("padded length");
            assert!(padded_len > content_len);
            assert!(
                (padded_len - content_len - 1) * 100 <= (content_len + 1) * 12,
                "content length {content_len} padded to {padded_len} exceeds 12% overhead",
            );
            assert_eq!(padme_padded_len(padded_len - 1), Some(padded_len));
        }
        assert_eq!(padme_padded_len(usize::MAX), None);
    }

    #[test]
    fn padme_max_content_len_is_the_largest_content_that_fits_the_capacity() {
        for capacity in [256, 257, 300, 1_024, 5_000, 780_000, 1_048_576] {
            let max_content = padme_max_content_len(capacity);
            assert!(padme_padded_len(max_content).expect("padded length") <= capacity);
            assert!(padme_padded_len(max_content + 1).expect("padded length") > capacity);
        }
        assert_eq!(padme_max_content_len(255), 0);
    }

    #[test]
    fn padme_pad_vector_is_content_marker_then_zeroes() {
        let padded = padme_pad(b"facets").expect("content should pad");
        let mut expected = b"facets".to_vec();
        expected.push(0x80);
        expected.resize(256, 0);
        assert_eq!(padded.as_slice(), expected.as_slice());
        assert_eq!(padme_unpad(&padded), Ok(b"facets".as_slice()));
        assert_eq!(
            padme_unpad(&padme_pad(&[0x80, 0, 0]).expect("content should pad")),
            Ok([0x80, 0, 0].as_slice()),
        );
        assert_eq!(
            padme_unpad(&padme_pad(&[]).expect("empty content should pad")),
            Ok([].as_slice())
        );
    }

    #[test]
    fn padme_unpad_rejects_truncated_extended_unmarked_and_non_canonical_padding() {
        let padded = padme_pad(&[7_u8; 300]).expect("content should pad");
        assert_eq!(padded.len(), 304);

        let malformed = [
            ("truncated", padded[..303].to_vec()),
            ("extended", {
                let mut extended = padded.to_vec();
                extended.push(0);
                extended
            }),
            ("all zero", vec![0_u8; 304]),
            ("empty", Vec::new()),
            ("wrong marker", {
                let mut wrong = padded.to_vec();
                wrong[300] = 0x01;
                wrong
            }),
            ("stray non-zero padding byte", {
                let mut tampered = padded.to_vec();
                tampered[302] = 0x01;
                tampered
            }),
            ("non-canonical bucket", {
                let mut longer = vec![7_u8; 300];
                longer.push(0x80);
                longer.resize(320, 0);
                longer
            }),
            ("short of the minimum bucket", {
                let mut short = b"facets".to_vec();
                short.push(0x80);
                short
            }),
        ];
        for (case, bytes) in malformed {
            assert_eq!(
                padme_unpad(&bytes),
                Err(PadmePaddingError::MalformedPadding),
                "{case} padding must be refused",
            );
        }
    }
}
