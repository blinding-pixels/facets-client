use crate::validation::required_text_is_invalid;
use zeroize::Zeroizing;

use crate::StoreError;

#[derive(PartialEq, Eq)]
pub struct NewOpenMlsKeyPackageState {
    pub account_subject: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub mls_leaf_signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
    pub provider_state_bytes: Zeroizing<Vec<u8>>,
}

#[derive(PartialEq, Eq)]
pub struct StoredOpenMlsKeyPackageState {
    pub key_package_sha256: String,
    pub account_subject: String,
    pub device_id: String,
    pub device_binding_id: String,
    pub mls_leaf_signing_public_key: Vec<u8>,
    pub key_package_bytes: Vec<u8>,
    pub provider_state_bytes: Zeroizing<Vec<u8>>,
    pub created_at_unix_ms: u64,
    pub used_at_unix_ms: Option<u64>,
    pub published_at_unix_ms: Option<u64>,
    pub relay_consumed_at_unix_ms: Option<u64>,
}

impl StoredOpenMlsKeyPackageState {
    pub fn last_resort(&self) -> bool {
        facets_crypto::openmls_key_package_terms(&self.key_package_bytes)
            .is_ok_and(|terms| terms.last_resort)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewSyncMlsArtifactUpload {
    pub upload_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub epoch: u64,
    pub commit_bytes: Vec<u8>,
    pub welcome_target_device_id: Option<String>,
    pub welcome_bytes: Option<Vec<u8>>,
    pub removal_manifest_bytes: Option<Vec<u8>>,
}

impl std::fmt::Debug for NewOpenMlsKeyPackageState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewOpenMlsKeyPackageState")
            .field("account_subject", &redact_text(&self.account_subject))
            .field("device_id", &redact_text(&self.device_id))
            .field("device_binding_id", &redact_text(&self.device_binding_id))
            .field(
                "mls_leaf_signing_public_key",
                &redact_bytes(&self.mls_leaf_signing_public_key),
            )
            .field("key_package_bytes", &redact_bytes(&self.key_package_bytes))
            .field(
                "provider_state_bytes",
                &redact_bytes(&self.provider_state_bytes),
            )
            .finish()
    }
}

impl std::fmt::Debug for StoredOpenMlsKeyPackageState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredOpenMlsKeyPackageState")
            .field("key_package_sha256", &self.key_package_sha256)
            .field("account_subject", &redact_text(&self.account_subject))
            .field("device_id", &redact_text(&self.device_id))
            .field("device_binding_id", &redact_text(&self.device_binding_id))
            .field(
                "mls_leaf_signing_public_key",
                &redact_bytes(&self.mls_leaf_signing_public_key),
            )
            .field("key_package_bytes", &redact_bytes(&self.key_package_bytes))
            .field(
                "provider_state_bytes",
                &redact_bytes(&self.provider_state_bytes),
            )
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("used_at_unix_ms", &self.used_at_unix_ms)
            .field("published_at_unix_ms", &self.published_at_unix_ms)
            .field("relay_consumed_at_unix_ms", &self.relay_consumed_at_unix_ms)
            .finish()
    }
}

impl std::fmt::Debug for NewSyncMlsArtifactUpload {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewSyncMlsArtifactUpload")
            .field("upload_id", &self.upload_id)
            .field("space_id", &self.space_id)
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("epoch", &self.epoch)
            .field("commit_bytes", &redact_bytes(&self.commit_bytes))
            .field(
                "welcome_target_device_id",
                &self.welcome_target_device_id.as_deref().map(redact_text),
            )
            .field(
                "welcome_bytes",
                &self.welcome_bytes.as_ref().map(|bytes| redact_bytes(bytes)),
            )
            .field(
                "removal_manifest_bytes",
                &self
                    .removal_manifest_bytes
                    .as_ref()
                    .map(|bytes| redact_bytes(bytes)),
            )
            .finish()
    }
}

pub(crate) fn validate_new_openmls_key_package_state(
    state: &NewOpenMlsKeyPackageState,
) -> Result<(), StoreError> {
    validate_required(&state.account_subject)?;
    validate_required(&state.device_id)?;
    validate_required(&state.device_binding_id)?;
    validate_bytes(&state.mls_leaf_signing_public_key)?;
    validate_bytes(&state.key_package_bytes)?;
    validate_bytes(&state.provider_state_bytes)
}

pub(crate) fn validate_new_sync_mls_artifact_upload(
    upload: &NewSyncMlsArtifactUpload,
) -> Result<(), StoreError> {
    validate_required(&upload.upload_id)?;
    validate_required(&upload.space_id)?;
    validate_required(&upload.scope_id)?;
    validate_required(&upload.stream_id)?;
    if upload.epoch == 0 {
        return Err(StoreError::InvalidKeyingState);
    }
    validate_bytes(&upload.commit_bytes)?;
    if let Some(manifest) = upload.removal_manifest_bytes.as_ref() {
        validate_bytes(manifest)?;
    }
    match (
        upload.welcome_target_device_id.as_deref(),
        upload.welcome_bytes.as_ref(),
    ) {
        (None, None) => Ok(()),
        (Some(device_id), Some(welcome)) => {
            validate_required(device_id)?;
            validate_bytes(welcome)
        }
        _ => Err(StoreError::InvalidKeyingState),
    }
}

fn validate_required(value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value) {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(())
}

fn validate_bytes(value: &[u8]) -> Result<(), StoreError> {
    if value.is_empty() {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(())
}

fn redact_text(value: &str) -> String {
    format!("<redacted:{}>", value.len())
}

fn redact_bytes(value: &[u8]) -> String {
    format!("<redacted:{}>", value.len())
}
