use serde::{Deserialize, Serialize};

pub const ACCOUNT_RECOVERY_WRAP_MAX_BYTES: usize = 4096;
pub const ACCOUNT_RECOVERY_METADATA_MAX_BYTES: usize = 4096;
pub const ACCOUNT_RECOVERY_NOTICE_PAGE_LIMIT: usize = 100;

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecoveryWrapUploadRequest {
    pub client_mutation_id: String,
    pub vault_id: String,
    pub wrap_id: String,
    pub root_generation: u64,
    pub wrapped_root_base64: String,
    pub recovery_root_binding_mac_base64: String,
    pub public_metadata_json: String,
}

impl std::fmt::Debug for AccountRecoveryWrapUploadRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountRecoveryWrapUploadRequest")
            .field("client_mutation_id", &self.client_mutation_id)
            .field("vault_id", &self.vault_id)
            .field("wrap_id", &self.wrap_id)
            .field("root_generation", &self.root_generation)
            .field("wrapped_root_base64", &"redacted")
            .field("recovery_root_binding_mac_base64", &"redacted")
            .field("public_metadata_json", &"redacted")
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecoveryWrapResponse {
    pub facets_account_id: String,
    pub vault_id: String,
    pub wrap_id: String,
    pub root_generation: u64,
    pub wrapped_root_base64: String,
    pub recovery_root_binding_mac_base64: String,
    pub public_metadata_json: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_identity_assertion_base64: Option<String>,
}

impl std::fmt::Debug for AccountRecoveryWrapResponse {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountRecoveryWrapResponse")
            .field("facets_account_id", &self.facets_account_id)
            .field("vault_id", &self.vault_id)
            .field("wrap_id", &self.wrap_id)
            .field("root_generation", &self.root_generation)
            .field("wrapped_root_base64", &"redacted")
            .field("recovery_root_binding_mac_base64", &"redacted")
            .field("public_metadata_json", &"redacted")
            .field(
                "published_identity_assertion_base64",
                &self
                    .published_identity_assertion_base64
                    .as_ref()
                    .map(String::len),
            )
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecoveryConfirmationRequest {
    pub client_mutation_id: String,
    pub account_public_key_base64: String,
    pub binding_payload_base64: String,
    pub binding_signature_base64: String,
}

impl std::fmt::Debug for AccountRecoveryConfirmationRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountRecoveryConfirmationRequest")
            .field("client_mutation_id", &self.client_mutation_id)
            .field("account_public_key_base64", &"redacted")
            .field("binding_payload_base64", &"redacted")
            .field("binding_signature_base64", &"redacted")
            .finish()
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecoveryNotice {
    pub notice_id: String,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecoveryConfirmationResponse {
    pub notice: AccountRecoveryNotice,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountRecoveryNoticePage {
    pub notices: Vec<AccountRecoveryNotice>,
    pub next_before_notice_id: Option<String>,
}
