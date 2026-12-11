use sha2::Digest as _;
use zeroize::Zeroizing;

#[cfg(feature = "device")]
pub type Sha256Hmac = hmac::Hmac<sha2::Sha256>;
pub(crate) type Sha256Hkdf = hkdf::Hkdf<sha2::Sha256>;

pub(crate) fn hkdf_sha256_32(salt: Option<&[u8]>, ikm: &[u8], info: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut output = Zeroizing::new([0_u8; 32]);
    Sha256Hkdf::new(salt, ikm)
        .expand(info, output.as_mut())
        .expect("one hash-length HKDF-SHA256 block is within the RFC 5869 output bound");
    output
}

pub(crate) fn sha256(bytes: &[u8]) -> [u8; 32] {
    sha2::Sha256::digest(bytes).into()
}

#[cfg(feature = "device")]
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    lowercase_hex(&sha256(bytes))
}

#[cfg(feature = "device")]
#[derive(Default)]
pub(crate) struct Sha256Hasher(sha2::Sha256);

#[cfg(feature = "device")]
impl Sha256Hasher {
    pub(crate) fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    pub(crate) fn finalize(self) -> [u8; 32] {
        self.0.finalize().into()
    }

    pub(crate) fn finalize_hex(self) -> String {
        lowercase_hex(&self.finalize())
    }
}

#[cfg(feature = "device")]
pub(crate) fn lowercase_hex(digest: &[u8; 32]) -> String {
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(feature = "device")]
macro_rules! purpose_sha256_hasher {
    ($(#[$attribute:meta])* $name:ident) => {
        $(#[$attribute])*
        #[derive(Default)]
        pub struct $name($crate::digest::Sha256Hasher);

        impl $name {
            pub fn new() -> Self {
                Self::default()
            }

            pub fn update(&mut self, bytes: impl AsRef<[u8]>) {
                self.0.update(bytes.as_ref());
            }

            pub fn finalize(self) -> [u8; 32] {
                self.0.finalize()
            }

            pub fn finalize_hex(self) -> String {
                self.0.finalize_hex()
            }
        }
    };
}
#[cfg(feature = "device")]
pub(crate) use purpose_sha256_hasher;
