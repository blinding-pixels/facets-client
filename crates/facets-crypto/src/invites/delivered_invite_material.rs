use std::fmt;

use tls_codec::{
    Serialize as TlsSerializeTrait, TlsDeserializeBytes, TlsSerialize, TlsSize, VLBytes,
};

use crate::tls_exact_bytes_decoding::decode_tls_exact_bytes;

pub const FACETS_DELIVERED_INVITE_ENVELOPE_PACKAGE_SCHEMA_VERSION: u16 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveredInviteMaterialError {
    MalformedEncoding,
    UnsupportedVersion,
    EmptyField,
    InvalidLifecycleState,
    InvalidLifecycleTimestamps,
    EncodeWire(crate::TlsCodecFailure),
    ParseWire(crate::TlsCodecFailure),
    EnvelopeIdUtf8Invalid,
    EnvelopeIdUtf8Incomplete,
    RecipientClaimHandleUtf8Invalid,
    RecipientClaimHandleUtf8Incomplete,
}

impl DeliveredInviteMaterialError {
    pub fn delivered_invite_material_public_error(&self) -> Self {
        match self {
            Self::MalformedEncoding => Self::MalformedEncoding,
            Self::UnsupportedVersion => Self::UnsupportedVersion,
            Self::EmptyField => Self::EmptyField,
            Self::InvalidLifecycleState => Self::InvalidLifecycleState,
            Self::InvalidLifecycleTimestamps => Self::InvalidLifecycleTimestamps,
            Self::EncodeWire(_) => Self::MalformedEncoding,
            Self::ParseWire(_) => Self::MalformedEncoding,
            Self::EnvelopeIdUtf8Invalid => Self::MalformedEncoding,
            Self::EnvelopeIdUtf8Incomplete => Self::MalformedEncoding,
            Self::RecipientClaimHandleUtf8Invalid => Self::MalformedEncoding,
            Self::RecipientClaimHandleUtf8Incomplete => Self::MalformedEncoding,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InviteEnvelopeLifecycleState {
    Pending,
    Consumed,
    Revoked,
}

impl InviteEnvelopeLifecycleState {
    fn as_code(self) -> u8 {
        match self {
            Self::Pending => 1,
            Self::Consumed => 2,
            Self::Revoked => 3,
        }
    }

    fn from_code(value: u8) -> Result<Self, DeliveredInviteMaterialError> {
        match value {
            1 => Ok(Self::Pending),
            2 => Ok(Self::Consumed),
            3 => Ok(Self::Revoked),
            _ => Err(DeliveredInviteMaterialError::InvalidLifecycleState),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeliveredInviteEnvelopePackage {
    pub signed_invite_envelope_bytes: Vec<u8>,
    pub envelope_id: String,
    pub recipient_claim_handle: String,
    pub claim_secret_preimage: Vec<u8>,
    pub member_registration_token: Vec<u8>,
    pub expires_at_unix_ms: u64,
    pub lifecycle_state: InviteEnvelopeLifecycleState,
    pub consumed_at_unix_ms: Option<u64>,
    pub revoked_at_unix_ms: Option<u64>,
    pub inviter_wake_address: Option<String>,
}

impl fmt::Debug for DeliveredInviteEnvelopePackage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("DeliveredInviteEnvelopePackage")
            .field(
                "signed_invite_envelope_bytes",
                &format_args!("<redacted:{}>", self.signed_invite_envelope_bytes.len()),
            )
            .field("envelope_id", &self.envelope_id)
            .field("recipient_claim_handle", &self.recipient_claim_handle)
            .field(
                "claim_secret_preimage",
                &format_args!("<redacted:{}>", self.claim_secret_preimage.len()),
            )
            .field(
                "member_registration_token",
                &format_args!("<redacted:{}>", self.member_registration_token.len()),
            )
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field("lifecycle_state", &self.lifecycle_state)
            .field("consumed_at_unix_ms", &self.consumed_at_unix_ms)
            .field("revoked_at_unix_ms", &self.revoked_at_unix_ms)
            .field("inviter_wake_address", &self.inviter_wake_address.is_some())
            .finish()
    }
}

#[derive(PartialEq, Eq, TlsSize, TlsSerialize, TlsDeserializeBytes)]
struct DeliveredInviteEnvelopePackageV1 {
    schema_version: u16,
    signed_invite_envelope_bytes: VLBytes,
    envelope_id: VLBytes,
    recipient_claim_handle: VLBytes,
    claim_secret_preimage: crate::secret_wire_bytes::SecretWireBytes,
    member_registration_token: crate::secret_wire_bytes::SecretWireBytes,
    expires_at_unix_ms: u64,
    lifecycle_state: u8,
    consumed_at_unix_ms: u64,
    revoked_at_unix_ms: u64,
    inviter_wake_address: VLBytes,
}

pub fn encode_delivered_invite_envelope_package(
    package: &DeliveredInviteEnvelopePackage,
) -> Result<Vec<u8>, DeliveredInviteMaterialError> {
    validate_delivered_invite_envelope_package(package)?;
    delivered_invite_envelope_package_to_wire(package)
        .tls_serialize_detached()
        .map_err(|error| DeliveredInviteMaterialError::EncodeWire(error.into()))
}

pub fn parse_delivered_invite_envelope_package(
    bytes: &[u8],
) -> Result<DeliveredInviteEnvelopePackage, DeliveredInviteMaterialError> {
    let version_prefix = bytes
        .get(..2)
        .ok_or(DeliveredInviteMaterialError::MalformedEncoding)?;
    let version = u16::from_be_bytes([version_prefix[0], version_prefix[1]]);
    if version != FACETS_DELIVERED_INVITE_ENVELOPE_PACKAGE_SCHEMA_VERSION {
        return Err(DeliveredInviteMaterialError::UnsupportedVersion);
    }

    let wire = decode_tls_exact_bytes::<DeliveredInviteEnvelopePackageV1>(bytes)
        .map_err(|error| DeliveredInviteMaterialError::ParseWire(error.into()))?;
    if wire.schema_version != FACETS_DELIVERED_INVITE_ENVELOPE_PACKAGE_SCHEMA_VERSION {
        return Err(DeliveredInviteMaterialError::UnsupportedVersion);
    }
    let package = DeliveredInviteEnvelopePackage {
        signed_invite_envelope_bytes: wire.signed_invite_envelope_bytes.as_slice().to_vec(),
        envelope_id: String::from_utf8(wire.envelope_id.as_slice().to_vec()).map_err(|error| {
            match error.utf8_error().error_len() {
                Some(_) => DeliveredInviteMaterialError::EnvelopeIdUtf8Invalid,
                None => DeliveredInviteMaterialError::EnvelopeIdUtf8Incomplete,
            }
        })?,
        recipient_claim_handle: String::from_utf8(wire.recipient_claim_handle.as_slice().to_vec())
            .map_err(|error| match error.utf8_error().error_len() {
                Some(_) => DeliveredInviteMaterialError::RecipientClaimHandleUtf8Invalid,
                None => DeliveredInviteMaterialError::RecipientClaimHandleUtf8Incomplete,
            })?,
        claim_secret_preimage: wire.claim_secret_preimage.as_slice().to_vec(),
        member_registration_token: wire.member_registration_token.as_slice().to_vec(),
        expires_at_unix_ms: wire.expires_at_unix_ms,
        lifecycle_state: InviteEnvelopeLifecycleState::from_code(wire.lifecycle_state)?,
        consumed_at_unix_ms: nonzero_to_option(wire.consumed_at_unix_ms),
        revoked_at_unix_ms: nonzero_to_option(wire.revoked_at_unix_ms),
        inviter_wake_address: match wire.inviter_wake_address.as_slice() {
            [] => None,
            address => Some(String::from_utf8(address.to_vec()).map_err(|utf8_failure| {
                drop(utf8_failure);
                DeliveredInviteMaterialError::MalformedEncoding
            })?),
        },
    };
    validate_delivered_invite_envelope_package(&package)?;
    Ok(package)
}

fn validate_delivered_invite_envelope_package(
    package: &DeliveredInviteEnvelopePackage,
) -> Result<(), DeliveredInviteMaterialError> {
    if package.signed_invite_envelope_bytes.is_empty()
        || package.envelope_id.trim().is_empty()
        || package.recipient_claim_handle.trim().is_empty()
        || package.claim_secret_preimage.is_empty()
        || package.member_registration_token.len() != crate::SPACE_MEMBER_REGISTRATION_TOKEN_BYTES
        || package.expires_at_unix_ms == 0
    {
        return Err(DeliveredInviteMaterialError::EmptyField);
    }
    if package
        .inviter_wake_address
        .as_deref()
        .is_some_and(|address| !crate::push_wake_address_is_valid(address))
    {
        return Err(DeliveredInviteMaterialError::MalformedEncoding);
    }
    match package.lifecycle_state {
        InviteEnvelopeLifecycleState::Pending => {
            if package.consumed_at_unix_ms.is_some() || package.revoked_at_unix_ms.is_some() {
                return Err(DeliveredInviteMaterialError::InvalidLifecycleTimestamps);
            }
        }
        InviteEnvelopeLifecycleState::Consumed => {
            if package.consumed_at_unix_ms.is_none() || package.revoked_at_unix_ms.is_some() {
                return Err(DeliveredInviteMaterialError::InvalidLifecycleTimestamps);
            }
        }
        InviteEnvelopeLifecycleState::Revoked => {
            if package.revoked_at_unix_ms.is_none() || package.consumed_at_unix_ms.is_some() {
                return Err(DeliveredInviteMaterialError::InvalidLifecycleTimestamps);
            }
        }
    }
    Ok(())
}

fn delivered_invite_envelope_package_to_wire(
    package: &DeliveredInviteEnvelopePackage,
) -> DeliveredInviteEnvelopePackageV1 {
    DeliveredInviteEnvelopePackageV1 {
        schema_version: FACETS_DELIVERED_INVITE_ENVELOPE_PACKAGE_SCHEMA_VERSION,
        signed_invite_envelope_bytes: package.signed_invite_envelope_bytes.clone().into(),
        envelope_id: package.envelope_id.clone().into_bytes().into(),
        recipient_claim_handle: package.recipient_claim_handle.clone().into_bytes().into(),
        claim_secret_preimage: crate::secret_wire_bytes::SecretWireBytes::from_vec(
            package.claim_secret_preimage.clone(),
        ),
        member_registration_token: crate::secret_wire_bytes::SecretWireBytes::from_vec(
            package.member_registration_token.clone(),
        ),
        expires_at_unix_ms: package.expires_at_unix_ms,
        lifecycle_state: package.lifecycle_state.as_code(),
        consumed_at_unix_ms: package.consumed_at_unix_ms.unwrap_or(0),
        revoked_at_unix_ms: package.revoked_at_unix_ms.unwrap_or(0),
        inviter_wake_address: package
            .inviter_wake_address
            .clone()
            .unwrap_or_default()
            .into_bytes()
            .into(),
    }
}

fn nonzero_to_option(value: u64) -> Option<u64> {
    (value != 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package() -> DeliveredInviteEnvelopePackage {
        DeliveredInviteEnvelopePackage {
            signed_invite_envelope_bytes: vec![1, 2, 3],
            envelope_id: "invite-env-1".to_string(),
            recipient_claim_handle: "claim-handle".to_string(),
            claim_secret_preimage: vec![4_u8; 32],
            member_registration_token: vec![5_u8; 32],
            expires_at_unix_ms: 4_000_000_000_000,
            lifecycle_state: InviteEnvelopeLifecycleState::Pending,
            consumed_at_unix_ms: None,
            revoked_at_unix_ms: None,
            inviter_wake_address: None,
        }
    }

    #[test]
    fn the_registration_token_and_inviter_wake_address_round_trip_in_a_version_four_package() {
        let bytes = encode_delivered_invite_envelope_package(&package()).expect("encode");
        assert_eq!(&bytes[..2], &[0, 4]);
        assert_eq!(
            parse_delivered_invite_envelope_package(&bytes).expect("parse"),
            package()
        );
        let addressed = DeliveredInviteEnvelopePackage {
            inviter_wake_address: Some("A".repeat(43)),
            ..package()
        };
        let bytes = encode_delivered_invite_envelope_package(&addressed).expect("encode");
        assert_eq!(
            parse_delivered_invite_envelope_package(&bytes).expect("parse"),
            addressed
        );
        for invalid in ["A".repeat(42), format!("{}=", "A".repeat(42))] {
            assert_eq!(
                encode_delivered_invite_envelope_package(&DeliveredInviteEnvelopePackage {
                    inviter_wake_address: Some(invalid),
                    ..package()
                }),
                Err(DeliveredInviteMaterialError::MalformedEncoding)
            );
        }
    }

    #[test]
    fn a_package_refuses_a_missing_or_wrong_length_registration_token() {
        for token in [vec![], vec![5_u8; 31], vec![5_u8; 33]] {
            let mut invalid = package();
            invalid.member_registration_token = token;
            assert_eq!(
                encode_delivered_invite_envelope_package(&invalid),
                Err(DeliveredInviteMaterialError::EmptyField)
            );
        }
    }

    #[test]
    fn a_version_three_package_without_an_inviter_wake_address_is_refused() {
        let mut bytes = encode_delivered_invite_envelope_package(&package()).expect("encode");
        bytes[1] = 3;
        assert_eq!(
            parse_delivered_invite_envelope_package(&bytes),
            Err(DeliveredInviteMaterialError::UnsupportedVersion)
        );
    }

    #[test]
    fn the_registration_token_is_bound_into_the_encoding() {
        let original = encode_delivered_invite_envelope_package(&package()).expect("encode");
        let mut other = package();
        other.member_registration_token = vec![6_u8; 32];
        let changed = encode_delivered_invite_envelope_package(&other).expect("encode");
        assert_ne!(original, changed);
        assert_eq!(
            parse_delivered_invite_envelope_package(&changed)
                .expect("parse")
                .member_registration_token,
            vec![6_u8; 32]
        );
    }
}
