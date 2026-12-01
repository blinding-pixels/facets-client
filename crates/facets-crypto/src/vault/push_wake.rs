use zeroize::Zeroizing;

use super::secrets::{LocalRootDerivation, LocalRootSecret};

pub const PUSH_WAKE_SECRET_BYTES: usize = 32;
const PUSH_WAKE_ADDRESS_DOMAIN: &[u8] = b"facets-push-wake-address-v1";

pub fn base64url_digest_is_valid(text: &str) -> bool {
    text.len() == 43
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub fn push_wake_address_is_valid(address: &str) -> bool {
    base64url_digest_is_valid(address)
}

pub struct PushWakeSecret(Zeroizing<[u8; PUSH_WAKE_SECRET_BYTES]>);

impl PushWakeSecret {
    pub fn of_account(local_root: &LocalRootSecret) -> Self {
        Self(local_root.derive(LocalRootDerivation::PushWake))
    }

    pub fn random() -> Self {
        let mut bytes = Zeroizing::new([0_u8; PUSH_WAKE_SECRET_BYTES]);
        rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, bytes.as_mut_slice());
        Self(bytes)
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        <[u8; PUSH_WAKE_SECRET_BYTES]>::try_from(bytes)
            .map_or_else(|std::array::TryFromSliceError { .. }| None, Some)
            .map(|bytes| Self(Zeroizing::new(bytes)))
    }

    pub fn bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    pub fn address(&self) -> String {
        let mut input = Zeroizing::new(PUSH_WAKE_ADDRESS_DOMAIN.to_vec());
        input.extend_from_slice(self.0.as_slice());
        base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            crate::digest::sha256(&input),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wake_address_is_the_domain_separated_digest_of_the_accounts_wake_secret() {
        let root = LocalRootSecret::from_bytes(vec![3_u8; 32]).expect("root");
        let secret = PushWakeSecret::of_account(&root);
        assert_eq!(
            base64::Engine::encode(
                &base64::engine::general_purpose::URL_SAFE_NO_PAD,
                secret.bytes()
            ),
            "IdcfqAadJ2534UfWFI-HwD8myucAFjDNh7-KpX-4swk"
        );
        assert_eq!(
            secret.address(),
            "zqe_ADz22YE0sk2_OV2LQquGUARxQZBKYobyMZgS39I"
        );
        assert_eq!(
            PushWakeSecret::from_bytes(secret.bytes())
                .expect("32 bytes")
                .address(),
            secret.address()
        );
        assert!(PushWakeSecret::from_bytes(&[3_u8; 31]).is_none());
        assert_ne!(
            PushWakeSecret::of_account(&LocalRootSecret::from_bytes(vec![4_u8; 32]).expect("root"))
                .address(),
            secret.address()
        );
    }
}
