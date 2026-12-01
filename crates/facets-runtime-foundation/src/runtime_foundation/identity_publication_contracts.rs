use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_sync::relay::transport::identity_assertions::IdentityAssertionPublicationResponse;
use facets_sync::RelayClientError;
pub const IDENTITY_ASSERTION_PUBLICATION_PENDING_REASON: &str =
    "identity-assertion-publication-pending";
pub const IDENTITY_ASSERTION_PUBLICATION_FAILED_REASON: &str =
    "identity-assertion-publication-failed";

use facets_crypto::ClerkCounterJwtField;
use std::fmt;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeIdentityAssertionSessionContext {
    pub facets_account_id: String,
    pub device_id: String,
    pub clerk_subject_id: String,
    pub clerk_verified_email: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeClerkCountersignatureIssue {
    pub countersignature: ClerkCounterJwtField,
    pub jwks_snapshot_bytes: Vec<u8>,
}

impl fmt::Debug for RuntimeClerkCountersignatureIssue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RuntimeClerkCountersignatureIssue")
            .field("countersignature", &self.countersignature)
            .field(
                "jwks_snapshot_bytes",
                &format_args!("<redacted:{}>", self.jwks_snapshot_bytes.len()),
            )
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimePublishedIdentityAssertion {
    pub facets_account_id: String,
    pub assertion_bytes: Vec<u8>,
    pub assertion_sha256: String,
    pub clerk_key_history_entry_id: String,
    pub clerk_issuer_url: String,
    pub clerk_jwks_snapshot_bytes: Vec<u8>,
    pub published_at_unix_ms: i64,
}

#[derive(Clone, PartialEq, Eq)]
pub struct RuntimeIdentityAssertionPublicationUpload {
    pub facets_account_id: String,
    pub assertion_bytes: Vec<u8>,
    pub clerk_key_history_entry_id: String,
    pub clerk_issuer_url: String,
    pub clerk_jwks_snapshot_bytes: Vec<u8>,
}

impl fmt::Debug for RuntimeIdentityAssertionPublicationUpload {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RuntimeIdentityAssertionPublicationUpload")
            .field("facets_account_id", &self.facets_account_id)
            .field(
                "assertion_bytes",
                &format_args!("<redacted:{}>", self.assertion_bytes.len()),
            )
            .field(
                "clerk_key_history_entry_id",
                &self.clerk_key_history_entry_id,
            )
            .field("clerk_issuer_url", &"<redacted>")
            .field(
                "clerk_jwks_snapshot_bytes",
                &format_args!("<redacted:{}>", self.clerk_jwks_snapshot_bytes.len()),
            )
            .finish()
    }
}

impl fmt::Debug for RuntimePublishedIdentityAssertion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RuntimePublishedIdentityAssertion")
            .field("facets_account_id", &self.facets_account_id)
            .field(
                "assertion_bytes",
                &format_args!("<redacted:{}>", self.assertion_bytes.len()),
            )
            .field("assertion_sha256", &self.assertion_sha256)
            .field(
                "clerk_key_history_entry_id",
                &self.clerk_key_history_entry_id,
            )
            .field("clerk_issuer_url", &"<redacted>")
            .field(
                "clerk_jwks_snapshot_bytes",
                &format_args!("<redacted:{}>", self.clerk_jwks_snapshot_bytes.len()),
            )
            .field("published_at_unix_ms", &self.published_at_unix_ms)
            .finish()
    }
}

impl RuntimePublishedIdentityAssertion {
    pub fn from_relay_response(
        response: IdentityAssertionPublicationResponse,
    ) -> Result<RuntimePublishedIdentityAssertion, RelayClientError> {
        let assertion_bytes = STANDARD
            .decode(response.assertion_bytes_base64)
            .map_err(|error| RelayClientError::Decode(error.into()))?;
        let clerk_jwks_snapshot_bytes = STANDARD
            .decode(response.clerk_jwks_snapshot_bytes_base64)
            .map_err(|error| RelayClientError::Decode(error.into()))?;
        Ok(RuntimePublishedIdentityAssertion {
            facets_account_id: response.facets_account_id,
            assertion_bytes,
            assertion_sha256: response.assertion_sha256,
            clerk_key_history_entry_id: response.clerk_key_history_entry_id,
            clerk_issuer_url: response.clerk_issuer_url,
            clerk_jwks_snapshot_bytes,
            published_at_unix_ms: response.published_at_unix_ms,
        })
    }
}

use facets_sync::{classify_relay_client_error, RelayFailureClass};
pub trait IdentityAssertionPublicationTransportError {
    fn identity_assertion_publication_reason(&self) -> String;
    fn identity_assertion_publication_diagnostic_class(&self)
        -> crate::RuntimeDiagnosticErrorClass;
}

impl IdentityAssertionPublicationTransportError for RelayClientError {
    fn identity_assertion_publication_diagnostic_class(
        &self,
    ) -> crate::RuntimeDiagnosticErrorClass {
        crate::diagnostics::runtime_relay_diagnostic_class(self.source_diagnostic_class())
    }
    fn identity_assertion_publication_reason(&self) -> String {
        match classify_relay_client_error(self) {
            RelayFailureClass::Retryable(reason)
            | RelayFailureClass::Refused(reason)
            | RelayFailureClass::RequestInvalid(reason) => reason,
        }
    }
}

impl IdentityAssertionPublicationTransportError for &'static str {
    fn identity_assertion_publication_diagnostic_class(
        &self,
    ) -> crate::RuntimeDiagnosticErrorClass {
        crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE
    }
    fn identity_assertion_publication_reason(&self) -> String {
        (*self).to_string()
    }
}

use crate::runtime_foundation::identity_verification_contracts::ClerkJwksTrustFetch;
use facets_sync::RelayControlPlaneHeaders;
pub trait IdentityAssertionPublicationTransport: ClerkJwksTrustFetch<Self::Error> {
    type Error: IdentityAssertionPublicationTransportError;

    fn authenticated_identity_assertion_context(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeIdentityAssertionSessionContext, Self::Error>;

    fn publish_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        upload: RuntimeIdentityAssertionPublicationUpload,
    ) -> Result<RuntimePublishedIdentityAssertion, Self::Error>;

    fn fetch_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        facets_account_id: &str,
    ) -> Result<Option<RuntimePublishedIdentityAssertion>, Self::Error>;

    fn resolve_claim_handle_account(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        recipient_claim_handle: &str,
    ) -> Result<Option<String>, Self::Error>;
}

use crate::runtime_foundation::command_status::RuntimeCommandReport;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeIdentityAssertionPublicationSnapshot {
    pub state: &'static str,
    pub unavailable_reason: Option<String>,
    pub updated_at_unix_ms: Option<u64>,
    pub published_at_unix_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeIdentityAssertionPublicationProcessReport {
    pub command: RuntimeCommandReport,
    pub publication_state: Option<RuntimeIdentityAssertionPublicationSnapshot>,
    pub state_changed: bool,
    pub next_attempt_unix_ms: Option<u64>,
}

use crate::RuntimeSyncStartError;
use facets_store::StoreError;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuntimeIdentityAssertionPublicationError<E> {
    Gated(facets_sync::Gate),
    RelayConfig(RelayClientError),
    RemoteAuthority(RuntimeSyncStartError),
    RuntimeUnavailable(crate::SyncGateRefusal),
    Store(StoreError),
    Transport(E),
}
impl RuntimeIdentityAssertionPublicationError<RelayClientError> {
    pub fn relay_unreachable(&self) -> bool {
        matches!(self, Self::Transport(error) if error.relay_unreachable())
    }
}

impl<E> RuntimeIdentityAssertionPublicationError<E> {
    pub fn reason(&self) -> &'static str {
        self.public_class().as_str()
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Gated(facets_sync::Gate::AccountNotLinked) => {
                crate::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED
            }
            Self::RelayConfig(_)
            | Self::RemoteAuthority(_)
            | Self::RuntimeUnavailable(_)
            | Self::Store(_)
            | Self::Transport(_) => self.refusal().public_class(),
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass
    where
        E: IdentityAssertionPublicationTransportError,
    {
        match self {
            Self::Gated(facets_sync::Gate::AccountNotLinked) => {
                crate::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED
            }
            Self::RelayConfig(error) => {
                crate::diagnostics::runtime_relay_diagnostic_class(error.source_diagnostic_class())
            }
            Self::RemoteAuthority(error) => error.diagnostic_class(),
            Self::RuntimeUnavailable(reason) => reason.diagnostic_class(),
            Self::Store(error) => {
                super::runtime_store_failure_vocabulary::store_error_diagnostic_class(error)
            }
            Self::Transport(error) => error.identity_assertion_publication_diagnostic_class(),
        }
    }

    pub fn failure_projection(&self) -> crate::IdentityPublicationFailureProjection
    where
        E: IdentityAssertionPublicationTransportError,
    {
        crate::IdentityPublicationFailureProjection::new(
            self.diagnostic_class(),
            self.public_class(),
            self.refusal(),
        )
    }

    pub fn refusal(&self) -> crate::SyncGateRefusal {
        match self {
            Self::Gated(facets_sync::Gate::AccountNotLinked) => crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::IdentityAssertionRequired,
            ),
            Self::RelayConfig(_) => crate::SyncGateRefusal::RelayConfigInvalid,
            Self::RemoteAuthority(error) => error.into(),
            Self::RuntimeUnavailable(reason) => reason.clone(),
            Self::Store(_) => {
                crate::SyncGateRefusal::Security(crate::SecurityFailureCode::StoreUnavailable)
            }
            Self::Transport(_) => crate::SyncGateRefusal::RelayUnavailable,
        }
    }
}

use crate::{RuntimeDiagnosticErrorClass, SyncGateRefusal};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentityPublicationFailureProjection {
    diagnostic_class: RuntimeDiagnosticErrorClass,
    public_class: RuntimeDiagnosticErrorClass,
    refusal: Box<SyncGateRefusal>,
}

impl IdentityPublicationFailureProjection {
    pub fn new(
        diagnostic_class: RuntimeDiagnosticErrorClass,
        public_class: RuntimeDiagnosticErrorClass,
        refusal: SyncGateRefusal,
    ) -> Self {
        Self {
            diagnostic_class,
            public_class,
            refusal: Box::new(refusal),
        }
    }

    pub(crate) fn diagnostic_class(&self) -> RuntimeDiagnosticErrorClass {
        self.diagnostic_class
    }

    pub(crate) fn public_class(&self) -> RuntimeDiagnosticErrorClass {
        self.public_class
    }

    pub(crate) fn into_refusal(self) -> SyncGateRefusal {
        *self.refusal
    }
}
