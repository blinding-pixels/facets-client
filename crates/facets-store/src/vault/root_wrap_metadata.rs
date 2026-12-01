use crate::validation::required_text_is_invalid;
use crate::StoreError;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RootWrapPublicMetadata {
    pub vault_id: String,
    pub account_subject: String,
    pub device_binding_id: String,
    pub lineage_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform_unlock_key_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ephemeral_public_key_base64: Option<String>,
}

impl std::fmt::Debug for RootWrapPublicMetadata {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RootWrapPublicMetadata")
            .field("vault_id", &self.vault_id)
            .field("account_subject", &"redacted")
            .field("device_binding_id", &"redacted")
            .field("lineage_id", &"redacted")
            .finish()
    }
}

impl RootWrapPublicMetadata {
    fn has_invalid_platform_unlock_fields(&self) -> bool {
        self.platform_unlock_key_id.is_some() != self.ephemeral_public_key_base64.is_some()
            || [
                self.platform_unlock_key_id.as_deref(),
                self.ephemeral_public_key_base64.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(required_text_is_invalid)
    }

    pub fn from_json(json: &str) -> Result<Self, StoreError> {
        let metadata = serde_json::from_str::<Self>(json).map_err(|error| {
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::RootWrapMetadataDecode(error.classify()),
            }
        })?;
        if required_text_is_invalid(&metadata.vault_id)
            || required_text_is_invalid(&metadata.account_subject)
            || required_text_is_invalid(&metadata.device_binding_id)
            || required_text_is_invalid(&metadata.lineage_id)
            || metadata.has_invalid_platform_unlock_fields()
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        Ok(metadata)
    }

    pub fn to_json(&self) -> Result<String, StoreError> {
        if required_text_is_invalid(&self.vault_id)
            || required_text_is_invalid(&self.account_subject)
            || required_text_is_invalid(&self.device_binding_id)
            || required_text_is_invalid(&self.lineage_id)
            || self.has_invalid_platform_unlock_fields()
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        serde_json::to_string(self).map_err(|error| StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::RootWrapMetadataEncode(error.classify()),
        })
    }
}
