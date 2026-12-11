use facets_crypto::{FileRevisionRendition, ShareLinkMode};
use serde::{Deserialize, Serialize};

use super::object_broker::FileEncryptionFrameDownloadResponse;

pub const FILE_SHARE_CREATE_ROUTE: &str = "/v1/files/shares";
pub const FILE_SHARE_LIST_ROUTE: &str = "/v1/files/shares/list";
pub const FILE_SHARE_REVOKE_ROUTE: &str = "/v1/files/shares/revoke";
pub const FILE_SHARE_REVOKE_FILE_ROUTE: &str = "/v1/files/shares/revoke-file";
pub const SHARE_OPEN_ROUTE: &str = "/v1/shares/{share_id}/open";
pub const SHARE_GRANT_ROUTE: &str = "/v1/shares/{share_id}/grant";
pub const SHARE_REPORT_ROUTE: &str = "/v1/shares/{share_id}/report";
pub const FILE_SHARE_MAX_EXPIRY_DAYS: u32 = 30;
pub const SHARE_REQUEST_MAX_BYTES: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreateFileShareRequest {
    pub client_mutation_id: String,
    pub share_id: String,
    pub scope_id: crate::ScopeId,
    pub file_id: String,
    pub file_revision_id: String,
    pub preview: Option<FileSharePreview>,
    pub mode: ShareLinkMode,
    pub has_password: bool,
    pub expires_in_days: u32,
    pub auth_verifier: String,
    pub sealed_payload: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileSharePreview {
    pub file_id: String,
    pub file_revision_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatedFileShare {
    pub share_id: String,
    pub expires_at_epoch_seconds: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListFileSharesRequest {
    pub scope_id: crate::ScopeId,
    pub file_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileShareSummary {
    pub share_id: String,
    pub mode: ShareLinkMode,
    pub has_password: bool,
    pub expires_at_epoch_seconds: i64,
    pub made_by_caller: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileShareList {
    pub shares: Vec<FileShareSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevokeFileShareRequest {
    pub client_mutation_id: String,
    pub scope_id: crate::ScopeId,
    pub share_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevokeFileSharesRequest {
    pub client_mutation_id: String,
    pub scope_id: crate::ScopeId,
    pub file_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareOpenRequest {
    pub auth: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShareGrantRequest {
    pub auth: String,
    pub rendition: FileRevisionRendition,
    pub frame_index: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareRefusal {
    NotFound,
    Expired,
    Revoked,
    FileDeleted,
    RemovedByFacets,
    TurnedOff,
    Paused,
    WrongAuth,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case", deny_unknown_fields)]
pub enum ShareOpenAnswer {
    Opened {
        mode: ShareLinkMode,
        expires_at_epoch_seconds: i64,
        sealed_payload: String,
    },
    Refused {
        refusal: ShareRefusal,
        paused_until_epoch_seconds: Option<i64>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ShareGrantAnswer {
    Granted {
        grant: FileEncryptionFrameDownloadResponse,
    },
    Refused {
        refusal: ShareRefusal,
        paused_until_epoch_seconds: Option<i64>,
    },
}
