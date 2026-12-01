use base64::{engine::general_purpose::STANDARD, Engine as _};
use serde::{Deserialize, Serialize};

use super::{
    account_binding::{
        account_binding_public_key_bytes, domain_json_payload, sign_account_binding_payload_bytes,
        verify_account_binding_payload_signature,
    },
    b2_space_namespace::{b2_backup_namespace, b2_space_namespace, validate_b2_cleanup_namespace},
    space_member_key::{sign_space_member_payload, space_member_public_key},
};
use crate::{LocalRootSecret, INITIAL_SPACE_MEMBER_KEY_GENERATION};

const DOMAIN: &[u8] = b"facets-b2-cleanup-v1\0";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum B2CleanupOperation {
    NamespaceDelete,
    ExactVersionDelete,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct B2CleanupEnvelope {
    pub version: u8,
    pub operation: B2CleanupOperation,
    pub signer_public_key: String,
    pub namespace_path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    pub client_mutation_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignedB2CleanupEnvelope {
    pub envelope: B2CleanupEnvelope,
    pub signature: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum B2CleanupEnvelopeError {
    InvalidEnvelope,
    EnvelopeFieldsInvalid,
    FileCoordinatesInvalid,
    SignerMismatch,
    CanonicalJsonIo,
    CanonicalJsonSyntax,
    CanonicalJsonData,
    CanonicalJsonEof,
    NamespaceValidation(crate::B2SpaceNamespaceError),
    ValidationSignerKeyBase64InvalidByte,
    ValidationSignerKeyBase64InvalidLength,
    ValidationSignerKeyBase64InvalidLastSymbol,
    ValidationSignerKeyBase64InvalidPadding,
    VerificationSignerKeyBase64InvalidByte,
    VerificationSignerKeyBase64InvalidLength,
    VerificationSignerKeyBase64InvalidLastSymbol,
    VerificationSignerKeyBase64InvalidPadding,
    SignatureBase64InvalidByte,
    SignatureBase64InvalidLength,
    SignatureBase64InvalidLastSymbol,
    SignatureBase64InvalidPadding,
    SignatureVerification(crate::RecoveryProofArtifactVerificationError),
}

impl B2CleanupEnvelopeError {
    pub fn public_error(self) -> Self {
        match self {
            Self::InvalidEnvelope
            | Self::EnvelopeFieldsInvalid
            | Self::FileCoordinatesInvalid
            | Self::SignerMismatch
            | Self::CanonicalJsonIo
            | Self::CanonicalJsonSyntax
            | Self::CanonicalJsonData
            | Self::CanonicalJsonEof
            | Self::NamespaceValidation(..)
            | Self::ValidationSignerKeyBase64InvalidByte
            | Self::ValidationSignerKeyBase64InvalidLength
            | Self::ValidationSignerKeyBase64InvalidLastSymbol
            | Self::ValidationSignerKeyBase64InvalidPadding
            | Self::VerificationSignerKeyBase64InvalidByte
            | Self::VerificationSignerKeyBase64InvalidLength
            | Self::VerificationSignerKeyBase64InvalidLastSymbol
            | Self::VerificationSignerKeyBase64InvalidPadding
            | Self::SignatureBase64InvalidByte
            | Self::SignatureBase64InvalidLength
            | Self::SignatureBase64InvalidLastSymbol
            | Self::SignatureBase64InvalidPadding
            | Self::SignatureVerification(..) => Self::InvalidEnvelope,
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
    fn validation_signer_key_base64(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::ValidationSignerKeyBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => Self::ValidationSignerKeyBase64InvalidLength,
            base64::DecodeError::InvalidLastSymbol(..) => {
                Self::ValidationSignerKeyBase64InvalidLastSymbol
            }
            base64::DecodeError::InvalidPadding => Self::ValidationSignerKeyBase64InvalidPadding,
        }
    }
    fn verification_signer_key_base64(error: base64::DecodeError) -> Self {
        match error {
            base64::DecodeError::InvalidByte(..) => Self::VerificationSignerKeyBase64InvalidByte,
            base64::DecodeError::InvalidLength(..) => {
                Self::VerificationSignerKeyBase64InvalidLength
            }
            base64::DecodeError::InvalidLastSymbol(..) => {
                Self::VerificationSignerKeyBase64InvalidLastSymbol
            }
            base64::DecodeError::InvalidPadding => Self::VerificationSignerKeyBase64InvalidPadding,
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

impl B2CleanupEnvelope {
    pub fn canonical_signed_bytes(&self) -> Result<Vec<u8>, B2CleanupEnvelopeError> {
        self.validate()?;
        domain_json_payload(DOMAIN, self).map_err(B2CleanupEnvelopeError::canonical_json)
    }

    fn validate(&self) -> Result<(), B2CleanupEnvelopeError> {
        validate_b2_cleanup_namespace(&self.namespace_path)
            .map_err(B2CleanupEnvelopeError::NamespaceValidation)?;
        let public_key = STANDARD
            .decode(&self.signer_public_key)
            .map_err(B2CleanupEnvelopeError::validation_signer_key_base64)?;
        if self.version != 1
            || public_key.len() != 32
            || STANDARD.encode(&public_key) != self.signer_public_key
            || (self.namespace_path != b2_space_namespace(&self.signer_public_key)
                && self.namespace_path != b2_backup_namespace(&self.signer_public_key))
            || crate::ClientMutationId::parse(&self.client_mutation_id).is_err()
        {
            return Err(B2CleanupEnvelopeError::EnvelopeFieldsInvalid);
        }
        match (
            self.operation,
            self.file_name.as_deref(),
            self.file_id.as_deref(),
        ) {
            (B2CleanupOperation::NamespaceDelete, None, None) => Ok(()),
            (B2CleanupOperation::ExactVersionDelete, Some(name), Some(id))
                if name.starts_with(&self.namespace_path)
                    && name.len() > self.namespace_path.len()
                    && name.len() <= 1024
                    && !name.chars().any(char::is_control)
                    && !id.trim().is_empty()
                    && id.chars().count() <= 200
                    && !id.chars().any(char::is_control) =>
            {
                Ok(())
            }
            _ => Err(B2CleanupEnvelopeError::FileCoordinatesInvalid),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum B2CleanupSigner<'a> {
    Account,
    SpaceFounder { space_id: &'a str },
}

impl B2CleanupSigner<'_> {
    pub fn public_key(self, local_root: &LocalRootSecret) -> String {
        match self {
            Self::Account => STANDARD.encode(account_binding_public_key_bytes(local_root)),
            Self::SpaceFounder { space_id } => STANDARD.encode(space_member_public_key(
                local_root,
                space_id,
                INITIAL_SPACE_MEMBER_KEY_GENERATION,
            )),
        }
    }

    pub fn namespace(self, local_root: &LocalRootSecret) -> String {
        let key = self.public_key(local_root);
        match self {
            Self::Account => b2_backup_namespace(&key),
            Self::SpaceFounder { .. } => b2_space_namespace(&key),
        }
    }

    fn sign(self, local_root: &LocalRootSecret, bytes: &[u8]) -> Vec<u8> {
        match self {
            Self::Account => sign_account_binding_payload_bytes(local_root, bytes),
            Self::SpaceFounder { space_id } => sign_space_member_payload(
                local_root,
                space_id,
                INITIAL_SPACE_MEMBER_KEY_GENERATION,
                bytes,
            )
            .to_vec(),
        }
    }
}

pub fn sign_b2_cleanup_envelope(
    local_root: &LocalRootSecret,
    signer: B2CleanupSigner<'_>,
    envelope: B2CleanupEnvelope,
) -> Result<SignedB2CleanupEnvelope, B2CleanupEnvelopeError> {
    if envelope.signer_public_key != signer.public_key(local_root)
        || envelope.namespace_path != signer.namespace(local_root)
    {
        return Err(B2CleanupEnvelopeError::SignerMismatch);
    }
    let bytes = envelope.canonical_signed_bytes()?;
    Ok(SignedB2CleanupEnvelope {
        signature: STANDARD.encode(signer.sign(local_root, &bytes)),
        envelope,
    })
}

pub fn verify_b2_cleanup_envelope(
    signed: &SignedB2CleanupEnvelope,
) -> Result<(), B2CleanupEnvelopeError> {
    let bytes = signed.envelope.canonical_signed_bytes()?;
    let public_key = STANDARD
        .decode(&signed.envelope.signer_public_key)
        .map_err(B2CleanupEnvelopeError::verification_signer_key_base64)?;
    let signature = STANDARD
        .decode(&signed.signature)
        .map_err(B2CleanupEnvelopeError::signature_base64)?;
    verify_account_binding_payload_signature(&public_key, &bytes, &signature)
        .map_err(B2CleanupEnvelopeError::SignatureVerification)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact_coordinates(namespace: &str) -> (Option<String>, Option<String>) {
        (
            Some(format!("{namespace}revision-objects/object.bin")),
            Some("version-1".to_owned()),
        )
    }

    #[test]
    fn cleanup_authority_matrix_binds_signer_namespace_operation_coordinates_and_mutation() {
        let owner = LocalRootSecret::from_bytes(vec![7; 32]).unwrap();
        let collaborator = LocalRootSecret::from_bytes(vec![9; 32]).unwrap();
        let founder = B2CleanupSigner::SpaceFounder {
            space_id: "space-a",
        };
        let other_space = B2CleanupSigner::SpaceFounder {
            space_id: "space-b",
        };
        let mut vectors = Vec::new();
        for signer in [founder, B2CleanupSigner::Account] {
            let key = signer.public_key(&owner);
            let namespace = signer.namespace(&owner);
            for operation in [
                B2CleanupOperation::NamespaceDelete,
                B2CleanupOperation::ExactVersionDelete,
            ] {
                let exact = operation == B2CleanupOperation::ExactVersionDelete;
                let (file_name, file_id) = if exact {
                    exact_coordinates(&namespace)
                } else {
                    (None, None)
                };
                let envelope = B2CleanupEnvelope {
                    version: 1,
                    operation,
                    signer_public_key: key.clone(),
                    namespace_path: namespace.clone(),
                    file_name,
                    file_id,
                    client_mutation_id: "mutation-1".to_owned(),
                };
                let coordinates = if exact {
                    format!(
                        r#","fileName":"{namespace}revision-objects/object.bin","fileId":"version-1""#
                    )
                } else {
                    String::new()
                };
                let operation_name = if exact {
                    "exact-version-delete"
                } else {
                    "namespace-delete"
                };
                let expected = format!(
                    "facets-b2-cleanup-v1\0{{\"version\":1,\"operation\":\"{operation_name}\",\"signerPublicKey\":\"{key}\",\"namespacePath\":\"{namespace}\"{coordinates},\"clientMutationId\":\"mutation-1\"}}"
                );
                assert_eq!(
                    envelope.canonical_signed_bytes().unwrap(),
                    expected.as_bytes()
                );
                let signed = sign_b2_cleanup_envelope(&owner, signer, envelope.clone()).unwrap();
                verify_b2_cleanup_envelope(&signed).unwrap();
                vectors.push(serde_json::json!({
                    "signed": signed,
                    "canonicalBase64": STANDARD.encode(signed.envelope.canonical_signed_bytes().unwrap()),
                }));
                assert!(sign_b2_cleanup_envelope(&collaborator, signer, envelope.clone()).is_err());
                if signer == founder {
                    assert!(sign_b2_cleanup_envelope(&owner, other_space, envelope).is_err());
                }
                for attack in [
                    "operation",
                    "collaborator",
                    "other-space-key",
                    "other-signer-kind-key",
                    "namespace-kind",
                    "mutation",
                    "version",
                    "file-name",
                    "file-id",
                    "signature",
                ] {
                    let mut tampered = signed.clone();
                    match attack {
                        "operation" => {
                            tampered.envelope.operation = if exact {
                                B2CleanupOperation::NamespaceDelete
                            } else {
                                B2CleanupOperation::ExactVersionDelete
                            };
                            let (file_name, file_id) = if exact {
                                (None, None)
                            } else {
                                exact_coordinates(&namespace)
                            };
                            tampered.envelope.file_name = file_name;
                            tampered.envelope.file_id = file_id;
                        }
                        "collaborator" => {
                            tampered.envelope.signer_public_key = signer.public_key(&collaborator)
                        }
                        "other-space-key" => {
                            tampered.envelope.signer_public_key = other_space.public_key(&owner)
                        }
                        "other-signer-kind-key" => {
                            tampered.envelope.signer_public_key = if signer == founder {
                                B2CleanupSigner::Account.public_key(&owner)
                            } else {
                                founder.public_key(&owner)
                            }
                        }
                        "namespace-kind" => {
                            tampered.envelope.namespace_path = if signer == founder {
                                B2CleanupSigner::Account.namespace(&owner)
                            } else {
                                founder.namespace(&owner)
                            };
                            if exact {
                                tampered.envelope.file_name =
                                    exact_coordinates(&tampered.envelope.namespace_path).0;
                            }
                        }
                        "mutation" => tampered.envelope.client_mutation_id.push('2'),
                        "version" => tampered.envelope.version = 2,
                        "file-name" => {
                            tampered.envelope.file_name =
                                Some(format!("{namespace}revision-objects/other.bin"))
                        }
                        "file-id" => tampered.envelope.file_id = Some("version-2".to_owned()),
                        "signature" => tampered.signature = STANDARD.encode([0; 64]),
                        _ => unreachable!(),
                    }
                    assert!(
                        verify_b2_cleanup_envelope(&tampered).is_err(),
                        "{signer:?} {operation:?}: {attack}"
                    );
                }
                for invalid in [
                    "foreign-namespace",
                    "version",
                    "coordinates",
                    "empty-mutation",
                ] {
                    let mut envelope = signed.envelope.clone();
                    match invalid {
                        "foreign-namespace" => {
                            envelope.namespace_path = if signer == founder {
                                other_space.namespace(&owner)
                            } else {
                                B2CleanupSigner::Account.namespace(&collaborator)
                            };
                            if exact {
                                envelope.file_name = exact_coordinates(&envelope.namespace_path).0;
                            }
                        }
                        "version" => envelope.version = 2,
                        "coordinates" => {
                            envelope.file_id = (!exact).then(|| "version-1".to_owned());
                        }
                        "empty-mutation" => envelope.client_mutation_id.clear(),
                        _ => unreachable!(),
                    }
                    assert!(
                        sign_b2_cleanup_envelope(&owner, signer, envelope.clone()).is_err(),
                        "{invalid}"
                    );
                    let mut bytes = b"facets-b2-cleanup-v1\0".to_vec();
                    bytes.extend(serde_json::to_vec(&envelope).unwrap());
                    let malicious = SignedB2CleanupEnvelope {
                        envelope,
                        signature: STANDARD.encode(signer.sign(&owner, &bytes)),
                    };
                    assert!(
                        verify_b2_cleanup_envelope(&malicious).is_err(),
                        "correctly signed {invalid}"
                    );
                }
            }
        }
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../apps/facets-files-edge/src/__fixtures__/b2-cleanup-envelopes.json"
        ))
        .unwrap();
        assert_eq!(serde_json::json!(vectors), fixture);
    }
}
