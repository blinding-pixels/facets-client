use tls_codec::{SecretVLBytes, TlsDeserialize, TlsDeserializeBytes, TlsSerialize, TlsSize};

#[derive(PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserialize, TlsDeserializeBytes)]
pub(crate) struct SecretWireBytes(SecretVLBytes);

impl zeroize::ZeroizeOnDrop for SecretWireBytes {}

impl SecretWireBytes {
    pub(crate) fn from_vec(bytes: Vec<u8>) -> Self {
        Self(SecretVLBytes::new(bytes))
    }

    pub(crate) fn as_slice(&self) -> &[u8] {
        self.0.as_slice()
    }
}
