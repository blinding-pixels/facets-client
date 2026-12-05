use hmac::Mac;
use zeroize::Zeroizing;

use crate::digest::{sha256, Sha256Hmac};
use crate::vault::secrets::{LocalRootDerivation, LocalRootSecret};

pub const SPACE_MEMBER_REGISTRATION_TOKEN_BYTES: usize = 32;
const SPACE_MEMBER_REGISTRATION_COMMITMENT_DOMAIN: &[u8] =
    b"facets-space-member-registration-commitment-v1";
const SPACE_DEVICE_LABEL_DOMAIN: &[u8] = b"facets-space-device-label-v1";
const SPACE_MEMBER_KEY_GENERATION_DOMAIN: &[u8] = b"facets-space-member-key-generation-v1";
const SPACE_PARTICIPANT_ID_DOMAIN: &[u8] = b"facets-space-participant-id-v1";
const INVITE_PROCESSING_EVENT_DOMAIN: &[u8] = b"facets-invite-processing-event-v2";
const OPEN_INVITE_SEAT_LABEL_DOMAIN: &[u8] = b"facets-space-open-invite-seat-v2";

fn registration_token_mac(registration_token: &[u8]) -> Option<Sha256Hmac> {
    if registration_token.len() != SPACE_MEMBER_REGISTRATION_TOKEN_BYTES {
        return None;
    }
    match <Sha256Hmac as hmac::KeyInit>::new_from_slice(registration_token) {
        Ok(state) => Some(state),
        Err(hmac::digest::InvalidLength) => None,
    }
}

fn registration_token_label(
    registration_token: &[u8],
    domain: &[u8],
    context: &[u8],
) -> Option<String> {
    let mut state = registration_token_mac(registration_token)?;
    state.update(domain);
    state.update(context);
    Some(
        state
            .finalize()
            .into_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    )
}

pub fn invited_member_processing_event_id(registration_token: &[u8]) -> Option<String> {
    registration_token_label(registration_token, INVITE_PROCESSING_EVENT_DOMAIN, &[])
        .map(|label| format!("invite-process:v2:{label}"))
}

pub fn invited_member_open_seat_label(registration_token: &[u8]) -> Option<String> {
    registration_token_label(registration_token, OPEN_INVITE_SEAT_LABEL_DOMAIN, &[])
}

pub(crate) const SPACE_PARTICIPANT_ID_PREFIX: &str = "participant-";
pub const SPACE_DEVICE_LABEL_PREFIX: &str = "spacedevice-";
const SPACE_DEVICE_LABEL_BYTES: usize = 16;

fn space_device_label_from_bytes(bytes: &[u8]) -> String {
    let mut label = String::from(SPACE_DEVICE_LABEL_PREFIX);
    for byte in &bytes[..SPACE_DEVICE_LABEL_BYTES] {
        label.push_str(&format!("{byte:02x}"));
    }
    label
}

pub fn invited_space_device_label(
    registration_token: &[u8],
    device_binding_id: &str,
) -> Option<String> {
    let mut state = registration_token_mac(registration_token)?;
    state.update(SPACE_DEVICE_LABEL_DOMAIN);
    let mut context = Vec::new();
    crate::length_prefixed::append_length_prefixed(&mut context, device_binding_id.as_bytes());
    state.update(&context);
    Some(space_device_label_from_bytes(
        &state.finalize().into_bytes(),
    ))
}

pub fn invited_space_participant_id(registration_token: &[u8]) -> Option<String> {
    let mut state = registration_token_mac(registration_token)?;
    state.update(SPACE_PARTICIPANT_ID_DOMAIN);
    let digest = state.finalize().into_bytes();
    let mut participant_id = String::from(SPACE_PARTICIPANT_ID_PREFIX);
    for byte in &digest[..SPACE_DEVICE_LABEL_BYTES] {
        participant_id.push_str(&format!("{byte:02x}"));
    }
    Some(participant_id)
}

pub fn invited_space_member_key_generation(registration_token: &[u8]) -> Option<u64> {
    let mut state = registration_token_mac(registration_token)?;
    state.update(SPACE_MEMBER_KEY_GENERATION_DOMAIN);
    let digest = state.finalize().into_bytes();
    let mut generation = [0_u8; 8];
    generation.copy_from_slice(&digest[..8]);
    Some((u64::from_be_bytes(generation) & i64::MAX.unsigned_abs()) | 1)
}

pub fn returning_space_device_label(
    local_root: &LocalRootSecret,
    space_id: &str,
    device_binding_id: &str,
) -> String {
    let mut context = Vec::new();
    crate::length_prefixed::append_length_prefixed(&mut context, space_id.as_bytes());
    crate::length_prefixed::append_length_prefixed(&mut context, device_binding_id.as_bytes());
    space_device_label_from_bytes(
        local_root
            .derive_for(LocalRootDerivation::SpaceDeviceLabelSeed, &context)
            .as_ref(),
    )
}

pub fn space_member_registration_token(
    local_root: &LocalRootSecret,
    invite_envelope_id: &str,
) -> Zeroizing<[u8; SPACE_MEMBER_REGISTRATION_TOKEN_BYTES]> {
    local_root.derive_for(
        LocalRootDerivation::SpaceMemberRegistrationToken,
        invite_envelope_id.as_bytes(),
    )
}

pub fn space_member_registration_commitment(token: &[u8]) -> Option<[u8; 32]> {
    if token.len() != SPACE_MEMBER_REGISTRATION_TOKEN_BYTES {
        return None;
    }
    let mut input = SPACE_MEMBER_REGISTRATION_COMMITMENT_DOMAIN.to_vec();
    input.extend_from_slice(token);
    Some(sha256(&input))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn the_open_invite_seat_label_is_the_token_hmac_under_its_own_domain() {
        assert_eq!(
            invited_member_open_seat_label(&[5; 32]).as_deref(),
            Some("8f9115202490c36a66d4d784df97a27114eb7f2241807ec6358faf47cc175841"),
        );
        assert_eq!(
            invited_member_open_seat_label(&[6; 32]).as_deref(),
            Some("21b5ec5a4b87040e8b0f50b86f4aa7fd7cb778c743b2b4f47ee7e3266259b938"),
        );
        assert_eq!(invited_member_open_seat_label(&[5; 31]), None);
        assert_ne!(
            invited_member_open_seat_label(&[5; 32]).map(String::into_bytes),
            space_member_registration_commitment(&[5; 32])
                .map(|commitment| hex(&commitment).into_bytes()),
        );
    }

    fn root(byte: u8) -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![byte; 32]).expect("root")
    }

    #[test]
    fn each_admission_derives_its_own_member_key_generation_and_key() {
        let generation =
            invited_space_member_key_generation(&[5_u8; SPACE_MEMBER_REGISTRATION_TOKEN_BYTES])
                .expect("generation");
        assert_eq!(generation, 2_681_274_076_586_686_233);
        assert!(i64::try_from(generation).is_ok());
        assert_ne!(generation, crate::INITIAL_SPACE_MEMBER_KEY_GENERATION);
        assert_ne!(
            Some(generation),
            invited_space_member_key_generation(&[6_u8; SPACE_MEMBER_REGISTRATION_TOKEN_BYTES])
        );
        assert_eq!(invited_space_member_key_generation(&[5_u8; 31]), None);
        let public_key = crate::space_member_public_key(&root(7), "space-a", generation);
        assert_eq!(
            hex(&public_key),
            "67fb2f83234db5e3dfade8ac2f6c9900ec1b228e8b4d3f47353bda8c2d84acd2"
        );
        assert_eq!(
            crate::space_member_key_id(&public_key).strip_prefix("spacekey-"),
            Some("c070110fd308f75fd33ab5b3f9a30cdc")
        );
        assert_ne!(
            public_key,
            crate::space_member_public_key(
                &root(7),
                "space-a",
                crate::INITIAL_SPACE_MEMBER_KEY_GENERATION
            ),
            "a re-admitted member must not reuse the key of its earlier admission"
        );
    }

    #[test]
    fn admission_ids_derive_from_the_registration_token_and_never_from_the_envelope_id() {
        let token = [5_u8; SPACE_MEMBER_REGISTRATION_TOKEN_BYTES];
        assert_eq!(
            invited_member_processing_event_id(&token).expect("processing id"),
            "invite-process:v2:c675c29fc31fa125972c9967bc00d77a4f1a8326443953e72e14b0efd108e59a"
        );
        assert_eq!(invited_member_processing_event_id(&[5_u8; 31]), None);
    }

    #[test]
    fn the_registration_token_and_commitment_match_their_known_answers() {
        let token = space_member_registration_token(&root(7), "invite-env-1");
        assert_eq!(
            hex(token.as_ref()),
            "a47d1bac06c742ae1e10b296494ec4c61e3dce8dcb3f16c577f916e8bdadda41"
        );
        assert_eq!(
            hex(&space_member_registration_commitment(token.as_ref()).expect("commitment")),
            "5f68b4b286afc8b6c7739ddd588dd484b9996b826aeaa2051bc8bf0f71946f9f"
        );
    }

    #[test]
    fn the_registration_token_is_bound_to_the_root_and_the_envelope() {
        let token = space_member_registration_token(&root(7), "invite-env-1");
        assert_ne!(
            token.as_ref(),
            space_member_registration_token(&root(8), "invite-env-1").as_ref()
        );
        assert_ne!(
            token.as_ref(),
            space_member_registration_token(&root(7), "invite-env-2").as_ref()
        );
        assert_ne!(
            space_member_registration_commitment(token.as_ref()),
            space_member_registration_commitment(
                space_member_registration_token(&root(7), "invite-env-2").as_ref()
            )
        );
        assert_ne!(
            space_member_registration_commitment(token.as_ref()).map(|value| value.to_vec()),
            Some(token.to_vec())
        );
    }

    #[test]
    fn the_invited_device_label_matches_its_known_answer_and_binds_the_token_and_device() {
        let token = space_member_registration_token(&root(7), "invite-env-1");
        assert_eq!(
            invited_space_device_label(token.as_ref(), "device-binding-mac").as_deref(),
            Some("spacedevice-5de820096bb3eea7b12f99ded5bfc164")
        );
        assert_eq!(
            invited_space_device_label(token.as_ref(), "device-binding-phone").as_deref(),
            Some("spacedevice-4fb75c19dc54e81048dd0737d90cd0e9")
        );
        let other = space_member_registration_token(&root(7), "invite-env-2");
        assert_ne!(
            invited_space_device_label(token.as_ref(), "device-binding-mac"),
            invited_space_device_label(other.as_ref(), "device-binding-mac")
        );
        assert_eq!(
            invited_space_device_label(&[7_u8; 31], "device-binding-mac"),
            None
        );
    }

    #[test]
    fn the_invited_participant_id_matches_its_known_answer_and_is_not_the_device_label() {
        let token = [5_u8; SPACE_MEMBER_REGISTRATION_TOKEN_BYTES];
        assert_eq!(
            invited_space_participant_id(&token).as_deref(),
            Some("participant-68d6b7267671fd8dd0a987cb923db740")
        );
        assert_eq!(
            invited_space_device_label(&token, "device-binding-mac").as_deref(),
            Some("spacedevice-bb5d7ea24c89e5000d437710c1fc7773")
        );
        assert_ne!(
            invited_space_participant_id(&token),
            invited_space_participant_id(&[6_u8; SPACE_MEMBER_REGISTRATION_TOKEN_BYTES])
        );
        assert_eq!(invited_space_participant_id(&[5_u8; 31]), None);
        assert_eq!(invited_space_participant_id(&[5_u8; 33]), None);
    }

    #[test]
    fn the_returning_device_label_matches_its_known_answer_and_binds_root_space_and_binding() {
        let label = returning_space_device_label(&root(7), "space-a", "binding-a");
        assert_eq!(label, "spacedevice-e3a4edb9ca2c6bb2d97fd5578d71b8c1");
        assert_eq!(
            returning_space_device_label(&root(7), "space-a", "binding-a"),
            label
        );
        for other in [
            returning_space_device_label(&root(8), "space-a", "binding-a"),
            returning_space_device_label(&root(7), "space-b", "binding-a"),
            returning_space_device_label(&root(7), "space-a", "binding-b"),
            returning_space_device_label(&root(7), "space-abinding-a", ""),
        ] {
            assert_ne!(other, label);
        }
    }

    #[test]
    fn a_registration_commitment_refuses_a_token_of_the_wrong_length() {
        assert_eq!(space_member_registration_commitment(&[7_u8; 31]), None);
        assert_eq!(space_member_registration_commitment(&[7_u8; 33]), None);
        assert_eq!(space_member_registration_commitment(&[]), None);
    }
}
