use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand_core::{OsRng, RngCore};
use zeroize::Zeroizing;

use crate::vault::LocalRootDerivation;
use crate::LocalRootSecret;

pub struct SqlcipherDatabaseKey {
    passphrase: Zeroizing<String>,
}

impl SqlcipherDatabaseKey {
    pub fn from_passphrase(passphrase: impl Into<String>) -> Self {
        Self {
            passphrase: Zeroizing::new(passphrase.into()),
        }
    }

    pub fn expose_passphrase(&self) -> &str {
        &self.passphrase
    }
}

pub fn derive_sqlcipher_database_key(local_root: &LocalRootSecret) -> SqlcipherDatabaseKey {
    let digest = local_root.derive(LocalRootDerivation::SqlcipherPassphrase);
    let mut passphrase = Zeroizing::new(String::with_capacity(digest.len() * 2));
    for &byte in digest.iter() {
        passphrase.push(lowercase_hex_digit(byte >> 4));
        passphrase.push(lowercase_hex_digit(byte & 0x0f));
    }
    SqlcipherDatabaseKey { passphrase }
}

fn lowercase_hex_digit(nibble: u8) -> char {
    char::from(if nibble < 10 {
        b'0' + nibble
    } else {
        b'a' + (nibble - 10)
    })
}

const SQLCIPHER_BOOTSTRAP_SECRET_BYTES: usize = 32;

pub fn generate_sqlcipher_bootstrap_passphrase() -> Zeroizing<String> {
    let mut secret = Zeroizing::new([0_u8; SQLCIPHER_BOOTSTRAP_SECRET_BYTES]);
    OsRng.fill_bytes(secret.as_mut());
    Zeroizing::new(URL_SAFE_NO_PAD.encode(secret.as_ref()))
}

impl std::fmt::Debug for SqlcipherDatabaseKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SqlcipherDatabaseKey")
            .field("passphrase", &"redacted")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derived_sqlcipher_passphrase_is_the_tagged_hkdf_of_the_local_root() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let database_key = derive_sqlcipher_database_key(&local_root);

        assert_eq!(
            database_key.expose_passphrase(),
            "9753ed3637a5f7d7d9d3b5498d6f4695573a1ff20eb17cec30e368e52d57f7e6"
        );
        assert_ne!(
            database_key.expose_passphrase(),
            "4bb06f8e4e3a7715d201d573d0aa423762e55dabd61a2c02278fa56cc6d294e0"
        );
    }
}
