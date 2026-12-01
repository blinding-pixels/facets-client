#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayClientDiagnosticClass {
    Response(crate::RelayErrorClass),
    RelayTransportBody,
    RelayTransportConnect,
    RelayTransportDecode,
    RelayTransport,
    RelayTransportRedirect,
    RelayTransportRequest,
    RelayTransportTimeout,
    RelayConfigInvalid,
    RelayPathInvalid,
    RelayEnvelopeInvalid,
    RelayPayloadTooLarge,
    RelayErrorResponseInvalid,
    RelayResponseDecode,
    RelayProtocol,
    RelayDisconnected,
    RelayRequestInvalidated,
    SourcePayloadEnvelopeShape(facets_crypto::EnvelopeShapeError),
    SourcePayloadEnvelopeLocator(facets_crypto::EnvelopeShapeError),
    SourceResponsePushLocator(facets_crypto::EnvelopeShapeError),
    SourceHttpValidateLocator(facets_crypto::EnvelopeShapeError),
    SourceWsSubscribeLocator(facets_crypto::EnvelopeShapeError),
    SourceWsSubscribeAsyncLocator(facets_crypto::EnvelopeShapeError),
    SourceWsUnsubscribeLocator(facets_crypto::EnvelopeShapeError),
    SourceWsUnsubscribeAsyncLocator(facets_crypto::EnvelopeShapeError),
    SourceWsPublishLocator(facets_crypto::EnvelopeShapeError),
    SourceHttpNormalizeBaseUrl(<reqwest::Url as std::str::FromStr>::Err),
    SourceHttpReadMlsArtifactsUrl(<reqwest::Url as std::str::FromStr>::Err),
    SourceHttpReadMlsArtifactsAsyncUrl(<reqwest::Url as std::str::FromStr>::Err),
    SourceWsNormalizeUrl(<reqwest::Url as std::str::FromStr>::Err),
    SourceHttpBoundedBodyRead(std::io::ErrorKind),
    SourceWsConnectReadyReceiveTimeout,
    SourceWsConnectReadyReceiveDisconnected,
}

impl RelayClientDiagnosticClass {
    pub fn public_projection(self) -> Self {
        match self {
            Self::Response(class) => Self::Response(class),
            Self::RelayTransportBody => Self::RelayTransportBody,
            Self::RelayTransportConnect => Self::RelayTransportConnect,
            Self::RelayTransportDecode => Self::RelayTransportDecode,
            Self::RelayTransport => Self::RelayTransport,
            Self::RelayTransportRedirect => Self::RelayTransportRedirect,
            Self::RelayTransportRequest => Self::RelayTransportRequest,
            Self::RelayTransportTimeout => Self::RelayTransportTimeout,
            Self::RelayConfigInvalid => Self::RelayConfigInvalid,
            Self::RelayPathInvalid => Self::RelayPathInvalid,
            Self::RelayEnvelopeInvalid => Self::RelayEnvelopeInvalid,
            Self::RelayPayloadTooLarge => Self::RelayPayloadTooLarge,
            Self::RelayErrorResponseInvalid => Self::RelayErrorResponseInvalid,
            Self::RelayResponseDecode => Self::RelayResponseDecode,
            Self::RelayProtocol => Self::RelayProtocol,
            Self::RelayDisconnected => Self::RelayDisconnected,
            Self::RelayRequestInvalidated => Self::RelayRequestInvalidated,
            Self::SourcePayloadEnvelopeShape(..) => Self::RelayEnvelopeInvalid,
            Self::SourcePayloadEnvelopeLocator(..) => Self::RelayEnvelopeInvalid,
            Self::SourceResponsePushLocator(..) => Self::RelayEnvelopeInvalid,
            Self::SourceHttpValidateLocator(..) => Self::RelayPathInvalid,
            Self::SourceWsSubscribeLocator(..) => Self::RelayPathInvalid,
            Self::SourceWsSubscribeAsyncLocator(..) => Self::RelayPathInvalid,
            Self::SourceWsUnsubscribeLocator(..) => Self::RelayPathInvalid,
            Self::SourceWsUnsubscribeAsyncLocator(..) => Self::RelayPathInvalid,
            Self::SourceWsPublishLocator(..) => Self::RelayPathInvalid,
            Self::SourceHttpNormalizeBaseUrl(..) => Self::RelayConfigInvalid,
            Self::SourceHttpReadMlsArtifactsUrl(..) => Self::RelayConfigInvalid,
            Self::SourceHttpReadMlsArtifactsAsyncUrl(..) => Self::RelayConfigInvalid,
            Self::SourceWsNormalizeUrl(..) => Self::RelayConfigInvalid,
            Self::SourceHttpBoundedBodyRead(..) => Self::RelayTransportBody,
            Self::SourceWsConnectReadyReceiveTimeout => Self::RelayTransport,
            Self::SourceWsConnectReadyReceiveDisconnected => Self::RelayTransport,
        }
    }
}

use std::{sync::Arc, time::Duration};

use crate::{RelayControlPlaneHeaders, RelayErrorCode, RelayErrorResponse, RelayPayloadLimits};

pub const FACETS_RELAY_URL_ENV: &str = "FACETS_RELAY_URL";
pub const FACETS_OBJECT_STORE_EDGE_BASE_URL_ENV: &str = "FACETS_OBJECT_STORE_EDGE_BASE_URL";
pub const FACETS_RELAY_BEARER_TOKEN_ENV: &str = "FACETS_RELAY_BEARER_TOKEN";
pub type RelayActivityCallback = Arc<dyn Fn() + Send + Sync + 'static>;
#[cfg(not(debug_assertions))]
const FACETS_RELAY_URL_BUILD: Option<&str> = option_env!("FACETS_RELAY_URL_BUILD");
#[cfg(not(debug_assertions))]
const FACETS_OBJECT_STORE_EDGE_BASE_URL_BUILD: Option<&str> =
    option_env!("FACETS_OBJECT_STORE_EDGE_BASE_URL_BUILD");
#[cfg(debug_assertions)]
const FACETS_RELAY_URL_BUILD: Option<&str> = None;
#[cfg(debug_assertions)]
const FACETS_OBJECT_STORE_EDGE_BASE_URL_BUILD: Option<&str> = None;

#[derive(Clone)]
pub struct RelayClientConfig {
    pub base_url: String,
    pub object_edge_origin: Option<String>,
    pub bearer_token: Option<String>,
    pub control_plane_headers: Option<RelayControlPlaneHeaders>,
    pub space_request_signer: Option<crate::SharedSpaceRequestSigner>,
    pub timeout: Duration,
    pub payload_limits: RelayPayloadLimits,
    pub allow_insecure_http: bool,
    pub(crate) activity_callback: Option<RelayActivityCallback>,
}

impl RelayClientConfig {
    pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

    pub(crate) fn without_account_credentials(&self) -> Self {
        Self {
            bearer_token: None,
            control_plane_headers: None,
            ..self.clone()
        }
    }

    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            object_edge_origin: None,
            bearer_token: None,
            control_plane_headers: None,
            space_request_signer: None,
            timeout: Self::DEFAULT_TIMEOUT,
            payload_limits: RelayPayloadLimits::default(),
            allow_insecure_http: false,
            activity_callback: None,
        }
    }

    pub fn from_env() -> Result<Option<Self>, RelayClientError> {
        let Some(base_url) = Self::base_url_from_env()? else {
            return Ok(None);
        };
        let bearer_token = Self::dev_bearer_token_from_env()?;
        let mut config = Self::from_host_values(base_url, bearer_token);
        config.object_edge_origin = Self::object_edge_origin_from_env()?;
        Ok(Some(config))
    }

    pub fn base_url_from_env() -> Result<Option<String>, RelayClientError> {
        #[cfg(any(debug_assertions, feature = "test-support"))]
        {
            match std::env::var(FACETS_RELAY_URL_ENV) {
                Ok(value) if !value.trim().is_empty() => return Ok(Some(value)),
                Ok(_) | Err(std::env::VarError::NotPresent) => {}
                Err(std::env::VarError::NotUnicode(_)) => {
                    return Err(RelayClientError::InvalidConfig)
                }
            }
        }
        Ok(FACETS_RELAY_URL_BUILD
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string))
    }

    pub fn dev_bearer_token_from_env() -> Result<Option<String>, RelayClientError> {
        #[cfg(any(debug_assertions, test))]
        {
            match std::env::var(FACETS_RELAY_BEARER_TOKEN_ENV) {
                Ok(value) if !value.trim().is_empty() => Ok(Some(value)),
                Ok(_) | Err(std::env::VarError::NotPresent) => Ok(None),
                Err(std::env::VarError::NotUnicode(_)) => Err(RelayClientError::InvalidConfig),
            }
        }

        #[cfg(not(any(debug_assertions, test)))]
        {
            Ok(None)
        }
    }

    pub fn object_edge_origin_from_env() -> Result<Option<String>, RelayClientError> {
        #[cfg(any(debug_assertions, feature = "test-support"))]
        {
            match std::env::var(FACETS_OBJECT_STORE_EDGE_BASE_URL_ENV) {
                Ok(value) if !value.trim().is_empty() => return Ok(Some(value)),
                Ok(_) | Err(std::env::VarError::NotPresent) => {}
                Err(std::env::VarError::NotUnicode(_)) => {
                    return Err(RelayClientError::InvalidConfig)
                }
            }
        }
        Ok(FACETS_OBJECT_STORE_EDGE_BASE_URL_BUILD
            .filter(|value| !value.trim().is_empty())
            .map(str::to_string))
    }

    pub fn from_host_values(
        base_url: impl Into<String>,
        bearer_token: Option<impl Into<String>>,
    ) -> Self {
        let mut config = Self::new(base_url);
        config.bearer_token = bearer_token.map(Into::into);
        config
    }

    pub fn allow_insecure_http_for_local_dev(mut self) -> Self {
        self.allow_insecure_http = true;
        self
    }

    pub fn with_object_edge_origin(mut self, origin: impl Into<String>) -> Self {
        self.object_edge_origin = Some(origin.into());
        self
    }

    pub fn with_control_plane_headers(mut self, headers: RelayControlPlaneHeaders) -> Self {
        self.control_plane_headers = Some(headers);
        self
    }

    pub fn with_space_request_signer(mut self, signer: crate::SharedSpaceRequestSigner) -> Self {
        self.space_request_signer = Some(signer);
        self
    }

    pub fn with_activity_callback(mut self, callback: RelayActivityCallback) -> Self {
        self.activity_callback = Some(callback);
        self
    }
}

impl std::fmt::Debug for RelayClientConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RelayClientConfig")
            .field("base_url", &self.redacted_base_url())
            .field(
                "object_edge_origin",
                &self.object_edge_origin.as_ref().map(|_| "redacted"),
            )
            .field(
                "bearer_token",
                &self.bearer_token.as_ref().map(|_| "redacted"),
            )
            .field(
                "control_plane_headers",
                &self.control_plane_headers.as_ref().map(|_| "redacted"),
            )
            .field("timeout", &self.timeout)
            .field("payload_limits", &self.payload_limits)
            .field("allow_insecure_http", &self.allow_insecure_http)
            .field(
                "activity_callback",
                &self.activity_callback.as_ref().map(|_| "installed"),
            )
            .finish()
    }
}

impl RelayClientConfig {
    fn redacted_base_url(&self) -> Option<&'static str> {
        if self.base_url.trim().is_empty() {
            None
        } else {
            Some("redacted")
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeRelayResponseCoordinates {
    pub content_type_category: Option<&'static str>,
    pub body_bytes: Option<u64>,
    pub via_cloudflare: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelayTransportErrorKind {
    Body,
    Connect,
    Decode,
    Other,
    Redirect,
    Request,
    Timeout,
}

#[derive(Clone)]
pub struct RelayTransportError {
    kind: RelayTransportErrorKind,
    source: Option<RelayClientDiagnosticClass>,
}

impl std::fmt::Debug for RelayTransportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RelayTransportError")
            .field("kind", &self.kind)
            .finish()
    }
}
impl PartialEq for RelayTransportError {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}
impl Eq for RelayTransportError {}

impl RelayTransportError {
    fn from_reqwest(error: reqwest::Error) -> Self {
        let kind = if error.is_timeout() {
            RelayTransportErrorKind::Timeout
        } else if error.is_connect() {
            RelayTransportErrorKind::Connect
        } else if error.is_redirect() {
            RelayTransportErrorKind::Redirect
        } else if error.is_body() {
            RelayTransportErrorKind::Body
        } else if error.is_decode() {
            RelayTransportErrorKind::Decode
        } else if error.is_request() {
            RelayTransportErrorKind::Request
        } else {
            RelayTransportErrorKind::Other
        };
        Self { kind, source: None }
    }

    pub(crate) fn retry_class(&self) -> &'static str {
        match self.kind {
            RelayTransportErrorKind::Body => "relay-transport-body",
            RelayTransportErrorKind::Connect => "relay-transport-connect",
            RelayTransportErrorKind::Decode => "relay-transport-decode",
            RelayTransportErrorKind::Other => "relay-transport",
            RelayTransportErrorKind::Redirect => "relay-transport-redirect",
            RelayTransportErrorKind::Request => "relay-transport-request",
            RelayTransportErrorKind::Timeout => "relay-transport-timeout",
        }
    }

    pub(crate) fn diagnostic_class(&self) -> RelayClientDiagnosticClass {
        match self.kind {
            RelayTransportErrorKind::Body => RelayClientDiagnosticClass::RelayTransportBody,
            RelayTransportErrorKind::Connect => RelayClientDiagnosticClass::RelayTransportConnect,
            RelayTransportErrorKind::Decode => RelayClientDiagnosticClass::RelayTransportDecode,
            RelayTransportErrorKind::Other => RelayClientDiagnosticClass::RelayTransport,
            RelayTransportErrorKind::Redirect => RelayClientDiagnosticClass::RelayTransportRedirect,
            RelayTransportErrorKind::Request => RelayClientDiagnosticClass::RelayTransportRequest,
            RelayTransportErrorKind::Timeout => RelayClientDiagnosticClass::RelayTransportTimeout,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayFailureDetail {
    Named(&'static str),
    Io(std::io::ErrorKind),
    Json(serde_json::error::Category),
    Base64,
    Url(<reqwest::Url as std::str::FromStr>::Err),
}

impl From<&'static str> for RelayFailureDetail {
    fn from(name: &'static str) -> Self {
        Self::Named(name)
    }
}

impl From<std::io::Error> for RelayFailureDetail {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.kind())
    }
}

impl From<serde_json::Error> for RelayFailureDetail {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error.classify())
    }
}

impl From<base64::DecodeError> for RelayFailureDetail {
    fn from(_: base64::DecodeError) -> Self {
        Self::Base64
    }
}

impl From<tokio_tungstenite::tungstenite::Error> for RelayFailureDetail {
    fn from(error: tokio_tungstenite::tungstenite::Error) -> Self {
        use tokio_tungstenite::tungstenite::Error;
        match error {
            Error::Io(error) => Self::Io(error.kind()),
            Error::ConnectionClosed | Error::AlreadyClosed => Self::Named("websocket-closed"),
            Error::Tls(_) => Self::Named("websocket-tls"),
            Error::Capacity(_) => Self::Named("websocket-capacity"),
            Error::Protocol(_) => Self::Named("websocket-protocol"),
            Error::WriteBufferFull(_) => Self::Named("websocket-write-buffer-full"),
            Error::Utf8(_) => Self::Named("websocket-utf8"),
            Error::AttackAttempt => Self::Named("websocket-attack-attempt"),
            Error::Url(_) => Self::Named("websocket-url"),
            Error::Http(_) => Self::Named("websocket-http"),
            Error::HttpFormat(_) => Self::Named("websocket-http-format"),
        }
    }
}

#[derive(Clone)]
pub enum RelayClientError {
    Source {
        parent: Box<RelayClientError>,
        cause: RelayClientDiagnosticClass,
    },
    InvalidConfig,
    InvalidPathSegment,
    InvalidEnvelope,
    PayloadTooLarge,
    Relay {
        status: u16,
        error: RelayErrorResponse,
        coordinates: Option<SafeRelayResponseCoordinates>,
    },
    InvalidErrorResponse {
        status: u16,
        coordinates: Option<SafeRelayResponseCoordinates>,
    },
    Transport(RelayFailureDetail),
    HttpTransport(RelayTransportError),
    Decode(RelayFailureDetail),
    Protocol(&'static str),
    Disconnected,
    RequestInvalidated,
}

impl std::fmt::Debug for RelayClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Source { parent, .. } => std::fmt::Debug::fmt(parent, f),
            Self::InvalidConfig => f.write_str("InvalidConfig"),
            Self::InvalidPathSegment => f.write_str("InvalidPathSegment"),
            Self::InvalidEnvelope => f.write_str("InvalidEnvelope"),
            Self::PayloadTooLarge => f.write_str("PayloadTooLarge"),
            Self::Disconnected => f.write_str("Disconnected"),
            Self::RequestInvalidated => f.write_str("RequestInvalidated"),
            Self::Transport(value) => f.debug_tuple("Transport").field(value).finish(),
            Self::HttpTransport(value) => f.debug_tuple("HttpTransport").field(value).finish(),
            Self::Decode(value) => f.debug_tuple("Decode").field(value).finish(),
            Self::Protocol(value) => f.debug_tuple("Protocol").field(value).finish(),
            Self::Relay {
                status,
                error,
                coordinates,
            } => f
                .debug_struct("Relay")
                .field("status", status)
                .field("error", error)
                .field("coordinates", coordinates)
                .finish(),
            Self::InvalidErrorResponse {
                status,
                coordinates,
            } => f
                .debug_struct("InvalidErrorResponse")
                .field("status", status)
                .field("coordinates", coordinates)
                .finish(),
        }
    }
}

impl PartialEq for RelayClientError {
    fn eq(&self, other: &Self) -> bool {
        match (self.public_parent(), other.public_parent()) {
            (Self::InvalidConfig, Self::InvalidConfig) => true,
            (Self::InvalidPathSegment, Self::InvalidPathSegment) => true,
            (Self::InvalidEnvelope, Self::InvalidEnvelope) => true,
            (Self::PayloadTooLarge, Self::PayloadTooLarge) => true,
            (Self::Disconnected, Self::Disconnected) => true,
            (Self::RequestInvalidated, Self::RequestInvalidated) => true,
            (Self::Transport(left), Self::Transport(right)) => left == right,
            (Self::HttpTransport(left), Self::HttpTransport(right)) => left == right,
            (Self::Decode(left), Self::Decode(right)) => left == right,
            (Self::Protocol(left), Self::Protocol(right)) => left == right,
            (
                Self::Relay {
                    status: a,
                    error: b,
                    coordinates: c,
                },
                Self::Relay {
                    status: x,
                    error: y,
                    coordinates: z,
                },
            ) => (a, b, c) == (x, y, z),
            (
                Self::InvalidErrorResponse {
                    status: a,
                    coordinates: b,
                },
                Self::InvalidErrorResponse {
                    status: x,
                    coordinates: y,
                },
            ) => (a, b) == (x, y),
            _ => false,
        }
    }
}
impl Eq for RelayClientError {}

impl RelayClientError {
    pub fn public_parent(&self) -> &Self {
        match self {
            Self::Source { parent, .. } => parent.public_parent(),
            error => error,
        }
    }

    pub fn source_diagnostic_class(&self) -> RelayClientDiagnosticClass {
        match self {
            Self::Source { cause, .. } => *cause,
            Self::HttpTransport(error) => error.source.unwrap_or_else(|| error.diagnostic_class()),
            error => error.diagnostic_class(),
        }
    }

    pub(crate) fn with_source_diagnostic(self, cause: RelayClientDiagnosticClass) -> Self {
        match self {
            Self::HttpTransport(mut error) => {
                error.source = Some(cause);
                Self::HttpTransport(error)
            }
            parent => Self::Source {
                parent: Box::new(parent),
                cause,
            },
        }
    }

    pub fn from_reqwest_transport(error: reqwest::Error) -> Self {
        Self::HttpTransport(RelayTransportError::from_reqwest(error))
    }

    pub fn http_response_body_transport() -> Self {
        Self::HttpTransport(RelayTransportError {
            kind: RelayTransportErrorKind::Body,
            source: None,
        })
    }

    pub fn relay(status: u16, error: RelayErrorResponse) -> Self {
        Self::relay_with_coordinates(status, error, None)
    }

    pub fn relay_with_coordinates(
        status: u16,
        error: RelayErrorResponse,
        coordinates: Option<SafeRelayResponseCoordinates>,
    ) -> Self {
        if !error.is_valid() || error.status_hint() != status {
            return Self::InvalidErrorResponse {
                status,
                coordinates,
            };
        }
        Self::Relay {
            status,
            error,
            coordinates,
        }
    }

    pub fn invalid_error_response(status: u16) -> Self {
        Self::InvalidErrorResponse {
            status,
            coordinates: None,
        }
    }

    pub fn safe_http_status(&self) -> Option<u16> {
        match self.public_parent() {
            Self::Relay { status, .. } | Self::InvalidErrorResponse { status, .. } => Some(*status),
            _ => None,
        }
    }

    pub fn safe_response_coordinates(&self) -> Option<&SafeRelayResponseCoordinates> {
        match self.public_parent() {
            Self::Relay {
                coordinates: Some(coordinates),
                ..
            }
            | Self::InvalidErrorResponse {
                coordinates: Some(coordinates),
                ..
            } => Some(coordinates),
            _ => None,
        }
    }

    pub fn relay_error(&self) -> Option<&RelayErrorResponse> {
        match self.public_parent() {
            Self::Relay { error, .. } => Some(error),
            _ => None,
        }
    }

    pub fn relay_correlation_id(&self) -> Option<&str> {
        self.relay_error()
            .and_then(RelayErrorResponse::correlation_id)
    }

    pub fn awaits_account(&self) -> bool {
        self.relay_error()
            .is_some_and(RelayErrorResponse::awaits_account)
    }

    pub fn is_session_expired(&self) -> bool {
        self.relay_error()
            .is_some_and(|error| error.code == RelayErrorCode::SessionExpired)
    }

    pub fn is_scope_denied(&self) -> bool {
        self.relay_error()
            .is_some_and(|error| error.code == RelayErrorCode::ScopeDenied)
    }

    pub fn is_scope_closed(&self) -> bool {
        self.relay_error()
            .is_some_and(|error| error.code == RelayErrorCode::ScopeClosed)
    }

    pub fn relay_unreachable(&self) -> bool {
        match self.public_parent() {
            Self::Transport(_) | Self::Disconnected => true,
            Self::HttpTransport(error) => matches!(
                error.kind,
                RelayTransportErrorKind::Body
                    | RelayTransportErrorKind::Connect
                    | RelayTransportErrorKind::Timeout
                    | RelayTransportErrorKind::Request
                    | RelayTransportErrorKind::Other
            ),
            _ => false,
        }
    }

    pub fn diagnostic_class(&self) -> RelayClientDiagnosticClass {
        match self.public_parent() {
            Self::Source { parent, .. } => parent.diagnostic_class(),
            Self::Relay { error, .. } => {
                RelayClientDiagnosticClass::Response(crate::relay_error_response_error_class(error))
            }
            Self::InvalidConfig => RelayClientDiagnosticClass::RelayConfigInvalid,
            Self::InvalidPathSegment => RelayClientDiagnosticClass::RelayPathInvalid,
            Self::InvalidEnvelope => RelayClientDiagnosticClass::RelayEnvelopeInvalid,
            Self::PayloadTooLarge => RelayClientDiagnosticClass::RelayPayloadTooLarge,
            Self::InvalidErrorResponse { .. } => {
                RelayClientDiagnosticClass::RelayErrorResponseInvalid
            }
            Self::Transport(_) => RelayClientDiagnosticClass::RelayTransport,
            Self::HttpTransport(error) => error.diagnostic_class(),
            Self::Decode(_) => RelayClientDiagnosticClass::RelayResponseDecode,
            Self::Protocol(_) => RelayClientDiagnosticClass::RelayProtocol,
            Self::Disconnected => RelayClientDiagnosticClass::RelayDisconnected,
            Self::RequestInvalidated => RelayClientDiagnosticClass::RelayRequestInvalidated,
        }
    }

    pub fn is_retryable(&self) -> bool {
        matches!(
            crate::classify_relay_client_error(self),
            crate::RelayFailureClass::Retryable(_)
        )
    }
}
