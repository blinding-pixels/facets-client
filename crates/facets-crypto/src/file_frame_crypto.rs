use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
#[cfg(feature = "device")]
use sha1::{Digest, Sha1};
use zeroize::Zeroizing;

use crate::length_prefixed::append_length_prefixed;
use crate::FileContentKey;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[cfg_attr(
    feature = "device",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum FileRevisionRendition {
    Original,
    Preview,
}

impl FileRevisionRendition {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Original => "original",
            Self::Preview => "preview",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "original" => Some(Self::Original),
            "preview" => Some(Self::Preview),
            _ => None,
        }
    }

    fn frame_domain(self) -> &'static str {
        match self {
            Self::Original => "facets-file-encryption-frame-v4",
            Self::Preview => "facets-file-preview-frame-v2",
        }
    }
}

pub struct FileFrameLabel<'a> {
    pub rendition: FileRevisionRendition,
    pub revision_id: &'a str,
    pub scope_id: &'a str,
    pub frame_index: u64,
    pub file_plaintext_size_bytes: u64,
    pub frame_plaintext_size_bytes: u64,
    pub padded_plaintext_size_bytes: u64,
}

impl FileFrameLabel<'_> {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut label = Vec::new();
        for text in [
            self.rendition.frame_domain(),
            self.revision_id,
            self.scope_id,
        ] {
            append_length_prefixed(&mut label, text.as_bytes());
        }
        for number in [
            self.frame_index,
            self.file_plaintext_size_bytes,
            self.frame_plaintext_size_bytes,
            self.padded_plaintext_size_bytes,
        ] {
            append_length_prefixed(&mut label, &number.to_be_bytes());
        }
        label
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct FileFrameCryptoError;

pub struct FileFrameCipher(Aes256Gcm);

impl FileFrameCipher {
    pub fn new(key: &FileContentKey) -> Result<Self, FileFrameCryptoError> {
        Aes256Gcm::new_from_slice(key.expose_bytes())
            .map(Self)
            .map_err(|aes_gcm::aes::cipher::InvalidLength| FileFrameCryptoError)
    }

    pub fn encrypt(
        &self,
        nonce: &[u8; 12],
        plaintext: &[u8],
        aad: &[u8],
    ) -> Result<Vec<u8>, FileFrameCryptoError> {
        self.0
            .encrypt(
                Nonce::from_slice(nonce),
                Payload {
                    msg: plaintext,
                    aad,
                },
            )
            .map_err(|aes_gcm::Error| FileFrameCryptoError)
    }

    pub fn decrypt(
        &self,
        nonce: &[u8; 12],
        ciphertext: &[u8],
        aad: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, FileFrameCryptoError> {
        self.0
            .decrypt(
                Nonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad,
                },
            )
            .map(Zeroizing::new)
            .map_err(|aes_gcm::Error| FileFrameCryptoError)
    }
}

#[cfg(feature = "device")]
pub fn fill_file_frame_nonce(nonce: &mut [u8; 12]) {
    facets_clock_entropy::fill_bytes(nonce);
}

#[cfg(feature = "device")]
pub fn file_session_suffix() -> String {
    let mut nonce = [0_u8; 16];
    facets_clock_entropy::fill_bytes(&mut nonce);
    nonce.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(feature = "device")]
pub struct FileObjectUploadHasher(Sha1);

#[cfg(feature = "device")]
impl Default for FileObjectUploadHasher {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "device")]
impl FileObjectUploadHasher {
    pub fn new() -> Self {
        Self(Sha1::new())
    }

    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    pub fn finalize_hex(self) -> String {
        format!("{:x}", self.0.finalize())
    }
}

#[cfg(all(feature = "device", any(test, feature = "test-support")))]
pub fn file_object_upload_sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = FileObjectUploadHasher::new();
    hasher.update(bytes);
    hasher.finalize_hex()
}

#[cfg(test)]
mod file_frame_vector_tests {
    use super::*;

    #[test]
    fn file_frames_match_aes256_gcm_vectors_and_refuse_changed_inputs() {
        let key = FileContentKey::from_slice(&[0; 32]).expect("fixed key");
        let cipher = FileFrameCipher::new(&key).expect("fixed cipher");
        for (plaintext, expected) in [
            (vec![], "530f8afbc74536b9a963b4f1c4cb738b"),
            (
                vec![0; 16],
                "cea7403d4d606b6e074ec5d3baf39d18d0d1c8a799996bf0265b98b5d48ab919",
            ),
        ] {
            let ciphertext = cipher
                .encrypt(&[0; 12], &plaintext, &[])
                .expect("vector encrypts");
            let hex: String = ciphertext
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            assert_eq!(hex, expected);
            assert_eq!(
                cipher
                    .decrypt(&[0; 12], &ciphertext, &[])
                    .expect("vector opens")
                    .as_slice(),
                plaintext
            );
            let mut changed = ciphertext.clone();
            changed[0] ^= 1;
            for (nonce, record, aad) in [
                ([1; 12], ciphertext.as_slice(), &[][..]),
                ([0; 12], changed.as_slice(), &[][..]),
                ([0; 12], ciphertext.as_slice(), &[1][..]),
            ] {
                assert!(matches!(
                    cipher.decrypt(&nonce, record, aad),
                    Err(FileFrameCryptoError)
                ));
            }
        }
    }

    fn label(rendition: FileRevisionRendition) -> FileFrameLabel<'static> {
        FileFrameLabel {
            rendition,
            revision_id: "rev",
            scope_id: "scope",
            frame_index: 1,
            file_plaintext_size_bytes: 2,
            frame_plaintext_size_bytes: 3,
            padded_plaintext_size_bytes: 4,
        }
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn frame_labels_match_the_length_prefixed_bytes_for_originals_and_previews() {
        let fields = "0000000000000003726576\
                      000000000000000573636f7065\
                      00000000000000080000000000000001\
                      00000000000000080000000000000002\
                      00000000000000080000000000000003\
                      00000000000000080000000000000004";
        assert_eq!(
            hex(&label(FileRevisionRendition::Original).to_bytes()),
            format!(
                "000000000000001f{}{fields}",
                hex(b"facets-file-encryption-frame-v4")
            )
        );
        assert_eq!(
            hex(&label(FileRevisionRendition::Preview).to_bytes()),
            format!(
                "000000000000001c{}{fields}",
                hex(b"facets-file-preview-frame-v2")
            )
        );
        for rendition in [
            FileRevisionRendition::Original,
            FileRevisionRendition::Preview,
        ] {
            assert_eq!(
                FileRevisionRendition::parse(rendition.as_str()),
                Some(rendition)
            );
        }
    }

    #[test]
    fn a_frame_opens_only_under_its_own_label() {
        let key = FileContentKey::from_slice(&[3; 32]).expect("fixed key");
        let cipher = FileFrameCipher::new(&key).expect("fixed cipher");
        let original = label(FileRevisionRendition::Original).to_bytes();
        let record = cipher
            .encrypt(&[0; 12], b"frame", &original)
            .expect("frame encrypts");
        assert_eq!(
            cipher
                .decrypt(&[0; 12], &record, &original)
                .expect("frame opens")
                .as_slice(),
            b"frame"
        );
        let mut changed = vec![label(FileRevisionRendition::Preview)];
        for edit in 0..6_u64 {
            let mut moved = label(FileRevisionRendition::Original);
            match edit {
                0 => moved.revision_id = "rew",
                1 => moved.scope_id = "scopf",
                2 => moved.frame_index = 0,
                3 => moved.file_plaintext_size_bytes = 0,
                4 => moved.frame_plaintext_size_bytes = 0,
                _ => moved.padded_plaintext_size_bytes = 0,
            }
            changed.push(moved);
        }
        for other in changed {
            assert!(matches!(
                cipher.decrypt(&[0; 12], &record, &other.to_bytes()),
                Err(FileFrameCryptoError)
            ));
        }
    }

    #[cfg(feature = "device")]
    #[test]
    fn object_upload_sha1_matches_the_wire_vector_across_chunks() {
        let expected = "a9993e364706816aba3e25717850c26c9cd0d89d";
        assert_eq!(file_object_upload_sha1_hex(b"abc"), expected);
        let mut hasher = FileObjectUploadHasher::new();
        hasher.update(b"a");
        hasher.update(b"bc");
        assert_eq!(hasher.finalize_hex(), expected);
    }
}
