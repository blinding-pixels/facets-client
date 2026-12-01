use crate::StoreError;
use serde::{Deserialize, Serialize};

#[derive(Clone, PartialEq, Eq)]
pub struct SignedProviderCleanupRequest(Vec<u8>);

impl SignedProviderCleanupRequest {
    pub fn new(bytes: Vec<u8>) -> Result<Self, StoreError> {
        if bytes.is_empty() || bytes.len() > 16 * 1024 {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
        let signed: facets_crypto::SignedB2CleanupEnvelope = serde_json::from_slice(&bytes)
            .map_err(|error| StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::SignedCleanupRequestDecode(
                    error.classify(),
                ),
            })?;
        facets_crypto::verify_b2_cleanup_envelope(&signed)
            .map_err(StoreError::InvalidFileMaterializationStateB2CleanupEnvelope)?;
        Ok(Self(bytes))
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    pub fn envelope(&self) -> Result<facets_crypto::B2CleanupEnvelope, StoreError> {
        serde_json::from_slice::<facets_crypto::SignedB2CleanupEnvelope>(&self.0)
            .map(|signed| signed.envelope)
            .map_err(|error| StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::CleanupEnvelopeDecode(
                    error.classify(),
                ),
            })
    }
}

impl std::fmt::Debug for SignedProviderCleanupRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SignedProviderCleanupRequest([redacted])")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderCleanupOutcome {
    Complete,
    InProgress,
    RateLimited,
    ProviderUnavailable,
    AuthorityDenied,
    InvalidRequest,
    ProviderConfiguration,
    RetentionBlocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderCleanupDisposition {
    Complete,
    Retry,
    Terminal,
}

impl ProviderCleanupOutcome {
    pub fn disposition(self) -> ProviderCleanupDisposition {
        match self {
            Self::Complete => ProviderCleanupDisposition::Complete,
            Self::InProgress
            | Self::RateLimited
            | Self::ProviderUnavailable
            | Self::ProviderConfiguration
            | Self::RetentionBlocked => ProviderCleanupDisposition::Retry,
            Self::AuthorityDenied | Self::InvalidRequest => ProviderCleanupDisposition::Terminal,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::InProgress => "in_progress",
            Self::RateLimited => "rate_limited",
            Self::ProviderUnavailable => "provider_unavailable",
            Self::AuthorityDenied => "authority_denied",
            Self::InvalidRequest => "invalid_request",
            Self::ProviderConfiguration => "provider_configuration",
            Self::RetentionBlocked => "retention_blocked",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpaceCleanupState {
    Pending,
    InProgress,
    Complete,
    NeedsAttention,
}

impl SpaceCleanupState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::InProgress => "in-progress",
            Self::Complete => "complete",
            Self::NeedsAttention => "needs-attention",
        }
    }
    pub fn ui_status(self) -> &'static str {
        match self {
            Self::Pending | Self::InProgress => "in-progress",
            Self::Complete => "done",
            Self::NeedsAttention => "needs-attention",
        }
    }
    pub fn is_pending(self) -> bool {
        matches!(self, Self::Pending | Self::InProgress)
    }
    pub(crate) fn from_sql(value: &str) -> Result<Self, StoreError> {
        match value {
            "pending" => Ok(Self::Pending),
            "in-progress" => Ok(Self::InProgress),
            "complete" => Ok(Self::Complete),
            "needs-attention" => Ok(Self::NeedsAttention),
            _ => Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceCleanupRequest {
    pub space_id: facets_sync::SpaceId,
    pub request: SignedProviderCleanupRequest,
    pub state: SpaceCleanupState,
    pub attempt_count: u32,
    pub next_retry_unix_ms: Option<u64>,
    pub last_outcome: Option<String>,
}
