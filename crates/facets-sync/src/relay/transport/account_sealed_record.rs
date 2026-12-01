use serde::{Deserialize, Serialize};

pub use facets_crypto::AccountSealedRecordKind;

pub const ACCOUNT_SEALED_RECORD_MAX_SEALED_BYTES: usize = 1 + 12 + 1024 * 1024 + 4096 + 16;

pub const ACCOUNT_SEALED_RECORD_ROUTE_PREFIX: &str = "/v1/account/records/";

pub fn account_sealed_record_route(kind: AccountSealedRecordKind) -> String {
    format!("{ACCOUNT_SEALED_RECORD_ROUTE_PREFIX}{}", kind.slug())
}

pub const PROFILE_ROUTE_PREFIX: &str = "/v1/profiles/";

pub fn profile_route(locator: &str) -> String {
    format!("{PROFILE_ROUTE_PREFIX}{locator}")
}

pub fn profile_locator_is_valid(locator: &str) -> bool {
    facets_crypto::base64url_digest_is_valid(locator)
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountSealedRecord {
    pub revision: u64,
    pub sealed_record_base64: String,
}

impl std::fmt::Debug for AccountSealedRecord {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AccountSealedRecord")
            .field("revision", &self.revision)
            .field("sealed_record_bytes", &self.sealed_record_base64.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StoreAccountSealedRecordRequest {
    pub client_mutation_id: String,
    pub expected_revision: u64,
    pub revision: u64,
    pub sealed_record_base64: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locator: Option<String>,
}

impl std::fmt::Debug for StoreAccountSealedRecordRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoreAccountSealedRecordRequest")
            .field("client_mutation_id", &self.client_mutation_id)
            .field("expected_revision", &self.expected_revision)
            .field("revision", &self.revision)
            .finish()
    }
}
