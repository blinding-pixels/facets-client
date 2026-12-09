use std::{io::Read, sync::Arc};

use crate::{RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage, RuntimeDiagnosticsRecorder};

use super::{
    BlockingAdmissionDocumentPartsUploadTransport, BlockingEpochReservationTransport,
    BlockingMembershipPreflightTransport, BlockingMembershipReconciliationTransport,
};

struct BlockingMembershipRequest {
    http: facets_sync::BlockingRelayHttp,
    request: reqwest::blocking::RequestBuilder,
    diagnostics: Arc<RuntimeDiagnosticsRecorder>,
    space_id: facets_sync::SpaceId,
    payload_limits: facets_sync::RelayPayloadLimits,
}

pub struct BlockingMembershipPreflightClient(BlockingMembershipRequest);

pub struct BlockingMembershipReconciliationClient(BlockingMembershipRequest);

pub struct BlockingAdmissionDocumentPartsUploadClient(BlockingMembershipRequest);
pub struct BlockingEpochReservationClient {
    request: BlockingMembershipRequest,
    requested_stream_ids: Vec<String>,
}

impl BlockingMembershipPreflightClient {
    pub fn prepare(
        diagnostics: Arc<RuntimeDiagnosticsRecorder>,
        client: &facets_sync::BlockingRelayHttp,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::SpaceAdmissionPreflightRequest,
    ) -> Result<Self, facets_sync::RelayClientError> {
        prepare_blocking_membership_request(
            diagnostics,
            client,
            config,
            space_id,
            "preflight",
            &request,
        )
        .map(Self)
    }
}

impl BlockingMembershipPreflightTransport for BlockingMembershipPreflightClient {
    fn preflight_space_admission(
        self,
    ) -> Result<facets_sync::SpaceAdmissionPreflightResponse, facets_sync::RelayClientError> {
        let client = self.0;
        let response = client
            .http
            .exchange(client.request)
            .map_err(facets_sync::RelayClientError::from_reqwest_transport)?;
        let status = response.status().as_u16();
        let body = read_limited_blocking_relay_response(
            response,
            client.payload_limits,
            &client.diagnostics,
        )?;
        if !(200..=299).contains(&status) {
            return Err(facets_sync::relay_error_from_status_body(
                status,
                Some(&body),
            ));
        }
        serde_json::from_slice(&body)
            .map_err(|error| facets_sync::RelayClientError::Decode(error.into()))
    }
}

impl BlockingMembershipReconciliationClient {
    pub fn prepare(
        diagnostics: Arc<RuntimeDiagnosticsRecorder>,
        client: &facets_sync::BlockingRelayHttp,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::SpaceMembershipReconciliationRequest,
    ) -> Result<Self, facets_sync::RelayClientError> {
        prepare_blocking_membership_request(
            diagnostics,
            client,
            config,
            space_id,
            "reconcile",
            &request,
        )
        .map(Self)
    }
}

impl BlockingMembershipReconciliationTransport for BlockingMembershipReconciliationClient {
    fn reconcile_space_membership(
        self,
    ) -> Result<facets_sync::SpaceMembershipReconciliationResponse, facets_sync::RelayClientError>
    {
        let client = self.0;
        let response = client
            .http
            .exchange(client.request)
            .map_err(facets_sync::RelayClientError::from_reqwest_transport)?;
        let status = response.status().as_u16();
        let body = read_limited_blocking_relay_response(
            response,
            client.payload_limits,
            &client.diagnostics,
        )?;
        if !(200..=299).contains(&status) {
            return Err(facets_sync::relay_error_from_status_body(
                status,
                Some(&body),
            ));
        }
        let response: facets_sync::SpaceMembershipReconciliationResponse =
            serde_json::from_slice(&body)
                .map_err(|error| facets_sync::RelayClientError::Decode(error.into()))?;
        if response.roster.space_id != client.space_id {
            return Err(facets_sync::RelayClientError::Protocol(
                "relay-roster-space-mismatch",
            ));
        }
        Ok(response)
    }
}

impl BlockingAdmissionDocumentPartsUploadClient {
    pub fn prepare(
        diagnostics: Arc<RuntimeDiagnosticsRecorder>,
        client: &facets_sync::BlockingRelayHttp,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: &facets_sync::SpaceAdmissionDocumentPartsUploadRequest,
    ) -> Result<Self, facets_sync::RelayClientError> {
        prepare_blocking_membership_request(
            diagnostics,
            client,
            config,
            space_id,
            "admission-document-parts",
            request,
        )
        .map(Self)
    }
}

impl BlockingAdmissionDocumentPartsUploadTransport for BlockingAdmissionDocumentPartsUploadClient {
    fn upload_admission_document_parts(
        self,
    ) -> Result<facets_sync::SpaceAdmissionDocumentPartsUploadResponse, facets_sync::RelayClientError>
    {
        let client = self.0;
        let response = client
            .http
            .exchange(client.request)
            .map_err(facets_sync::RelayClientError::from_reqwest_transport)?;
        let status = response.status().as_u16();
        let body = read_limited_blocking_relay_response(
            response,
            client.payload_limits,
            &client.diagnostics,
        )?;
        if !(200..=299).contains(&status) {
            return Err(facets_sync::relay_error_from_status_body(
                status,
                Some(&body),
            ));
        }
        serde_json::from_slice(&body)
            .map_err(|error| facets_sync::RelayClientError::Decode(error.into()))
    }
}

impl BlockingEpochReservationClient {
    pub fn prepare(
        diagnostics: Arc<RuntimeDiagnosticsRecorder>,
        client: &facets_sync::BlockingRelayHttp,
        config: &facets_sync::RelayClientConfig,
        space_id: &facets_sync::SpaceId,
        request: facets_sync::ScopeEpochReservationRequest,
    ) -> Result<Self, facets_sync::RelayClientError> {
        let requested_stream_ids = request.stream_ids.clone();
        Ok(Self {
            request: prepare_blocking_membership_request(
                diagnostics,
                client,
                config,
                space_id,
                "reserve-epoch",
                &request,
            )?,
            requested_stream_ids,
        })
    }
}

impl BlockingEpochReservationTransport for BlockingEpochReservationClient {
    fn reserve_scope_epoch(
        self,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, facets_sync::RelayClientError> {
        let Self {
            request: client,
            requested_stream_ids,
        } = self;
        let response = client
            .http
            .exchange(client.request)
            .map_err(facets_sync::RelayClientError::from_reqwest_transport)?;
        let status = response.status().as_u16();
        let body = read_limited_blocking_relay_response(
            response,
            client.payload_limits,
            &client.diagnostics,
        )?;
        if !(200..=299).contains(&status) {
            return Err(facets_sync::relay_error_from_status_body(
                status,
                Some(&body),
            ));
        }
        let response: facets_sync::ScopeEpochReservationResponse = serde_json::from_slice(&body)
            .map_err(|error| facets_sync::RelayClientError::Decode(error.into()))?;
        if !response.is_well_formed(&requested_stream_ids) {
            return Err(facets_sync::RelayClientError::Protocol(
                "invalid epoch reservation response",
            ));
        }
        Ok(response)
    }
}

fn membership_request_url_refusal<E: std::error::Error>(
    _unparsed_url: E,
) -> facets_sync::RelayClientError {
    facets_sync::RelayClientError::InvalidConfig
}

fn prepare_blocking_membership_request(
    diagnostics: Arc<RuntimeDiagnosticsRecorder>,
    client: &facets_sync::BlockingRelayHttp,
    config: &facets_sync::RelayClientConfig,
    space_id: &facets_sync::SpaceId,
    operation: &str,
    request: &impl serde::Serialize,
) -> Result<BlockingMembershipRequest, facets_sync::RelayClientError> {
    validate_relay_path_segment(space_id)?;
    validate_relay_path_segment(operation)?;
    let body = serde_json::to_vec(request)
        .map_err(|error| facets_sync::RelayClientError::Decode(error.into()))?;
    if operation == "reconcile" || operation == "admission-document-parts" {
        facets_sync::validate_membership_reconciliation_request_limit(body.len())?;
    } else {
        facets_sync::validate_request_limit(body.len(), config.payload_limits)?;
    }
    let base_url = normalized_relay_base_url(config, &diagnostics)?;
    let url = format!("{base_url}/v1/control/spaces/{space_id}/membership/{operation}");
    let signed = config
        .space_request_signer
        .as_ref()
        .ok_or(facets_sync::RelayClientError::InvalidConfig)?
        .sign_space_request(
            space_id.as_str(),
            None,
            "POST",
            reqwest::Url::parse(&url)
                .map_err(membership_request_url_refusal)?
                .path(),
            &body,
        )?;
    let mut http_request = client
        .post(url)
        .timeout(config.timeout)
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .body(body);
    for (name, value) in facets_sync::space_request_headers(&signed, false) {
        http_request = http_request.header(name, value);
    }
    Ok(BlockingMembershipRequest {
        http: client.clone(),
        request: http_request,
        diagnostics,
        space_id: space_id.clone(),
        payload_limits: config.payload_limits,
    })
}

fn normalized_relay_base_url(
    config: &facets_sync::RelayClientConfig,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> Result<String, facets_sync::RelayClientError> {
    facets_sync::validate_configured_base_url(&config.base_url, config.allow_insecure_http)
        .map_err(|error| {
            if let facets_sync::ConfiguredBaseUrlError::Parse(error) = error {
                diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                    RuntimeDiagnosticErrorClass::CLOUD_SESSION_MEMBERSHIP_BASE_URL_PARSE,
                    facets_runtime_foundation::UrlFailureSite::CloudSessionMembershipBaseUrlParse
                        .class(error),
                    false,
                );
            }
            facets_sync::RelayClientError::InvalidConfig
        })?;
    Ok(config.base_url.trim().trim_end_matches('/').to_string())
}

fn validate_relay_path_segment(value: &str) -> Result<(), facets_sync::RelayClientError> {
    if value.len() > facets_crypto::MAX_SYNC_LOCATOR_ID_BYTES {
        return Err(facets_sync::RelayClientError::InvalidPathSegment);
    }
    if value.is_empty()
        || value.bytes().any(|byte| {
            matches!(
                byte,
                b'/' | b'%' | b'?' | b'#' | b' ' | b'\t' | b'\r' | b'\n'
            )
        })
    {
        return Err(facets_sync::RelayClientError::InvalidPathSegment);
    }
    Ok(())
}

fn read_limited_blocking_relay_response(
    response: reqwest::blocking::Response,
    limits: facets_sync::RelayPayloadLimits,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, facets_sync::RelayClientError> {
    if response
        .content_length()
        .is_some_and(|content_length| content_length > limits.max_response_bytes as u64)
    {
        return Err(facets_sync::RelayClientError::PayloadTooLarge);
    }
    let mut body = Vec::new();
    response
        .take((limits.max_response_bytes as u64).saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                RuntimeDiagnosticErrorClass::CLOUD_SESSION_MEMBERSHIP_RESPONSE_BODY_READ,
                RuntimeDiagnosticErrorClass::cloud_session_membership_response_body_read_diagnostic_class(&error),
                true,
            );
            facets_sync::RelayClientError::http_response_body_transport()
        })?;
    facets_sync::validate_response_limit(body.len(), limits)?;
    Ok(body)
}
