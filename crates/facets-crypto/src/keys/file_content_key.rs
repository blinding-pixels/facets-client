use crate::digest::{hkdf_sha256_32, sha256};
use crate::length_prefixed::append_length_prefixed;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

const FILE_KEY_COMMITMENT_DOMAIN: &[u8] = b"facets-file-key-v2";
const FILE_KEY_COMMITMENT_LEN: usize = 32;
const FILE_PREVIEW_KEY_INFO: &[u8] = b"facets-file-preview-key-v1";
pub const FILE_CONTENT_KEY_BYTES: usize = 32;

pub struct FileContentKey(Zeroizing<[u8; FILE_CONTENT_KEY_BYTES]>);

impl FileContentKey {
    #[cfg(feature = "device")]
    pub fn generate() -> Self {
        let mut bytes = Zeroizing::new([0_u8; FILE_CONTENT_KEY_BYTES]);
        facets_clock_entropy::fill_bytes(bytes.as_mut());
        Self(bytes)
    }

    pub fn from_slice(bytes: &[u8]) -> Option<Self> {
        let mut key = Zeroizing::new([0_u8; FILE_CONTENT_KEY_BYTES]);
        key.as_mut()
            .copy_from_slice(bytes.get(..FILE_CONTENT_KEY_BYTES)?);
        (bytes.len() == FILE_CONTENT_KEY_BYTES).then_some(Self(key))
    }

    pub fn expose_bytes(&self) -> &[u8; FILE_CONTENT_KEY_BYTES] {
        &self.0
    }

    pub fn derive_preview_key(&self) -> Self {
        Self(hkdf_sha256_32(
            None,
            self.0.as_slice(),
            FILE_PREVIEW_KEY_INFO,
        ))
    }

    pub fn commitment(&self, space_id: &str, revision_id: &str) -> FileKeyCommitment {
        let mut preimage = Zeroizing::new(Vec::new());
        for field in [
            FILE_KEY_COMMITMENT_DOMAIN,
            space_id.as_bytes(),
            revision_id.as_bytes(),
            self.0.as_slice(),
        ] {
            append_length_prefixed(&mut preimage, field);
        }
        FileKeyCommitment(sha256(&preimage))
    }
}

pub struct FileKeyCommitment([u8; FILE_KEY_COMMITMENT_LEN]);

impl FileKeyCommitment {
    pub fn to_hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    pub fn matches_hex(&self, expected_hex: &str) -> bool {
        self.to_hex()
            .as_bytes()
            .ct_eq(expected_hex.as_bytes())
            .into()
    }
}

impl std::fmt::Debug for FileKeyCommitment {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("FileKeyCommitment(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE_KEY: [u8; 32] = [9; 32];
    const COMMITMENT: &str = "e869b40d31337763cd3825168828dd1fc76f89bdf8326f97d8c5d4966ac87082";
    const PLAIN_KEY_SHA256: &str =
        "8c0cc17a04942cc4f8e0fe0b302606d3108860c126428ba2ceeb5f9ed41c2b05";

    fn commitment(key: [u8; 32], space_id: &str, revision_id: &str) -> FileKeyCommitment {
        FileContentKey::from_slice(&key)
            .expect("a 32-byte key should load")
            .commitment(space_id, revision_id)
    }

    #[test]
    fn commitment_matches_the_length_prefixed_v2_vector_and_never_the_plain_key_hash() {
        let commitment = commitment(FILE_KEY, "space-a", "revision-a");

        assert_eq!(commitment.to_hex(), COMMITMENT);
        assert_ne!(commitment.to_hex(), PLAIN_KEY_SHA256);
        assert!(commitment.matches_hex(COMMITMENT));
        assert!(!commitment.matches_hex(PLAIN_KEY_SHA256));
        assert!(!commitment.matches_hex(&COMMITMENT.to_uppercase()));
        assert!(!commitment.matches_hex(&COMMITMENT[..63]));
    }

    #[test]
    fn the_preview_key_matches_the_hkdf_vector_for_a_fixed_key() {
        let preview_key = FileContentKey::from_slice(&FILE_KEY)
            .expect("a 32-byte key should load")
            .derive_preview_key();
        let hex: String = preview_key
            .expose_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            hex,
            "9f82bd638f5caca1b0d89291db52eb289318a714ba6d203bae4c6dc996eaee26"
        );
    }

    #[test]
    fn commitment_is_bound_to_every_coordinate_and_unambiguous() {
        let baseline = commitment(FILE_KEY, "space-a", "revision-a").to_hex();
        for (space_id, revision_id) in [
            ("space-b", "revision-a"),
            ("space-a", "revision-b"),
            ("space-ar", "evision-a"),
        ] {
            assert_ne!(
                commitment(FILE_KEY, space_id, revision_id).to_hex(),
                baseline
            );
        }
        assert_ne!(
            commitment([10; 32], "space-a", "revision-a").to_hex(),
            baseline
        );
    }

    #[test]
    fn a_content_key_loads_only_from_exactly_32_bytes_and_is_freshly_generated() {
        assert!(FileContentKey::from_slice(&[7; 31]).is_none());
        assert!(FileContentKey::from_slice(&[7; 33]).is_none());
        let key = FileContentKey::from_slice(&[0xab; 32]).expect("32 bytes should load");
        assert_eq!(key.expose_bytes(), &[0xab; 32]);
        #[cfg(feature = "device")]
        assert_ne!(
            FileContentKey::generate().expose_bytes(),
            FileContentKey::generate().expose_bytes()
        );
        let preview_key = key.derive_preview_key();
        assert_ne!(
            preview_key.expose_bytes(),
            key.expose_bytes(),
            "preview frames must never be sealed under the original's content key"
        );
        assert_eq!(
            preview_key.expose_bytes(),
            key.derive_preview_key().expose_bytes()
        );
        assert_ne!(
            preview_key.expose_bytes(),
            FileContentKey::from_slice(&[0xac; 32])
                .expect("32 bytes should load")
                .derive_preview_key()
                .expose_bytes()
        );
    }
}
