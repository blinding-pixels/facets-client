use openmls_traits::crypto::OpenMlsCrypto;
use openmls_traits::types::{HpkeAeadType, HpkeCiphertext, HpkeConfig, HpkeKdfType, HpkeKemType};

use crate::digest::{hkdf_sha256_32, lowercase_hex};
use crate::vault::LocalRootDerivation;
use crate::{EnvelopeCryptoError, LocalRootSecret};

const INVITE_ADMISSION_MAILBOX_CAPABILITY_INFO: &[u8] = b"facets.invite-admission-mailbox.v1";
const INVITE_ADMISSION_WELCOME_HPKE_INFO: &[u8] = b"facets-invite-admission-welcome-hpke-v1";
const INVITE_ADMISSION_MAILBOX_WELCOME_VERSION: u8 = 2;
const INVITE_ADMISSION_MAILBOX_KEM_OUTPUT_BYTES: usize = 32;
const INVITE_ADMISSION_MAILBOX_EPOCH_BYTES: usize = 8;

#[derive(Clone, PartialEq, Eq)]
pub struct InviteAdmissionWelcome {
    pub epoch: u64,
    pub welcome_bytes: Vec<u8>,
}

impl std::fmt::Debug for InviteAdmissionWelcome {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("InviteAdmissionWelcome")
            .field("epoch", &self.epoch)
            .field("welcome_bytes_len", &self.welcome_bytes.len())
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteAdmissionMailboxError {
    InvalidRecipientKey,
    InvalidCapability,
    InvalidWelcome,
    Malformed,
    OpenRefused,
}

impl InviteAdmissionMailboxError {
    fn hpke_seal_failed(_: openmls_traits::types::CryptoError) -> Self {
        Self::InvalidRecipientKey
    }

    fn hpke_open_failed(_: openmls_traits::types::CryptoError) -> Self {
        Self::OpenRefused
    }
}

fn invite_admission_welcome_hpke_config() -> HpkeConfig {
    HpkeConfig(
        HpkeKemType::DhKem25519,
        HpkeKdfType::HkdfSha256,
        HpkeAeadType::AesGcm256,
    )
}

fn invite_admission_welcome_aad(
    mailbox_capability: &str,
) -> Result<Vec<u8>, InviteAdmissionMailboxError> {
    if mailbox_capability.len() != 64
        || !mailbox_capability
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(InviteAdmissionMailboxError::InvalidCapability);
    }
    let mut aad = vec![INVITE_ADMISSION_MAILBOX_WELCOME_VERSION];
    aad.extend_from_slice(mailbox_capability.as_bytes());
    Ok(aad)
}

pub fn seal_invite_admission_mailbox_welcome(
    recipient_invite_inbox_public_key: &[u8],
    mailbox_capability: &str,
    welcome: &InviteAdmissionWelcome,
) -> Result<Vec<u8>, InviteAdmissionMailboxError> {
    if welcome.epoch == 0 || welcome.welcome_bytes.is_empty() {
        return Err(InviteAdmissionMailboxError::InvalidWelcome);
    }
    if recipient_invite_inbox_public_key.len() != INVITE_ADMISSION_MAILBOX_KEM_OUTPUT_BYTES {
        return Err(InviteAdmissionMailboxError::InvalidRecipientKey);
    }
    let aad = invite_admission_welcome_aad(mailbox_capability)?;
    let mut plaintext = zeroize::Zeroizing::new(Vec::with_capacity(
        INVITE_ADMISSION_MAILBOX_EPOCH_BYTES + welcome.welcome_bytes.len(),
    ));
    plaintext.extend_from_slice(&welcome.epoch.to_be_bytes());
    plaintext.extend_from_slice(&welcome.welcome_bytes);
    let sealed = openmls_rust_crypto::RustCrypto::default()
        .hpke_seal(
            invite_admission_welcome_hpke_config(),
            recipient_invite_inbox_public_key,
            INVITE_ADMISSION_WELCOME_HPKE_INFO,
            &aad,
            plaintext.as_slice(),
        )
        .map_err(InviteAdmissionMailboxError::hpke_seal_failed)?;
    let kem_output = sealed.kem_output.as_slice();
    if kem_output.len() != INVITE_ADMISSION_MAILBOX_KEM_OUTPUT_BYTES {
        return Err(InviteAdmissionMailboxError::InvalidRecipientKey);
    }
    let ciphertext = sealed.ciphertext.as_slice();
    let mut stored = Vec::with_capacity(1 + kem_output.len() + ciphertext.len());
    stored.push(INVITE_ADMISSION_MAILBOX_WELCOME_VERSION);
    stored.extend_from_slice(kem_output);
    stored.extend_from_slice(ciphertext);
    Ok(stored)
}

pub fn open_invite_admission_mailbox_welcome(
    local_root: &LocalRootSecret,
    mailbox_capability: &str,
    sealed: &[u8],
) -> Result<InviteAdmissionWelcome, InviteAdmissionMailboxError> {
    let Some((&version, rest)) = sealed.split_first() else {
        return Err(InviteAdmissionMailboxError::Malformed);
    };
    if version != INVITE_ADMISSION_MAILBOX_WELCOME_VERSION
        || rest.len() <= INVITE_ADMISSION_MAILBOX_KEM_OUTPUT_BYTES
    {
        return Err(InviteAdmissionMailboxError::Malformed);
    }
    let aad = invite_admission_welcome_aad(mailbox_capability)?;
    let (kem_output, ciphertext) = rest.split_at(INVITE_ADMISSION_MAILBOX_KEM_OUTPUT_BYTES);
    let private_key =
        zeroize::Zeroizing::new(*local_root.derive(LocalRootDerivation::InviteInboxPrivateKey));
    let plaintext = zeroize::Zeroizing::new(
        openmls_rust_crypto::RustCrypto::default()
            .hpke_open(
                invite_admission_welcome_hpke_config(),
                &HpkeCiphertext {
                    kem_output: kem_output.to_vec().into(),
                    ciphertext: ciphertext.to_vec().into(),
                },
                private_key.as_slice(),
                INVITE_ADMISSION_WELCOME_HPKE_INFO,
                &aad,
            )
            .map_err(InviteAdmissionMailboxError::hpke_open_failed)?,
    );
    let Some((epoch, welcome_bytes)) =
        plaintext.split_first_chunk::<INVITE_ADMISSION_MAILBOX_EPOCH_BYTES>()
    else {
        return Err(InviteAdmissionMailboxError::Malformed);
    };
    let epoch = u64::from_be_bytes(*epoch);
    if epoch == 0 || welcome_bytes.is_empty() {
        return Err(InviteAdmissionMailboxError::Malformed);
    }
    Ok(InviteAdmissionWelcome {
        epoch,
        welcome_bytes: welcome_bytes.to_vec(),
    })
}

pub fn invite_admission_mailbox_capability(
    member_registration_token: &[u8],
) -> Result<String, EnvelopeCryptoError> {
    if member_registration_token.len() != crate::SPACE_MEMBER_REGISTRATION_TOKEN_BYTES {
        return Err(EnvelopeCryptoError::InvalidPublicData);
    }
    Ok(lowercase_hex(&hkdf_sha256_32(
        None,
        member_registration_token,
        INVITE_ADMISSION_MAILBOX_CAPABILITY_INFO,
    )))
}

#[cfg(feature = "test-support")]
pub fn mailbox_welcome_opens_under_a_registration_token_derived_key_for_test(
    member_registration_token: &[u8],
    mailbox_capability: &str,
    sealed: &[u8],
) -> bool {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    let Some((&version, rest)) = sealed.split_first() else {
        return false;
    };
    let mut aad = vec![version];
    aad.extend_from_slice(mailbox_capability.as_bytes());
    let mut keys = vec![zeroize::Zeroizing::new(
        <[u8; 32]>::try_from(member_registration_token).unwrap_or([0; 32]),
    )];
    for info in [
        INVITE_ADMISSION_MAILBOX_CAPABILITY_INFO,
        b"facets.invite-admission-mailbox-seal.v1".as_slice(),
        INVITE_ADMISSION_WELCOME_HPKE_INFO,
    ] {
        keys.push(zeroize::Zeroizing::new(*hkdf_sha256_32(
            None,
            member_registration_token,
            info,
        )));
    }
    rest.len() > 12
        && keys.iter().any(|key| {
            let (nonce, ciphertext) = rest.split_at(12);
            aes_gcm::Aes256Gcm::new(key.as_slice().into())
                .decrypt(
                    aes_gcm::Nonce::from_slice(nonce),
                    Payload {
                        msg: ciphertext,
                        aad: &aad,
                    },
                )
                .is_ok()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mailbox_capability_is_the_hkdf_of_the_registration_token_under_its_own_label() {
        assert_eq!(
            invite_admission_mailbox_capability(&[5; 32]).expect("capability"),
            "74eec5c97a98ddea38d39b40e77932f2074a31464f8997c29fe3216032002d36",
        );
        assert_eq!(
            invite_admission_mailbox_capability(&[6; 32]).expect("capability"),
            "1d48797ca9b551af7fccaa852a356dddeedcb7b0c0bb1f1d8f5a58463c48c6e5",
        );
        assert_eq!(
            invite_admission_mailbox_capability(&[5; 31]),
            Err(EnvelopeCryptoError::InvalidPublicData),
        );
    }

    fn welcome() -> InviteAdmissionWelcome {
        InviteAdmissionWelcome {
            epoch: 7,
            welcome_bytes: b"openmls welcome for the invitee".to_vec(),
        }
    }

    fn root(byte: u8) -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![byte; 32]).expect("root")
    }

    fn capability(token: u8) -> String {
        invite_admission_mailbox_capability(&[token; 32]).expect("capability")
    }

    #[test]
    fn a_mailbox_welcome_opens_only_with_the_recipient_inbox_key_and_its_own_capability() {
        let bob = root(9);
        let sealed = seal_invite_admission_mailbox_welcome(
            &crate::invite_inbox_public_key_bytes(&bob),
            &capability(5),
            &welcome(),
        )
        .expect("seals");
        assert_eq!(
            open_invite_admission_mailbox_welcome(&bob, &capability(5), &sealed).expect("opens"),
            welcome()
        );
        assert_eq!(
            open_invite_admission_mailbox_welcome(&root(10), &capability(5), &sealed),
            Err(InviteAdmissionMailboxError::OpenRefused)
        );
        assert_eq!(
            open_invite_admission_mailbox_welcome(&bob, &capability(6), &sealed),
            Err(InviteAdmissionMailboxError::OpenRefused)
        );
        let mut flipped = sealed.clone();
        let last = flipped.len() - 1;
        flipped[last] ^= 1;
        assert_eq!(
            open_invite_admission_mailbox_welcome(&bob, &capability(5), &flipped),
            Err(InviteAdmissionMailboxError::OpenRefused)
        );
        assert_eq!(
            open_invite_admission_mailbox_welcome(&bob, &capability(5), &sealed[..33]),
            Err(InviteAdmissionMailboxError::Malformed)
        );
        assert_eq!(
            open_invite_admission_mailbox_welcome(&bob, "not-a-capability", &sealed),
            Err(InviteAdmissionMailboxError::InvalidCapability)
        );
    }

    #[test]
    fn a_mailbox_welcome_carries_only_a_version_an_hpke_encapsulation_and_ciphertext() {
        let recipient = crate::invite_inbox_public_key_bytes(&root(9));
        let sealed = seal_invite_admission_mailbox_welcome(&recipient, &capability(5), &welcome())
            .expect("seals");
        let again = seal_invite_admission_mailbox_welcome(&recipient, &capability(5), &welcome())
            .expect("seals");
        assert_eq!(sealed[0], INVITE_ADMISSION_MAILBOX_WELCOME_VERSION);
        assert_eq!(
            sealed.len(),
            1 + INVITE_ADMISSION_MAILBOX_KEM_OUTPUT_BYTES
                + INVITE_ADMISSION_MAILBOX_EPOCH_BYTES
                + welcome().welcome_bytes.len()
                + 16
        );
        assert_ne!(sealed, again);
        for needle in [
            welcome().welcome_bytes,
            recipient.clone(),
            capability(5).into_bytes(),
        ] {
            assert!(!sealed
                .windows(needle.len())
                .any(|window| window == needle.as_slice()));
        }
        assert_eq!(
            seal_invite_admission_mailbox_welcome(
                &recipient,
                &capability(5),
                &InviteAdmissionWelcome {
                    epoch: 0,
                    welcome_bytes: vec![1],
                }
            ),
            Err(InviteAdmissionMailboxError::InvalidWelcome)
        );
        assert_eq!(
            seal_invite_admission_mailbox_welcome(&recipient[..31], &capability(5), &welcome()),
            Err(InviteAdmissionMailboxError::InvalidRecipientKey)
        );
    }

    #[test]
    fn a_registration_token_used_as_a_root_opens_no_mailbox_welcome() {
        let sealed = seal_invite_admission_mailbox_welcome(
            &crate::invite_inbox_public_key_bytes(&root(9)),
            &capability(5),
            &welcome(),
        )
        .expect("seals");
        assert_eq!(
            open_invite_admission_mailbox_welcome(&root(5), &capability(5), &sealed),
            Err(InviteAdmissionMailboxError::OpenRefused)
        );
    }
}
