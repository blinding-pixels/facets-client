use crate::StoreError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IdentityAssertionPublicationStatus {
    Pending,
    Published,
    Failed,
}

impl IdentityAssertionPublicationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Published => "published",
            Self::Failed => "failed",
        }
    }

    pub fn from_label(value: &str) -> Result<Self, StoreError> {
        value.parse()
    }
}

impl std::str::FromStr for IdentityAssertionPublicationStatus {
    type Err = StoreError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "pending" => Ok(Self::Pending),
            "published" => Ok(Self::Published),
            "failed" => Ok(Self::Failed),
            _ => Err(StoreError::InvalidLocalAccountState),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct NewIdentityAssertionPublicationIntent {
    pub account_subject: String,
    pub device_id: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredIdentityAssertionPublicationState {
    pub account_subject: String,
    pub device_id: String,
    pub status: IdentityAssertionPublicationStatus,
    pub attempt_count: u64,
    pub last_error_reason: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    pub published_at_unix_ms: Option<u64>,
    pub next_attempt_unix_ms: Option<u64>,
    pub pending_countersignature: Option<PendingLinkCountersignature>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PendingLinkCountersignature {
    pub link_challenge_id: String,
    pub clerk_subject_id: String,
    pub authority_generation: u64,
    pub issued_at_unix_ms: u64,
    pub compact_jws_token: Option<String>,
}

impl std::fmt::Debug for PendingLinkCountersignature {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PendingLinkCountersignature")
            .field("link_challenge_id", &self.link_challenge_id)
            .field("clerk_subject_id", &"<redacted>")
            .field("authority_generation", &self.authority_generation)
            .field("issued_at_unix_ms", &self.issued_at_unix_ms)
            .field(
                "compact_jws_token",
                &self
                    .compact_jws_token
                    .as_ref()
                    .map(|_| "<countersignature>"),
            )
            .finish()
    }
}

impl std::fmt::Debug for NewIdentityAssertionPublicationIntent {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewIdentityAssertionPublicationIntent")
            .field("account_subject", &"<redacted>")
            .field("device_id", &"<redacted>")
            .finish()
    }
}

impl std::fmt::Debug for StoredIdentityAssertionPublicationState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredIdentityAssertionPublicationState")
            .field("account_subject", &"<redacted>")
            .field("device_id", &"<redacted>")
            .field("status", &self.status)
            .field("attempt_count", &self.attempt_count)
            .field("last_error_reason", &self.last_error_reason)
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .field("updated_at_unix_ms", &self.updated_at_unix_ms)
            .field("published_at_unix_ms", &self.published_at_unix_ms)
            .field("next_attempt_unix_ms", &self.next_attempt_unix_ms)
            .finish()
    }
}
