use hmac::{KeyInit, Mac};
use zeroize::Zeroizing;

use crate::digest::Sha256Hmac;
use crate::vault::secrets::{LocalRootDerivation, LocalRootSecret};

pub const INVITE_ENVELOPE_OWNER_SECRET_BYTES: usize = 32;
const INVITE_ENVELOPE_OWNER_SECRET_DOMAIN: &[u8] = b"facets.invite-envelope-owner-secret.v1\0";
const INVITE_ENVELOPE_OWNER_COMMITMENT_DOMAIN: &[u8] = b"facets.invite-envelope-owner.v1\0";

pub struct InviteEnvelopeOwnerKey {
    key: Zeroizing<[u8; 32]>,
}

pub fn invite_envelope_owner_key(local_root: &LocalRootSecret) -> InviteEnvelopeOwnerKey {
    InviteEnvelopeOwnerKey {
        key: local_root.derive(LocalRootDerivation::InviteEnvelopeOwnerSecret),
    }
}

impl InviteEnvelopeOwnerKey {
    pub fn owner_secret(
        &self,
        invite_envelope_id: &str,
    ) -> Zeroizing<[u8; INVITE_ENVELOPE_OWNER_SECRET_BYTES]> {
        let mut mac = <Sha256Hmac as KeyInit>::new_from_slice(self.key.as_slice())
            .expect("HMAC-SHA256 accepts a 32-byte key");
        mac.update(INVITE_ENVELOPE_OWNER_SECRET_DOMAIN);
        let mut context = Vec::new();
        crate::length_prefixed::append_length_prefixed(&mut context, invite_envelope_id.as_bytes());
        mac.update(&context);
        Zeroizing::new(mac.finalize().into_bytes().into())
    }
}

pub fn invite_envelope_owner_commitment(owner_secret: &[u8]) -> Option<String> {
    if owner_secret.len() != INVITE_ENVELOPE_OWNER_SECRET_BYTES {
        return None;
    }
    let mut input = Zeroizing::new(INVITE_ENVELOPE_OWNER_COMMITMENT_DOMAIN.to_vec());
    input.extend_from_slice(owner_secret);
    Some(crate::digest::sha256_hex(&input))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn each_envelope_gets_its_own_owner_secret_and_a_domain_separated_commitment() {
        let root = LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("root");
        let key = invite_envelope_owner_key(&root);
        assert_eq!(
            hex(key.owner_secret("envelope-a").as_slice()),
            "4ddd2a387f0f59705c02f8e7e1249879cf7366f449d49820ed641b0b6015bb0d"
        );
        assert_ne!(
            key.owner_secret("envelope-a"),
            key.owner_secret("envelope-b")
        );
        assert_ne!(
            *key.owner_secret("envelope-a"),
            *crate::space_member_registration_token(&root, "envelope-a"),
        );
        assert_eq!(
            invite_envelope_owner_commitment(&[5; INVITE_ENVELOPE_OWNER_SECRET_BYTES]).as_deref(),
            Some("6ae9eda4a13e1341bf5dc579660a76d3c9144dddd61c41aa2e34d61d20ba3ede"),
        );
        assert_eq!(invite_envelope_owner_commitment(&[5; 31]), None);
    }
}
