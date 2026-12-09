use facets_crypto::{
    clerk_jwks_snapshot_sha256_hex, verify_countersigned_identity_assertion,
    ArchivedClerkCounterJwtJwk, ClerkCounterJwtAuthorizedParty, ClerkCounterJwtKeyHistory,
    IdentityAssertionVerificationError, VerifiedIdentityAssertion,
};
use facets_store::{ClerkKeyHistoryStore, NewClerkKeyHistoryEntry, StoreError};
use facets_sync::BlockingRelayHttp as Client;
use facets_sync::{validate_response_limit, RelayClientError, RelayPayloadLimits};
use reqwest::{StatusCode, Url};
use std::{cell::RefCell, io::Read};

use crate::LocalStoreHandle;
use crate::RuntimeDiagnosticErrorClass as Class;

const CLERK_FRONTEND_API_URL_ENV: &str = "FACETS_CLERK_FRONTEND_API_URL";
const CLERK_FRONTEND_API_URL_BUILD: Option<&str> =
    option_env!("FACETS_CLERK_FRONTEND_API_URL_BUILD");

pub(crate) use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::{
    clerk_jwks_trust_diagnostic, identity_assertion_verification_diagnostic, ClerkJwksTrustError,
};

pub(crate) use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError;

pub(crate) struct SyncLinkWebsiteAuthorizedParty;

impl ClerkCounterJwtAuthorizedParty for SyncLinkWebsiteAuthorizedParty {
    fn permits(&self, authorized_party: &str) -> bool {
        facets_runtime_foundation::runtime_foundation::sync_link_origin_policy::sync_link_website_origin_allowed(authorized_party)
    }
}

pub fn verify_archived_identity_assertion<S: ClerkKeyHistoryStore + ?Sized>(
    store: &mut S,
    assertion_bytes: &[u8],
    existing_pin_generation: Option<u64>,
) -> Result<VerifiedIdentityAssertion, ArchivedIdentityAssertionVerificationError> {
    let resolver = StoredClerkJwksResolver {
        store: RefCell::new(store),
        store_error: RefCell::new(None),
    };
    let result = verify_countersigned_identity_assertion(
        assertion_bytes,
        &resolver,
        &SyncLinkWebsiteAuthorizedParty,
        existing_pin_generation,
    );
    match result {
        Ok(verified) => Ok(verified),
        Err(error) => match resolver.store_error.into_inner() {
            Some(store_error) => Err(ArchivedIdentityAssertionVerificationError::Store(
                store_error,
            )),
            None => Err(ArchivedIdentityAssertionVerificationError::Verification(
                error,
            )),
        },
    }
}

pub(crate) fn archived_jwks_snapshot_holding_signing_key<S: ClerkKeyHistoryStore + ?Sized>(
    store: &mut S,
    compact_jws_token: &str,
) -> Result<Option<Vec<u8>>, StoreError> {
    Ok(store
        .load_directly_trusted_clerk_key_history(usize::MAX)?
        .into_iter()
        .find(|entry| {
            facets_crypto::clerk_counter_jwt_field_from_compact_token(
                compact_jws_token,
                &entry.jwks_snapshot_bytes,
            )
            .is_ok_and(|field| field.key_history_entry_id == entry.entry_id)
        })
        .map(|entry| entry.jwks_snapshot_bytes))
}

struct StoredClerkJwksResolver<'a, S: ?Sized> {
    store: RefCell<&'a mut S>,
    store_error: RefCell<Option<StoreError>>,
}

impl<S: ClerkKeyHistoryStore + ?Sized> ClerkCounterJwtKeyHistory
    for StoredClerkJwksResolver<'_, S>
{
    fn lookup_jwks_by_issuer_and_kid(
        &self,
        issuer_url: &str,
        kid: &str,
    ) -> Result<Vec<ArchivedClerkCounterJwtJwk>, IdentityAssertionVerificationError> {
        self.store
            .borrow_mut()
            .lookup_clerk_jwks_by_issuer_and_kid(issuer_url, kid)
            .map(|keys| {
                keys.into_iter()
                    .map(|key| ArchivedClerkCounterJwtJwk {
                        key_history_entry_id: key.key_history_entry_id,
                        jwks_snapshot_sha256: key.jwks_snapshot_sha256,
                        jwk_json: key.jwk_json,
                    })
                    .collect()
            })
            .map_err(|error| {
                self.store_error.replace(Some(error));
                IdentityAssertionVerificationError::KeyHistoryUnavailable
            })
    }

    fn verify_jwks_snapshot_sha256(
        &self,
        entry_id: &str,
        jwks_snapshot_sha256: &str,
    ) -> Result<bool, IdentityAssertionVerificationError> {
        self.store
            .borrow_mut()
            .verify_clerk_jwks_snapshot_sha256(entry_id, jwks_snapshot_sha256)
            .map_err(|error| {
                self.store_error.replace(Some(error));
                IdentityAssertionVerificationError::KeyHistoryUnavailable
            })
    }
}

pub use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ClerkJwksTrustFetch;

pub fn fetch_configured_clerk_jwks(
    client: &Client,
    assertion_issuer_url: &str,
    limits: RelayPayloadLimits,
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, RelayClientError> {
    let configured_issuer = configured_clerk_frontend_api_url(diagnostics)?;
    fetch_clerk_jwks_from_explicit_origin(
        client,
        assertion_issuer_url,
        &configured_issuer,
        limits,
        diagnostics,
    )
}

pub(crate) fn fetch_clerk_jwks_from_explicit_origin(
    client: &Client,
    assertion_issuer_url: &str,
    configured_issuer_url: &str,
    limits: RelayPayloadLimits,
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, RelayClientError> {
    let configured_issuer = normalize_issuer_url(
        configured_issuer_url,
        diagnostics,
        Class::CLERK_JWKS_CONFIGURED_ISSUER_NORMALIZE,
    )?;
    let assertion_issuer = normalize_issuer_url(
        assertion_issuer_url,
        diagnostics,
        Class::CLERK_JWKS_ASSERTED_ISSUER_NORMALIZE,
    )?;
    if assertion_issuer != configured_issuer {
        return Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_ORIGIN_MISMATCH,
                Class::CLERK_JWKS_ORIGIN_MISMATCH,
                false,
            );
            RelayClientError::Protocol("clerk-issuer-mismatch")
        });
    }
    let mut jwks_url = Url::parse(&configured_issuer).map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            Class::CLERK_JWKS_ENDPOINT_PARSE_FAILED,
            facets_runtime_foundation::UrlFailureSite::ClerkJwksUrlParse.class(error),
            false,
        );
        RelayClientError::InvalidConfig
    })?;
    jwks_url.set_path("/.well-known/jwks.json");
    jwks_url.set_query(None);
    jwks_url.set_fragment(None);
    let response = client
        .exchange(client.get(jwks_url))
        .map_err(RelayClientError::from_reqwest_transport)
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_SEND_FAILED,
                facets_runtime_foundation::runtime_relay_diagnostic_class(
                    error.source_diagnostic_class(),
                ),
                false,
            );
            error
        })?;
    if !response.status().is_success() {
        diagnostics.record_runtime_operation_error(
            facets_runtime_foundation::RuntimeOperationErrorDiagnostic {
                operation: Class::CLERK_JWKS_STATUS_REFUSED.as_str(),
                stage: crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                error_class: Class::CLERK_JWKS_STATUS_REFUSED,
                relay_correlation_id: None,
                retryable: false,
                http_status: Some(response.status().as_u16()),
                relay_response: None,
            },
        );
        return Err(clerk_jwks_status_error(response.status()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > limits.max_response_bytes as u64)
    {
        return Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_ADVERTISED_LIMIT,
                Class::CLERK_JWKS_ADVERTISED_LIMIT,
                false,
            );
            RelayClientError::PayloadTooLarge
        });
    }
    let mut bytes = Vec::new();
    response
        .take((limits.max_response_bytes as u64).saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_BODY_READ_FAILED,
                crate::IoFailureSite::ClerkJwksBodyReadIo.class(error.kind()),
                false,
            );
            RelayClientError::http_response_body_transport()
        })?;
    validate_response_limit(bytes.len(), limits).map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            Class::CLERK_JWKS_ACTUAL_LIMIT,
            facets_runtime_foundation::runtime_relay_diagnostic_class(
                error.source_diagnostic_class(),
            ),
            false,
        );
        error
    })?;
    validate_jwks_shape(&bytes, diagnostics, Class::CLERK_JWKS_FETCH_SHAPE).map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            Class::CLERK_JWKS_FETCH_INVALID,
            clerk_jwks_trust_diagnostic(&error).0,
            false,
        );
        RelayClientError::Protocol("clerk-jwks-invalid")
    })?;
    Ok(bytes)
}

fn clerk_jwks_status_error(status: StatusCode) -> RelayClientError {
    if status.is_server_error()
        || matches!(
            status,
            StatusCode::REQUEST_TIMEOUT | StatusCode::TOO_MANY_REQUESTS
        )
    {
        RelayClientError::Transport("clerk-jwks-unavailable".into())
    } else {
        RelayClientError::Protocol("clerk-jwks-unavailable")
    }
}

pub fn verify_and_archive_identity_assertion_from_clerk(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    store: &LocalStoreHandle,
    assertion_bytes: &[u8],
    expected_issuer_url: &str,
    key_history_entry_id: &str,
    presented_jwks_snapshot_bytes: &[u8],
    directly_fetched_jwks_snapshot_bytes: &[u8],
    captured_at_unix_ms: u64,
) -> Result<VerifiedIdentityAssertion, ClerkJwksTrustError> {
    if key_history_entry_id.trim().is_empty() {
        return Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_ARCHIVE_ENTRY_ID_EMPTY,
                Class::CLERK_JWKS_ARCHIVE_ENTRY_ID_EMPTY,
                false,
            );
            ClerkJwksTrustError::Invalid
        });
    }
    if captured_at_unix_ms == 0 {
        return Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_ARCHIVE_CAPTURE_TIME_ZERO,
                Class::CLERK_JWKS_ARCHIVE_CAPTURE_TIME_ZERO,
                false,
            );
            ClerkJwksTrustError::Invalid
        });
    }
    let issuer_url = normalize_issuer_url(
        expected_issuer_url,
        diagnostics,
        Class::CLERK_JWKS_ARCHIVE_ISSUER_NORMALIZE,
    )
    .map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            Class::CLERK_JWKS_ARCHIVE_ISSUER_INVALID,
            facets_runtime_foundation::runtime_relay_diagnostic_class(
                error.source_diagnostic_class(),
            ),
            false,
        );
        ClerkJwksTrustError::Invalid
    })?;
    let resolver = DirectClerkJwksResolver::new(
        issuer_url.clone(),
        key_history_entry_id.to_string(),
        presented_jwks_snapshot_bytes,
        directly_fetched_jwks_snapshot_bytes,
        diagnostics,
    )?;
    let verified = verify_countersigned_identity_assertion(
        assertion_bytes,
        &resolver,
        &SyncLinkWebsiteAuthorizedParty,
        None,
    )
    .map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            Class::CLERK_JWKS_ARCHIVE_ASSERTION_VERIFY_FAILED,
            Class::invite_upload_identity_crypto_diagnostic_class(error),
            false,
        );
        match error.public_error() {
            IdentityAssertionVerificationError::VerifiedEmailUnavailable => {
                ClerkJwksTrustError::VerifiedEmailUnavailable
            }
            IdentityAssertionVerificationError::CounterJwtUnauthorizedParty => {
                ClerkJwksTrustError::UnauthorizedParty
            }
            _ => ClerkJwksTrustError::Invalid,
        }
    })?;
    let directly_verified_signing_jwk = resolver.directly_verified_signing_jwks_snapshot()?;
    store
        .main_store_handle_lock_or_record_unavailable(diagnostics).map_err(ClerkJwksTrustError::Store)?
        .append_direct_clerk_key_history_entry(NewClerkKeyHistoryEntry {
            entry_id: key_history_entry_id.to_string(),
            issuer_url,
            jwks_snapshot_bytes: presented_jwks_snapshot_bytes.to_vec(),
            directly_fetched_jwks_snapshot_bytes: directly_verified_signing_jwk,
            captured_at_unix_ms,
        })
        .map_err(|error| {diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::CLERK_JWKS_ARCHIVE_STORE_APPEND_FAILED,{ diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);ClerkJwksTrustError::Store(error)})?;
    Ok(verified)
}

fn configured_clerk_frontend_api_url(
    diagnostics:&facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
) -> Result<String, RelayClientError> {
    #[cfg(any(debug_assertions, test, feature = "test-support"))]
    let (runtime_value, runtime_cause) = match std::env::var(CLERK_FRONTEND_API_URL_ENV) {
        Ok(value) => (Some(value), Class::CLERK_JWKS_RUNTIME_CONFIGURATION_EMPTY),
        Err(std::env::VarError::NotPresent) => {
            (None, Class::CLERK_JWKS_RUNTIME_CONFIGURATION_ABSENT)
        }
        Err(std::env::VarError::NotUnicode(_)) => {
            (None, Class::CLERK_JWKS_RUNTIME_CONFIGURATION_NON_UNICODE)
        }
    };
    #[cfg(any(debug_assertions, test, feature = "test-support"))]
    let configured = runtime_value
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            CLERK_FRONTEND_API_URL_BUILD
                .filter(|value| !value.trim().is_empty())
                .map(str::to_string)
        });
    #[cfg(not(any(debug_assertions, test, feature = "test-support")))]
    let configured = CLERK_FRONTEND_API_URL_BUILD
        .filter(|value| !value.trim().is_empty())
        .map(str::to_string);
    configured
        .ok_or_else(|| {
            #[cfg(any(debug_assertions, test, feature = "test-support"))]
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_CONFIGURATION_MISSING,
                runtime_cause,
                false,
            );
            let build_cause = if CLERK_FRONTEND_API_URL_BUILD.is_none() {
                Class::CLERK_JWKS_BUILD_CONFIGURATION_ABSENT
            } else {
                Class::CLERK_JWKS_BUILD_CONFIGURATION_EMPTY
            };
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_BUILD_CONFIGURATION_MISSING,
                build_cause,
                false,
            );
            RelayClientError::InvalidConfig
        })
        .and_then(|url| {
            normalize_issuer_url(
                &url,
                diagnostics,
                Class::CLERK_JWKS_CONFIGURATION_ISSUER_NORMALIZE,
            )
        })
}

fn normalize_issuer_url(
    value: &str,
    diagnostics:&facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    context: Class,
) -> Result<String, RelayClientError> {
    use facets_sync::ConfiguredBaseUrlError as Refused;
    let development = cfg!(any(debug_assertions, test, feature = "test-support"));
    let mut url =
        facets_sync::validate_configured_base_url(value, development).map_err(|error| {
            let cause = match error {
                Refused::Parse(error) => {
                    facets_runtime_foundation::UrlFailureSite::ClerkJwksUrlParse.class(error)
                }
                Refused::Scheme => Class::CLERK_JWKS_URL_SCHEME_REFUSED,
                Refused::Username => Class::CLERK_JWKS_URL_USERNAME_REFUSED,
                Refused::Password => Class::CLERK_JWKS_URL_PASSWORD_REFUSED,
                Refused::CannotBeABase => Class::CLERK_JWKS_URL_HOST_MISSING,
                Refused::Query => Class::CLERK_JWKS_URL_QUERY_REFUSED,
                Refused::Fragment => Class::CLERK_JWKS_URL_FRAGMENT_REFUSED,
                Refused::CrLf => Class::CLERK_JWKS_URL_CRLF_REFUSED,
            };
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                context,
                cause,
                false,
            );
            RelayClientError::InvalidConfig
        })?;
    url.set_path("");
    Ok(url.as_str().trim_end_matches('/').to_string())
}

struct DirectClerkJwksResolver<'a> { diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    issuer_url: String,
    key_history_entry_id: String,
    jwks_snapshot_sha256: String,
    keys: Vec<serde_json::Value>,
    observed_kid: RefCell<Option<String>>,
}

impl<'a> DirectClerkJwksResolver<'a> {
    fn new(
        issuer_url: String,
        key_history_entry_id: String,
        presented_snapshot: &[u8],
        directly_fetched_snapshot: &[u8],
        diagnostics: &'a facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Self, ClerkJwksTrustError> {
        validate_jwks_shape(
            presented_snapshot,
            diagnostics,
            Class::CLERK_JWKS_PRESENTED_SHAPE,
        )?;
        let keys = validate_jwks_shape(
            directly_fetched_snapshot,
            diagnostics,
            Class::CLERK_JWKS_DIRECTLY_FETCHED_SHAPE,
        )?;
        Ok(Self {
            diagnostics,
            issuer_url,
            key_history_entry_id,
            jwks_snapshot_sha256: clerk_jwks_snapshot_sha256_hex(presented_snapshot),
            keys,
            observed_kid: RefCell::new(None),
        })
    }

    fn directly_verified_signing_jwks_snapshot(&self) -> Result<Vec<u8>, ClerkJwksTrustError> {
        let observed_kid = self.observed_kid.borrow();
        let kid = observed_kid.as_deref().ok_or_else(|| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_SIGNING_KID_UNOBSERVED,
                Class::CLERK_JWKS_SIGNING_KID_UNOBSERVED,
                false,
            );
            ClerkJwksTrustError::Invalid
        })?;
        let mut matching_keys = self
            .keys
            .iter()
            .filter(|key| key.get("kid").and_then(serde_json::Value::as_str) == Some(kid));
        let key = matching_keys.next().ok_or_else(|| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_SIGNING_KEY_MISSING,
                Class::CLERK_JWKS_SIGNING_KEY_MISSING,
                false,
            );
            ClerkJwksTrustError::Invalid
        })?;
        if matching_keys.next().is_some() {
            return Err({
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                    Class::CLERK_JWKS_SIGNING_KEY_DUPLICATE,
                    Class::CLERK_JWKS_SIGNING_KEY_DUPLICATE,
                    false,
                );
                ClerkJwksTrustError::Invalid
            });
        }
        serde_json::to_vec(&serde_json::json!({ "keys": [key] })).map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::CLERK_JWKS_SIGNING_SNAPSHOT_ENCODE_FAILED,
                crate::JsonFailureSite::ClerkJwksSigningJson.class(error.classify()),
                false,
            );
            ClerkJwksTrustError::Invalid
        })
    }
}

impl ClerkCounterJwtKeyHistory for DirectClerkJwksResolver<'_> {
    fn lookup_jwks_by_issuer_and_kid(
        &self,
        issuer_url: &str,
        kid: &str,
    ) -> Result<Vec<ArchivedClerkCounterJwtJwk>, IdentityAssertionVerificationError> {
        if issuer_url.trim_end_matches('/') != self.issuer_url || kid.trim().is_empty() {
            return Ok(Vec::new());
        }
        self.observed_kid.replace(Some(kid.to_string()));
        self.keys
            .iter()
            .filter(|key| key.get("kid").and_then(serde_json::Value::as_str) == Some(kid))
            .map(|key| {
                serde_json::to_vec(key)
                    .map(|jwk_json| ArchivedClerkCounterJwtJwk {
                        key_history_entry_id: self.key_history_entry_id.clone(),
                        jwks_snapshot_sha256: self.jwks_snapshot_sha256.clone(),
                        jwk_json,
                    })
                    .map_err(|error| {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::CLERK_JWKS_LOOKUP_KEY_ENCODE_FAILED,
                            crate::JsonFailureSite::ClerkJwksLookupJson.class(error.classify()),
                            false,
                        );
                        IdentityAssertionVerificationError::JwsVerificationFailed
                    })
            })
            .collect()
    }

    fn verify_jwks_snapshot_sha256(
        &self,
        entry_id: &str,
        presented_jwks_snapshot_sha256: &str,
    ) -> Result<bool, IdentityAssertionVerificationError> {
        Ok(entry_id == self.key_history_entry_id
            && presented_jwks_snapshot_sha256 == self.jwks_snapshot_sha256)
    }
}

fn validate_jwks_shape(
    snapshot: &[u8],
    diagnostics:&facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    context: Class,
) -> Result<Vec<serde_json::Value>, ClerkJwksTrustError> {
    let value: serde_json::Value = serde_json::from_slice(snapshot).map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            context,
            crate::JsonFailureSite::ClerkJwksShapeJson.class(error.classify()),
            false,
        );
        ClerkJwksTrustError::Invalid
    })?;
    let keys = value
        .get("keys")
        .ok_or_else(|| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                context,
                Class::CLERK_JWKS_KEYS_MISSING,
                false,
            );
            ClerkJwksTrustError::Invalid
        })?
        .as_array()
        .ok_or_else(|| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                context,
                Class::CLERK_JWKS_KEYS_NOT_ARRAY,
                false,
            );
            ClerkJwksTrustError::Invalid
        })?;
    if keys.is_empty() {
        return Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                context,
                Class::CLERK_JWKS_KEYS_EMPTY,
                false,
            );
            ClerkJwksTrustError::Invalid
        });
    }
    Ok(keys.clone())
}

#[derive(Debug, Default)]
pub struct ConfiguredClerkJwksFetcher;

impl ConfiguredClerkJwksFetcher {
    pub fn fetch(
        &self,
        client: &Client,
        assertion_issuer_url: &str,
        limits: RelayPayloadLimits,
        diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Vec<u8>, RelayClientError> {
        fetch_configured_clerk_jwks(client, assertion_issuer_url, limits, diagnostics)
    }
}
