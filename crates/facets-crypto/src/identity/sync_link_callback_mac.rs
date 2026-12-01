use crate::digest::Sha256Hmac;
use crate::length_prefixed::append_length_prefixed;
use hmac::Mac;

const SYNC_LINK_CALLBACK_MAC_DOMAIN: &[u8] = b"facets-link-callback-v1";
pub const SYNC_LINK_CALLBACK_SECRET_BYTES: usize = 32;

pub fn verify_sync_link_callback_mac(
    secret: &[u8; SYNC_LINK_CALLBACK_SECRET_BYTES],
    link_challenge_id: &str,
    clerk_subject_id: &str,
    mac: &[u8],
) -> bool {
    sync_link_callback_mac_state(secret, link_challenge_id, clerk_subject_id)
        .is_some_and(|state| state.verify_slice(mac).is_ok())
}

#[cfg(any(test, feature = "test-support"))]
pub fn sync_link_callback_mac(
    secret: &[u8],
    link_challenge_id: &str,
    clerk_subject_id: &str,
) -> Vec<u8> {
    sync_link_callback_mac_state(secret, link_challenge_id, clerk_subject_id)
        .map(|state| state.finalize().into_bytes().to_vec())
        .unwrap_or_default()
}

fn sync_link_callback_mac_state(
    secret: &[u8],
    link_challenge_id: &str,
    clerk_subject_id: &str,
) -> Option<Sha256Hmac> {
    let mut message = SYNC_LINK_CALLBACK_MAC_DOMAIN.to_vec();
    append_length_prefixed(&mut message, link_challenge_id.as_bytes());
    append_length_prefixed(&mut message, clerk_subject_id.as_bytes());
    let mut state = match <Sha256Hmac as hmac::KeyInit>::new_from_slice(secret) {
        Ok(state) => state,
        Err(hmac::digest::InvalidLength) => return None,
    };
    state.update(&message);
    Some(state)
}

#[cfg(test)]
mod tests {
    use super::{sync_link_callback_mac, verify_sync_link_callback_mac};
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};

    const KAT_SECRET: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    const KAT_CHALLENGE: &str = "link_kat_challenge_0001";
    const KAT_SUBJECT: &str = "user_2kAtVectorSubject";
    const KAT_MAC: &str = "yYzKG0qAYWDYvm6YNzbhxaydg9iTsisZNN1UZKMCHHY";

    fn kat_secret() -> [u8; 32] {
        URL_SAFE_NO_PAD
            .decode(KAT_SECRET)
            .expect("vector secret decodes")
            .try_into()
            .expect("vector secret is 32 bytes")
    }

    #[test]
    fn sync_link_callback_mac_matches_the_vector_the_link_site_computes() {
        let secret = kat_secret();
        let mac = URL_SAFE_NO_PAD.decode(KAT_MAC).expect("vector mac decodes");

        assert_eq!(
            URL_SAFE_NO_PAD.encode(sync_link_callback_mac(&secret, KAT_CHALLENGE, KAT_SUBJECT)),
            KAT_MAC
        );
        assert!(verify_sync_link_callback_mac(
            &secret,
            KAT_CHALLENGE,
            KAT_SUBJECT,
            &mac
        ));
        for index in 0..mac.len() {
            let mut tampered = mac.clone();
            tampered[index] ^= 0x01;
            assert!(!verify_sync_link_callback_mac(
                &secret,
                KAT_CHALLENGE,
                KAT_SUBJECT,
                &tampered
            ));
        }
        assert!(!verify_sync_link_callback_mac(
            &secret,
            KAT_CHALLENGE,
            KAT_SUBJECT,
            &mac[..31]
        ));
        assert!(!verify_sync_link_callback_mac(
            &secret,
            KAT_CHALLENGE,
            "user_2kAtVectorSubjec",
            &mac
        ));
        assert!(!verify_sync_link_callback_mac(
            &secret,
            "link_kat_challenge_000",
            "1user_2kAtVectorSubject",
            &mac
        ));
    }
}
