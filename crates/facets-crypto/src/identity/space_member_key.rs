use ed25519_dalek::{Signature, SignatureError, Signer, SigningKey, VerifyingKey};

use crate::digest::sha256;
use crate::length_prefixed::append_length_prefixed;
use crate::vault::secrets::{LocalRootDerivation, LocalRootSecret};

pub const SPACE_MEMBER_PUBLIC_KEY_BYTES: usize = 32;
pub const INITIAL_SPACE_MEMBER_KEY_GENERATION: u64 = 0;
pub const SPACE_REQUEST_SIGNATURE_BYTES: usize = 64;
const SPACE_MEMBER_KEY_ID_DOMAIN: &[u8] = b"facets-space-member-key-id-v1";
const SPACE_REQUEST_DOMAIN: &[u8] = b"facets-space-request-v1";
const SPACE_SUBSCRIBE_DOMAIN: &[u8] = b"facets-space-subscribe-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceRequestSignatureError {
    InvalidPublicKey,
    InvalidSignature,
    SignatureRefused,
}

impl SpaceRequestSignatureError {
    fn invalid_public_key(_: SignatureError) -> Self {
        Self::InvalidPublicKey
    }

    fn signature_refused(_: SignatureError) -> Self {
        Self::SignatureRefused
    }
}

pub struct SpaceRequestSigningInput<'a> {
    pub space_id: &'a str,
    pub device_label: &'a str,
    pub method: &'a str,
    pub path_and_query: &'a str,
    pub body: &'a [u8],
}

pub struct SpaceSubscribeSigningInput<'a> {
    pub space_id: &'a str,
    pub device_label: &'a str,
    pub scope_id: &'a str,
    pub stream_id: &'a str,
}

fn space_member_signing_key(
    local_root: &LocalRootSecret,
    space_id: &str,
    generation: u64,
) -> SigningKey {
    let mut context = Vec::new();
    append_length_prefixed(&mut context, space_id.as_bytes());
    context.extend_from_slice(&generation.to_be_bytes());
    let seed = local_root.derive_for(LocalRootDerivation::SpaceMemberSigningKey, &context);
    SigningKey::from_bytes(&seed)
}

pub fn space_member_public_key(
    local_root: &LocalRootSecret,
    space_id: &str,
    generation: u64,
) -> [u8; SPACE_MEMBER_PUBLIC_KEY_BYTES] {
    space_member_signing_key(local_root, space_id, generation)
        .verifying_key()
        .to_bytes()
}

pub fn space_member_key_id(public_key: &[u8; SPACE_MEMBER_PUBLIC_KEY_BYTES]) -> String {
    let mut input = SPACE_MEMBER_KEY_ID_DOMAIN.to_vec();
    input.extend_from_slice(public_key);
    let digest = sha256(&input);
    let mut id = String::from("spacekey-");
    for byte in &digest[..16] {
        id.push_str(&format!("{byte:02x}"));
    }
    id
}

fn space_request_message(input: &SpaceRequestSigningInput<'_>) -> Vec<u8> {
    let mut message = SPACE_REQUEST_DOMAIN.to_vec();
    append_length_prefixed(&mut message, input.space_id.as_bytes());
    append_length_prefixed(&mut message, input.device_label.as_bytes());
    append_length_prefixed(&mut message, input.method.as_bytes());
    append_length_prefixed(&mut message, input.path_and_query.as_bytes());
    message.extend_from_slice(&sha256(input.body));
    message
}

fn space_subscribe_message(input: &SpaceSubscribeSigningInput<'_>) -> Vec<u8> {
    let mut message = SPACE_SUBSCRIBE_DOMAIN.to_vec();
    append_length_prefixed(&mut message, input.space_id.as_bytes());
    append_length_prefixed(&mut message, input.device_label.as_bytes());
    append_length_prefixed(&mut message, input.scope_id.as_bytes());
    append_length_prefixed(&mut message, input.stream_id.as_bytes());
    message
}

pub fn sign_space_request(
    local_root: &LocalRootSecret,
    generation: u64,
    input: &SpaceRequestSigningInput<'_>,
) -> [u8; SPACE_REQUEST_SIGNATURE_BYTES] {
    space_member_signing_key(local_root, input.space_id, generation)
        .sign(&space_request_message(input))
        .to_bytes()
}

pub fn sign_space_subscribe(
    local_root: &LocalRootSecret,
    generation: u64,
    input: &SpaceSubscribeSigningInput<'_>,
) -> [u8; SPACE_REQUEST_SIGNATURE_BYTES] {
    space_member_signing_key(local_root, input.space_id, generation)
        .sign(&space_subscribe_message(input))
        .to_bytes()
}

pub fn sign_space_member_payload(
    local_root: &LocalRootSecret,
    space_id: &str,
    generation: u64,
    payload: &[u8],
) -> [u8; SPACE_REQUEST_SIGNATURE_BYTES] {
    space_member_signing_key(local_root, space_id, generation)
        .sign(payload)
        .to_bytes()
}

pub fn verify_space_member_payload(
    public_key: &[u8],
    payload: &[u8],
    signature: &[u8],
) -> Result<(), SpaceRequestSignatureError> {
    verify_space_message(public_key, payload, signature)
}

fn verify_space_message(
    public_key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), SpaceRequestSignatureError> {
    let public_key = public_key
        .as_array::<SPACE_MEMBER_PUBLIC_KEY_BYTES>()
        .ok_or(SpaceRequestSignatureError::InvalidPublicKey)?;
    let verifying_key = VerifyingKey::from_bytes(public_key)
        .map_err(SpaceRequestSignatureError::invalid_public_key)?;
    let signature = signature
        .as_array::<SPACE_REQUEST_SIGNATURE_BYTES>()
        .ok_or(SpaceRequestSignatureError::InvalidSignature)?;
    verifying_key
        .verify_strict(message, &Signature::from_bytes(signature))
        .map_err(SpaceRequestSignatureError::signature_refused)
}

pub fn verify_space_request(
    public_key: &[u8],
    input: &SpaceRequestSigningInput<'_>,
    signature: &[u8],
) -> Result<(), SpaceRequestSignatureError> {
    verify_space_message(public_key, &space_request_message(input), signature)
}

pub fn verify_space_subscribe(
    public_key: &[u8],
    input: &SpaceSubscribeSigningInput<'_>,
    signature: &[u8],
) -> Result<(), SpaceRequestSignatureError> {
    verify_space_message(public_key, &space_subscribe_message(input), signature)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("root")
    }

    fn request<'a>(body: &'a [u8]) -> SpaceRequestSigningInput<'a> {
        SpaceRequestSigningInput {
            space_id: "space-a",
            device_label: "device-label-1",
            method: "POST",
            path_and_query: "/v1/sync/envelopes",
            body,
        }
    }

    #[test]
    fn the_space_member_key_is_stable_per_space_and_generation_and_differs_across_them() {
        let root = root();
        let a0 = space_member_public_key(&root, "space-a", 0);
        assert_eq!(a0, space_member_public_key(&root, "space-a", 0));
        assert_ne!(a0, space_member_public_key(&root, "space-b", 0));
        assert_ne!(a0, space_member_public_key(&root, "space-a", 1));
        let other_root = LocalRootSecret::from_bytes(vec![8_u8; 32]).expect("root");
        assert_ne!(a0, space_member_public_key(&other_root, "space-a", 0));
        assert_eq!(
            space_member_key_id(&a0),
            space_member_key_id(&space_member_public_key(&root, "space-a", 0))
        );
        assert!(space_member_key_id(&a0).starts_with("spacekey-"));
        assert_eq!(space_member_key_id(&a0).len(), "spacekey-".len() + 32);
    }

    #[test]
    fn the_space_member_key_matches_its_known_answer() {
        let public_key = space_member_public_key(&root(), "space-a", 0);
        let hex: String = public_key
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(
            hex,
            "6f4f064e0c4bc2403079a7cb6135c77622556b9db6bbe76ba439a2d4cb30f020"
        );
        assert_eq!(
            space_member_key_id(&public_key).strip_prefix("spacekey-"),
            Some("178d33da461841f6c1039778739ac743")
        );
    }

    #[test]
    fn a_signed_space_request_verifies_and_every_signed_field_is_bound() {
        let root = root();
        let public_key = space_member_public_key(&root, "space-a", 0);
        let body = br#"{"x":1}"#;
        let signature = sign_space_request(&root, 0, &request(body));
        assert_eq!(
            verify_space_request(&public_key, &request(body), &signature),
            Ok(())
        );
        assert_eq!(signature, sign_space_request(&root, 0, &request(body)));

        let tampered: Vec<SpaceRequestSigningInput<'_>> = vec![
            SpaceRequestSigningInput {
                space_id: "space-b",
                ..request(body)
            },
            SpaceRequestSigningInput {
                device_label: "device-label-2",
                ..request(body)
            },
            SpaceRequestSigningInput {
                method: "GET",
                ..request(body)
            },
            SpaceRequestSigningInput {
                path_and_query: "/v1/sync/envelopes?x=1",
                ..request(body)
            },
            SpaceRequestSigningInput {
                body: br#"{"x":2}"#,
                ..request(body)
            },
        ];
        for input in &tampered {
            assert_eq!(
                verify_space_request(&public_key, input, &signature),
                Err(SpaceRequestSignatureError::SignatureRefused)
            );
        }
        let other_generation = space_member_public_key(&root, "space-a", 1);
        assert_eq!(
            verify_space_request(&other_generation, &request(body), &signature),
            Err(SpaceRequestSignatureError::SignatureRefused)
        );
        assert_eq!(
            verify_space_request(&public_key[..31], &request(body), &signature),
            Err(SpaceRequestSignatureError::InvalidPublicKey)
        );
        assert_eq!(
            verify_space_request(&public_key, &request(body), &signature[..63]),
            Err(SpaceRequestSignatureError::InvalidSignature)
        );
    }

    #[test]
    fn a_subscribe_signature_cannot_stand_in_for_a_request_signature() {
        let root = root();
        let public_key = space_member_public_key(&root, "space-a", 0);
        let subscribe = SpaceSubscribeSigningInput {
            space_id: "space-a",
            device_label: "device-label-1",
            scope_id: "space-a",
            stream_id: "space-authority",
        };
        let signature = sign_space_subscribe(&root, 0, &subscribe);
        assert_eq!(
            verify_space_subscribe(&public_key, &subscribe, &signature),
            Ok(())
        );
        assert_eq!(
            verify_space_request(&public_key, &request(b""), &signature),
            Err(SpaceRequestSignatureError::SignatureRefused)
        );
        assert_eq!(
            verify_space_subscribe(
                &public_key,
                &SpaceSubscribeSigningInput {
                    stream_id: "space-document-lane",
                    ..subscribe
                },
                &signature
            ),
            Err(SpaceRequestSignatureError::SignatureRefused)
        );
    }
}
