use serde::{Deserialize, Serialize};

pub const DEVICE_LINK_SEALED_MESSAGE_MIN_BYTES: usize = 48;
pub const DEVICE_LINK_SEALED_MESSAGE_MAX_BYTES: usize = 512 * 1024;
pub const DEVICE_LINK_MESSAGE_TTL_SECONDS: i64 = 600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLinkSlot {
    Payload,
    Reply,
}

impl DeviceLinkSlot {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Payload => "payload",
            Self::Reply => "reply",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        [Self::Payload, Self::Reply]
            .into_iter()
            .find(|slot| slot.as_str() == slug)
    }

    pub fn route(self) -> String {
        format!("/v1/device-link/{}", self.as_str())
    }

    pub fn written_by_the_new_device(self) -> bool {
        self == Self::Reply
    }
}

fn base64url_of_length(text: &str, length: usize) -> bool {
    text.len() == length
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

pub fn valid_device_link_mailbox_address(address: &str) -> bool {
    base64url_of_length(address, 22)
}

pub fn valid_device_link_grant_sha256(digest: &str) -> bool {
    base64url_of_length(digest, 43)
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceLinkMessage {
    pub mailbox_address: String,
    pub sealed_message_base64: String,
}

impl std::fmt::Debug for DeviceLinkMessage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeviceLinkMessage")
            .field("sealed_message_bytes", &self.sealed_message_base64.len())
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceLinkTakeRequest {
    pub mailbox_address: String,
}

impl std::fmt::Debug for DeviceLinkTakeRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("DeviceLinkTakeRequest").finish()
    }
}

pub const DEVICE_LINK_GRANT_ROUTE: &str = "/v1/control/account/devices/link-grant";
pub const DEVICE_LINK_REDEEM_ROUTE: &str = "/v1/link/device-grant";
pub const DEVICE_LINK_GRANT_TTL_SECONDS: i64 = 300;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceLinkGrantRequest {
    pub grant_sha256: String,
}

impl std::fmt::Debug for DeviceLinkGrantRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("DeviceLinkGrantRequest").finish()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceLinkRedeemRequest {
    pub grant: String,
    pub proof: crate::relay::transport::link::CloudSessionRefreshRequest,
}

impl std::fmt::Debug for DeviceLinkRedeemRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeviceLinkRedeemRequest")
            .field("device_id", &self.proof.device_id)
            .finish_non_exhaustive()
    }
}

pub const ACCOUNT_DEVICE_SIGN_OUT_ROUTE: &str = "/v1/control/account/devices/sign-out";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountDeviceSignOutRequest {
    pub device_id: String,
}
