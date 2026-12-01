use base64::{engine::general_purpose::STANDARD, Engine as _};
pub use facets_runtime_foundation::InvitePackageRelayFailure;
use facets_sync::relay::transport::account_sealed_record::{
    account_sealed_record_route, AccountSealedRecord, AccountSealedRecordKind,
};
use facets_sync::relay::transport::identity_assertions::IdentityAssertionPublicationResponse;
use facets_sync::relay::transport::invite_packages::{
    invite_envelope_owner_header_value, DeviceAdmissionRequestPackageListResponse,
    DeviceAdmissionRequestPackageResponse, DeviceAdmissionRequestPackageUploadRequest,
    InviteAdmissionMailboxRequest, InviteAdmissionMailboxResponse, InviteClaimPackageListResponse,
    InviteClaimPackageResponse, InviteClaimPackageUploadRequest, InviteEnvelopePackageListResponse,
    InviteEnvelopePackageResponse, InviteEnvelopePackageUploadRequest,
    InviteEnvelopeRecipientWakeRequest, INVITE_ENVELOPE_OWNER_HEADER,
};
use facets_sync::{
    relay_error_from_status_body_with_coordinates, relay_error_response_body_limit,
    safe_relay_response_coordinates, validate_request_limit, RelayClientConfig, RelayClientError,
    RelayControlPlaneHeaders,
};
use once_cell::sync::OnceCell;
use reqwest::{
    blocking::{Client, RequestBuilder},
    header::CONTENT_TYPE,
    Url,
};
use std::fmt;
use std::{io::Read, sync::Arc};

use crate::{
    ClerkJwksTrustFetch, RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage,
    RuntimeDiagnosticsRecorder,
};
use facets_runtime_foundation::RuntimePublishedIdentityAssertion;

pub trait InviteRelayJwksFetch: Send + Sync + 'static {
    fn fetch(
        &self,
        client: &Client,
        expected_issuer_url: &str,
        limits: facets_sync::RelayPayloadLimits,
        diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Vec<u8>, RelayClientError>;
}

pub use facets_runtime_foundation::runtime_foundation::invite_package_transport_port::{
    DeviceAdmissionRequestRelayPackage, DeviceAdmissionRequestRelayPackageUpload,
    InviteEnvelopeOwnerSecret, InvitePackageRelayTransport, InviteRelayClaimPackage,
    InviteRelayClaimPackageUpload, InviteRelayEnvelopePackage, InviteRelayEnvelopePackageUpload,
    InviteRelayRecipientIdentity,
};

pub struct HttpInvitePackageRelayClient {
    jwks_fetch: Arc<dyn InviteRelayJwksFetch>,
    diagnostics: Arc<RuntimeDiagnosticsRecorder>,
    blocking_invite_package_client: OnceCell<Arc<Client>>,
    config: RelayClientConfig,
    control_plane_headers: Option<RelayControlPlaneHeaders>,
    base_url: String,
    endpoint_base: Url,
}

impl fmt::Debug for HttpInvitePackageRelayClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HttpInvitePackageRelayClient")
            .field(
                "blocking_invite_package_client",
                &self.blocking_invite_package_client,
            )
            .field("config", &self.config)
            .field("control_plane_headers", &self.control_plane_headers)
            .field("base_url", &self.base_url)
            .finish()
    }
}

impl HttpInvitePackageRelayClient {
    pub fn new(
        config: RelayClientConfig,
        jwks_fetch: Arc<dyn InviteRelayJwksFetch>,
        diagnostics: Arc<RuntimeDiagnosticsRecorder>,
    ) -> Result<Self, RelayClientError> {
        let (base_url, endpoint_base) =
            normalize_base_url(&config.base_url, config.allow_insecure_http, &diagnostics)?;
        Ok(Self {
            jwks_fetch,
            diagnostics,
            blocking_invite_package_client: OnceCell::new(),
            control_plane_headers: config.control_plane_headers.clone(),
            config,
            base_url,
            endpoint_base,
        })
    }

    pub(crate) fn with_connection_pool(
        config: RelayClientConfig,
        client: Arc<Client>,
        jwks_fetch: Arc<dyn InviteRelayJwksFetch>,
        diagnostics: Arc<RuntimeDiagnosticsRecorder>,
    ) -> Result<Self, RelayClientError> {
        let (base_url, endpoint_base) =
            normalize_base_url(&config.base_url, config.allow_insecure_http, &diagnostics)?;
        let blocking_invite_package_client = OnceCell::new();
        blocking_invite_package_client
            .set(client)
            .map_err(|std::sync::Arc { .. }| RelayClientError::InvalidConfig)?;
        Ok(Self {
            jwks_fetch,
            diagnostics,
            blocking_invite_package_client,
            control_plane_headers: config.control_plane_headers.clone(),
            config,
            base_url,
            endpoint_base,
        })
    }

    fn blocking_invite_package_client(&self) -> Result<&Client, RelayClientError> {
        self.blocking_invite_package_client
            .get_or_try_init(|| {
                Client::builder()
                    .timeout(self.config.timeout)
                    .build()
                    .map(Arc::new)
                    .map_err(RelayClientError::from_reqwest_transport)
            })
            .map(Arc::as_ref)
    }

    fn authorized(&self, request: RequestBuilder) -> RequestBuilder {
        let request = request.timeout(self.config.timeout);
        let request = match self.config.bearer_token.as_deref() {
            Some(token) => request.bearer_auth(token),
            None => request,
        };
        match self.control_plane_headers.as_ref() {
            Some(headers) => request
                .header("x-facets-account-id", headers.facets_account_id.as_str())
                .header("x-facets-device-id", headers.device_id.as_str())
                .header(
                    "x-facets-account-public-key",
                    headers.account_public_key.as_str(),
                ),
            None => request,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn shares_connection_pool_with(&self, other: &Self) -> bool {
        self.blocking_invite_package_client
            .get()
            .zip(other.blocking_invite_package_client.get())
            .is_some_and(|(left, right)| Arc::ptr_eq(left, right))
    }

    fn send_json<T: serde::de::DeserializeOwned>(
        &self,
        request: RequestBuilder,
    ) -> Result<T, RelayClientError> {
        let response = request
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        let status = response.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(invite_relay_error_from_response(
                response,
                self.config.payload_limits,
                &self.diagnostics,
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
        let response = request
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let status = response.status().as_u16();
        if !(200..=299).contains(&status) {
            return Err(invite_relay_error_from_response(
                response,
                self.config.payload_limits,
                &self.diagnostics,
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

fn invite_relay_error_from_response(
    response: reqwest::blocking::Response,
    payload_limits: facets_sync::RelayPayloadLimits,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> RelayClientError {
    let status = response.status().as_u16();
    let declared_length = response.content_length();
    let mut coordinates = safe_relay_response_coordinates(response.headers(), declared_length);
    let max_body_bytes = relay_error_response_body_limit(payload_limits);
    let body = if declared_length.is_some_and(|length| length > max_body_bytes as u64) {
        None
    } else {
        let mut body = Vec::new();
        let mut limited = response.take((max_body_bytes as u64).saturating_add(1));
        limited
            .read_to_end(&mut body)
            .map_or_else(
                |error| {
                    diagnostics.record_runtime_local_cause(
                        RuntimeDiagnosticStage::RELAY_SUBMIT,
                        RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_ERROR_BODY_READ,
                        crate::IoFailureSite::InvitePackageRelayBodyReadIo.class(error.kind()),
                        false,
                    );
                    None
                },
                Some,
            )
            .filter(|_| body.len() <= max_body_bytes)
            .map(|_| body)
    };
    if let Some(body) = body.as_deref() {
        coordinates.body_bytes =
            u64::try_from(body.len()).map_or_else(|std::num::TryFromIntError { .. }| None, Some);
    }
    relay_error_from_status_body_with_coordinates(status, body.as_deref(), Some(coordinates))
}

impl ClerkJwksTrustFetch<RelayClientError> for HttpInvitePackageRelayClient {
    fn fetch_trusted_clerk_jwks(
        &mut self,
        expected_issuer_url: &str,
        diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<Vec<u8>, RelayClientError> {
        let payload_limits = self.config.payload_limits;
        let client = self.blocking_invite_package_client()?;
        self.jwks_fetch
            .fetch(client, expected_issuer_url, payload_limits, diagnostics)
    }
}

impl InvitePackageRelayTransport for HttpInvitePackageRelayClient {
    type Error = RelayClientError;

    fn upload_invite_envelope_package(
        &mut self,
        upload: InviteRelayEnvelopePackageUpload,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error> {
        let owner_header =
            invite_envelope_owner_header_value(upload.owner.relay_presentation_bytes());
        let body = serde_json::to_vec(&InviteEnvelopePackageUploadRequest {
            envelope_id: upload.envelope_id,
            recipient_claim_handle: upload.recipient_claim_handle,
            delivery_state: upload.delivery_state.as_str().to_string(),
            recipient_facets_account_id: upload.recipient_facets_account_id,
            recipient_authority_generation: upload.recipient_authority_generation,
            recipient_assertion_sha256: upload.recipient_assertion_sha256,
            package_bytes_base64: STANDARD.encode(upload.package_bytes),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let upload_url = format!("{}/v1/invites/envelope-packages", self.base_url);
        let request = self
            .blocking_invite_package_client()?
            .post(upload_url)
            .header(INVITE_ENVELOPE_OWNER_HEADER, owner_header)
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let response = self
            .authorized(request)
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(None);
        }
        if !response.status().is_success() {
            return Err(invite_relay_error_from_response(
                response,
                self.config.payload_limits,
                &self.diagnostics,
            ));
        }
        let declared_length = response.content_length();
        let response: InviteEnvelopePackageResponse = facets_sync::decode_bounded_relay_json(
            response,
            declared_length,
            self.config.payload_limits,
        )?;
        invite_relay_envelope_package(response).map(Some)
    }

    fn invite_recipient_identity_for_envelope(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
        recipient_claim_handle: &str,
    ) -> Result<Option<InviteRelayRecipientIdentity>, Self::Error> {
        let mut url = Url::parse(&format!("{}/v1/invites/envelope-packages", self.base_url))
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_SUBMIT,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_RECIPIENT_IDENTITY_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse
                        .class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .push(envelope_id)
            .push("recipient-identity");
        url.query_pairs_mut()
            .append_pair("recipientClaimHandle", recipient_claim_handle);
        let request = self.blocking_invite_package_client()?.get(url).header(
            INVITE_ENVELOPE_OWNER_HEADER,
            invite_envelope_owner_header_value(owner.relay_presentation_bytes()),
        );
        let response = self
            .send_optional_json::<IdentityAssertionPublicationResponse>(self.authorized(request))?;
        response.map(invite_relay_recipient_identity).transpose()
    }

    fn invite_envelope_packages_for_claim_handle(
        &mut self,
        recipient_claim_handle: &str,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error> {
        let mut url = Url::parse(&format!("{}/v1/invites/envelope-packages", self.base_url))
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_SUBMIT,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_ENVELOPE_CLAIM_HANDLE_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse
                        .class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        url.query_pairs_mut()
            .append_pair("recipientClaimHandle", recipient_claim_handle);
        let request = self.blocking_invite_package_client()?.get(url);
        let response =
            self.send_json::<InviteEnvelopePackageListResponse>(self.authorized(request))?;
        response
            .packages
            .into_iter()
            .map(invite_relay_envelope_package)
            .collect()
    }

    fn invite_envelope_packages_for_current_account(
        &mut self,
    ) -> Result<Vec<InviteRelayEnvelopePackage>, Self::Error> {
        let url = Url::parse(&format!("{}/v1/invites/envelope-packages", self.base_url))
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_SUBMIT,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_ENVELOPE_CURRENT_ACCOUNT_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse.class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        let request = self.blocking_invite_package_client()?.get(url);
        let response =
            self.send_json::<InviteEnvelopePackageListResponse>(self.authorized(request))?;
        response
            .packages
            .into_iter()
            .map(invite_relay_envelope_package)
            .collect()
    }

    fn mark_invite_envelope_consumed(
        &mut self,
        envelope_id: &str,
    ) -> Result<Option<InviteRelayEnvelopePackage>, Self::Error> {
        let mut url = Url::parse(&format!("{}/v1/invites/envelope-packages", self.base_url))
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_SUBMIT,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_MARK_CONSUMED_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse
                        .class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .push(envelope_id)
            .push("consume");
        let request = self.blocking_invite_package_client()?.post(url);
        self.send_optional_json::<InviteEnvelopePackageResponse>(self.authorized(request))?
            .map(invite_relay_envelope_package)
            .transpose()
    }

    fn complete_invite_envelope_admission(
        &mut self,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        let url = self.invite_relay_endpoint(&[
            "v1",
            "invites",
            "envelope-packages",
            envelope_id,
            "admission-completed",
        ])?;
        let response = self
            .authorized(self.blocking_invite_package_client()?.post(url))
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(false);
        }
        if response.status().is_success() {
            return Ok(true);
        }
        Err(invite_relay_error_from_response(
            response,
            self.config.payload_limits,
            &self.diagnostics,
        ))
    }

    fn fetch_invite_admission_mailbox(
        &mut self,
        mailbox_capability: &str,
    ) -> Result<Option<Vec<u8>>, Self::Error> {
        let url = self.invite_relay_endpoint(&["v1", "invites", "admission-mailbox"])?;
        let request =
            self.blocking_invite_package_client()?
                .post(url)
                .json(&InviteAdmissionMailboxRequest {
                    mailbox_capability: mailbox_capability.to_string(),
                });
        self.send_optional_json::<InviteAdmissionMailboxResponse>(request)?
            .map(|response| {
                STANDARD
                    .decode(response.sealed_admission_welcome_base64)
                    .map_err(|error| RelayClientError::Decode(error.into()))
            })
            .transpose()
    }

    fn delete_invite_envelope_package(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        let mut url = Url::parse(&format!("{}/v1/invites/envelope-packages", self.base_url))
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_SUBMIT,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_DELETE_ENVELOPE_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse
                        .class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .push(envelope_id);
        let response = self
            .authorized(self.blocking_invite_package_client()?.delete(url).header(
                INVITE_ENVELOPE_OWNER_HEADER,
                invite_envelope_owner_header_value(owner.relay_presentation_bytes()),
            ))
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(false);
        }
        if response.status().is_success() {
            return Ok(true);
        }
        Err(invite_relay_error_from_response(
            response,
            self.config.payload_limits,
            &self.diagnostics,
        ))
    }

    fn wake_invite_envelope_recipient(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<bool, Self::Error> {
        let url =
            self.invite_relay_endpoint(&["v1", "invites", "envelope-packages", "recipient-wake"])?;
        let response = self
            .authorized(
                self.blocking_invite_package_client()?
                    .post(url)
                    .header(
                        INVITE_ENVELOPE_OWNER_HEADER,
                        invite_envelope_owner_header_value(owner.relay_presentation_bytes()),
                    )
                    .json(&InviteEnvelopeRecipientWakeRequest {
                        envelope_id: envelope_id.to_string(),
                    }),
            )
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NOT_FOUND {
            return Ok(false);
        }
        if response.status().is_success() {
            return Ok(true);
        }
        Err(invite_relay_error_from_response(
            response,
            self.config.payload_limits,
            &self.diagnostics,
        ))
    }

    fn release_open_invite_seat(
        &mut self,
        space_id: &facets_sync::SpaceId,
        invite_label: &str,
    ) -> Result<(), Self::Error> {
        let mut url = Url::parse(&format!("{}/v1/control/spaces", self.base_url))
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_SUBMIT,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_RELEASE_OPEN_INVITE_SEAT_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse.class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            })?;
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .push(space_id.as_str())
            .push("membership")
            .push("release-invite");
        let body = serde_json::to_vec(&facets_sync::SpaceOpenInviteReleaseRequest {
            invite_label: invite_label.to_string(),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let response = self
            .blocking_invite_package_client()?
            .post(url)
            .header(CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(invite_relay_error_from_response(
            response,
            self.config.payload_limits,
            &self.diagnostics,
        ))
    }

    fn upload_invite_claim_package(
        &mut self,
        upload: InviteRelayClaimPackageUpload,
    ) -> Result<InviteRelayClaimPackage, Self::Error> {
        let body = serde_json::to_vec(&InviteClaimPackageUploadRequest {
            envelope_id: upload.envelope_id,
            package_bytes_base64: STANDARD.encode(upload.package_bytes),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let upload_url = format!("{}/v1/invites/claim-packages", self.base_url);
        let request = self
            .blocking_invite_package_client()?
            .post(upload_url)
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let response = self.send_json::<InviteClaimPackageResponse>(self.authorized(request))?;
        invite_relay_claim_package(response)
    }

    fn invite_claim_packages_for_envelope(
        &mut self,
        owner: &InviteEnvelopeOwnerSecret,
        envelope_id: &str,
    ) -> Result<Vec<InviteRelayClaimPackage>, Self::Error> {
        let mut url = Url::parse(&format!("{}/v1/invites/claim-packages", self.base_url)).map_err(
            |error| {
                self.diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_SUBMIT,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_CLAIM_PACKAGE_LIST_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse
                        .class(error),
                    false,
                );
                RelayClientError::InvalidConfig
            },
        )?;
        url.query_pairs_mut().append_pair("envelopeId", envelope_id);
        let request = self.blocking_invite_package_client()?.get(url).header(
            INVITE_ENVELOPE_OWNER_HEADER,
            invite_envelope_owner_header_value(owner.relay_presentation_bytes()),
        );
        let response =
            self.send_json::<InviteClaimPackageListResponse>(self.authorized(request))?;
        response
            .packages
            .into_iter()
            .map(invite_relay_claim_package)
            .collect()
    }

    fn upload_device_admission_request_package(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
        upload: DeviceAdmissionRequestRelayPackageUpload,
    ) -> Result<DeviceAdmissionRequestRelayPackage, Self::Error> {
        let body = serde_json::to_vec(&DeviceAdmissionRequestPackageUploadRequest {
            request_id: upload.request_id,
            package_bytes_base64: STANDARD.encode(upload.package_bytes),
        })
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let url = self.space_device_admission_url(space_id, &[])?;
        let request = self
            .space_signed_request(
                self.blocking_invite_package_client()?.post(url.clone()),
                space_id,
                Some(device_label),
                "POST",
                &url,
                &body,
            )?
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let response = self.send_json::<DeviceAdmissionRequestPackageResponse>(request)?;
        device_admission_request_relay_package(response)
    }

    fn device_admission_request_packages_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<DeviceAdmissionRequestRelayPackage>, Self::Error> {
        let url = self.space_device_admission_url(space_id, &[])?;
        let request = self.space_signed_request(
            self.blocking_invite_package_client()?.get(url.clone()),
            space_id,
            None,
            "GET",
            &url,
            &[],
        )?;
        let response = self.send_json::<DeviceAdmissionRequestPackageListResponse>(request)?;
        Ok(response
            .packages
            .into_iter()
            .filter_map(|package| {
                device_admission_request_relay_package(package)
                    .map_or_else(undecodable_device_admission_request_package, Some)
            })
            .collect())
    }

    fn space_directory(&mut self) -> Result<Option<AccountSealedRecord>, Self::Error> {
        let url = format!(
            "{}{}",
            self.base_url,
            account_sealed_record_route(AccountSealedRecordKind::SpaceDirectory)
        );
        let request = self.blocking_invite_package_client()?.get(url);
        self.send_optional_json::<AccountSealedRecord>(self.authorized(request))
    }

    fn member_return_space_roster(
        &mut self,
        space_id: &facets_sync::SpaceId,
        device_label: &str,
    ) -> Result<facets_sync::SpaceMembershipRosterResponse, Self::Error> {
        let url =
            self.invite_relay_endpoint(&["v1", "control", "spaces", space_id.as_str(), "members"])?;
        let request = self.space_signed_request(
            self.blocking_invite_package_client()?.get(url.clone()),
            space_id,
            Some(device_label),
            "GET",
            &url,
            &[],
        )?;
        let roster = self.send_json::<facets_sync::SpaceMembershipRosterResponse>(request)?;
        if roster.space_id != *space_id {
            return Err(RelayClientError::Protocol(
                "member-return-roster-space-mismatch",
            ));
        }
        Ok(roster)
    }

    fn mark_device_admission_request_package_consumed(
        &mut self,
        space_id: &facets_sync::SpaceId,
        request_id: &str,
    ) -> Result<Option<DeviceAdmissionRequestRelayPackage>, Self::Error> {
        let url = self.space_device_admission_url(space_id, &[request_id, "consume"])?;
        let request = self.space_signed_request(
            self.blocking_invite_package_client()?.post(url.clone()),
            space_id,
            None,
            "POST",
            &url,
            &[],
        )?;
        self.send_optional_json::<DeviceAdmissionRequestPackageResponse>(request)?
            .map(device_admission_request_relay_package)
            .transpose()
    }
}

impl HttpInvitePackageRelayClient {
    fn space_device_admission_url(
        &self,
        space_id: &facets_sync::SpaceId,
        trailing: &[&str],
    ) -> Result<Url, RelayClientError> {
        let mut url = self.invite_relay_endpoint(&[
            "v1",
            "control",
            "spaces",
            space_id.as_str(),
            "device-admission-requests",
        ])?;
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .extend(trailing);
        Ok(url)
    }

    fn invite_relay_endpoint(&self, segments: &[&str]) -> Result<Url, RelayClientError> {
        let mut url = self.endpoint_base.clone();
        url.path_segments_mut()
            .map_err(|()| RelayClientError::InvalidConfig)?
            .pop_if_empty()
            .extend(segments);
        Ok(url)
    }

    fn space_signed_request(
        &self,
        request: RequestBuilder,
        space_id: &facets_sync::SpaceId,
        device_label: Option<&str>,
        method: &str,
        url: &Url,
        body: &[u8],
    ) -> Result<RequestBuilder, RelayClientError> {
        let signed = self
            .config
            .space_request_signer
            .as_ref()
            .ok_or(RelayClientError::InvalidConfig)?
            .sign_space_request(space_id.as_str(), device_label, method, url.path(), body)?;
        let mut request = request.timeout(self.config.timeout);
        for (name, value) in facets_sync::space_request_headers(&signed, false) {
            request = request.header(name, value);
        }
        Ok(request)
    }
}

fn invite_relay_recipient_identity(
    response: IdentityAssertionPublicationResponse,
) -> Result<InviteRelayRecipientIdentity, RelayClientError> {
    RuntimePublishedIdentityAssertion::from_relay_response(response).map(Into::into)
}
fn invite_relay_envelope_package(
    response: InviteEnvelopePackageResponse,
) -> Result<InviteRelayEnvelopePackage, RelayClientError> {
    let package_bytes = STANDARD
        .decode(response.package_bytes_base64)
        .map_err(|error| RelayClientError::Decode(error.into()))?;
    Ok(InviteRelayEnvelopePackage {
        admission_rejection_package_bytes: response
            .admission_rejection_package_bytes_base64
            .map(|bytes| STANDARD.decode(bytes))
            .transpose()
            .map_err(|error| RelayClientError::Decode(error.into()))?,
        envelope_id: response.envelope_id,
        recipient_claim_handle: response.recipient_claim_handle,
        package_bytes,
        uploaded_at_unix_ms: response.uploaded_at_unix_ms,
        consumed_at_unix_ms: response.consumed_at_unix_ms,
        pre_admitted: response.pre_admitted,
    })
}

fn invite_relay_claim_package(
    response: InviteClaimPackageResponse,
) -> Result<InviteRelayClaimPackage, RelayClientError> {
    let package_bytes = STANDARD
        .decode(response.package_bytes_base64)
        .map_err(|error| RelayClientError::Decode(error.into()))?;
    Ok(InviteRelayClaimPackage {
        relay_claim_package_id: response.relay_claim_package_id,
        envelope_id: response.envelope_id,
        package_bytes,
        package_sha256: response.package_sha256,
        uploaded_at_unix_ms: response.uploaded_at_unix_ms,
    })
}

fn device_admission_request_relay_package(
    response: DeviceAdmissionRequestPackageResponse,
) -> Result<DeviceAdmissionRequestRelayPackage, RelayClientError> {
    let package_bytes = STANDARD
        .decode(response.package_bytes_base64)
        .map_err(|error| RelayClientError::Decode(error.into()))?;
    Ok(DeviceAdmissionRequestRelayPackage {
        request_id: response.request_id,
        package_bytes,
        package_sha256: response.package_sha256,
        uploaded_at_unix_ms: response.uploaded_at_unix_ms,
        consumed_at_unix_ms: response.consumed_at_unix_ms,
    })
}

fn undecodable_device_admission_request_package(
    _: RelayClientError,
) -> Option<DeviceAdmissionRequestRelayPackage> {
    None
}

fn normalize_base_url(
    value: &str,
    allow_insecure_http: bool,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> Result<(String, Url), RelayClientError> {
    let trimmed = value.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(RelayClientError::InvalidConfig);
    }
    let url =
        facets_sync::validate_configured_base_url(value, allow_insecure_http).map_err(|error| {
            if let facets_sync::ConfiguredBaseUrlError::Parse(error) = error {
                diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                    RuntimeDiagnosticErrorClass::SYNC_SOURCE_INVITE_RELAY_NORMALIZE_URL,
                    facets_runtime_foundation::UrlFailureSite::InvitePackageRelayUrlParse
                        .class(error),
                    false,
                );
            }
            RelayClientError::InvalidConfig
        })?;
    Ok((trimmed.to_string(), url))
}
