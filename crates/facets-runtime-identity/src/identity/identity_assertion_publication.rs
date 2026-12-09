use crate::identity::{IdentityRuntimeHost, RuntimeIdentity};
use crate::RuntimeDiagnosticErrorClass as Class;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_crypto::{
    attach_clerk_countersignature_to_identity_assertion, issue_self_signed_identity_assertion,
    IdentityAssertionIssueRequest,
};
use facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class;
pub use facets_runtime_foundation::RuntimeIdentityAssertionPublicationError;
use facets_store::{
    IdentityAssertionPublicationStatus, NewIdentityAssertionPublicationIntent,
    StoredIdentityAssertionPublicationState,
};
use facets_sync::relay::transport::identity_assertions::{
    ClaimHandleAccountResolutionRequest, ClaimHandleAccountResolutionResponse,
    IdentityAssertionPublicationRequest, IdentityAssertionPublicationResponse,
    IdentityAssertionSessionContextResponse,
};
use facets_sync::BlockingRelayHttp as Client;
use facets_sync::{
    validate_request_limit, validate_response_limit, RelayClientConfig, RelayClientError,
    RelayControlPlaneHeaders,
};
use reqwest::{blocking::RequestBuilder, header::CONTENT_TYPE, Url};
use std::{fmt, io::Read};

use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::{ClerkJwksTrustFetch, CloudSessionFencedSyncTransport};

pub use facets_runtime_foundation::runtime_foundation::identity_publication_contracts::{
    RuntimeClerkCountersignatureIssue, RuntimeIdentityAssertionPublicationUpload,
    RuntimeIdentityAssertionSessionContext, RuntimePublishedIdentityAssertion,
};

pub use facets_runtime_foundation::runtime_foundation::identity_publication_contracts::{
    RuntimeIdentityAssertionPublicationProcessReport, RuntimeIdentityAssertionPublicationSnapshot,
};

pub use facets_runtime_foundation::runtime_foundation::identity_publication_contracts::IdentityAssertionPublicationTransportError;

fn identity_publication_stored_reason<E: IdentityAssertionPublicationTransportError>(
    error: &RuntimeIdentityAssertionPublicationError<E>,
) -> String {
    match error {
        RuntimeIdentityAssertionPublicationError::Transport(error) => {
            error.identity_assertion_publication_reason()
        }
        RuntimeIdentityAssertionPublicationError::Gated(_)
        | RuntimeIdentityAssertionPublicationError::RelayConfig(_)
        | RuntimeIdentityAssertionPublicationError::RemoteAuthority(_)
        | RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(_)
        | RuntimeIdentityAssertionPublicationError::Store(_) => error.reason().to_string(),
    }
}

pub use facets_runtime_foundation::runtime_foundation::identity_publication_contracts::IdentityAssertionPublicationTransport;

struct PreparedIdentityAssertionPublication {
    headers: RelayControlPlaneHeaders,
    upload: RuntimeIdentityAssertionPublicationUpload,
    assertion_sha256: String,
}

#[derive(Clone)]
pub struct HttpIdentityAssertionPublicationClient {
    pub(super) client: std::sync::Arc<Client>,
    pub(super) config: RelayClientConfig,
    pub(super) base_url: String,
    trusted_clerk_issuer_url: Option<String>,
    diagnostics: std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
}

impl fmt::Debug for HttpIdentityAssertionPublicationClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpIdentityAssertionPublicationClient")
            .field("base_url", &"<redacted>")
            .field("config", &self.config)
            .finish()
    }
}

impl HttpIdentityAssertionPublicationClient {
    #[cfg(any(test, feature = "test-support"))]
    pub fn request_for_test(&self, url: &str) -> reqwest::blocking::RequestBuilder {
        self.client.get(url)
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn send_json_for_test<T: serde::de::DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<T, RelayClientError> {
        self.send_json(request)
    }
    #[cfg(any(test, feature = "test-support"))]
    pub fn send_optional_json_for_test<T: serde::de::DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<Option<T>, RelayClientError> {
        self.send_optional_json(request)
    }

    pub fn new(
        config: RelayClientConfig,
        client: std::sync::Arc<Client>,
        diagnostics: std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
    ) -> Result<Self, RelayClientError> {
        let base_url =
            normalize_base_url(&config.base_url, config.allow_insecure_http, &diagnostics)?;
        Ok(Self {
            client,
            config,
            base_url,
            trusted_clerk_issuer_url: None,
            diagnostics,
        })
    }

    pub(super) fn authorized(
        &self,
        request: RequestBuilder,
        headers: &RelayControlPlaneHeaders,
    ) -> RequestBuilder {
        let request = match self.config.bearer_token.as_deref() {
            Some(token) => request.bearer_auth(token),
            None => request,
        };
        request
            .header("x-facets-account-id", headers.facets_account_id.as_str())
            .header("x-facets-device-id", headers.device_id.as_str())
            .header(
                "x-facets-account-public-key",
                headers.account_public_key.as_str(),
            )
    }

    pub(super) fn send_json<T: serde::de::DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<T, RelayClientError> {
        let response = self
            .client
            .exchange(request.timeout(self.config.timeout))
            .map_err(RelayClientError::from_reqwest_transport)?;
        if !response.status().is_success() {
            return Err(identity_assertion_relay_error_from_response(
                response,
                self.config.payload_limits,
            ));
        }
        let declared_length = response.content_length();
        facets_sync::decode_bounded_relay_json(
            response,
            declared_length,
            self.config.payload_limits,
        )
    }

    fn send_optional_json<T: serde::de::DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<Option<T>, RelayClientError> {
        let response = self
            .client
            .exchange(request.timeout(self.config.timeout))
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(identity_assertion_relay_error_from_response(
                response,
                self.config.payload_limits,
            ));
        }
        let declared_length = response.content_length();
        facets_sync::decode_bounded_relay_json(
            response,
            declared_length,
            self.config.payload_limits,
        )
        .map(Some)
    }
}

fn identity_assertion_relay_error_from_response(
    response: reqwest::blocking::Response,
    limits: facets_sync::RelayPayloadLimits,
) -> RelayClientError {
    let status = response.status().as_u16();
    if response
        .content_length()
        .is_some_and(|content_length| content_length > limits.max_response_bytes as u64)
    {
        return RelayClientError::PayloadTooLarge;
    }
    let mut coordinates =
        facets_sync::safe_relay_response_coordinates(response.headers(), response.content_length());
    let mut body = Vec::new();
    let read_result = response
        .take((limits.max_response_bytes as u64).saturating_add(1))
        .read_to_end(&mut body);
    coordinates.body_bytes = match u64::try_from(body.len()) {
        Ok(value) => Some(value),
        Err(std::num::TryFromIntError { .. }) => None,
    };
    if read_result.is_err() || validate_response_limit(body.len(), limits).is_err() {
        return RelayClientError::InvalidErrorResponse {
            status,
            coordinates: Some(coordinates),
        };
    }
    facets_sync::relay_error_from_status_body_with_coordinates(
        status,
        Some(&body),
        Some(coordinates),
    )
}

impl ClerkJwksTrustFetch<RelayClientError> for HttpIdentityAssertionPublicationClient {
    fn fetch_trusted_clerk_jwks(
        &mut self,
        expected_issuer_url: &str,
        diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Vec<u8>, RelayClientError> {
        match self.trusted_clerk_issuer_url.as_deref() {
            Some(configured_issuer_url) => {
                crate::identity::clerk_jwks_trust::fetch_clerk_jwks_from_explicit_origin(
                    &self.client,
                    expected_issuer_url,
                    configured_issuer_url,
                    self.config.payload_limits,
                    diagnostics,
                )
            }
            None => crate::identity::clerk_jwks_trust::fetch_configured_clerk_jwks(
                &self.client,
                expected_issuer_url,
                self.config.payload_limits,
                diagnostics,
            ),
        }
    }
}

impl IdentityAssertionPublicationTransport for HttpIdentityAssertionPublicationClient {
    type Error = RelayClientError;

    fn authenticated_identity_assertion_context(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<RuntimeIdentityAssertionSessionContext, Self::Error> {
        let request = self.client.get(format!(
            "{}/v1/control/identity-assertions/session-context",
            self.base_url
        ));
        let response = self.send_json::<IdentityAssertionSessionContextResponse>(
            self.authorized(request, headers),
        )?;
        Ok(runtime_identity_assertion_session_context(response))
    }

    fn publish_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        upload: RuntimeIdentityAssertionPublicationUpload,
    ) -> Result<RuntimePublishedIdentityAssertion, Self::Error> {
        let body = serde_json::to_vec(&IdentityAssertionPublicationRequest {
            assertion_bytes_base64: STANDARD.encode(&upload.assertion_bytes),
            clerk_key_history_entry_id: upload.clerk_key_history_entry_id,
            clerk_issuer_url: upload.clerk_issuer_url,
            clerk_jwks_snapshot_bytes_base64: STANDARD.encode(upload.clerk_jwks_snapshot_bytes),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let mut url =
            Url::parse(&format!("{}/v1/control/accounts", self.base_url)).map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                    Class::IDENTITY_PUBLICATION_PUBLISH_URL_PARSE,
                    facets_runtime_foundation::UrlFailureSite::ClerkJwksUrlParse.class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .push(&upload.facets_account_id)
            .push("identity-assertion");
        let request = self
            .client
            .put(url)
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let response = self
            .send_json::<IdentityAssertionPublicationResponse>(self.authorized(request, headers))?;
        RuntimePublishedIdentityAssertion::from_relay_response(response)
    }

    fn fetch_identity_assertion(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        facets_account_id: &str,
    ) -> Result<Option<RuntimePublishedIdentityAssertion>, Self::Error> {
        let mut url =
            Url::parse(&format!("{}/v1/control/accounts", self.base_url)).map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                    Class::IDENTITY_PUBLICATION_FETCH_URL_PARSE,
                    facets_runtime_foundation::UrlFailureSite::ClerkJwksUrlParse.class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .push(facets_account_id)
            .push("identity-assertion");
        let request = self.client.get(url);
        let response = self.send_optional_json::<IdentityAssertionPublicationResponse>(
            self.authorized(request, headers),
        )?;
        response
            .map(RuntimePublishedIdentityAssertion::from_relay_response)
            .transpose()
    }

    fn resolve_claim_handle_account(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        recipient_claim_handle: &str,
    ) -> Result<Option<String>, Self::Error> {
        let body = serde_json::to_vec(&ClaimHandleAccountResolutionRequest {
            recipient_claim_handle: recipient_claim_handle.to_string(),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let url = Url::parse(&format!(
            "{}/v1/control/identity-assertions/claim-handle-account",
            self.base_url
        ))
        .map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                Class::IDENTITY_PUBLICATION_RESOLVE_URL_PARSE,
                facets_runtime_foundation::UrlFailureSite::ClerkJwksUrlParse.class(error),
                false,
            );
            RelayClientError::InvalidConfig
        })?;
        let request = self
            .client
            .post(url)
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        Ok(self
            .send_optional_json::<ClaimHandleAccountResolutionResponse>(
                self.authorized(request, headers),
            )?
            .map(|response| response.facets_account_id))
    }
}

impl<H: IdentityRuntimeHost + ?Sized> RuntimeIdentity<'_, H> {
    pub fn load_identity_assertion_publication_snapshot(
        &self,
        account_subject: &str,
    ) -> Result<Option<RuntimeIdentityAssertionPublicationSnapshot>, RuntimeCommandReport> {
        let lock_error_state = self.authority.state();
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeCommandReport::unavailable(
                        lock_error_state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    )
                }
            })?
            .load_identity_assertion_publication_state(account_subject)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                    Class::IDENTITY_PUBLICATION_SNAPSHOT_STORE_READ,
                    {
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                            &error,
                        );
                        store_error_diagnostic_class(&error)
                    },
                    false,
                );
                RuntimeCommandReport::unavailable(
                    lock_error_state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            })
            .map(|state| state.map(identity_assertion_publication_snapshot))
    }

    pub(crate) fn ensure_identity_assertion_publication_intent_for_current_account(
        &self,
    ) -> Result<
        StoredIdentityAssertionPublicationState,
        RuntimeIdentityAssertionPublicationError<RelayClientError>,
    > {
        let binding = self.current_runtime_account_binding()?;
        let headers = self.current_relay_control_plane_headers()?;
        if headers.facets_account_id != binding.account_id {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingMismatch,
                    ),
                ),
            );
        }
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                        crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::StoreUnavailable,
                        ),
                    )
                }
            })?
            .ensure_identity_assertion_publication_intent(NewIdentityAssertionPublicationIntent {
                account_subject: binding.account_id,
                device_id: headers.device_id,
            })
            .map_err(RuntimeIdentityAssertionPublicationError::Store)
    }

    fn pending_link_countersignature<E>(
        &self,
        account_subject: &str,
    ) -> Result<
        facets_store::PendingLinkCountersignature,
        RuntimeIdentityAssertionPublicationError<E>,
    > {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                        crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::StoreUnavailable,
                        ),
                    )
                }
            })?
            .load_identity_assertion_publication_state(account_subject)
            .map_err(RuntimeIdentityAssertionPublicationError::Store)?
            .and_then(|state| state.pending_countersignature)
            .ok_or(RuntimeIdentityAssertionPublicationError::Gated(
                facets_sync::Gate::AccountNotLinked,
            ))
    }

    pub fn process_pending_identity_assertion_publication_against_configured_relay(
        &self,
        now_unix_ms: u64,
    ) -> RuntimeIdentityAssertionPublicationProcessReport {
        let intent = match self.ensure_identity_assertion_publication_intent_for_current_account() {
            Ok(intent) => intent,
            Err(error) => return identity_assertion_publication_unavailable(self, &error),
        };
        if let Some(report) =
            self.identity_assertion_publication_without_attempt(&intent, now_unix_ms)
        {
            return report;
        }
        let mut client = match self.configured_identity_assertion_publication_transport() {
            Ok(client) => client,
            Err(error) => {
                return self.settle_identity_assertion_publication_failure(
                    &intent,
                    &error,
                    now_unix_ms,
                );
            }
        };
        match self.publish_local_countersigned_identity_assertion_with_transport(&mut client) {
            Ok((_, sent)) => self.mark_identity_assertion_publication_published_report(
                &intent.account_subject,
                &sent,
                now_unix_ms,
                facets_sync::settle_attempt(
                    facets_sync::AttemptReport::NotPrepared(
                        facets_sync::RetryReason::LocalStoreFailure,
                    ),
                    intent.attempt_count,
                    now_unix_ms,
                )
                .and_then(|settlement| settlement.next_attempt_unix_ms),
            ),
            Err(error) => {
                if let RuntimeIdentityAssertionPublicationError::RelayConfig(relay_error)
                | RuntimeIdentityAssertionPublicationError::Transport(relay_error) = &error
                {
                    self.host.record_runtime_relay_failure(
                        "identity-assertion-publication",
                        crate::RuntimeDiagnosticStage::PUBLISH,
                        relay_error,
                    );
                }
                self.settle_identity_assertion_publication_failure(&intent, &error, now_unix_ms)
            }
        }
    }

    fn identity_assertion_publication_without_attempt(
        &self,
        intent: &StoredIdentityAssertionPublicationState,
        now_unix_ms: u64,
    ) -> Option<RuntimeIdentityAssertionPublicationProcessReport> {
        let unchanged =
            |command: RuntimeCommandReport| RuntimeIdentityAssertionPublicationProcessReport {
                command,
                publication_state: Some(identity_assertion_publication_snapshot(intent.clone())),
                state_changed: false,
                next_attempt_unix_ms: intent.next_attempt_unix_ms,
            };
        if intent.status == IdentityAssertionPublicationStatus::Published {
            return Some(unchanged(RuntimeCommandReport::applied(
                self.authority.state(),
            )));
        }
        if let Err(gate) = self.identity_assertion_publication_link_gate::<RelayClientError>(intent)
        {
            let reason = gate.reason();
            if intent.status == IdentityAssertionPublicationStatus::Failed
                && intent.next_attempt_unix_ms.is_none()
                && intent.last_error_reason.as_deref() == Some(reason)
            {
                return Some(unchanged(RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    gate.public_class(),
                )));
            }
            return Some(self.settle_identity_assertion_publication_failure(
                intent,
                &gate,
                now_unix_ms,
            ));
        }
        match intent.next_attempt_unix_ms {
            Some(next_attempt_unix_ms) if next_attempt_unix_ms > now_unix_ms => {
                Some(unchanged(RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                )))
            }
            _ => None,
        }
    }

    fn identity_assertion_publication_link_gate<E>(
        &self,
        intent: &StoredIdentityAssertionPublicationState,
    ) -> Result<(), RuntimeIdentityAssertionPublicationError<E>> {
        let not_linked =
            || RuntimeIdentityAssertionPublicationError::Gated(facets_sync::Gate::AccountNotLinked);
        let pending = intent
            .pending_countersignature
            .as_ref()
            .ok_or_else(not_linked)?;
        if pending.compact_jws_token.is_none() {
            return Err(not_linked());
        }
        if pending.authority_generation
            != self.current_account_authority_generation(&intent.account_subject)?
        {
            return Err(not_linked());
        }
        Ok(())
    }

    fn settle_identity_assertion_publication_failure(
        &self,
        intent: &StoredIdentityAssertionPublicationState,
        error: &RuntimeIdentityAssertionPublicationError<RelayClientError>,
        now_unix_ms: u64,
    ) -> RuntimeIdentityAssertionPublicationProcessReport {
        let next_attempt_unix_ms = identity_assertion_publication_attempt_report(error)
            .and_then(|report| {
                facets_sync::settle_attempt(report, intent.attempt_count, now_unix_ms)
            })
            .and_then(|settlement| settlement.next_attempt_unix_ms);
        self.mark_identity_assertion_publication_failed_report(
            &intent.account_subject,
            error,
            next_attempt_unix_ms,
        )
    }

    fn mark_identity_assertion_publication_failed_report<
        E: IdentityAssertionPublicationTransportError,
    >(
        &self,
        account_subject: &str,
        error: &RuntimeIdentityAssertionPublicationError<E>,
        next_attempt_unix_ms: Option<u64>,
    ) -> RuntimeIdentityAssertionPublicationProcessReport {
        let lock_error_state = self.authority.state();
        match self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeCommandReport::unavailable(
                        lock_error_state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    )
                }
            })
            .and_then(|mut store| {
                store
                    .mark_identity_assertion_publication_failed(
                        account_subject,
                        &identity_publication_stored_reason(error),
                        next_attempt_unix_ms,
                    )
                    .map_err(|error| {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                            Class::IDENTITY_PUBLICATION_MARK_FAILED_STORE_WRITE,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                                    &error,
                                );
                                store_error_diagnostic_class(&error)
                            },
                            false,
                        );
                        RuntimeCommandReport::unavailable(
                            lock_error_state,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        )
                    })
            }) {
            Ok(state) => {
                let command_reason =
                    identity_assertion_publication_command_reason(error.public_class());
                if command_reason == crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE {
                    report_identity_assertion_failure(
                        self,
                        error.diagnostic_class(),
                        error.public_class(),
                    );
                }
                RuntimeIdentityAssertionPublicationProcessReport {
                    command: RuntimeCommandReport::unavailable(
                        self.authority.state(),
                        command_reason,
                    ),
                    publication_state: Some(identity_assertion_publication_snapshot(state)),
                    state_changed: true,
                    next_attempt_unix_ms,
                }
            }
            Err(command) => RuntimeIdentityAssertionPublicationProcessReport {
                command,
                publication_state: None,
                state_changed: false,
                next_attempt_unix_ms,
            },
        }
    }

    fn mark_identity_assertion_publication_published_report(
        &self,
        account_subject: &str,
        sent: &facets_store::PendingLinkCountersignature,
        now_unix_ms: u64,
        retry_when_unrecorded_unix_ms: Option<u64>,
    ) -> RuntimeIdentityAssertionPublicationProcessReport {
        let lock_error_state = self.authority.state();
        match self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeCommandReport::unavailable(
                        lock_error_state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    )
                }
            })
            .and_then(|mut store| {
                store
                    .mark_identity_assertion_publication_published(
                        account_subject,
                        Some(sent.link_challenge_id.as_str()),
                        sent.compact_jws_token.as_deref(),
                    )
                    .map_err(|error| {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                            Class::IDENTITY_PUBLICATION_MARK_PUBLISHED_STORE_WRITE,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                                    &error,
                                );
                                store_error_diagnostic_class(&error)
                            },
                            false,
                        );
                        RuntimeCommandReport::unavailable(
                            lock_error_state,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        )
                    })
            }) {
            Ok(Some(state)) => RuntimeIdentityAssertionPublicationProcessReport {
                command: RuntimeCommandReport::applied(self.authority.state()),
                publication_state: Some(identity_assertion_publication_snapshot(state)),
                state_changed: true,
                next_attempt_unix_ms: None,
            },
            Ok(None) => RuntimeIdentityAssertionPublicationProcessReport {
                command: RuntimeCommandReport::applied(self.authority.state()),
                publication_state: None,
                state_changed: false,
                next_attempt_unix_ms: Some(now_unix_ms),
            },
            Err(command) => RuntimeIdentityAssertionPublicationProcessReport {
                command,
                publication_state: None,
                state_changed: false,
                next_attempt_unix_ms: retry_when_unrecorded_unix_ms,
            },
        }
    }

    pub fn fetch_published_countersigned_identity_assertion_with_transport<T>(
        &self,
        transport: &mut T,
        account_subject: &str,
    ) -> Result<Vec<u8>, RuntimeIdentityAssertionPublicationError<T::Error>>
    where
        T: IdentityAssertionPublicationTransport + ?Sized,
    {
        let account_subject = account_subject.trim();
        if account_subject.is_empty() {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionRequired,
                    ),
                ),
            );
        }
        let headers = self.current_relay_control_plane_headers()?;
        let publication = transport
            .fetch_identity_assertion(&headers, account_subject)
            .map_err(RuntimeIdentityAssertionPublicationError::Transport)?
            .ok_or(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionRequired,
                    ),
                ),
            )?;
        if publication.facets_account_id != account_subject {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionInvalid,
                    ),
                ),
            );
        }
        let captured_at_unix_ms = u64::try_from(publication.published_at_unix_ms).map_err(
            |std::num::TryFromIntError { .. }| {
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionInvalid,
                    ),
                )
            },
        )?;
        let verified = self.verify_or_establish_clerk_trust(
            transport,
            &publication.assertion_bytes,
            &publication.clerk_issuer_url,
            &publication.clerk_key_history_entry_id,
            &publication.clerk_jwks_snapshot_bytes,
            captured_at_unix_ms,
        )?;
        if verified.facets_account_id != publication.facets_account_id {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionInvalid,
                    ),
                ),
            );
        }
        Ok(publication.assertion_bytes)
    }

    pub fn countersigned_identity_assertion_bytes_for_runtime(
        &self,
        account_subject: &str,
    ) -> Result<Vec<u8>, RuntimeIdentityAssertionPublicationError<RelayClientError>> {
        if let Some(assertion_bytes) = self
            .identity_assertion_source
            .countersigned_identity_assertion(account_subject)
        {
            return Ok(assertion_bytes);
        }
        let configured = match self.host.configured_cloud_relay_config_for_sync_context() {
            Ok(configured) => configured,
            Err(crate::RuntimeCloudRelayConfigError::MissingRelayConfig) => {
                return Err(
                    RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                        crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::IdentityAssertionRequired,
                        ),
                    ),
                );
            }
            Err(error) => {
                return Err(identity_assertion_error_from_cloud_relay_config_error(
                    error,
                ))
            }
        };
        std::thread::scope(|scope| {
            scope
                .spawn(move || {
                    let client = self
                        .host
                        .relay_blocking_http_client()
                        .and_then(|client| {
                            HttpIdentityAssertionPublicationClient::new(
                                configured.relay_config,
                                client,
                                std::sync::Arc::clone(self.diagnostics),
                            )
                        })
                        .map_err(RuntimeIdentityAssertionPublicationError::RelayConfig)?;
                    let mut client = CloudSessionFencedSyncTransport::new(
                        std::sync::Arc::clone(self.cloud_session_authority),
                        configured.cloud_session_fence,
                        client,
                    );
                    self.fetch_published_countersigned_identity_assertion_with_transport(
                        &mut client,
                        account_subject,
                    )
                })
                .join()
                .unwrap_or_else(|_| {
                    Err(RuntimeIdentityAssertionPublicationError::Transport(
                        RelayClientError::Transport(
                            "identity-assertion-fetch-worker-join-failed".into(),
                        ),
                    ))
                })
        })
    }

    pub(crate) fn publish_local_countersigned_identity_assertion_with_transport<T>(
        &self,
        transport: &mut T,
    ) -> Result<
        (
            RuntimePublishedIdentityAssertion,
            facets_store::PendingLinkCountersignature,
        ),
        RuntimeIdentityAssertionPublicationError<T::Error>,
    >
    where
        T: IdentityAssertionPublicationTransport + ?Sized,
    {
        let binding = self.current_runtime_account_binding()?;
        let pending = self.pending_link_countersignature(&binding.account_id)?;
        let prepared =
            self.prepare_countersigned_identity_assertion_with_transport(transport, &pending)?;
        let published = transport
            .publish_identity_assertion(&prepared.headers, prepared.upload)
            .map_err(RuntimeIdentityAssertionPublicationError::Transport)?;
        if published.assertion_sha256 != prepared.assertion_sha256 {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionInvalid,
                    ),
                ),
            );
        }
        Ok((published, pending))
    }

    pub fn verify_link_countersignature_against_configured_relay(
        &self,
        pending: &facets_store::PendingLinkCountersignature,
    ) -> Result<(), RuntimeIdentityAssertionPublicationError<RelayClientError>> {
        let verified = self
            .configured_identity_assertion_publication_transport()
            .and_then(|mut transport| {
                self.prepare_countersigned_identity_assertion_with_transport(
                    &mut transport,
                    pending,
                )
            });
        match verified {
            Err(error) if link_countersignature_decided_bad(&error) => Err(error),
            Err(unfinished) => {
                record_identity_assertion_acquisition_failure(
                    self,
                    "identity-link-verification",
                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                    &unfinished,
                );
                Ok(())
            }
            Ok(_) => Ok(()),
        }
    }

    fn configured_identity_assertion_publication_transport(
        &self,
    ) -> Result<
        CloudSessionFencedSyncTransport<HttpIdentityAssertionPublicationClient>,
        RuntimeIdentityAssertionPublicationError<RelayClientError>,
    > {
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(identity_assertion_error_from_cloud_relay_config_error)?;
        let client = self
            .host
            .relay_blocking_http_client()
            .and_then(|client| {
                HttpIdentityAssertionPublicationClient::new(
                    configured.relay_config,
                    client,
                    std::sync::Arc::clone(self.diagnostics),
                )
            })
            .map_err(|error| {
                self.host.record_runtime_relay_failure(
                    "identity-assertion-publication",
                    crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                    &error,
                );
                RuntimeIdentityAssertionPublicationError::RelayConfig(error)
            })?;
        Ok(CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(self.cloud_session_authority),
            configured.cloud_session_fence,
            client,
        ))
    }

    fn prepare_countersigned_identity_assertion_with_transport<T>(
        &self,
        transport: &mut T,
        pending: &facets_store::PendingLinkCountersignature,
    ) -> Result<
        PreparedIdentityAssertionPublication,
        RuntimeIdentityAssertionPublicationError<T::Error>,
    >
    where
        T: IdentityAssertionPublicationTransport + ?Sized,
    {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(RuntimeIdentityAssertionPublicationError::RemoteAuthority)?;
        let binding = self.current_runtime_account_binding()?;
        let headers = self.current_relay_control_plane_headers()?;
        if headers.facets_account_id != binding.account_id {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingMismatch,
                    ),
                ),
            );
        }
        let Some(compact_jws_token) = pending.compact_jws_token.as_deref() else {
            return Err(RuntimeIdentityAssertionPublicationError::Gated(
                facets_sync::Gate::AccountNotLinked,
            ));
        };
        let authority_generation =
            self.current_account_authority_generation(&binding.account_id)?;
        if pending.authority_generation != authority_generation {
            return Err(RuntimeIdentityAssertionPublicationError::Gated(
                facets_sync::Gate::AccountNotLinked,
            ));
        }
        let issuer_url =
            facets_crypto::clerk_counter_jwt_issuer_url_from_compact_token(compact_jws_token)
                .map_err(|error| {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                        Class::IDENTITY_PUBLICATION_EXTRACT_ISSUER,
                        Class::invite_upload_identity_crypto_diagnostic_class(error),
                        false,
                    );
                    RuntimeIdentityAssertionPublicationError::Gated(
                        facets_sync::Gate::AccountNotLinked,
                    )
                })?;
        let context = transport
            .authenticated_identity_assertion_context(&headers)
            .map_err(RuntimeIdentityAssertionPublicationError::Transport)?;
        if context.facets_account_id != binding.account_id || context.device_id != headers.device_id
        {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingMismatch,
                    ),
                ),
            );
        }
        if pending.clerk_subject_id != context.clerk_subject_id {
            return Err(RuntimeIdentityAssertionPublicationError::Gated(
                facets_sync::Gate::AccountNotLinked,
            ));
        }
        let issued_at_unix_ms = pending.issued_at_unix_ms;
        let self_signed = self
            .host
            .with_host_local_root(|local_root| {
                issue_self_signed_identity_assertion(
                    local_root,
                    IdentityAssertionIssueRequest {
                        facets_account_id: binding.account_id.clone(),
                        clerk_subject_id: pending.clerk_subject_id.clone(),
                        authority_generation,
                        issued_at_unix_ms,
                    },
                )
            })
            .map_err(|report| {
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(crate::SecurityFailureCode::HostLocalRoot(
                        report.reason,
                    )),
                )
            })?
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                    Class::IDENTITY_PUBLICATION_ISSUE_SELF_SIGNED,
                    Class::invite_upload_identity_crypto_diagnostic_class(error),
                    false,
                );
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionInvalid,
                    ),
                )
            })?;
        let archived_jwks_snapshot =
            crate::identity::clerk_jwks_trust::archived_jwks_snapshot_holding_signing_key(
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                    .map_err(RuntimeIdentityAssertionPublicationError::Store)?
                    .as_mut(),
                compact_jws_token,
            )
            .map_err(RuntimeIdentityAssertionPublicationError::Store)?;
        let jwks_snapshot_bytes = match archived_jwks_snapshot {
            Some(snapshot) => snapshot,
            None => transport
                .fetch_trusted_clerk_jwks(&issuer_url, self.diagnostics)
                .map_err(RuntimeIdentityAssertionPublicationError::Transport)?,
        };
        let issue = RuntimeClerkCountersignatureIssue {
            countersignature: facets_crypto::clerk_counter_jwt_field_from_compact_token(
                compact_jws_token,
                &jwks_snapshot_bytes,
            )
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                    Class::IDENTITY_PUBLICATION_EXTRACT_COUNTERSIGNATURE,
                    Class::invite_upload_identity_crypto_diagnostic_class(error),
                    false,
                );
                RuntimeIdentityAssertionPublicationError::Gated(facets_sync::Gate::AccountNotLinked)
            })?,
            jwks_snapshot_bytes,
        };
        let countersigned = self
            .host
            .with_host_local_root(|local_root| {
                attach_clerk_countersignature_to_identity_assertion(
                    local_root,
                    &self_signed,
                    issue.countersignature.clone(),
                )
            })
            .map_err(|report| {
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(crate::SecurityFailureCode::HostLocalRoot(
                        report.reason,
                    )),
                )
            })?
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                    Class::IDENTITY_PUBLICATION_ATTACH_COUNTERSIGNATURE,
                    Class::invite_upload_identity_crypto_diagnostic_class(error),
                    false,
                );
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionInvalid,
                    ),
                )
            })?;
        let verified = self.verify_or_establish_clerk_trust(
            transport,
            &countersigned,
            &issue.countersignature.issuer_url,
            &issue.countersignature.key_history_entry_id,
            &issue.jwks_snapshot_bytes,
            issued_at_unix_ms,
        )?;
        if verified.facets_account_id != binding.account_id
            || verified.clerk_subject_id != context.clerk_subject_id
            || verified.verified_email != context.clerk_verified_email
            || verified.authority_generation != authority_generation
        {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::IdentityAssertionInvalid,
                    ),
                ),
            );
        }
        Ok(PreparedIdentityAssertionPublication {
            assertion_sha256: facets_crypto::identity_assertion_sha256_hex(&countersigned),
            upload: RuntimeIdentityAssertionPublicationUpload {
                facets_account_id: binding.account_id.clone(),
                assertion_bytes: countersigned,
                clerk_key_history_entry_id: issue.countersignature.key_history_entry_id.clone(),
                clerk_issuer_url: issue.countersignature.issuer_url.clone(),
                clerk_jwks_snapshot_bytes: issue.jwks_snapshot_bytes,
            },
            headers,
        })
    }

    fn verify_or_establish_clerk_trust<T>(
        &self,
        transport: &mut T,
        assertion_bytes: &[u8],
        issuer_url: &str,
        key_history_entry_id: &str,
        presented_jwks_snapshot_bytes: &[u8],
        captured_at_unix_ms: u64,
    ) -> Result<
        facets_crypto::VerifiedIdentityAssertion,
        RuntimeIdentityAssertionPublicationError<T::Error>,
    >
    where
        T: IdentityAssertionPublicationTransport + ?Sized,
    {
        let locally_verified = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return Err(
                        RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                            crate::SyncGateRefusal::Security(
                                crate::SecurityFailureCode::StoreUnavailable,
                            ),
                        ),
                    )
                }
            };
            crate::identity::clerk_jwks_trust::verify_archived_identity_assertion(
                store.as_mut(),
                assertion_bytes,
                None,
            )
            .map_or_else(
                |error| {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                        Class::IDENTITY_PUBLICATION_VERIFY_ARCHIVED_FALLBACK,
                        Class::invite_upload_archived_identity_diagnostic_class(&error),
                        false,
                    );
                    None
                },
                Some,
            )
        };
        if let Some(verified) = locally_verified {
            return Ok(verified);
        }
        let trusted_jwks = transport
            .fetch_trusted_clerk_jwks(issuer_url, self.diagnostics)
            .map_err(RuntimeIdentityAssertionPublicationError::Transport)?;
        crate::identity::clerk_jwks_trust::verify_and_archive_identity_assertion_from_clerk(
            self.diagnostics,
            self.store,
            assertion_bytes,
            issuer_url,
            key_history_entry_id,
            presented_jwks_snapshot_bytes,
            &trusted_jwks,
            captured_at_unix_ms,
        )
        .map_err(|error| {
            record_clerk_jwks_trust_failure(
                self,
                "identity-assertion-publication",
                crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                &error,
            );
            RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::IdentityAssertionInvalid,
                ),
            )
        })
    }

    fn current_runtime_account_binding<E>(
        &self,
    ) -> Result<
        crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        RuntimeIdentityAssertionPublicationError<E>,
    > {
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::RuntimeAccountBindingUnavailable,
                )
            })?
            .clone()
            .ok_or(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                ),
            )?;
        if binding.account_id.trim().is_empty() || binding.vault_id.trim().is_empty() {
            return Err(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::InvalidAccountBinding,
                ),
            );
        }
        Ok(binding)
    }

    pub fn current_relay_control_plane_headers<E>(
        &self,
    ) -> Result<RelayControlPlaneHeaders, RuntimeIdentityAssertionPublicationError<E>> {
        let binding = self.current_runtime_account_binding()?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::Security(crate::SecurityFailureCode::StoreUnavailable),
                )
            }
        })?;
        let record = store
            .load_local_account_bootstrap_record(&binding.account_id)
            .map_err(RuntimeIdentityAssertionPublicationError::Store)?
            .ok_or(
                RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                    crate::SyncGateRefusal::AccountBootstrapRequired,
                ),
            )?;
        let account_public_key = record.binding_public_key_base64.ok_or(
            RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                crate::SyncGateRefusal::BindingStatementRequired,
            ),
        )?;
        Ok(RelayControlPlaneHeaders {
            facets_account_id: binding.account_id,
            device_id: record.device_id,
            account_public_key,
        })
    }

    fn current_account_authority_generation<E>(
        &self,
        account_subject: &str,
    ) -> Result<u64, RuntimeIdentityAssertionPublicationError<E>> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                        crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::StoreUnavailable,
                        ),
                    )
                }
            })?
            .load_account_authority_generation(account_subject)
            .map_err(RuntimeIdentityAssertionPublicationError::Store)
    }
}

fn identity_assertion_publication_unavailable<H: IdentityRuntimeHost + ?Sized>(
    runtime: &RuntimeIdentity<'_, H>,
    error: &RuntimeIdentityAssertionPublicationError<RelayClientError>,
) -> RuntimeIdentityAssertionPublicationProcessReport {
    let reason = error.public_class();
    runtime.diagnostics.record_runtime_local_failure(
        "identity-assertion-publication",
        crate::RuntimeDiagnosticStage::IDENTITY_PUBLICATION_INTENT,
        error.diagnostic_class(),
        reason == crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
    );
    RuntimeIdentityAssertionPublicationProcessReport {
        command: RuntimeCommandReport::unavailable(runtime.authority.state(), reason),
        publication_state: None,
        state_changed: false,
        next_attempt_unix_ms: None,
    }
}

fn link_countersignature_decided_bad(
    error: &RuntimeIdentityAssertionPublicationError<RelayClientError>,
) -> bool {
    matches!(
        error,
        RuntimeIdentityAssertionPublicationError::Gated(_)
            | RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::IdentityAssertionInvalid
                        | crate::SecurityFailureCode::AccountBindingMismatch,
                ),
            )
    )
}

fn identity_assertion_publication_attempt_report(
    error: &RuntimeIdentityAssertionPublicationError<RelayClientError>,
) -> Option<facets_sync::AttemptReport> {
    use facets_sync::{AttemptReport, RetryReason};
    match error {
        RuntimeIdentityAssertionPublicationError::Gated(_) => None,
        RuntimeIdentityAssertionPublicationError::Transport(_) if error.relay_unreachable() => {
            Some(AttemptReport::RelayUnreachable)
        }
        RuntimeIdentityAssertionPublicationError::Transport(_) => Some(AttemptReport::RelayRefused),
        RuntimeIdentityAssertionPublicationError::Store(_) => {
            Some(AttemptReport::NotPrepared(RetryReason::LocalStoreFailure))
        }
        RuntimeIdentityAssertionPublicationError::RelayConfig(_)
        | RuntimeIdentityAssertionPublicationError::RemoteAuthority(_)
        | RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(_) => {
            Some(AttemptReport::NotPrepared(RetryReason::LocalPreparation))
        }
    }
}

fn is_local_store_unavailable(reason: Class) -> bool {
    matches!(
        reason,
        Class::STORE_UNAVAILABLE
            | Class::Io(crate::IoFailureSite::SecurityVaultRecoveryIo, _)
            | Class::SECURITY_BOOTSTRAP_INTERRUPTED_DATABASE_REMOVE
            | Class::SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_OPEN
            | Class::SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_READ
            | Class::SECURITY_BOOTSTRAP_TRANSFER_DIRECTORY_CREATE
            | Class::SECURITY_BOOTSTRAP_TRANSFER_BOOTSTRAP_SIDECAR_MOVE
            | Class::SECURITY_BOOTSTRAP_TRANSFER_STAGING_INSTALL
            | Class::SECURITY_BOOTSTRAP_SET_ASIDE_DIRECTORY_CREATE
            | Class::SECURITY_BOOTSTRAP_SET_ASIDE_FILES_MOVE
            | Class::SECURITY_BOOTSTRAP_SET_ASIDE_VAULT_MOVE
            | Class::SECURITY_BOOTSTRAP_START_OVER_REQUEST_WRITE
            | Class::SECURITY_BOOTSTRAP_START_OVER_REQUEST_READ
            | Class::SECURITY_BOOTSTRAP_START_OVER_REQUEST_REMOVE
            | Class::SECURITY_BOOTSTRAP_EARLIER_VAULT_FILES_REMOVE
            | Class::SECURITY_CURRENT_DEVICE_KEY_PACKAGE_SAVE
            | Class::SECURITY_RECOVERY_NOTICE_RELAY_CONFIG
            | Class::SECURITY_RECOVERY_NOTICE_REQUEST_FENCE
            | Class::SECURITY_RECOVERY_NOTICE_ENQUEUE
            | Class::SECURITY_REMOTE_ACCOUNT_VERIFICATION
            | Class::SECURITY_DELIVERED_CLAIM_INVITE_LOAD
            | Class::SECURITY_DELIVERED_CLAIM_ACCOUNT_KEY_LOAD
            | Class::SECURITY_DELIVERED_CLAIM_ACCOUNT_GENERATION_LOAD
            | Class::SECURITY_DELIVERED_CLAIM_PIN_LOAD
            | Class::SECURITY_DELIVERED_CLAIM_PIN_WRITE
            | Class::SECURITY_DELIVERED_CLAIM_BOOTSTRAP_MARKER_LOAD
            | Class::SECURITY_MANUAL_BEGIN_PIN_LOAD
            | Class::SECURITY_MANUAL_CONSUMED_PIN_WRITE
            | Class::SECURITY_MANUAL_CONFIRM_PIN_LOAD
            | Class::SECURITY_PRODUCT_JOIN_ATTENTION_LOAD
            | Class::INVITE_UPLOAD_SECURITY_PREADMISSION_ASSERTION_RELAY_CLIENT
            | Class::INVITE_UPLOAD_SECURITY_PREADMISSION_INVITE_RELAY_CLIENT
            | Class::SECURITY_NATIVE_HANDOFF_LIVE_AUTHORITY
            | Class::SECURITY_HOME_AUTHORIZED_GRANTS_LOAD
            | Class::SECURITY_FIXTURE_KEYING_GROUP_RELOAD
            | Class::SECURITY_GRANT_AUTHORITY_RECORD_LOAD
            | Class::SECURITY_PROVISIONED_PLATFORM_KEY_FIELD
            | Class::SECURITY_LINK_PUBLICATION_INTENT
            | Class::SECURITY_LINK_PUBLICATION_STATE_LOAD
            | Class::SECURITY_RECOVERY_BOOTSTRAP_RECORD_WRITE
            | Class::SECURITY_PROFILE_MANIFEST_APPLY
            | Class::SECURITY_PROFILE_MANIFEST_COMMIT
            | Class::SECURITY_PROFILE_MANIFEST_STAGE
            | Class::SECURITY_UNLOCK_BINDING_MANIFEST_APPLY
            | Class::SECURITY_UNLOCK_BINDING_MANIFEST_COMMIT
            | Class::SECURITY_LOCKED_BOOTSTRAP_PROFILE_LOAD
            | Class::SECURITY_LOCKED_BOOTSTRAP_MANIFEST_LOAD
            | Class::SECURITY_UNLOCK_BINDING_MANIFEST_STAGE
            | Class::SECURITY_INVITE_MATERIALIZATION_INVITE_LOAD
            | Class::SECURITY_INVITE_MATERIALIZATION_RELAY_LOAD
            | Class::SECURITY_INVITE_MATERIALIZATION_CAPABILITY_LOAD
            | Class::SECURITY_DELIVERED_INVITE_RECHECK_LOAD
            | Class::SECURITY_DELIVERED_RELAY_RECHECK_LOAD
            | Class::SECURITY_CLAIM_LIVE_AUTHORITY_LOAD
            | Class::SECURITY_CLAIM_LIVE_SYNC_AUTHORITY_LOAD
            | Class::SECURITY_CLAIM_PREPARATION_INVITE_LOAD
            | Class::SECURITY_CLAIM_PREPARATION_RESULT_LOAD
            | Class::SECURITY_CLAIM_PREPARATION_CAPABILITY_LOAD
            | Class::SECURITY_CLAIM_PREPARATION_SYNC_AUTHORITY_LOAD
            | Class::SECURITY_CLAIM_PREPARATION_KEYING_LOAD
            | Class::SECURITY_INVITE_ISSUANCE_BOOTSTRAP_LOAD
            | Class::SECURITY_INVITE_ISSUANCE_PRUNE
            | Class::SECURITY_INVITE_ENVELOPE_RECORD_LOAD
            | Class::SECURITY_INVITE_CLAIM_RECORD_LOAD
            | Class::SECURITY_INVITE_RESULT_RECORD_LOAD
            | Class::SECURITY_MANUAL_VERIFICATION_STORE_OPEN
            | Class::SECURITY_VAULT_UNLOCK_ONBOARDING_LOAD
            | Class::SECURITY_PROVIDER_RESTORE_PENDING_MANIFEST_LOAD
            | Class::SECURITY_PROVIDER_RESTORE_MANIFEST_LOAD
            | Class::SECURITY_EXIT_NOTIFICATIONS_LOAD
            | Class::SECURITY_EXIT_CLEANUP_MARKER_WRITE
            | Class::SECURITY_LOCKED_BOOTSTRAP_PENDING_MANIFEST_LOAD
            | Class::VAULT_BOOTSTRAP_PROVISION_STAGE_POISONED
            | Class::VAULT_BOOTSTRAP_PROVISION_COMMIT_POISONED
            | Class::VAULT_BOOTSTRAP_RECOVERY_GENERATION_READ_POISONED
            | Class::VAULT_BOOTSTRAP_UNLOCK_MANIFEST_READ_POISONED
            | Class::VAULT_BOOTSTRAP_UNLOCK_GENERATION_COMMIT_POISONED
            | Class::VAULT_BOOTSTRAP_RECOVERY_SNAPSHOT_READ_POISONED
            | Class::VAULT_BOOTSTRAP_PHRASE_VERIFICATION_READ_POISONED
            | Class::VAULT_BOOTSTRAP_FRESH_RECOVERY_GENERATION_READ_POISONED
            | Class::VAULT_BOOTSTRAP_FRESH_RECOVERY_COMMIT_POISONED
            | Class::MAIN_STORE_PUBLISH_POISONED
            | Class::MAIN_STORE_PUBLISH_NOT_INSTALLED
            | Class::MAIN_STORE_TRANSITION_ALREADY_UNLOCKED
            | Class::MAIN_STORE_TRANSITION_ALREADY_ACTIVE
            | Class::MAIN_STORE_TRANSITION_POISONED
            | Class::MAIN_STORE_TRANSITION_OPENER_MISSING
            | Class::MAIN_STORE_TRANSITION_GATE_BUSY
            | Class::MAIN_STORE_TRANSITION_NOT_ACTIVE
            | Class::MAIN_STORE_POISONED
            | Class::MAIN_STORE_NOT_INSTALLED
            | Class::UNLOCK_KEY_BINDING_BOOTSTRAP_LOCK_POISONED
            | Class::ONBOARDING_PROFILE_BOOTSTRAP_LOCK_POISONED
            | Class::ONBOARDING_RECOVERY_WRAP_BOOTSTRAP_LOCK_POISONED
            | Class::ONBOARDING_RECOVERY_WRAP_FINALIZE_LOCK_POISONED
            | Class::ACCOUNT_RECOVERY_DISCARD_STORE_POISONED
            | Class::ACCOUNT_RECOVERY_PREPARE_STORE_POISONED
            | Class::ACCOUNT_RECOVERY_PREPARE_STAGE_STORE_POISONED
    )
}

fn identity_assertion_publication_command_reason(reason: Class) -> Class {
    match reason {
        Class::ACCOUNT_BINDING_MISMATCH
        | Class::ACCOUNT_BINDING_REQUIRED
        | Class::ACCOUNT_BOOTSTRAP_REQUIRED
        | Class::BINDING_STATEMENT_REQUIRED
        | Class::COUNTERSIGNATURE_REQUIRED
        | Class::IDENTITY_ASSERTION_INVALID
        | Class::IDENTITY_ASSERTION_REQUIRED
        | Class::LOCAL_UNLOCK_REQUIRED
        | Class::RELAY_CONFIG_INVALID
        | Class::SYSTEM_TIME_UNAVAILABLE => reason,
        Class::SECURITY_FIXTURE_ACCOUNT_KEY_LOAD => Class::ACCOUNT_BINDING_REQUIRED,
        Class::SECURITY_LINK_PENDING_REQUEST_WRITE => Class::IDENTITY_ASSERTION_INVALID,
        Class::SECURITY_LINK_COUNTERSIGNATURE_WRITE => Class::COUNTERSIGNATURE_REQUIRED,
        reason if is_local_store_unavailable(reason) => Class::STORE_UNAVAILABLE,
        _ => Class::RELAY_UNAVAILABLE,
    }
}

pub fn record_identity_assertion_acquisition_failure<H: IdentityRuntimeHost + ?Sized>(
    runtime: &RuntimeIdentity<'_, H>,
    operation: &'static str,
    stage: crate::RuntimeDiagnosticStage,
    error: &RuntimeIdentityAssertionPublicationError<RelayClientError>,
) {
    match error {
        RuntimeIdentityAssertionPublicationError::RelayConfig(error)
        | RuntimeIdentityAssertionPublicationError::Transport(error) => {
            runtime
                .host
                .record_runtime_relay_failure(operation, stage, error);
        }
        RuntimeIdentityAssertionPublicationError::Store(error) => {
            let error = crate::RuntimeStoreAccessError::Store(error.clone());
            runtime.diagnostics.record_runtime_local_failure(
                operation,
                stage,
                {
                    runtime
                        .diagnostics
                        .record_store_access_error_causes(stage, &error);
                    error.diagnostic_class()
                },
                error.diagnostic_retryable(),
            );
        }
        RuntimeIdentityAssertionPublicationError::RemoteAuthority(error) => {
            let error_class = error.diagnostic_class();
            runtime.diagnostics.record_runtime_local_failure(
                operation,
                stage,
                error_class,
                error.sync_progress_diagnostic_retryable().unwrap_or(false),
            );
        }
        RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(reason) => {
            record_identity_assertion_reason(
                runtime,
                operation,
                stage,
                reason.diagnostic_class(),
                reason.public_class(),
            );
        }
        RuntimeIdentityAssertionPublicationError::Gated(facets_sync::Gate::AccountNotLinked) => {
            runtime.diagnostics.record_runtime_local_failure(
                operation,
                stage,
                crate::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED,
                true,
            );
        }
    }
}

pub(crate) fn record_clerk_jwks_trust_failure<H: IdentityRuntimeHost + ?Sized>(
    runtime: &RuntimeIdentity<'_, H>,
    operation: &'static str,
    stage: crate::RuntimeDiagnosticStage,
    error: &crate::identity::clerk_jwks_trust::ClerkJwksTrustError,
) {
    let (error_class, retryable) =
        crate::identity::clerk_jwks_trust::clerk_jwks_trust_diagnostic(error);
    runtime
        .diagnostics
        .record_runtime_local_failure(operation, stage, error_class, retryable);
}

fn report_identity_assertion_failure<H: IdentityRuntimeHost + ?Sized>(
    runtime: &RuntimeIdentity<'_, H>,
    reason: crate::RuntimeDiagnosticErrorClass,
    policy_reason: crate::RuntimeDiagnosticErrorClass,
) {
    record_identity_assertion_reason(
        runtime,
        "identity-assertion-publication",
        crate::RuntimeDiagnosticStage::PUBLISH,
        reason,
        policy_reason,
    );
}

fn record_identity_assertion_reason<H: IdentityRuntimeHost + ?Sized>(
    runtime: &RuntimeIdentity<'_, H>,
    operation: &'static str,
    stage: crate::RuntimeDiagnosticStage,
    reason: crate::RuntimeDiagnosticErrorClass,
    policy_reason: crate::RuntimeDiagnosticErrorClass,
) {
    if let Some(retryable) = identity_assertion_diagnostic_recording_retryable(policy_reason) {
        runtime
            .diagnostics
            .record_runtime_local_failure(operation, stage, reason, retryable);
    }
}

fn identity_assertion_diagnostic_recording_retryable(reason: Class) -> Option<bool> {
    match reason {
        Class::RELAY_CONFIG_MISSING
        | Class::SECURITY_SYNC_HOST_CONFIGURED_MISSING_RELAY_CONFIG
        | Class::RELAY_HISTORY_REPLACED
        | Class::RELAY_SCOPE_DENIED
        | Class::RELAY_SETTLEMENT_INVALID
        | Class::RELAY_UNAVAILABLE
        | Class::RELAY_TRANSPORT_TIMEOUT
        | Class::RELAY_FAILED
        | Class::SECURITY_SYNC_HOST_CONFIGURED_RELAY_CONFIG
        | Class::SECURITY_SYNC_HOST_CONFIGURED_RELAY_UNAVAILABLE
        | Class::SECURITY_SYNC_HOST_CONFIGURED_MLS_ARTIFACT_RECEIVE
        | Class::SECURITY_SYNC_HOST_CONFIGURED_CYCLE
        | Class::RELAY_SCOPE_BOOTSTRAP_PENDING
        | Class::REMOVAL_CATCHUP_PENDING
        | Class::OWN_STAGED_COMMIT_SETTLING
        | Class::RELAY_CONFLICT
        | Class::RELAY_ENTITLEMENT_DENIED
        | Class::RELAY_NOT_FOUND
        | Class::RELAY_OBJECT_NOT_DELETED
        | Class::RELAY_OBJECT_UNAVAILABLE
        | Class::RELAY_RATE_LIMITED
        | Class::RELAY_REQUEST_INVALID
        | Class::RELAY_DISCONNECTED
        | Class::RELAY_ENVELOPE_INVALID
        | Class::RELAY_ERROR_RESPONSE_INVALID
        | Class::RELAY_LIMIT_REJECTED
        | Class::RELAY_PATH_INVALID
        | Class::RELAY_PAYLOAD_TOO_LARGE
        | Class::RELAY_PROTOCOL
        | Class::RELAY_REQUEST_INVALIDATED
        | Class::RELAY_RESPONSE_DECODE
        | Class::RELAY_TRANSPORT
        | Class::RELAY_TRANSPORT_BODY
        | Class::RELAY_TRANSPORT_CONNECT
        | Class::RELAY_TRANSPORT_DECODE
        | Class::RELAY_TRANSPORT_REDIRECT
        | Class::RELAY_TRANSPORT_REQUEST
        | Class::RELAY_SETTLEMENT_DENIED
        | Class::RELAY_CONFIG_INVALID => None,
        Class::ACCOUNT_SESSION_EXPIRED
        | Class::ACCOUNT_SESSION_INVALID
        | Class::ACCOUNT_VERIFICATION_UNAVAILABLE
        | Class::SECURITY_SYNC_HOST_CONFIGURED_ACCOUNT_VERIFICATION
        | Class::RUNTIME_PAUSED
        | Class::SYNC_SCOPE_BUSY
        | Class::CLOUD_SESSION_EXPIRED
        | Class::CLOUD_SESSION_UNAVAILABLE
        | Class::SECURITY_CLOUD_ASYNC_REQUEST_FENCE
        | Class::SECURITY_CLOUD_ASYNC_RESPONSE_FENCE
        | Class::SECURITY_CLOUD_SYNC_REQUEST_FENCE
        | Class::SECURITY_CLOUD_ADMISSION_PREFLIGHT_RESPONSE_FENCE
        | Class::SECURITY_CLOUD_MEMBERSHIP_RESPONSE_FENCE
        | Class::SECURITY_CLOUD_EPOCH_RESERVATION_RESPONSE_FENCE
        | Class::SECURITY_CLOUD_ADMISSION_PARTS_RESPONSE_FENCE
        | Class::ACCOUNT_REFRESH_SIGNING_TIME_UNAVAILABLE
        | Class::ACCOUNT_REFRESH_PAYLOAD_TYPE_INVALID
        | Class::ACCOUNT_REFRESH_PROOF_VERSION_INVALID
        | Class::Json(crate::JsonFailureSite::AccountRefreshSerialization, _) => Some(true),
        reason if is_local_store_unavailable(reason) => Some(true),
        _ => Some(false),
    }
}

pub(crate) fn identity_assertion_publication_snapshot(
    state: StoredIdentityAssertionPublicationState,
) -> RuntimeIdentityAssertionPublicationSnapshot {
    let (state_label, unavailable_reason) = match state.status {
        IdentityAssertionPublicationStatus::Pending => (
            "pending",
            Some(IDENTITY_ASSERTION_PUBLICATION_PENDING_REASON.to_string()),
        ),
        IdentityAssertionPublicationStatus::Published => ("published", None),
        IdentityAssertionPublicationStatus::Failed => (
            "failed",
            Some(IDENTITY_ASSERTION_PUBLICATION_FAILED_REASON.to_string()),
        ),
    };
    RuntimeIdentityAssertionPublicationSnapshot {
        state: state_label,
        unavailable_reason,
        updated_at_unix_ms: Some(state.updated_at_unix_ms),
        published_at_unix_ms: state.published_at_unix_ms,
    }
}

fn identity_assertion_error_from_cloud_relay_config_error(
    error: crate::RuntimeCloudRelayConfigError,
) -> RuntimeIdentityAssertionPublicationError<RelayClientError> {
    match error {
        crate::RuntimeCloudRelayConfigError::MissingRelayConfig => {
            RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(
                crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::IdentityAssertionRequired,
                ),
            )
        }
        crate::RuntimeCloudRelayConfigError::RelayConfig(error) => {
            RuntimeIdentityAssertionPublicationError::RelayConfig(error)
        }
        crate::RuntimeCloudRelayConfigError::AccountVerification(error) => {
            RuntimeIdentityAssertionPublicationError::RemoteAuthority(error)
        }
        crate::RuntimeCloudRelayConfigError::CloudSession(error) => {
            RuntimeIdentityAssertionPublicationError::RuntimeUnavailable(error.into())
        }
    }
}

fn runtime_identity_assertion_session_context(
    response: IdentityAssertionSessionContextResponse,
) -> RuntimeIdentityAssertionSessionContext {
    RuntimeIdentityAssertionSessionContext {
        facets_account_id: response.facets_account_id,
        device_id: response.device_id,
        clerk_subject_id: response.clerk_subject_id,
        clerk_verified_email: response.clerk_verified_email,
    }
}

fn normalize_base_url(
    value: &str,
    allow_insecure_http: bool,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<String, RelayClientError> {
    let trimmed = value.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(RelayClientError::InvalidConfig);
    }
    facets_sync::validate_configured_base_url(value, allow_insecure_http).map_err(|error| {
        if let facets_sync::ConfiguredBaseUrlError::Parse(error) = error {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::PROVIDER_VERIFY,
                Class::IDENTITY_PUBLICATION_BASE_URL_PARSE,
                facets_runtime_foundation::UrlFailureSite::ClerkJwksUrlParse.class(error),
                false,
            );
        }
        RelayClientError::InvalidConfig
    })?;
    Ok(trimmed.to_string())
}

pub(crate) use facets_runtime_foundation::runtime_foundation::identity_publication_contracts::{
    IDENTITY_ASSERTION_PUBLICATION_FAILED_REASON, IDENTITY_ASSERTION_PUBLICATION_PENDING_REASON,
};
