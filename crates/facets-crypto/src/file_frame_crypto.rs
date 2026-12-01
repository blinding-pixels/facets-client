use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use rand_core::{OsRng, RngCore};
use sha1::{Digest, Sha1};
use zeroize::Zeroizing;

use crate::FileContentKey;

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

pub fn fill_file_frame_nonce(nonce: &mut [u8; 12]) {
    OsRng.fill_bytes(nonce);
}

pub fn file_session_suffix() -> String {
    let mut nonce = [0_u8; 16];
    OsRng.fill_bytes(&mut nonce);
    nonce.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub struct FileObjectUploadHasher(Sha1);

impl Default for FileObjectUploadHasher {
    fn default() -> Self {
        Self::new()
    }
}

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

#[cfg(any(test, feature = "test-support"))]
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
