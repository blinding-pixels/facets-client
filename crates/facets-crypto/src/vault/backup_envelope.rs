use crate::digest::{sha256_hex, Sha256Hkdf};
use crate::length_prefixed::append_length_prefixed;
use crate::Sha256Hex;
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, Zeroizing};

pub const VAULT_BACKUP_ENVELOPE_VERSION: u16 = 4;
pub const VAULT_BACKUP_AAD_CONTEXT: &str = "facets-vault-backup-aad-v1";

pub const VAULT_BACKUP_ROOT_WRAP_VERSION: u16 = 1;
pub const VAULT_BACKUP_ROOT_VAULT_WRAP_CONTEXT: &str = "facets-vault-backup-root-vault-wrap-v1";
pub const VAULT_BACKUP_IMAGE_KEY_CONTEXT: &str = "facets-vault-backup-image-key-v1";
pub const VAULT_BACKUP_ROOT_WRAP_AAD_CONTEXT: &str = "facets-vault-backup-root-wrap-aad-v1";
pub const VAULT_BACKUP_ROOT_WRAP_SET_DIGEST_CONTEXT: &str =
    "facets-vault-backup-root-wrap-set-digest-v1";
pub const VAULT_BACKUP_DEVICE_SIGNATURE_CONTEXT: &str = "facets-vault-backup-device-signature-v2";

pub const VAULT_BACKUP_NONCE_LEN: usize = 12;
pub const VAULT_BACKUP_ROOT_LEN: usize = 32;
const VAULT_BACKUP_AEAD_TAG_LEN: usize = 16;

pub const fn vault_backup_ciphertext_len(plaintext_len: usize) -> Option<usize> {
    match crate::padme_padding::padme_padded_len(plaintext_len) {
        Some(padded_len) => padded_len.checked_add(VAULT_BACKUP_AEAD_TAG_LEN),
        None => None,
    }
}

pub struct VaultBackupRootKey(Zeroizing<[u8; VAULT_BACKUP_ROOT_LEN]>);

impl std::fmt::Debug for VaultBackupRootKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("VaultBackupRootKey(redacted)")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VaultBackupRootWrapKind {
    VaultRoot,
}

impl VaultBackupRootWrapKind {
    fn context(self) -> &'static str {
        match self {
            Self::VaultRoot => VAULT_BACKUP_ROOT_VAULT_WRAP_CONTEXT,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupRootWrap {
    pub format_version: u16,
    pub kind: VaultBackupRootWrapKind,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

impl std::fmt::Debug for VaultBackupRootWrap {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultBackupRootWrap")
            .field("format_version", &self.format_version)
            .field("kind", &self.kind)
            .field("nonce_len", &self.nonce.len())
            .field("ciphertext_len", &self.ciphertext.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupRootWrapSet {
    pub vault_root_wrap: VaultBackupRootWrap,
}

impl std::fmt::Debug for VaultBackupRootWrapSet {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultBackupRootWrapSet")
            .field("vault_root_wrap", &self.vault_root_wrap)
            .finish()
    }
}

impl VaultBackupRootWrapSet {
    pub fn digest_sha256(&self) -> Result<String, VaultBackupEnvelopeError> {
        let canonical = canonical_root_wrap_set(self)?;
        Ok(sha256_hex(&canonical))
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupPredecessor {
    pub backup_id: Option<String>,
    pub backup_generation: u64,
    pub ciphertext_sha256: Option<String>,
}

impl VaultBackupPredecessor {
    pub fn genesis() -> Self {
        Self {
            backup_id: None,
            backup_generation: 0,
            ciphertext_sha256: None,
        }
    }

    pub fn validate(&self) -> Result<(), VaultBackupEnvelopeError> {
        match (
            self.backup_id.as_deref(),
            self.backup_generation,
            self.ciphertext_sha256.as_deref(),
        ) {
            (None, 0, None) => Ok(()),
            (Some(backup_id), generation, Some(ciphertext_sha256))
                if !backup_id.trim().is_empty()
                    && generation > 0
                    && Sha256Hex::parse(ciphertext_sha256).is_ok() =>
            {
                Ok(())
            }
            _ => Err(VaultBackupEnvelopeError::InvalidShape),
        }
    }
}

impl std::fmt::Debug for VaultBackupPredecessor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("VaultBackupPredecessor")
            .field("backup_id", &self.backup_id.as_ref().map(|_| "redacted"))
            .field("backup_generation", &self.backup_generation)
            .field(
                "ciphertext_sha256",
                &self.ciphertext_sha256.as_ref().map(|_| "redacted"),
            )
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultBackupRootContext {
    pub account_binding_id: String,
    pub vault_lineage_id: String,
    pub root_generation: u64,
}

#[derive(PartialEq, Eq)]
pub struct VaultBackupRootSealRequest {
    pub backup_id: String,
    pub backup_generation: u64,
    pub created_at_unix_ms: u64,
    pub account_binding_id: String,
    pub vault_lineage_id: String,
    pub root_generation: u64,
    pub predecessor: VaultBackupPredecessor,
    pub root_wraps_digest_sha256: String,
    pub store_schema_version: u32,
    pub export_format_version: u32,
    pub manifest_digest_sha256: String,
    pub frontier_digest_sha256: String,
    pub plaintext: Zeroizing<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupEnvelopeHeader {
    pub facets_backup_envelope_version: u16,
    pub backup_id: String,
    pub backup_generation: u64,
    pub created_at_unix_ms: u64,
    pub account_binding_id: String,
    pub vault_lineage_id: String,
    pub root_generation: u64,
    pub predecessor: VaultBackupPredecessor,
    pub root_wraps_digest_sha256: String,
    pub store_schema_version: u32,
    pub export_format_version: u32,
    pub manifest_digest_sha256: String,
    pub frontier_digest_sha256: String,
    pub ciphertext_length: u64,
    pub ciphertext_hash: String,
    pub kdf_context: String,
    pub aad_context: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VaultBackupEnvelope {
    pub header: VaultBackupEnvelopeHeader,
    pub nonce: Vec<u8>,
    pub ciphertext: Vec<u8>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignedVaultBackupArtifact {
    pub envelope: VaultBackupEnvelope,
    pub device_authority_generation: u64,
    pub device_identity_certificate: Vec<u8>,
    pub device_signature: Vec<u8>,
}

impl std::fmt::Debug for SignedVaultBackupArtifact {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SignedVaultBackupArtifact")
            .field("envelope", &self.envelope)
            .field(
                "device_authority_generation",
                &self.device_authority_generation,
            )
            .field(
                "device_identity_certificate_len",
                &self.device_identity_certificate.len(),
            )
            .field("device_signature_len", &self.device_signature.len())
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultBackupOpenExpectation {
    pub account_binding_id: String,
    pub vault_lineage_id: String,
    pub min_backup_generation: u64,
    pub root_generation: u64,
    pub store_schema_version: u32,
    pub export_format_version: u32,
    pub manifest_digest_sha256: String,
    pub frontier_digest_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultBackupEnvelopeError {
    InvalidShape,
    SerializationIo,
    SerializationSyntax,
    SerializationData,
    SerializationEof,
    CipherInitializationFailed,
    EncryptionFailed,
    KeyDerivationFailed,
    LengthOverflow,
    UnsupportedVersion,
    AccountMismatch,
    VaultLineageMismatch,
    RollbackSuspect,
    RootGenerationMismatch,
    StoreSchemaMismatch,
    ExportFormatMismatch,
    AuthenticationFailed,
    MalformedPadding,
    HashMismatch,
    ProvenanceSigning(crate::EnvelopeCryptoError),
    ProvenanceCertificate(crate::FacetsMlsCertificateError),
    ProvenanceBindingMismatch,
    ProvenanceSignature(crate::EnvelopeCryptoError),
}

impl VaultBackupEnvelopeError {
    pub fn diagnostic_reason(&self) -> &'static str {
        match self {
            Self::InvalidShape => "backup-envelope-invalid-shape",
            Self::SerializationIo => "backup-envelope-serialization-io",
            Self::SerializationSyntax => "backup-envelope-serialization-syntax",
            Self::SerializationData => "backup-envelope-serialization-data",
            Self::SerializationEof => "backup-envelope-serialization-eof",
            Self::CipherInitializationFailed => "backup-envelope-cipher-initialization-failed",
            Self::EncryptionFailed => "backup-envelope-encryption-failed",
            Self::KeyDerivationFailed => "backup-envelope-key-derivation-failed",
            Self::LengthOverflow => "backup-envelope-length-overflow",
            Self::UnsupportedVersion => "backup-envelope-version-unsupported",
            Self::AccountMismatch => "backup-envelope-account-mismatch",
            Self::VaultLineageMismatch => "backup-envelope-vault-lineage-mismatch",
            Self::RollbackSuspect => "backup-envelope-rollback-suspect",
            Self::RootGenerationMismatch => "backup-envelope-root-generation-mismatch",
            Self::StoreSchemaMismatch => "backup-envelope-store-schema-mismatch",
            Self::ExportFormatMismatch => "backup-envelope-export-format-mismatch",
            Self::AuthenticationFailed => "backup-envelope-authentication-failed",
            Self::MalformedPadding => "backup-envelope-malformed-padding",
            Self::HashMismatch => "backup-envelope-hash-mismatch",
            Self::ProvenanceSigning(_) => "backup-envelope-provenance-signing-failed",
            Self::ProvenanceCertificate(_) => "backup-envelope-provenance-certificate-invalid",
            Self::ProvenanceBindingMismatch => "backup-envelope-provenance-binding-mismatch",
            Self::ProvenanceSignature(_) => "backup-envelope-provenance-signature-mismatch",
        }
    }
}

impl std::fmt::Display for VaultBackupEnvelopeError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::InvalidShape => "backup envelope shape is invalid",
            Self::SerializationIo => "backup envelope serialization I/O failed",
            Self::SerializationSyntax => "backup envelope serialization syntax is invalid",
            Self::SerializationData => "backup envelope serialization data is invalid",
            Self::SerializationEof => "backup envelope serialization ended unexpectedly",
            Self::CipherInitializationFailed => "backup cipher initialization failed",
            Self::EncryptionFailed => "backup encryption failed",
            Self::KeyDerivationFailed => "backup key derivation failed",
            Self::LengthOverflow => "backup envelope length overflowed",
            Self::UnsupportedVersion => "backup envelope version is unsupported",
            Self::AccountMismatch => "backup account binding does not match",
            Self::VaultLineageMismatch => "backup vault lineage does not match",
            Self::RollbackSuspect => "backup generation is stale",
            Self::RootGenerationMismatch => "backup root generation does not match",
            Self::StoreSchemaMismatch => "backup store schema version does not match",
            Self::ExportFormatMismatch => "backup export format version does not match",
            Self::AuthenticationFailed => "backup authentication failed",
            Self::MalformedPadding => "backup padding is malformed",
            Self::HashMismatch => "backup hash verification failed",
            Self::ProvenanceSigning(_) => "backup provenance signing failed",
            Self::ProvenanceCertificate(_) => "backup provenance certificate is invalid",
            Self::ProvenanceBindingMismatch => "backup provenance binding does not match",
            Self::ProvenanceSignature(_) => "backup provenance signature does not match",
        })
    }
}

impl std::error::Error for VaultBackupEnvelopeError {}

fn map_json_error(error: serde_json::Error) -> VaultBackupEnvelopeError {
    match error.classify() {
        serde_json::error::Category::Io => VaultBackupEnvelopeError::SerializationIo,
        serde_json::error::Category::Syntax => VaultBackupEnvelopeError::SerializationSyntax,
        serde_json::error::Category::Data => VaultBackupEnvelopeError::SerializationData,
        serde_json::error::Category::Eof => VaultBackupEnvelopeError::SerializationEof,
    }
}

fn map_cipher_initialization_error<T>(source_error: T) -> VaultBackupEnvelopeError {
    let _source_error = source_error;
    VaultBackupEnvelopeError::CipherInitializationFailed
}

fn map_encryption_error<T>(source_error: T) -> VaultBackupEnvelopeError {
    let _source_error = source_error;
    VaultBackupEnvelopeError::EncryptionFailed
}

fn map_authentication_error<T>(source_error: T) -> VaultBackupEnvelopeError {
    let _source_error = source_error;
    VaultBackupEnvelopeError::AuthenticationFailed
}

fn map_key_derivation_error<T>(source_error: T) -> VaultBackupEnvelopeError {
    let _source_error = source_error;
    VaultBackupEnvelopeError::KeyDerivationFailed
}

fn map_padding_error(
    source_error: crate::padme_padding::PadmePaddingError,
) -> VaultBackupEnvelopeError {
    match source_error {
        crate::padme_padding::PadmePaddingError::LengthOverflow => {
            VaultBackupEnvelopeError::LengthOverflow
        }
        crate::padme_padding::PadmePaddingError::MalformedPadding => {
            VaultBackupEnvelopeError::MalformedPadding
        }
    }
}

pub fn create_vault_backup_root(
    local_root: &crate::LocalRootSecret,
    context: &VaultBackupRootContext,
) -> Result<(VaultBackupRootKey, VaultBackupRootWrapSet), VaultBackupEnvelopeError> {
    let root = derive_vault_backup_root(local_root, context)?;
    let vault_root_wrap = wrap_backup_root(
        &root,
        local_root.expose_bytes(),
        context,
        VaultBackupRootWrapKind::VaultRoot,
    )?;
    Ok((root, VaultBackupRootWrapSet { vault_root_wrap }))
}

pub fn derive_vault_backup_root(
    local_root: &crate::LocalRootSecret,
    context: &VaultBackupRootContext,
) -> Result<VaultBackupRootKey, VaultBackupEnvelopeError> {
    validate_root_context(context)?;
    let bytes = local_root.derive(super::LocalRootDerivation::BackupEncryptionKey);
    Ok(VaultBackupRootKey(bytes))
}

pub fn open_vault_backup_root_with_vault_root(
    local_root: &crate::LocalRootSecret,
    wrap: &VaultBackupRootWrap,
    context: &VaultBackupRootContext,
) -> Result<VaultBackupRootKey, VaultBackupEnvelopeError> {
    unwrap_backup_root(
        local_root.expose_bytes(),
        wrap,
        context,
        VaultBackupRootWrapKind::VaultRoot,
    )
}

pub fn seal_vault_backup_envelope_with_root(
    root: &VaultBackupRootKey,
    request: VaultBackupRootSealRequest,
) -> Result<VaultBackupEnvelope, VaultBackupEnvelopeError> {
    validate_seal_request(&request)?;
    let key = derive_generation_key(
        root,
        &request.backup_id,
        request.backup_generation,
        VAULT_BACKUP_IMAGE_KEY_CONTEXT,
    )?;
    seal_vault_backup_envelope_with_key(request, key)
}

pub fn open_vault_backup_envelope_with_root(
    root: &VaultBackupRootKey,
    envelope: &VaultBackupEnvelope,
    expectation: &VaultBackupOpenExpectation,
) -> Result<Zeroizing<Vec<u8>>, VaultBackupEnvelopeError> {
    validate_header_with_kdf(
        &envelope.header,
        envelope,
        expectation,
        VAULT_BACKUP_IMAGE_KEY_CONTEXT,
    )?;
    let key = derive_generation_key(
        root,
        &envelope.header.backup_id,
        envelope.header.backup_generation,
        VAULT_BACKUP_IMAGE_KEY_CONTEXT,
    )?;
    open_vault_backup_envelope_with_key(envelope, key)
}

pub fn sign_vault_backup_artifact(
    envelope: VaultBackupEnvelope,
    device_authority_generation: u64,
    device_identity_certificate: Vec<u8>,
    signer: &crate::OpenMlsDeviceSigningKeyPair,
) -> Result<SignedVaultBackupArtifact, VaultBackupEnvelopeError> {
    if device_authority_generation == 0 || device_identity_certificate.is_empty() {
        return Err(VaultBackupEnvelopeError::ProvenanceBindingMismatch);
    }
    let message = backup_device_signature_message(&envelope)?;
    let device_signature = crate::sign_openmls_device_authority(signer, &message)
        .map_err(VaultBackupEnvelopeError::ProvenanceSigning)?;
    Ok(SignedVaultBackupArtifact {
        envelope,
        device_authority_generation,
        device_identity_certificate,
        device_signature,
    })
}

pub fn verify_vault_backup_artifact(
    artifact: &SignedVaultBackupArtifact,
    expected_account_binding_public_key: &[u8],
) -> Result<(), VaultBackupEnvelopeError> {
    let certificate = crate::verify_device_identity_certificate(
        &artifact.device_identity_certificate,
        expected_account_binding_public_key,
        artifact.device_authority_generation,
    )
    .map_err(VaultBackupEnvelopeError::ProvenanceCertificate)?;
    if certificate.account_id != artifact.envelope.header.account_binding_id
        || certificate.authority_generation != artifact.device_authority_generation
    {
        return Err(VaultBackupEnvelopeError::ProvenanceBindingMismatch);
    }
    let message = backup_device_signature_message(&artifact.envelope)?;
    crate::verify_openmls_device_authority(
        &certificate.device_identity_public_key,
        &message,
        &artifact.device_signature,
    )
    .map_err(VaultBackupEnvelopeError::ProvenanceSignature)
}

fn backup_device_signature_message(
    envelope: &VaultBackupEnvelope,
) -> Result<Vec<u8>, VaultBackupEnvelopeError> {
    let mut message = VAULT_BACKUP_DEVICE_SIGNATURE_CONTEXT.as_bytes().to_vec();
    append_length_prefixed(
        &mut message,
        &serde_json::to_vec(&envelope.header).map_err(map_json_error)?,
    );
    append_length_prefixed(&mut message, &envelope.nonce);
    append_length_prefixed(&mut message, sha256_hex(&envelope.ciphertext).as_bytes());
    Ok(message)
}
fn seal_vault_backup_envelope_with_key(
    request: VaultBackupRootSealRequest,
    mut key: Zeroizing<[u8; VAULT_BACKUP_ROOT_LEN]>,
) -> Result<VaultBackupEnvelope, VaultBackupEnvelopeError> {
    let cipher =
        Aes256Gcm::new_from_slice(key.as_ref()).map_err(map_cipher_initialization_error)?;
    key.zeroize();
    let mut nonce = [0_u8; VAULT_BACKUP_NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let mut header = VaultBackupEnvelopeHeader {
        facets_backup_envelope_version: VAULT_BACKUP_ENVELOPE_VERSION,
        backup_id: request.backup_id,
        backup_generation: request.backup_generation,
        created_at_unix_ms: request.created_at_unix_ms,
        account_binding_id: request.account_binding_id,
        vault_lineage_id: request.vault_lineage_id,
        root_generation: request.root_generation,
        predecessor: request.predecessor,
        root_wraps_digest_sha256: request.root_wraps_digest_sha256,
        store_schema_version: request.store_schema_version,
        export_format_version: request.export_format_version,
        manifest_digest_sha256: request.manifest_digest_sha256,
        frontier_digest_sha256: request.frontier_digest_sha256,
        ciphertext_length: 0,
        ciphertext_hash: String::new(),
        kdf_context: VAULT_BACKUP_IMAGE_KEY_CONTEXT.to_string(),
        aad_context: VAULT_BACKUP_AAD_CONTEXT.to_string(),
    };
    let padded = crate::padme_padding::padme_pad(&request.plaintext).map_err(map_padding_error)?;
    header.ciphertext_length = vault_backup_ciphertext_len(request.plaintext.len())
        .ok_or(VaultBackupEnvelopeError::LengthOverflow)? as u64;
    let aad = backup_aad(&header)?;
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: padded.as_slice(),
                aad: &aad,
            },
        )
        .map_err(map_encryption_error)?;
    if header.ciphertext_length != ciphertext.len() as u64 {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    header.ciphertext_hash = sha256_hex(&ciphertext);
    Ok(VaultBackupEnvelope {
        header,
        nonce: nonce.to_vec(),
        ciphertext,
    })
}

fn open_vault_backup_envelope_with_key(
    envelope: &VaultBackupEnvelope,
    mut key: Zeroizing<[u8; VAULT_BACKUP_ROOT_LEN]>,
) -> Result<Zeroizing<Vec<u8>>, VaultBackupEnvelopeError> {
    let cipher =
        Aes256Gcm::new_from_slice(key.as_ref()).map_err(map_cipher_initialization_error)?;
    key.zeroize();
    let aad = backup_aad(&envelope.header)?;
    let padded = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(&envelope.nonce),
                Payload {
                    msg: envelope.ciphertext.as_slice(),
                    aad: &aad,
                },
            )
            .map_err(map_authentication_error)?,
    );
    let plaintext = crate::padme_padding::padme_unpad(&padded).map_err(map_padding_error)?;
    Ok(Zeroizing::new(plaintext.to_vec()))
}

fn wrap_backup_root(
    root: &VaultBackupRootKey,
    authority: &[u8],
    context: &VaultBackupRootContext,
    kind: VaultBackupRootWrapKind,
) -> Result<VaultBackupRootWrap, VaultBackupEnvelopeError> {
    let mut key = derive_root_wrap_key(authority, context, kind)?;
    let cipher =
        Aes256Gcm::new_from_slice(key.as_ref()).map_err(map_cipher_initialization_error)?;
    key.zeroize();
    let mut nonce = [0_u8; VAULT_BACKUP_NONCE_LEN];
    OsRng.fill_bytes(&mut nonce);
    let aad = backup_root_wrap_aad(context, kind);
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: root.0.as_ref(),
                aad: &aad,
            },
        )
        .map_err(map_encryption_error)?;
    Ok(VaultBackupRootWrap {
        format_version: VAULT_BACKUP_ROOT_WRAP_VERSION,
        kind,
        nonce: nonce.to_vec(),
        ciphertext,
    })
}

fn unwrap_backup_root(
    authority: &[u8],
    wrap: &VaultBackupRootWrap,
    context: &VaultBackupRootContext,
    expected_kind: VaultBackupRootWrapKind,
) -> Result<VaultBackupRootKey, VaultBackupEnvelopeError> {
    validate_root_context(context)?;
    validate_root_wrap(wrap, expected_kind)?;
    let mut key = derive_root_wrap_key(authority, context, expected_kind)?;
    let cipher =
        Aes256Gcm::new_from_slice(key.as_ref()).map_err(map_cipher_initialization_error)?;
    key.zeroize();
    let aad = backup_root_wrap_aad(context, expected_kind);
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                Nonce::from_slice(&wrap.nonce),
                Payload {
                    msg: &wrap.ciphertext,
                    aad: &aad,
                },
            )
            .map_err(map_authentication_error)?,
    );
    if plaintext.len() != VAULT_BACKUP_ROOT_LEN {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    let mut bytes = Zeroizing::new([0_u8; VAULT_BACKUP_ROOT_LEN]);
    bytes.copy_from_slice(&plaintext);
    Ok(VaultBackupRootKey(bytes))
}

fn derive_root_wrap_key(
    authority: &[u8],
    context: &VaultBackupRootContext,
    kind: VaultBackupRootWrapKind,
) -> Result<Zeroizing<[u8; VAULT_BACKUP_ROOT_LEN]>, VaultBackupEnvelopeError> {
    validate_root_context(context)?;
    let salt = backup_root_wrap_aad(context, kind);
    let hkdf = Sha256Hkdf::new(Some(&salt), authority);
    let mut key = Zeroizing::new([0_u8; VAULT_BACKUP_ROOT_LEN]);
    hkdf.expand(kind.context().as_bytes(), key.as_mut())
        .map_err(map_key_derivation_error)?;
    Ok(key)
}

fn derive_generation_key(
    root: &VaultBackupRootKey,
    backup_id: &str,
    backup_generation: u64,
    domain_context: &str,
) -> Result<Zeroizing<[u8; VAULT_BACKUP_ROOT_LEN]>, VaultBackupEnvelopeError> {
    if backup_id.trim().is_empty()
        || backup_generation == 0
        || domain_context != VAULT_BACKUP_IMAGE_KEY_CONTEXT
    {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    let hkdf = Sha256Hkdf::new(Some(backup_id.as_bytes()), root.0.as_ref());
    let mut info = Vec::with_capacity(domain_context.len() + 8);
    info.extend_from_slice(domain_context.as_bytes());
    info.extend_from_slice(&backup_generation.to_be_bytes());
    let mut key = Zeroizing::new([0_u8; VAULT_BACKUP_ROOT_LEN]);
    hkdf.expand(&info, key.as_mut())
        .map_err(map_key_derivation_error)?;
    info.zeroize();
    Ok(key)
}

fn backup_root_wrap_aad(
    context: &VaultBackupRootContext,
    kind: VaultBackupRootWrapKind,
) -> Vec<u8> {
    let mut aad = Vec::with_capacity(
        VAULT_BACKUP_ROOT_WRAP_AAD_CONTEXT.len()
            + context.account_binding_id.len()
            + context.vault_lineage_id.len()
            + kind.context().len()
            + 16,
    );
    aad.extend_from_slice(VAULT_BACKUP_ROOT_WRAP_AAD_CONTEXT.as_bytes());
    aad.push(0);
    aad.extend_from_slice(context.account_binding_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(context.vault_lineage_id.as_bytes());
    aad.push(0);
    aad.extend_from_slice(&context.root_generation.to_be_bytes());
    aad.push(0);
    aad.extend_from_slice(kind.context().as_bytes());
    aad
}

fn validate_root_context(context: &VaultBackupRootContext) -> Result<(), VaultBackupEnvelopeError> {
    if context.account_binding_id.trim().is_empty()
        || context.vault_lineage_id.trim().is_empty()
        || context.root_generation == 0
    {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    Ok(())
}

fn validate_seal_request(
    request: &VaultBackupRootSealRequest,
) -> Result<(), VaultBackupEnvelopeError> {
    validate_successor_generation(request.backup_generation, &request.predecessor)?;
    if request.backup_id.trim().is_empty()
        || request.backup_generation == 0
        || request.created_at_unix_ms == 0
        || request.account_binding_id.trim().is_empty()
        || request.vault_lineage_id.trim().is_empty()
        || request.root_generation == 0
        || request.store_schema_version == 0
        || request.export_format_version == 0
        || Sha256Hex::parse(&request.root_wraps_digest_sha256).is_err()
        || Sha256Hex::parse(&request.manifest_digest_sha256).is_err()
        || Sha256Hex::parse(&request.frontier_digest_sha256).is_err()
        || request.plaintext.is_empty()
    {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    Ok(())
}

fn validate_header_with_kdf(
    header: &VaultBackupEnvelopeHeader,
    envelope: &VaultBackupEnvelope,
    expectation: &VaultBackupOpenExpectation,
    expected_kdf_context: &str,
) -> Result<(), VaultBackupEnvelopeError> {
    if header.facets_backup_envelope_version != VAULT_BACKUP_ENVELOPE_VERSION {
        return Err(VaultBackupEnvelopeError::UnsupportedVersion);
    }
    if header.kdf_context != expected_kdf_context
        || header.aad_context != VAULT_BACKUP_AAD_CONTEXT
        || envelope.nonce.len() != VAULT_BACKUP_NONCE_LEN
        || envelope.ciphertext.is_empty()
        || header.ciphertext_length != envelope.ciphertext.len() as u64
        || Sha256Hex::parse(&header.manifest_digest_sha256).is_err()
        || Sha256Hex::parse(&header.frontier_digest_sha256).is_err()
        || Sha256Hex::parse(&header.root_wraps_digest_sha256).is_err()
        || Sha256Hex::parse(&header.ciphertext_hash).is_err()
    {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    validate_successor_generation(header.backup_generation, &header.predecessor)?;
    let ciphertext_hash = sha256_hex(&envelope.ciphertext);
    if !constant_time_eq(&header.ciphertext_hash, &ciphertext_hash) {
        return Err(VaultBackupEnvelopeError::HashMismatch);
    }
    if header.account_binding_id != expectation.account_binding_id {
        return Err(VaultBackupEnvelopeError::AccountMismatch);
    }
    if header.vault_lineage_id != expectation.vault_lineage_id {
        return Err(VaultBackupEnvelopeError::VaultLineageMismatch);
    }
    if header.backup_generation < expectation.min_backup_generation {
        return Err(VaultBackupEnvelopeError::RollbackSuspect);
    }
    if header.root_generation != expectation.root_generation {
        return Err(VaultBackupEnvelopeError::RootGenerationMismatch);
    }
    if header.store_schema_version != expectation.store_schema_version {
        return Err(VaultBackupEnvelopeError::StoreSchemaMismatch);
    }
    if header.export_format_version != expectation.export_format_version {
        return Err(VaultBackupEnvelopeError::ExportFormatMismatch);
    }
    if !constant_time_eq(
        &header.manifest_digest_sha256,
        &expectation.manifest_digest_sha256,
    ) || !constant_time_eq(
        &header.frontier_digest_sha256,
        &expectation.frontier_digest_sha256,
    ) {
        return Err(VaultBackupEnvelopeError::HashMismatch);
    }
    Ok(())
}

fn canonical_root_wrap_set(
    wraps: &VaultBackupRootWrapSet,
) -> Result<Zeroizing<Vec<u8>>, VaultBackupEnvelopeError> {
    validate_root_wrap_set(wraps)?;
    let mut canonical = Zeroizing::new(Vec::new());
    append_length_prefixed(
        &mut canonical,
        VAULT_BACKUP_ROOT_WRAP_SET_DIGEST_CONTEXT.as_bytes(),
    );
    append_root_wrap(&mut canonical, &wraps.vault_root_wrap);
    Ok(canonical)
}

fn append_root_wrap(target: &mut Vec<u8>, wrap: &VaultBackupRootWrap) {
    target.extend_from_slice(&wrap.format_version.to_be_bytes());
    append_length_prefixed(target, wrap.kind.context().as_bytes());
    append_length_prefixed(target, &wrap.nonce);
    append_length_prefixed(target, &wrap.ciphertext);
}

fn validate_root_wrap_set(wraps: &VaultBackupRootWrapSet) -> Result<(), VaultBackupEnvelopeError> {
    validate_root_wrap(&wraps.vault_root_wrap, VaultBackupRootWrapKind::VaultRoot)
}

fn validate_root_wrap(
    wrap: &VaultBackupRootWrap,
    expected_kind: VaultBackupRootWrapKind,
) -> Result<(), VaultBackupEnvelopeError> {
    if wrap.format_version != VAULT_BACKUP_ROOT_WRAP_VERSION
        || wrap.kind != expected_kind
        || wrap.nonce.len() != VAULT_BACKUP_NONCE_LEN
        || wrap.ciphertext.len() != VAULT_BACKUP_ROOT_LEN + 16
    {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    Ok(())
}

fn validate_successor_generation(
    backup_generation: u64,
    predecessor: &VaultBackupPredecessor,
) -> Result<(), VaultBackupEnvelopeError> {
    predecessor.validate()?;
    if predecessor.backup_generation.checked_add(1) != Some(backup_generation) {
        return Err(VaultBackupEnvelopeError::InvalidShape);
    }
    Ok(())
}

fn backup_aad(header: &VaultBackupEnvelopeHeader) -> Result<Vec<u8>, VaultBackupEnvelopeError> {
    let mut aad_header = header.clone();
    aad_header.ciphertext_hash.clear();
    let mut aad = serde_json::to_vec(&aad_header).map_err(map_json_error)?;
    aad.extend_from_slice(VAULT_BACKUP_AAD_CONTEXT.as_bytes());
    Ok(aad)
}

pub fn vault_backup_recovery_link_nonce_sha256_hex(domain_separated_nonce: &[u8]) -> String {
    sha256_hex(domain_separated_nonce)
}

fn constant_time_eq(left: &str, right: &str) -> bool {
    left.as_bytes().ct_eq(right.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LocalRootSecret;

    fn root_request() -> VaultBackupRootSealRequest {
        VaultBackupRootSealRequest {
            backup_id: "backup-a".to_string(),
            backup_generation: 2,
            created_at_unix_ms: 10,
            account_binding_id: "account-a".to_string(),
            vault_lineage_id: "lineage-a".to_string(),
            root_generation: 1,
            predecessor: VaultBackupPredecessor {
                backup_id: Some("backup-a-prev".to_string()),
                backup_generation: 1,
                ciphertext_sha256: Some("c".repeat(64)),
            },
            root_wraps_digest_sha256: "d".repeat(64),
            store_schema_version: 33,
            export_format_version: 1,
            manifest_digest_sha256: "a".repeat(64),
            frontier_digest_sha256: "b".repeat(64),
            plaintext: Zeroizing::new(b"opaque vault export bytes".to_vec()),
        }
    }

    fn expectation() -> VaultBackupOpenExpectation {
        VaultBackupOpenExpectation {
            account_binding_id: "account-a".to_string(),
            vault_lineage_id: "lineage-a".to_string(),
            min_backup_generation: 2,
            root_generation: 1,
            store_schema_version: 33,
            export_format_version: 1,
            manifest_digest_sha256: "a".repeat(64),
            frontier_digest_sha256: "b".repeat(64),
        }
    }

    fn root_request_for_wraps(wraps: &VaultBackupRootWrapSet) -> VaultBackupRootSealRequest {
        let mut request = root_request();
        request.root_wraps_digest_sha256 = wraps.digest_sha256().unwrap();
        request
    }

    fn root_context() -> VaultBackupRootContext {
        VaultBackupRootContext {
            account_binding_id: "account-a".to_string(),
            vault_lineage_id: "lineage-a".to_string(),
            root_generation: 1,
        }
    }

    fn reseal_backup_plaintext(
        root: &VaultBackupRootKey,
        envelope: &VaultBackupEnvelope,
        plaintext: &[u8],
    ) -> VaultBackupEnvelope {
        let key = derive_generation_key(
            root,
            &envelope.header.backup_id,
            envelope.header.backup_generation,
            VAULT_BACKUP_IMAGE_KEY_CONTEXT,
        )
        .unwrap();
        let mut header = envelope.header.clone();
        header.ciphertext_length = (plaintext.len() + VAULT_BACKUP_AEAD_TAG_LEN) as u64;
        let ciphertext = Aes256Gcm::new_from_slice(key.as_ref())
            .unwrap()
            .encrypt(
                Nonce::from_slice(&envelope.nonce),
                Payload {
                    msg: plaintext,
                    aad: &backup_aad(&header).unwrap(),
                },
            )
            .unwrap();
        header.ciphertext_hash = sha256_hex(&ciphertext);
        VaultBackupEnvelope {
            header,
            nonce: envelope.nonce.clone(),
            ciphertext,
        }
    }

    #[test]
    fn backup_records_of_nearby_sizes_seal_to_one_padded_ciphertext_length() {
        let local_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let (backup_root, wraps) = create_vault_backup_root(&local_root, &root_context()).unwrap();
        let sealed_len = |plaintext_len: usize| {
            let mut request = root_request_for_wraps(&wraps);
            request.plaintext = Zeroizing::new(vec![3_u8; plaintext_len]);
            let envelope = seal_vault_backup_envelope_with_root(&backup_root, request).unwrap();
            assert_eq!(
                open_vault_backup_envelope_with_root(&backup_root, &envelope, &expectation())
                    .unwrap()
                    .as_slice(),
                vec![3_u8; plaintext_len].as_slice(),
            );
            assert_eq!(
                envelope.header.ciphertext_length,
                envelope.ciphertext.len() as u64
            );
            envelope.ciphertext.len()
        };
        for plaintext_len in [1, 25, 200, 255] {
            assert_eq!(
                sealed_len(plaintext_len),
                256 + 16,
                "{plaintext_len}-byte record"
            );
        }
        assert_eq!(sealed_len(5_000), 5_120 + 16);
        assert_eq!(sealed_len(5_100), 5_120 + 16);
        assert_eq!(
            vault_backup_ciphertext_len(8 * 1024 * 1024),
            Some(8_650_752 + 16)
        );
        assert_eq!(vault_backup_ciphertext_len(usize::MAX), None);
    }

    #[test]
    fn authentic_backup_with_malformed_padding_is_refused_after_authentication() {
        let local_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let (backup_root, wraps) = create_vault_backup_root(&local_root, &root_context()).unwrap();
        let envelope =
            seal_vault_backup_envelope_with_root(&backup_root, root_request_for_wraps(&wraps))
                .unwrap();
        let expected = root_request().plaintext;
        let padded = crate::padme_padding::padme_pad(&expected).unwrap();
        assert_eq!(
            open_vault_backup_envelope_with_root(
                &backup_root,
                &reseal_backup_plaintext(&backup_root, &envelope, &padded),
                &expectation(),
            )
            .unwrap()
            .as_slice(),
            expected.as_slice(),
            "a correctly padded re-seal must open, so each refusal below is the padding",
        );
        let mut stray = padded.to_vec();
        *stray.last_mut().unwrap() = 1;
        let mut extended = padded.to_vec();
        extended.extend_from_slice(&[0; 16]);
        for (case, plaintext) in [
            ("unpadded", expected.to_vec()),
            ("stray non-zero padding byte", stray),
            ("truncated padding", padded[..padded.len() - 8].to_vec()),
            ("extended padding", extended),
        ] {
            assert_eq!(
                open_vault_backup_envelope_with_root(
                    &backup_root,
                    &reseal_backup_plaintext(&backup_root, &envelope, &plaintext),
                    &expectation(),
                ),
                Err(VaultBackupEnvelopeError::MalformedPadding),
                "{case} must be refused",
            );
        }
        let mut previous_version = envelope.clone();
        previous_version.header.facets_backup_envelope_version = 3;
        assert_eq!(
            open_vault_backup_envelope_with_root(&backup_root, &previous_version, &expectation()),
            Err(VaultBackupEnvelopeError::UnsupportedVersion),
        );
    }

    #[test]
    fn vault_derived_backup_root_round_trips_through_the_vault_root_wrap() {
        let local_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let (backup_root, wraps) = create_vault_backup_root(&local_root, &root_context()).unwrap();
        assert_eq!(
            wraps.vault_root_wrap.kind,
            VaultBackupRootWrapKind::VaultRoot
        );

        let envelope =
            seal_vault_backup_envelope_with_root(&backup_root, root_request_for_wraps(&wraps))
                .unwrap();
        let vault_opened = open_vault_backup_root_with_vault_root(
            &local_root,
            &wraps.vault_root_wrap,
            &root_context(),
        )
        .unwrap();
        let expected = root_request().plaintext;
        assert_eq!(
            open_vault_backup_envelope_with_root(&vault_opened, &envelope, &expectation())
                .unwrap()
                .as_slice(),
            expected.as_slice()
        );
    }

    #[test]
    fn backup_root_is_the_device_independent_vault_root_derivation() {
        let first_device_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let second_device_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let other_account_root = LocalRootSecret::from_bytes(vec![5_u8; 32]).unwrap();
        let expected =
            first_device_root.derive(super::super::LocalRootDerivation::BackupEncryptionKey);

        let (first, _) = create_vault_backup_root(&first_device_root, &root_context()).unwrap();
        let (second, _) = create_vault_backup_root(&second_device_root, &root_context()).unwrap();
        let (other, _) = create_vault_backup_root(&other_account_root, &root_context()).unwrap();

        assert_eq!(first.0.as_ref(), expected.as_ref());
        assert_eq!(second.0.as_ref(), expected.as_ref());
        assert_ne!(other.0.as_ref(), expected.as_ref());
    }

    #[test]
    fn signed_backup_provenance_rejects_every_mutated_authority_input() {
        let local_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let signer = crate::generate_openmls_device_signing_key_pair().unwrap();
        let certificate = crate::issue_device_identity_certificate(
            &local_root,
            crate::DeviceIdentityCertificateIssueRequest {
                account_id: "account-a".to_string(),
                device_id: "device-a".to_string(),
                device_binding_id: "binding-a".to_string(),
                device_identity_public_key: signer.public_key().to_vec(),
                authority_generation: 1,
                algorithm_suite: crate::FACETS_MLS_CERTIFICATE_ALGORITHM_SUITE_ED25519_V1,
                reserved_attestation: Vec::new(),
            },
        )
        .unwrap();
        let (backup_root, wraps) = create_vault_backup_root(&local_root, &root_context()).unwrap();
        let envelope =
            seal_vault_backup_envelope_with_root(&backup_root, root_request_for_wraps(&wraps))
                .unwrap();
        let valid = sign_vault_backup_artifact(envelope, 1, certificate, &signer).unwrap();
        let account_key = crate::account_binding_public_key_bytes(&local_root);

        verify_vault_backup_artifact(&valid, &account_key).unwrap();

        let mut bad_ciphertext = valid.clone();
        *bad_ciphertext
            .envelope
            .ciphertext
            .first_mut()
            .expect("ciphertext must contain an authenticated byte") ^= 1;
        let mut bad_signature = valid.clone();
        *bad_signature
            .device_signature
            .first_mut()
            .expect("signature must contain an authenticated byte") ^= 1;
        let unrelated_signer = crate::generate_openmls_device_signing_key_pair().unwrap();
        let wrong_signer = sign_vault_backup_artifact(
            valid.envelope.clone(),
            1,
            valid.device_identity_certificate.clone(),
            &unrelated_signer,
        )
        .unwrap();
        let mut wrong_account = valid.clone();
        wrong_account.envelope.header.account_binding_id = "account-b".to_string();
        let wrong_account = sign_vault_backup_artifact(
            wrong_account.envelope,
            1,
            wrong_account.device_identity_certificate,
            &signer,
        )
        .unwrap();

        for (invalid, expected) in [
            (
                bad_ciphertext,
                VaultBackupEnvelopeError::ProvenanceSignature(
                    crate::EnvelopeCryptoError::MlsSignatureMismatch(
                        crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningVerify.rejection(
                            crate::mls::openmls_diagnostic_codes::OpenMlsCryptoFailure::InvalidSignature,
                        ),
                    ),
                ),
            ),
            (
                bad_signature,
                VaultBackupEnvelopeError::ProvenanceSignature(
                    crate::EnvelopeCryptoError::MlsSignatureMismatch(
                        crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningVerify.rejection(
                            crate::mls::openmls_diagnostic_codes::OpenMlsCryptoFailure::InvalidSignature,
                        ),
                    ),
                ),
            ),
            (
                wrong_signer,
                VaultBackupEnvelopeError::ProvenanceSignature(
                    crate::EnvelopeCryptoError::MlsSignatureMismatch(
                        crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningVerify.rejection(
                            crate::mls::openmls_diagnostic_codes::OpenMlsCryptoFailure::InvalidSignature,
                        ),
                    ),
                ),
            ),
            (
                wrong_account,
                VaultBackupEnvelopeError::ProvenanceBindingMismatch,
            ),
        ] {
            assert_eq!(
                verify_vault_backup_artifact(&invalid, &account_key),
                Err(expected)
            );
        }
        let mut wrong_generation = valid.clone();
        wrong_generation.device_authority_generation = 2;
        assert_eq!(
            verify_vault_backup_artifact(&wrong_generation, &account_key),
            Err(VaultBackupEnvelopeError::ProvenanceCertificate(
                crate::FacetsMlsCertificateError::AuthorityGenerationRejected,
            ))
        );
    }

    #[test]
    fn backup_root_and_generation_keys_fail_closed_on_wrong_authority_or_context() {
        let local_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let (backup_root, wraps) = create_vault_backup_root(&local_root, &root_context()).unwrap();

        let mut wrong_context = root_context();
        wrong_context.vault_lineage_id = "lineage-b".to_string();
        assert_eq!(
            open_vault_backup_root_with_vault_root(
                &local_root,
                &wraps.vault_root_wrap,
                &wrong_context,
            )
            .unwrap_err(),
            VaultBackupEnvelopeError::AuthenticationFailed
        );

        let envelope =
            seal_vault_backup_envelope_with_root(&backup_root, root_request_for_wraps(&wraps))
                .unwrap();
        let mut wrong_generation = envelope.clone();
        wrong_generation.header.backup_generation += 1;
        assert_eq!(
            open_vault_backup_envelope_with_root(&backup_root, &wrong_generation, &expectation(),)
                .unwrap_err(),
            VaultBackupEnvelopeError::InvalidShape
        );
    }

    #[test]
    fn generation_keys_are_distinct_per_generation() {
        let local_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let (backup_root, _wraps) = create_vault_backup_root(&local_root, &root_context()).unwrap();
        let image_key_generation_2 =
            derive_generation_key(&backup_root, "backup-a", 2, VAULT_BACKUP_IMAGE_KEY_CONTEXT)
                .unwrap();
        let image_key_generation_3 =
            derive_generation_key(&backup_root, "backup-a", 3, VAULT_BACKUP_IMAGE_KEY_CONTEXT)
                .unwrap();
        assert_ne!(&*image_key_generation_2, &*image_key_generation_3);
    }

    #[test]
    fn backup_metadata_and_wrap_mutations_fail_closed_through_existing_opens() {
        let local_root = LocalRootSecret::from_bytes(vec![4_u8; 32]).unwrap();
        let (backup_root, wraps) = create_vault_backup_root(&local_root, &root_context()).unwrap();
        let envelope =
            seal_vault_backup_envelope_with_root(&backup_root, root_request_for_wraps(&wraps))
                .unwrap();
        let expectation = expectation();

        let mut predecessor_tampered = envelope.clone();
        predecessor_tampered.header.predecessor.backup_id = Some("other-backup".to_string());
        assert_eq!(
            open_vault_backup_envelope_with_root(&backup_root, &predecessor_tampered, &expectation)
                .unwrap_err(),
            VaultBackupEnvelopeError::AuthenticationFailed
        );

        let mut wrap_digest_tampered = envelope.clone();
        wrap_digest_tampered.header.root_wraps_digest_sha256 = "e".repeat(64);
        assert_eq!(
            open_vault_backup_envelope_with_root(&backup_root, &wrap_digest_tampered, &expectation)
                .unwrap_err(),
            VaultBackupEnvelopeError::AuthenticationFailed
        );

        let mut ciphertext_tampered = envelope.clone();
        *ciphertext_tampered
            .ciphertext
            .first_mut()
            .expect("ciphertext must contain an authenticated byte") ^= 1;
        assert_eq!(
            open_vault_backup_envelope_with_root(&backup_root, &ciphertext_tampered, &expectation)
                .unwrap_err(),
            VaultBackupEnvelopeError::HashMismatch
        );

        let mut vault_wrap_tampered = wraps.clone();
        *vault_wrap_tampered
            .vault_root_wrap
            .ciphertext
            .first_mut()
            .expect("vault root wrap must contain an authenticated byte") ^= 1;
        assert_ne!(
            vault_wrap_tampered.digest_sha256().unwrap(),
            wraps.digest_sha256().unwrap()
        );
        assert_eq!(
            open_vault_backup_root_with_vault_root(
                &local_root,
                &vault_wrap_tampered.vault_root_wrap,
                &root_context(),
            )
            .unwrap_err(),
            VaultBackupEnvelopeError::AuthenticationFailed
        );
    }
}
