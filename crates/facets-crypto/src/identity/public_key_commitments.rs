use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};

use crate::digest::Sha256Hasher;

const ACCOUNT_PUBLIC_KEY_COMMITMENT_DOMAIN: &str = "facets-account-public-key-v1";
const DEVICE_PUBLIC_KEY_COMMITMENT_DOMAIN: &str = "facets-device-public-key-v1";
const SPACE_MEMBER_PUBLIC_KEY_COMMITMENT_DOMAIN: &str = "facets-space-member-public-key-v1";

pub fn account_public_key_commitment(account_public_key: &str) -> String {
    commitment(ACCOUNT_PUBLIC_KEY_COMMITMENT_DOMAIN, account_public_key)
}

pub fn space_member_public_key_commitment(space_member_public_key: &str) -> String {
    commitment(
        SPACE_MEMBER_PUBLIC_KEY_COMMITMENT_DOMAIN,
        space_member_public_key,
    )
}

pub fn device_public_key_commitment(device_id: &str, account_public_key: &str) -> String {
    commitment(
        DEVICE_PUBLIC_KEY_COMMITMENT_DOMAIN,
        &format!("{device_id}:{account_public_key}"),
    )
}

fn commitment(domain: &str, value: &str) -> String {
    let mut hasher = Sha256Hasher::default();
    hasher.update(domain.as_bytes());
    hasher.update(&[0_u8]);
    hasher.update(value.as_bytes());
    format!("sha256:{}", URL_SAFE_NO_PAD.encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commitments_preserve_the_existing_protocol_vectors() {
        let account_public_key = "public-key";

        assert_eq!(
            account_public_key_commitment(account_public_key),
            "sha256:PcOT4oJVjY7nv3b6f5xvU2BltkJxgPcR54Y9j5pstkw"
        );
        assert_eq!(
            device_public_key_commitment("device-a", account_public_key),
            "sha256:8K3UmCFu14SfIFKA0Opt45NzOERqzalRHK-Yx4GP8cs"
        );
    }
}
