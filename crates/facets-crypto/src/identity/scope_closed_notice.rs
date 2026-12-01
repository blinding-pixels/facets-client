use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};

use super::account_binding::domain_json_payload;
use super::space_member_key::{
    sign_space_member_payload, space_member_public_key, verify_space_member_payload,
};
use crate::LocalRootSecret;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScopeClosedNotice {
    pub version: u8,
    pub scope_id: String,
    pub closure_epoch: u64,
    pub commit_identity: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignedScopeClosedNotice {
    pub envelope: ScopeClosedNotice,
    pub member_public_key: String,
    pub signature: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopeClosedNoticeError {
    InvalidNotice,
    EnvelopeFieldsInvalid,
    NonCanonicalEncoding,
    CanonicalJsonIo,
    CanonicalJsonSyntax,
    CanonicalJsonData,
    CanonicalJsonEof,
    MemberPublicKeyBase64InvalidByte,
    MemberPublicKeyBase64InvalidLength,
    MemberPublicKeyBase64InvalidLastSymbol,
    MemberPublicKeyBase64InvalidPadding,
    SignatureBase64InvalidByte,
    SignatureBase64InvalidLength,
    SignatureBase64InvalidLastSymbol,
    SignatureBase64InvalidPadding,
    MemberSignatureVerification(crate::SpaceRequestSignatureError),
}

impl ScopeClosedNoticeError {
    pub fn public_error(self) -> Self {
        match self {
            Self::InvalidNotice
            | Self::EnvelopeFieldsInvalid
            | Self::NonCanonicalEncoding
            | Self::CanonicalJsonIo
            | Self::CanonicalJsonSyntax
            | Self::CanonicalJsonData
            | Self::CanonicalJsonEof
            | Self::MemberPublicKeyBase64InvalidByte
            | Self::MemberPublicKeyBase64InvalidLength
            | Self::MemberPublicKeyBase64InvalidLastSymbol
            | Self::MemberPublicKeyBase64InvalidPadding
            | Self::SignatureBase64InvalidByte
            | Self::SignatureBase64InvalidLength
            | Self::SignatureBase64InvalidLastSymbol
            | Self::SignatureBase64InvalidPadding
            | Self::MemberSignatureVerification(..) => Self::InvalidNotice,
        }
    }
    fn canonical_json(error: serde_json::Error) -> Self {
        match error.classify() {
            serde_json::error::Category::Io => Self::CanonicalJsonIo,
            serde_json::error::Category::Syntax => Self::CanonicalJsonSyntax,
            serde_json::error::Category::Data => Self::CanonicalJsonData,
            serde_json::error::Category::Eof => Self::CanonicalJsonEof,
        }
    }
    fn signature_base64(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::SignatureBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::SignatureBase64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => Self::SignatureBase64InvalidLastSymbol,
            base64::DecodeError::InvalidPadding => Self::SignatureBase64InvalidPadding,
        }
    }
}

impl From<base64::DecodeError> for ScopeClosedNoticeError {
    fn from(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::MemberPublicKeyBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::MemberPublicKeyBase64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => {
                Self::MemberPublicKeyBase64InvalidLastSymbol
            }
            base64::DecodeError::InvalidPadding => Self::MemberPublicKeyBase64InvalidPadding,
        }
    }
}

impl ScopeClosedNotice {
    pub fn canonical_signed_bytes(&self) -> Result<Vec<u8>, ScopeClosedNoticeError> {
        if self.version != 1
            || self.closure_epoch == 0
            || self.closure_epoch > i64::MAX as u64
            || crate::validate_sync_scope_id(&self.scope_id).is_err()
            || crate::Sha256Hex::parse(&self.commit_identity).is_err()
            || crate::ClientMutationId::parse(&self.client_mutation_id).is_err()
        {
            return Err(ScopeClosedNoticeError::EnvelopeFieldsInvalid);
        }
        domain_json_payload(b"facets-scope-closed-v1\0", self)
            .map_err(ScopeClosedNoticeError::canonical_json)
    }
}

pub fn sign_scope_closed_notice(
    local_root: &LocalRootSecret,
    member_key_generation: u64,
    envelope: ScopeClosedNotice,
) -> Result<SignedScopeClosedNotice, ScopeClosedNoticeError> {
    let bytes = envelope.canonical_signed_bytes()?;
    let space_id = envelope.scope_id.clone();
    Ok(SignedScopeClosedNotice {
        envelope,
        member_public_key: STANDARD.encode(space_member_public_key(
            local_root,
            &space_id,
            member_key_generation,
        )),
        signature: STANDARD.encode(sign_space_member_payload(
            local_root,
            &space_id,
            member_key_generation,
            &bytes,
        )),
    })
}

impl SignedScopeClosedNotice {
    pub fn member_public_key_bytes(&self) -> Result<Vec<u8>, ScopeClosedNoticeError> {
        STANDARD
            .decode(&self.member_public_key)
            .map_err(ScopeClosedNoticeError::from)
    }
}

pub fn verify_scope_closed_notice(
    signed: &SignedScopeClosedNotice,
) -> Result<(), ScopeClosedNoticeError> {
    let bytes = signed.envelope.canonical_signed_bytes()?;
    let public_key = signed.member_public_key_bytes()?;
    let signature = STANDARD
        .decode(&signed.signature)
        .map_err(ScopeClosedNoticeError::signature_base64)?;
    if STANDARD.encode(&public_key) != signed.member_public_key
        || STANDARD.encode(&signature) != signed.signature
    {
        return Err(ScopeClosedNoticeError::NonCanonicalEncoding);
    }
    verify_space_member_payload(&public_key, &bytes, &signature)
        .map_err(ScopeClosedNoticeError::MemberSignatureVerification)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scope_notice_signature_binds_domain_scope_epoch_commit_and_mutation() {
        let owner = LocalRootSecret::from_bytes(vec![7; 32]).unwrap();
        let other = LocalRootSecret::from_bytes(vec![9; 32]).unwrap();
        let envelope = ScopeClosedNotice {
            version: 1,
            scope_id: "scope-a".into(),
            closure_epoch: 2,
            commit_identity: "a".repeat(64),
            client_mutation_id: "close-1".into(),
        };
        let expected = format!("facets-scope-closed-v1\0{{\"version\":1,\"scopeId\":\"scope-a\",\"closureEpoch\":2,\"commitIdentity\":\"{}\",\"clientMutationId\":\"close-1\"}}", "a".repeat(64));
        assert_eq!(
            envelope.canonical_signed_bytes().unwrap(),
            expected.as_bytes()
        );
        let signed = sign_scope_closed_notice(&owner, 0, envelope).unwrap();
        verify_scope_closed_notice(&signed).unwrap();
        assert_eq!(
            signed.member_public_key,
            STANDARD.encode(space_member_public_key(&owner, "scope-a", 0))
        );
        for attack in [
            "scope",
            "epoch",
            "commit",
            "mutation",
            "version",
            "signer",
            "generation",
            "signature",
            "domain",
        ] {
            let mut invalid = signed.clone();
            match attack {
                "scope" => invalid.envelope.scope_id.push('b'),
                "epoch" => invalid.envelope.closure_epoch += 1,
                "commit" => invalid.envelope.commit_identity = "b".repeat(64),
                "mutation" => invalid.envelope.client_mutation_id.push('b'),
                "version" => invalid.envelope.version = 2,
                "signer" => {
                    invalid.member_public_key =
                        STANDARD.encode(space_member_public_key(&other, "scope-a", 0))
                }
                "generation" => {
                    invalid.member_public_key =
                        STANDARD.encode(space_member_public_key(&owner, "scope-a", 1))
                }
                "signature" => invalid.signature = STANDARD.encode([0; 64]),
                "domain" => {
                    invalid.signature = STANDARD.encode(sign_space_member_payload(
                        &owner,
                        "scope-a",
                        0,
                        &domain_json_payload(b"facets-b2-cleanup-v1\0", &signed.envelope).unwrap(),
                    ))
                }
                _ => unreachable!(),
            }
            assert!(verify_scope_closed_notice(&invalid).is_err(), "{attack}");
        }
    }
}
