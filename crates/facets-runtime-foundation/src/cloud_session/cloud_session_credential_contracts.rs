use crate::RuntimeSyncStartError;
use facets_crypto::Zeroizing;
use facets_sync::{RelayClientConfig, RelayClientError};
use std::{future::Future, pin::Pin};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeCloudSessionError {
    Missing,
    Expired,
    RefreshUnavailable,
    HardDenied,
    AccountLinkRequired,
    VerificationRequired,
    InvalidCredential,
    StaleRefresh,
    StaleRequest,
}

impl RuntimeCloudSessionError {
    pub(crate) fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        crate::SyncGateRefusal::from(*self).diagnostic_class()
    }

    pub fn reason(&self) -> &'static str {
        crate::SyncGateRefusal::from(*self).as_str()
    }
}

pub fn runtime_cloud_session_refresh_error_from_relay(
    error: RelayClientError,
) -> RuntimeCloudSessionError {
    let Some(error) = error.relay_error() else {
        return RuntimeCloudSessionError::RefreshUnavailable;
    };
    match error.code {
        facets_sync::RelayErrorCode::SessionExpired
        | facets_sync::RelayErrorCode::DeviceRelinkRequired => {
            RuntimeCloudSessionError::AccountLinkRequired
        }
        facets_sync::RelayErrorCode::VerificationRequired => {
            RuntimeCloudSessionError::VerificationRequired
        }
        facets_sync::RelayErrorCode::RateLimited
        | facets_sync::RelayErrorCode::TemporarilyUnavailable => {
            RuntimeCloudSessionError::RefreshUnavailable
        }
        _ => RuntimeCloudSessionError::HardDenied,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeCloudRelayConfigError {
    MissingRelayConfig,
    RelayConfig(RelayClientError),
    AccountVerification(RuntimeSyncStartError),
    CloudSession(RuntimeCloudSessionError),
}

impl RuntimeCloudRelayConfigError {
    pub fn account_gate(
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
        reason: crate::SyncGateRefusal,
    ) -> Self {
        Self::AccountVerification(RuntimeSyncStartError::UnknownSyncGate { state, reason })
    }

    pub fn from_host_local_root(
        error: crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    ) -> Self {
        Self::account_gate(
            error.state,
            crate::SyncGateRefusal::Security(crate::SecurityFailureCode::HostLocalRoot(
                error.reason,
            )),
        )
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::MissingRelayConfig => {
                crate::RuntimeDiagnosticErrorClass::FACETS_RELAY_URL_NOT_CONFIGURED
            }
            Self::RelayConfig(_) => crate::RuntimeDiagnosticErrorClass::FACETS_RELAY_CONFIG_INVALID,
            Self::AccountVerification(error) => error.diagnostic_class(),
            Self::CloudSession(error) => error.diagnostic_class(),
        }
    }

    pub fn reason(&self) -> &'static str {
        match self {
            Self::MissingRelayConfig => "facets-relay-url-not-configured",
            Self::RelayConfig(_) => "facets-relay-config-invalid",
            Self::AccountVerification(error) => error.reason(),
            Self::CloudSession(error) => error.reason(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeCloudSessionCredentialSnapshot {
    bearer: Zeroizing<String>,
    generation: u64,
}

impl RuntimeCloudSessionCredentialSnapshot {
    pub(super) fn new(bearer: impl Into<String>, generation: u64) -> Self {
        Self {
            bearer: Zeroizing::new(bearer.into()),
            generation,
        }
    }

    pub fn bearer_for_request(&self) -> String {
        self.bearer.to_string()
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }
}

impl std::fmt::Debug for RuntimeCloudSessionCredentialSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeCloudSessionCredentialSnapshot")
            .field("bearer", &"redacted")
            .field("generation", &self.generation)
            .finish()
    }
}

#[derive(Debug)]
pub struct RuntimeCloudRelayConfig {
    pub relay_config: RelayClientConfig,
    pub cloud_session_fence: RuntimeCloudSessionRequestFence,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeCloudSessionRouteIdentity {
    relay_base_url: String,
    facets_account_id: String,
    device_id: String,
}

impl RuntimeCloudSessionRouteIdentity {
    pub fn new(relay_base_url: String, facets_account_id: String, device_id: String) -> Self {
        Self {
            relay_base_url,
            facets_account_id,
            device_id,
        }
    }
}

impl std::fmt::Debug for RuntimeCloudSessionRouteIdentity {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeCloudSessionRouteIdentity")
            .field("relay_base_url", &"redacted")
            .field("facets_account_id", &"redacted")
            .field("device_id", &"redacted")
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeCloudSessionRequestFence {
    generation: u64,
    route_identity: RuntimeCloudSessionRouteIdentity,
}

impl RuntimeCloudSessionRequestFence {
    pub(super) fn new(generation: u64, route_identity: RuntimeCloudSessionRouteIdentity) -> Self {
        Self {
            generation,
            route_identity,
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn route_identity(&self) -> &RuntimeCloudSessionRouteIdentity {
        &self.route_identity
    }
}

impl std::fmt::Debug for RuntimeCloudSessionRequestFence {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeCloudSessionRequestFence")
            .field("generation", &self.generation)
            .field("route_identity", &self.route_identity)
            .finish()
    }
}

pub struct RuntimeCloudSessionCredential {
    bearer: Zeroizing<String>,
    expires_at_unix_ms: u64,
    issued_at_unix_ms: u64,
}

impl RuntimeCloudSessionCredential {
    pub fn new(
        bearer: impl Into<String>,
        issued_at_unix_ms: u64,
        expires_at_unix_ms: u64,
    ) -> Result<Self, RuntimeCloudSessionError> {
        let bearer = bearer.into();
        if bearer.trim().is_empty() || expires_at_unix_ms <= issued_at_unix_ms {
            return Err(RuntimeCloudSessionError::InvalidCredential);
        }
        Ok(Self {
            bearer: Zeroizing::new(bearer),
            expires_at_unix_ms,
            issued_at_unix_ms,
        })
    }

    pub(super) fn snapshot(&self, generation: u64) -> RuntimeCloudSessionCredentialSnapshot {
        RuntimeCloudSessionCredentialSnapshot::new(self.bearer.to_string(), generation)
    }

    pub(super) fn usable_until_unix_ms(&self) -> u64 {
        let lifetime = self.expires_at_unix_ms - self.issued_at_unix_ms;
        let refresh_window = refresh_window_ms(lifetime);
        if lifetime <= refresh_window {
            self.issued_at_unix_ms
        } else {
            self.expires_at_unix_ms - refresh_window
        }
    }

    pub(super) fn is_usable_at(&self, now_unix_ms: u64) -> bool {
        if now_unix_ms >= self.expires_at_unix_ms {
            return false;
        }
        let lifetime = self.expires_at_unix_ms - self.issued_at_unix_ms;
        let refresh_window = refresh_window_ms(lifetime);
        if lifetime <= refresh_window {
            return false;
        }
        self.expires_at_unix_ms - now_unix_ms > refresh_window
    }
}

impl std::fmt::Debug for RuntimeCloudSessionCredential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RuntimeCloudSessionCredential")
            .field("bearer", &"redacted")
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .field("issued_at_unix_ms", &self.issued_at_unix_ms)
            .finish()
    }
}

pub type RuntimeCloudSessionRefreshProof =
    facets_sync::relay::transport::link::CloudSessionRefreshRequest;
pub type RuntimeCloudSessionRefreshResponse =
    facets_sync::relay::transport::link::LinkChallengeStatus;

pub type RuntimeCloudSessionRefreshFuture<'a> = Pin<
    Box<
        dyn Future<Output = Result<RuntimeCloudSessionCredential, RuntimeCloudSessionError>>
            + Send
            + 'a,
    >,
>;

pub trait RuntimeCloudSessionRefresher: Send + Sync {
    fn refresh_cloud_session<'a>(
        &'a self,
        proof: RuntimeCloudSessionRefreshProof,
        diagnostics: &'a crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> RuntimeCloudSessionRefreshFuture<'a>;
}

pub struct UnavailableRuntimeCloudSessionRefresher;

impl RuntimeCloudSessionRefresher for UnavailableRuntimeCloudSessionRefresher {
    fn refresh_cloud_session<'a>(
        &'a self,
        _proof: RuntimeCloudSessionRefreshProof,
        _diagnostics: &'a crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> RuntimeCloudSessionRefreshFuture<'a> {
        Box::pin(async { Err(RuntimeCloudSessionError::RefreshUnavailable) })
    }
}

const MIN_REFRESH_WINDOW_MS: u64 = 60_000;
const MAX_REFRESH_WINDOW_MS: u64 = 5 * 60_000;

fn refresh_window_ms(lifetime_ms: u64) -> u64 {
    let ten_percent = lifetime_ms / 10;
    ten_percent.clamp(MIN_REFRESH_WINDOW_MS, MAX_REFRESH_WINDOW_MS)
}

impl From<crate::RuntimeCloudSessionError> for crate::SyncGateRefusal {
    fn from(error: crate::RuntimeCloudSessionError) -> Self {
        match error {
            RuntimeCloudSessionError::Missing => Self::CloudSessionRequired,
            RuntimeCloudSessionError::Expired => Self::CloudSessionExpired,
            RuntimeCloudSessionError::RefreshUnavailable
            | RuntimeCloudSessionError::StaleRefresh
            | RuntimeCloudSessionError::StaleRequest => Self::CloudSessionUnavailable,
            RuntimeCloudSessionError::HardDenied => Self::CloudSessionDenied,
            RuntimeCloudSessionError::AccountLinkRequired => Self::AccountLinkRequired,
            RuntimeCloudSessionError::VerificationRequired => Self::AccountVerificationRequired,
            RuntimeCloudSessionError::InvalidCredential => Self::CloudSessionInvalid,
        }
    }
}
