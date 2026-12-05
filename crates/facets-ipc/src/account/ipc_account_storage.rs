use facets_runtime::FacetsRuntime;
use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryAccountStorageRequestDto {}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AccountStorageDto {
    pub available: bool,
    pub used_bytes: u64,
    pub limit_bytes: u64,
}

pub fn ipc_query_account_storage(
    runtime: &FacetsRuntime,
    _request: QueryAccountStorageRequestDto,
) -> AccountStorageDto {
    let Ok(Some(storage)) = runtime.account().account_storage() else {
        return AccountStorageDto {
            available: false,
            used_bytes: 0,
            limit_bytes: 0,
        };
    };
    AccountStorageDto {
        available: true,
        used_bytes: storage.used_bytes,
        limit_bytes: storage.limit_bytes,
    }
}
