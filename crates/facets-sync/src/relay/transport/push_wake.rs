use serde::{Deserialize, Serialize};

pub const PUSH_REGISTRATION_ROUTE: &str = "/v1/push/registration";
pub const PUSH_REGISTRATION_REMOVE_ROUTE: &str = "/v1/push/registration/remove";
pub const PUSH_SECRET_RETIRE_ROUTE: &str = "/v1/push/registration/retire";
pub const PUSH_WAKE_ROUTE: &str = "/v1/push/wake";
pub const PUSH_WAKE_MAX_ADDRESSES: usize = 256;
pub const PUSH_WAKE_REQUEST_MAX_BYTES: usize = 32 * 1024;

pub use facets_crypto::push_wake_address_is_valid;

pub fn apns_token_is_valid(token: &str) -> bool {
    (64..=200).contains(&token.len())
        && token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApnsEnvironment {
    Production,
    Development,
}

impl ApnsEnvironment {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Production => "production",
            Self::Development => "development",
        }
    }

    pub fn from_label(label: &str) -> Option<Self> {
        match label {
            "production" => Some(Self::Production),
            "development" => Some(Self::Development),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PushWakeKind {
    Silent,
    Alert,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushRegistrationRequest {
    pub wake_secret: String,
    pub apns_token: String,
    pub environment: ApnsEnvironment,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushRegistrationRemoveRequest {
    pub wake_secret: String,
    pub apns_token: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushSecretRetireRequest {
    pub wake_secret: String,
}

impl std::fmt::Debug for PushSecretRetireRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PushSecretRetireRequest")
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for PushRegistrationRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PushRegistrationRequest")
            .field("environment", &self.environment)
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for PushRegistrationRemoveRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PushRegistrationRemoveRequest")
            .finish_non_exhaustive()
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushWake {
    pub address: String,
    pub kind: PushWakeKind,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PushWakeRequest {
    pub wakes: Vec<PushWake>,
}

impl std::fmt::Debug for PushWakeRequest {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PushWakeRequest")
            .field("wakes", &self.wakes.len())
            .finish()
    }
}
