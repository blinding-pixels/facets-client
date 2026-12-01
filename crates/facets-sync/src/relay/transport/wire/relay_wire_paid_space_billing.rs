use serde::{Deserialize, Serialize};

pub const FREE_ACCOUNT_STORAGE_POOL_BYTES: i64 = 2 * 1024 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PaidSpaceBillingStatusResponse {
    pub space_id: crate::SpaceId,
    pub seat_limit: Option<i64>,
    pub active_member_count: i64,
    pub storage_limit_bytes: Option<i64>,
    pub committed_bytes: i64,
    pub reserved_bytes: i64,
    pub freeze_reason: Option<crate::RelayFreezeReason>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountBillingStatusResponse {
    pub devices_allowed: i64,
    pub storage_limit_bytes: i64,
}
