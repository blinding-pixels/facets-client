use super::{error_from_runtime_store, Deserialize, FacetsRuntime, OpaqueStoreErrorDto, Serialize};
use facets_sync::relay::transport::object_broker::SpaceStoragePool;

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceStorageRequestDto {
    pub space_id: facets_sync::SpaceId,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceStoragePoolDto {
    Space,
    Account,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SpaceStorageSummaryDto {
    pub space_id: facets_sync::SpaceId,
    pub pool: SpaceStoragePoolDto,
    pub files_bytes: u64,
    pub used_bytes: Option<u64>,
    pub limit_bytes: Option<u64>,
    pub observed_at_unix_ms: u64,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SpaceStorageUnavailableReasonDto {
    NotSeenYet,
}

#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QuerySpaceStorageResponseDto {
    pub summary: Option<SpaceStorageSummaryDto>,
    pub unavailable_reason: Option<SpaceStorageUnavailableReasonDto>,
}

pub fn query_space_storage(
    runtime: &FacetsRuntime,
    request: QuerySpaceStorageRequestDto,
) -> Result<QuerySpaceStorageResponseDto, OpaqueStoreErrorDto> {
    let stored = runtime
        .spaces_read_model()
        .load_space_storage(&request.space_id)
        .map_err(|error| error_from_runtime_store(runtime, error))?;
    Ok(match stored {
        Some(stored) => QuerySpaceStorageResponseDto {
            summary: Some(SpaceStorageSummaryDto {
                space_id: request.space_id,
                pool: match stored.usage.pool {
                    SpaceStoragePool::Space => SpaceStoragePoolDto::Space,
                    SpaceStoragePool::Account => SpaceStoragePoolDto::Account,
                },
                files_bytes: stored.usage.files_bytes,
                used_bytes: stored.usage.ledger.map(|ledger| ledger.used_bytes),
                limit_bytes: stored.usage.ledger.map(|ledger| ledger.limit_bytes),
                observed_at_unix_ms: stored.observed_at_unix_ms,
            }),
            unavailable_reason: None,
        },
        None => QuerySpaceStorageResponseDto {
            summary: None,
            unavailable_reason: Some(SpaceStorageUnavailableReasonDto::NotSeenYet),
        },
    })
}
