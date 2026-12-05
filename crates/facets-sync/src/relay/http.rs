use crate::RelayClientDiagnosticClass as SourceClass;
#[cfg(any(test, feature = "test-support"))]
use reqwest::blocking::{Client as BlockingClient, RequestBuilder as BlockingRequestBuilder};
use reqwest::{
    header::CONTENT_TYPE, Client as AsyncClient, RequestBuilder as AsyncRequestBuilder, Url,
};
use serde::de::DeserializeOwned;
#[cfg(any(test, feature = "test-support"))]
use std::io::Read;
use std::sync::Arc;

#[cfg(any(test, feature = "test-support"))]
use crate::RelayTransport;
use crate::{
    classify_relay_client_error, encode_publish_request_within_limit, validate_envelope_limit,
    validate_membership_reconciliation_request_limit, validate_membership_roster_response,
    validate_publish_response, validate_read_mls_artifacts_response, validate_replay_response,
    validate_request_limit, validate_response_limit, validate_stream_head_response,
    AsyncRelayTransport, EnsureRelayHistoryGenerationRequest, PublishEnvelopeRequest,
    PublishEnvelopeResponse, ReadMlsArtifactsForDeviceRequest, ReadMlsArtifactsForDeviceResponse,
    RelayClientConfig, RelayClientError, RelayControlPlaneHeaders, RelayErrorResponse,
    RelayFailureClass, RelayPayloadLimits, ReplayRequest, ReplayResponse,
    SafeRelayResponseCoordinates, ScopeEpochReservationRequest, ScopeEpochReservationResponse,
    SpaceMembershipFreezeRequest, SpaceMembershipFreezeResponse,
    SpaceMembershipReconciliationRequest, SpaceMembershipReconciliationResponse,
    SpaceMembershipRosterResponse, StreamHeadRequest, StreamHeadResponse, RELAY_ACCOUNT_ID_HEADER,
    RELAY_ACCOUNT_PUBLIC_KEY_HEADER, RELAY_DEVICE_ID_HEADER,
};

const MAX_ERROR_RESPONSE_BYTES: usize = 16 * 1024;
pub const HISTORY_GENERATION_HEADER: &str = "x-facets-relay-history-generation";

mod account_recovery;
mod device_link;
pub use device_link::DeviceLinkRecoveryLink;

pub struct HttpRelayClient {
    #[cfg(any(test, feature = "test-support"))]
    blocking_client: Option<BlockingClient>,
    async_client: Arc<AsyncClient>,
    config: RelayClientConfig,
    base_url: String,
    last_history_generation: Option<String>,
}

pub struct HttpRelayClientFactory {
    async_client: Arc<AsyncClient>,
    config: RelayClientConfig,
    base_url: String,
}

#[derive(Clone)]
pub struct HttpRelayConnectionPool {
    async_client: Arc<AsyncClient>,
}

impl HttpRelayConnectionPool {
    pub fn new() -> Result<Self, RelayClientError> {
        let async_client = AsyncClient::builder()
            .default_headers(crate::relay_client_default_headers())
            .build()
            .map_err(RelayClientError::from_reqwest_transport)?;
        Ok(Self {
            async_client: Arc::new(async_client),
        })
    }
}

impl HttpRelayClientFactory {
    pub fn new(config: RelayClientConfig) -> Result<Self, RelayClientError> {
        let pool = HttpRelayConnectionPool::new()?;
        Self::with_connection_pool(config, &pool)
    }

    pub fn with_connection_pool(
        config: RelayClientConfig,
        pool: &HttpRelayConnectionPool,
    ) -> Result<Self, RelayClientError> {
        let base_url = normalize_base_url(&config.base_url, config.allow_insecure_http)?;
        Ok(Self {
            async_client: Arc::clone(&pool.async_client),
            config,
            base_url,
        })
    }

    pub fn client(&self) -> HttpRelayClient {
        HttpRelayClient {
            #[cfg(any(test, feature = "test-support"))]
            blocking_client: None,
            async_client: Arc::clone(&self.async_client),
            config: self.config.clone(),
            base_url: self.base_url.clone(),
            last_history_generation: None,
        }
    }
}

impl std::fmt::Debug for HttpRelayClient {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HttpRelayClient")
            .field("config", &self.config)
            .field("base_url", &"redacted")
            .finish_non_exhaustive()
    }
}

impl HttpRelayClient {
    pub fn new(config: RelayClientConfig) -> Result<Self, RelayClientError> {
        Ok(HttpRelayClientFactory::new(config)?.client())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn health(&mut self) -> Result<(), RelayClientError> {
        let url = format!("{}/healthz", self.base_url);
        let request = self.blocking_client()?.get(url);
        let response = self
            .authorized_blocking(request)
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if !response.status().is_success() {
            return Err(relay_error_from_blocking_response(
                response,
                self.config.payload_limits,
            ));
        }

        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn ready(&mut self) -> Result<(), RelayClientError> {
        let url = format!("{}/readyz", self.base_url);
        let request = self.blocking_client()?.get(url);
        let response = self
            .authorized_blocking(request)
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if !response.status().is_success() {
            return Err(relay_error_from_blocking_response(
                response,
                self.config.payload_limits,
            ));
        }

        Ok(())
    }

    pub async fn health_async(&mut self) -> Result<(), RelayClientError> {
        self.probe_async("healthz").await
    }

    async fn probe_async(&mut self, path: &'static str) -> Result<(), RelayClientError> {
        let response = self
            .authorized_async(self.async_client.get(format!("{}/{path}", self.base_url)))
            .send()
            .await
            .map_err(RelayClientError::from_reqwest_transport)?;
        if !response.status().is_success() {
            return Err(
                relay_error_from_async_response(response, self.config.payload_limits).await,
            );
        }

        Ok(())
    }

    pub async fn ready_async(&mut self) -> Result<(), RelayClientError> {
        self.probe_async("readyz").await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn head(
        &mut self,
        scope_id: &crate::ScopeId,
        stream_id: &str,
    ) -> Result<StreamHeadResponse, RelayClientError> {
        RelayTransport::head(self, StreamHeadRequest::new(scope_id.clone(), stream_id))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn reconcile_space_membership(
        &mut self,
        space_id: &crate::SpaceId,
        request: SpaceMembershipReconciliationRequest,
    ) -> Result<SpaceMembershipReconciliationResponse, RelayClientError> {
        validate_path_segment(space_id)?;
        let body =
            serde_json::to_vec(&request).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_membership_reconciliation_request_limit(body.len())?;
        let url = format!(
            "{}/v1/control/spaces/{}/membership/reconcile",
            self.base_url, space_id
        );
        let request = self
            .blocking_client()?
            .post(&url)
            .header(CONTENT_TYPE, "application/json")
            .body(body.clone());
        let request = self.space_signed_blocking(request, space_id, "POST", &url, &body, false)?;
        let response: SpaceMembershipReconciliationResponse = self.send_json(request)?;
        validate_response_space(space_id, &response.roster.space_id)?;
        validate_membership_roster_response(&response.roster)?;

        Ok(response)
    }

    async fn post_membership_request_async<Q: serde::Serialize, R: DeserializeOwned>(
        &mut self,
        space_id: &crate::SpaceId,
        operation: &str,
        body: &Q,
    ) -> Result<R, RelayClientError> {
        validate_path_segment(space_id)?;
        let body =
            serde_json::to_vec(body).map_err(|error| RelayClientError::Decode(error.into()))?;
        if operation == "reconcile" {
            validate_membership_reconciliation_request_limit(body.len())?;
        } else {
            validate_request_limit(body.len(), self.config.payload_limits)?;
        }
        let url = format!(
            "{}/v1/control/spaces/{}/membership/{}",
            self.base_url, space_id, operation
        );
        let request = self
            .async_client
            .post(&url)
            .header(CONTENT_TYPE, "application/json")
            .body(body.clone());
        let request = self.space_signed_async(request, space_id, "POST", &url, &body, false)?;
        self.send_json_async(request).await
    }

    pub async fn submit_scope_closed_notice_async(
        &mut self,
        scope_id: &crate::ScopeId,
        bytes: &[u8],
    ) -> Result<(), RelayClientError> {
        validate_path_segment(scope_id)?;
        validate_request_limit(bytes.len(), self.config.payload_limits)?;
        let url = format!("{}/v1/control/scopes/{}/closed", self.base_url, scope_id);
        let request = self
            .async_client
            .post(&url)
            .header(CONTENT_TYPE, "application/json")
            .body(bytes.to_vec());
        let response = self
            .space_signed_async(request, scope_id, "POST", &url, bytes, false)?
            .send()
            .await
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(());
        }
        Err(relay_error_from_async_response(response, self.config.payload_limits).await)
    }

    pub async fn delete_account_async(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        request: &crate::relay::transport::account_deletion::AccountDeletionRequest,
    ) -> Result<crate::relay::transport::account_deletion::AccountDeletionOutcome, RelayClientError>
    {
        let body =
            serde_json::to_vec(request).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .async_client
            .post(format!("{}/v1/control/account/delete", self.base_url))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let request = self.with_control_plane_headers_async(request, headers);
        let response: crate::relay::transport::account_deletion::AccountDeletionResponse =
            self.send_json_async(self.authorized_async(request)).await?;
        Ok(response.outcome)
    }

    pub async fn solo_owned_spaces_async(
        &mut self,
        headers: &RelayControlPlaneHeaders,
    ) -> Result<crate::relay::transport::account_deletion::SoloOwnedSpacesResponse, RelayClientError>
    {
        let request = self.async_client.post(format!(
            "{}/v1/control/account/solo-owned-spaces",
            self.base_url
        ));
        let request = self.with_control_plane_headers_async(request, headers);
        self.send_json_async(self.authorized_async(request)).await
    }

    pub async fn close_solo_owned_space_async(
        &mut self,
        headers: &RelayControlPlaneHeaders,
        request: &crate::relay::transport::account_deletion::CloseSoloOwnedSpaceRequest,
    ) -> Result<
        crate::relay::transport::account_deletion::CloseSoloOwnedSpaceResponse,
        RelayClientError,
    > {
        let body =
            serde_json::to_vec(request).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(body.len(), self.config.payload_limits)?;
        let request = self
            .async_client
            .post(format!(
                "{}/v1/control/account/solo-owned-spaces/close",
                self.base_url
            ))
            .header(CONTENT_TYPE, "application/json")
            .body(body);
        let request = self.with_control_plane_headers_async(request, headers);
        self.send_json_async(self.authorized_async(request)).await
    }

    pub async fn freeze_space_closure_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: crate::SpaceClosureFreezeRequest,
    ) -> Result<SpaceMembershipFreezeResponse, RelayClientError> {
        self.post_membership_request_async(space_id, "closure/freeze", &request)
            .await
    }

    pub async fn reconcile_space_closure_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: crate::SpaceClosureReconciliationRequest,
    ) -> Result<crate::SpaceClosureReconciliationResponse, RelayClientError> {
        self.post_membership_request_async(space_id, "closure/reconcile", &request)
            .await
    }

    pub async fn reconcile_space_membership_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: SpaceMembershipReconciliationRequest,
    ) -> Result<SpaceMembershipReconciliationResponse, RelayClientError> {
        let response: SpaceMembershipReconciliationResponse = self
            .post_membership_request_async(space_id, "reconcile", &request)
            .await?;
        validate_response_space(space_id, &response.roster.space_id)?;
        validate_membership_roster_response(&response.roster)?;

        Ok(response)
    }

    pub async fn list_space_admission_document_parts_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: crate::SpaceAdmissionDocumentPartsListRequest,
    ) -> Result<crate::SpaceAdmissionDocumentPartsListResponse, RelayClientError> {
        let response: crate::SpaceAdmissionDocumentPartsListResponse = self
            .post_membership_request_async(space_id, "admission-document-parts/list", &request)
            .await?;
        if response.parts.len() > crate::RELAY_ADMISSION_DOCUMENT_PART_LIST_PAGE_SIZE
            || response.next_after.is_some_and(|next| {
                response
                    .parts
                    .last()
                    .map(crate::SpaceAdmissionDocumentPartListing::digest)
                    != Some(next)
            })
        {
            return Err(RelayClientError::Protocol(
                "invalid admission document part listing",
            ));
        }
        Ok(response)
    }

    pub async fn fetch_space_admission_document_parts_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: crate::SpaceAdmissionDocumentPartsFetchRequest,
    ) -> Result<crate::SpaceAdmissionDocumentPartsFetchResponse, RelayClientError> {
        let requested = request.parts.clone();
        let response: crate::SpaceAdmissionDocumentPartsFetchResponse = self
            .post_membership_request_async(space_id, "admission-document-parts/fetch", &request)
            .await?;
        if response
            .parts
            .iter()
            .any(|part| !requested.contains(&part.digest()))
        {
            return Err(RelayClientError::Protocol(
                "admission document part fetch returned an unrequested part",
            ));
        }
        Ok(response)
    }

    pub async fn delete_space_admission_document_parts_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: crate::SpaceAdmissionDocumentPartsDeleteRequest,
    ) -> Result<crate::SpaceAdmissionDocumentPartsDeleteResponse, RelayClientError> {
        self.post_membership_request_async(space_id, "admission-document-parts/delete", &request)
            .await
    }

    pub async fn freeze_space_member_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: SpaceMembershipFreezeRequest,
    ) -> Result<SpaceMembershipFreezeResponse, RelayClientError> {
        let response: SpaceMembershipFreezeResponse = self
            .post_membership_request_async(space_id, "freeze", &request)
            .await?;
        let live_freeze = response.accepted_event.is_none()
            && response.frozen_until_unix_ms > 0
            && response.frozen_heads.len() == 2
            && response.frozen_heads[0].stream_id == request.native_stream_id
            && response.frozen_heads[1].stream_id == request.opaque_stream_id;
        let settled = response.accepted_event.is_some()
            && response.frozen_until_unix_ms == 0
            && response.frozen_heads.is_empty();
        if response.space_id != *space_id || !(live_freeze || settled) {
            return Err(RelayClientError::Protocol(
                "invalid membership freeze response",
            ));
        }
        Ok(response)
    }

    pub async fn reserve_scope_epoch_async(
        &mut self,
        space_id: &crate::SpaceId,
        request: ScopeEpochReservationRequest,
    ) -> Result<ScopeEpochReservationResponse, RelayClientError> {
        if request.scope_id != crate::ScopeId::for_space(space_id)
            || request.base_epoch == 0
            || request.target_epoch != request.base_epoch.checked_add(1).unwrap_or(0)
        {
            return Err(RelayClientError::InvalidEnvelope);
        }
        let response: ScopeEpochReservationResponse = self
            .post_membership_request_async(space_id, "reserve-epoch", &request)
            .await?;
        if !response.is_well_formed(&request.stream_ids) {
            return Err(RelayClientError::Protocol(
                "invalid epoch reservation response",
            ));
        }
        Ok(response)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn space_members(
        &mut self,
        space_id: &crate::SpaceId,
    ) -> Result<SpaceMembershipRosterResponse, RelayClientError> {
        validate_path_segment(space_id)?;
        let url = format!("{}/v1/control/spaces/{}/members", self.base_url, space_id);
        let request = self.blocking_client()?.get(&url);
        let request = self.space_signed_blocking(request, space_id, "GET", &url, &[], false)?;
        let response: SpaceMembershipRosterResponse = self.send_json(request)?;
        validate_response_space(space_id, &response.space_id)?;
        validate_membership_roster_response(&response)?;

        Ok(response)
    }

    pub async fn space_members_async(
        &mut self,
        space_id: &crate::SpaceId,
    ) -> Result<SpaceMembershipRosterResponse, RelayClientError> {
        validate_path_segment(space_id)?;
        let url = format!("{}/v1/control/spaces/{}/members", self.base_url, space_id);
        let request = self.async_client.get(&url);
        let request = self.space_signed_async(request, space_id, "GET", &url, &[], false)?;
        let response: SpaceMembershipRosterResponse = self.send_json_async(request).await?;
        validate_response_space(space_id, &response.space_id)?;
        validate_membership_roster_response(&response)?;

        Ok(response)
    }

    pub async fn paid_space_billing_status_async(
        &mut self,
        space_id: &crate::SpaceId,
    ) -> Result<Option<crate::PaidSpaceBillingStatusResponse>, RelayClientError> {
        validate_path_segment(space_id)?;
        let url = format!(
            "{}/v1/control/spaces/{}/paid-billing",
            self.base_url, space_id
        );
        let request = self.async_client.get(&url);
        let request = self.space_signed_async(request, space_id, "GET", &url, &[], false)?;
        let response: crate::PaidSpaceBillingStatusResponse =
            match self.send_json_async(request).await {
                Ok(response) => response,
                Err(error)
                    if matches!(
                        error.public_parent(),
                        RelayClientError::Relay { status: 404, .. }
                    ) =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(error),
            };
        validate_response_space(space_id, &response.space_id)?;
        Ok(Some(response))
    }

    pub async fn space_storage_usage_async(
        &mut self,
        scope_id: &crate::ScopeId,
    ) -> Result<crate::relay::transport::object_broker::SpaceStorageUsage, RelayClientError> {
        let body = serde_json::to_vec(
            &crate::relay::transport::object_broker::SpaceStorageUsageRequest {
                scope_id: scope_id.clone(),
            },
        )
        .map_err(|error| RelayClientError::Decode(error.into()))?;
        let url = format!("{}/v1/files/storage-usage", self.base_url);
        let request = self
            .async_client
            .post(&url)
            .header(CONTENT_TYPE, "application/json")
            .body(body.clone());
        let request = self.space_signed_async(request, scope_id, "POST", &url, &body, false)?;
        self.send_json_async(request).await
    }

    pub async fn available_data_backups_async(
        &self,
    ) -> Result<
        crate::relay::transport::vault_backups::DataBackupGenerationsResponse,
        RelayClientError,
    > {
        let request = self.with_configured_control_plane_headers_async(
            self.async_client
                .get(format!("{}/v1/data-backups/generations", self.base_url)),
        );
        self.send_json_async(self.authorized_async(request)).await
    }

    pub async fn register_space_member_key_async(
        &mut self,
        space_id: &str,
        device_label: &str,
        registration: &crate::SpaceMemberKeyRegistrationRequest,
    ) -> Result<(), RelayClientError> {
        validate_path_segment(space_id)?;
        let bytes = serde_json::to_vec(registration)
            .map_err(|error| RelayClientError::Decode(error.into()))?;
        let url = format!(
            "{}/v1/control/spaces/{}/membership/member-key",
            self.base_url, space_id
        );
        let request = self
            .async_client
            .post(&url)
            .header(CONTENT_TYPE, "application/json")
            .body(bytes.clone());
        let response = self
            .space_signed_for_device_async(
                request,
                space_id,
                Some(device_label),
                "POST",
                &url,
                &bytes,
                true,
            )?
            .send()
            .await
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status() == reqwest::StatusCode::NO_CONTENT {
            return Ok(());
        }
        Err(relay_error_from_async_response(response, self.config.payload_limits).await)
    }

    pub async fn load_account_sealed_record_async(
        &mut self,
        kind: crate::relay::transport::account_sealed_record::AccountSealedRecordKind,
    ) -> Result<
        Option<crate::relay::transport::account_sealed_record::AccountSealedRecord>,
        RelayClientError,
    > {
        let url = format!(
            "{}{}",
            self.base_url,
            crate::relay::transport::account_sealed_record::account_sealed_record_route(kind)
        );
        let request = self.async_client.get(url);
        let request = self.with_configured_control_plane_headers_async(request);
        let request = self.authorized_async(request);
        match self.send_json_async(request).await {
            Ok(record) => Ok(Some(record)),
            Err(error)
                if matches!(
                    error.public_parent(),
                    RelayClientError::Relay { status: 404, .. }
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    pub async fn account_billing_status_async(
        &mut self,
    ) -> Result<crate::AccountBillingStatusResponse, RelayClientError> {
        let url = format!("{}/v1/account/billing", self.base_url);
        let request = self.async_client.get(url);
        let request = self.with_configured_control_plane_headers_async(request);
        let request = self.authorized_async(request);
        let response: crate::AccountBillingStatusResponse = self.send_json_async(request).await?;
        if response.devices_allowed < 1 || response.storage_limit_bytes < 0 {
            return Err(RelayClientError::Protocol(
                "invalid account billing status response",
            ));
        }
        Ok(response)
    }

    pub async fn load_profile_record_async(
        &mut self,
        locator: &str,
    ) -> Result<
        Option<crate::relay::transport::account_sealed_record::AccountSealedRecord>,
        RelayClientError,
    > {
        let url = format!(
            "{}{}",
            self.base_url,
            crate::relay::transport::account_sealed_record::profile_route(locator)
        );
        match self.send_json_async(self.async_client.get(url)).await {
            Ok(record) => Ok(Some(record)),
            Err(error)
                if matches!(
                    error.public_parent(),
                    RelayClientError::Relay { status: 404, .. }
                ) =>
            {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    pub async fn register_push_async(
        &mut self,
        request: &crate::relay::transport::push_wake::PushRegistrationRequest,
    ) -> Result<(), RelayClientError> {
        self.post_push_async(
            crate::relay::transport::push_wake::PUSH_REGISTRATION_ROUTE,
            request,
        )
        .await
    }

    pub async fn remove_push_registration_async(
        &mut self,
        request: &crate::relay::transport::push_wake::PushRegistrationRemoveRequest,
    ) -> Result<(), RelayClientError> {
        self.post_push_async(
            crate::relay::transport::push_wake::PUSH_REGISTRATION_REMOVE_ROUTE,
            request,
        )
        .await
    }

    pub async fn retire_push_secret_async(
        &mut self,
        request: &crate::relay::transport::push_wake::PushSecretRetireRequest,
    ) -> Result<(), RelayClientError> {
        self.post_push_async(
            crate::relay::transport::push_wake::PUSH_SECRET_RETIRE_ROUTE,
            request,
        )
        .await
    }

    pub async fn wake_push_async(
        &mut self,
        request: &crate::relay::transport::push_wake::PushWakeRequest,
    ) -> Result<(), RelayClientError> {
        self.post_push_async(crate::relay::transport::push_wake::PUSH_WAKE_ROUTE, request)
            .await
    }

    async fn post_push_async(
        &self,
        route: &str,
        request: &impl serde::Serialize,
    ) -> Result<(), RelayClientError> {
        let bytes =
            serde_json::to_vec(request).map_err(|error| RelayClientError::Decode(error.into()))?;
        let response = self
            .async_client
            .post(format!("{}{route}", self.base_url))
            .timeout(self.config.timeout)
            .header(CONTENT_TYPE, "application/json")
            .body(bytes)
            .send()
            .await
            .map_err(RelayClientError::from_reqwest_transport)?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(relay_error_from_async_response(response, self.config.payload_limits).await)
    }

    pub async fn store_account_sealed_record_async(
        &mut self,
        kind: crate::relay::transport::account_sealed_record::AccountSealedRecordKind,
        request: &crate::relay::transport::account_sealed_record::StoreAccountSealedRecordRequest,
    ) -> Result<crate::relay::transport::account_sealed_record::AccountSealedRecord, RelayClientError>
    {
        let bytes =
            serde_json::to_vec(request).map_err(|error| RelayClientError::Decode(error.into()))?;
        validate_request_limit(bytes.len(), self.config.payload_limits)?;
        let url = format!(
            "{}{}",
            self.base_url,
            crate::relay::transport::account_sealed_record::account_sealed_record_route(kind)
        );
        let request = self
            .async_client
            .put(url)
            .header(CONTENT_TYPE, "application/json")
            .body(bytes);
        let request = self.with_configured_control_plane_headers_async(request);
        let request = self.authorized_async(request);
        self.send_json_async(request).await
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn read_mls_artifacts_for_device(
        &mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, RelayClientError> {
        validate_sync_path_locator(&request.scope_id, &request.stream_id)?;
        validate_path_segment(&request.target_device_id)?;
        let url = format!(
            "{}/v1/sync/scopes/{}/streams/{}/devices/{}/mls-artifacts",
            self.base_url, request.scope_id, request.stream_id, request.target_device_id
        );
        let mut url = Url::parse(&url).map_err(|error| {
            RelayClientError::InvalidConfig
                .with_source_diagnostic(SourceClass::SourceHttpReadMlsArtifactsUrl(error))
        })?;
        if let Some(since_epoch) = request.since_epoch_exclusive {
            url.query_pairs_mut()
                .append_pair("sinceEpochExclusive", &since_epoch.to_string());
        }
        let http_request = self.blocking_client()?.get(url.as_str());
        let http_request = self.space_signed_blocking(
            http_request,
            &request.scope_id,
            "GET",
            url.as_str(),
            &[],
            false,
        )?;
        let response: ReadMlsArtifactsForDeviceResponse = self.send_json(http_request)?;
        validate_response_locator(
            &request.scope_id,
            &request.stream_id,
            &response.scope_id,
            &response.stream_id,
        )?;
        if response.target_device_id != request.target_device_id {
            return Err(RelayClientError::InvalidEnvelope);
        }
        validate_read_mls_artifacts_response(&response)?;

        Ok(response)
    }

    pub async fn read_mls_artifacts_for_device_async(
        &mut self,
        request: ReadMlsArtifactsForDeviceRequest,
    ) -> Result<ReadMlsArtifactsForDeviceResponse, RelayClientError> {
        validate_sync_path_locator(&request.scope_id, &request.stream_id)?;
        validate_path_segment(&request.target_device_id)?;
        let url = format!(
            "{}/v1/sync/scopes/{}/streams/{}/devices/{}/mls-artifacts",
            self.base_url, request.scope_id, request.stream_id, request.target_device_id
        );
        let mut url = Url::parse(&url).map_err(|error| {
            RelayClientError::InvalidConfig
                .with_source_diagnostic(SourceClass::SourceHttpReadMlsArtifactsAsyncUrl(error))
        })?;
        if let Some(since_epoch) = request.since_epoch_exclusive {
            url.query_pairs_mut()
                .append_pair("sinceEpochExclusive", &since_epoch.to_string());
        }
        if let Some(registration) = request.member_registration.as_ref() {
            self.register_space_member_key_async(
                &request.scope_id,
                &request.target_device_id,
                registration,
            )
            .await?;
        }
        let http_request = self.async_client.get(url.as_str());
        let http_request = self.space_signed_for_device_async(
            http_request,
            &request.scope_id,
            Some(&request.target_device_id),
            "GET",
            url.as_str(),
            &[],
            false,
        )?;
        let response: ReadMlsArtifactsForDeviceResponse =
            self.send_json_async(http_request).await?;
        validate_response_locator(
            &request.scope_id,
            &request.stream_id,
            &response.scope_id,
            &response.stream_id,
        )?;
        if response.target_device_id != request.target_device_id {
            return Err(RelayClientError::InvalidEnvelope);
        }
        validate_read_mls_artifacts_response(&response)?;

        Ok(response)
    }

    fn space_signed_async(
        &self,
        request: AsyncRequestBuilder,
        space_id: &str,
        method: &str,
        url: &str,
        body: &[u8],
        include_founder_key: bool,
    ) -> Result<AsyncRequestBuilder, RelayClientError> {
        self.space_signed_for_device_async(
            request,
            space_id,
            None,
            method,
            url,
            body,
            include_founder_key,
        )
    }

    fn space_signed_for_device_async(
        &self,
        request: AsyncRequestBuilder,
        space_id: &str,
        device_label: Option<&str>,
        method: &str,
        url: &str,
        body: &[u8],
        include_founder_key: bool,
    ) -> Result<AsyncRequestBuilder, RelayClientError> {
        let signed = self.sign_space_request(space_id, device_label, method, url, body)?;
        let mut request = request.timeout(self.config.timeout);
        for (name, value) in
            super::space_request_signing::space_request_headers(&signed, include_founder_key)
        {
            request = request.header(name, value);
        }
        Ok(request)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn space_signed_blocking(
        &self,
        request: BlockingRequestBuilder,
        space_id: &str,
        method: &str,
        url: &str,
        body: &[u8],
        include_founder_key: bool,
    ) -> Result<BlockingRequestBuilder, RelayClientError> {
        let signed = self.sign_space_request(space_id, None, method, url, body)?;
        let mut request = request;
        for (name, value) in
            super::space_request_signing::space_request_headers(&signed, include_founder_key)
        {
            request = request.header(name, value);
        }
        Ok(request)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn space_signed_for_device_blocking(
        &self,
        request: BlockingRequestBuilder,
        space_id: &str,
        device_label: Option<&str>,
        method: &str,
        url: &str,
        body: &[u8],
    ) -> Result<BlockingRequestBuilder, RelayClientError> {
        let signed = self.sign_space_request(space_id, device_label, method, url, body)?;
        let mut request = request;
        for (name, value) in super::space_request_signing::space_request_headers(&signed, false) {
            request = request.header(name, value);
        }
        Ok(request)
    }

    fn sign_space_request(
        &self,
        space_id: &str,
        device_label: Option<&str>,
        method: &str,
        url: &str,
        body: &[u8],
    ) -> Result<crate::SignedSpaceRequest, RelayClientError> {
        let url = Url::parse(url).map_err(signed_space_request_url_refusal)?;
        let path_and_query = match url.query() {
            Some(query) => format!("{}?{}", url.path(), query),
            None => url.path().to_string(),
        };
        self.config
            .space_request_signer
            .as_ref()
            .ok_or(RelayClientError::InvalidConfig)?
            .sign_space_request(space_id, device_label, method, &path_and_query, body)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn authorized_blocking(&self, request: BlockingRequestBuilder) -> BlockingRequestBuilder {
        match self.config.bearer_token.as_deref() {
            Some(token) if !token.is_empty() => request.bearer_auth(token),
            _ => request,
        }
    }

    fn authorized_async(&self, request: AsyncRequestBuilder) -> AsyncRequestBuilder {
        let request = request.timeout(self.config.timeout);
        match self.config.bearer_token.as_deref() {
            Some(token) if !token.is_empty() => request.bearer_auth(token),
            _ => request,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    fn with_founder_account_session_blocking(
        &self,
        request: BlockingRequestBuilder,
    ) -> BlockingRequestBuilder {
        let request = self.authorized_blocking(request);
        match self.config.control_plane_headers.as_ref() {
            Some(headers) => request
                .header(RELAY_ACCOUNT_ID_HEADER, headers.facets_account_id.as_str())
                .header(RELAY_DEVICE_ID_HEADER, headers.device_id.as_str())
                .header(
                    RELAY_ACCOUNT_PUBLIC_KEY_HEADER,
                    headers.account_public_key.as_str(),
                ),
            None => request,
        }
    }

    fn with_configured_control_plane_headers_async(
        &self,
        request: AsyncRequestBuilder,
    ) -> AsyncRequestBuilder {
        match self.config.control_plane_headers.as_ref() {
            Some(headers) => self.with_control_plane_headers_async(request, headers),
            None => request,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    fn with_history_generation(&self, request: BlockingRequestBuilder) -> BlockingRequestBuilder {
        match self.last_history_generation.as_deref() {
            Some(generation) => request.header(HISTORY_GENERATION_HEADER, generation),
            None => request,
        }
    }

    fn with_history_generation_async(&self, request: AsyncRequestBuilder) -> AsyncRequestBuilder {
        match self.last_history_generation.as_deref() {
            Some(generation) => request.header(HISTORY_GENERATION_HEADER, generation),
            None => request,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    fn blocking_client(&mut self) -> Result<&BlockingClient, RelayClientError> {
        if self.blocking_client.is_none() {
            self.blocking_client = Some(Self::build_blocking_client(&self.config)?);
        }
        self.blocking_client
            .as_ref()
            .ok_or_else(|| RelayClientError::Transport("blocking relay client unavailable".into()))
    }

    #[cfg(any(test, feature = "test-support"))]
    fn build_blocking_client(
        config: &RelayClientConfig,
    ) -> Result<BlockingClient, RelayClientError> {
        BlockingClient::builder()
            .default_headers(crate::relay_client_default_headers())
            .timeout(config.timeout)
            .build()
            .map_err(RelayClientError::from_reqwest_transport)
    }

    fn with_control_plane_headers_async(
        &self,
        request: AsyncRequestBuilder,
        headers: &RelayControlPlaneHeaders,
    ) -> AsyncRequestBuilder {
        request
            .header(RELAY_ACCOUNT_ID_HEADER, headers.facets_account_id.as_str())
            .header(RELAY_DEVICE_ID_HEADER, headers.device_id.as_str())
            .header(
                RELAY_ACCOUNT_PUBLIC_KEY_HEADER,
                headers.account_public_key.as_str(),
            )
    }

    #[cfg(any(test, feature = "test-support"))]
    fn send_json<T: DeserializeOwned>(
        &self,
        request: BlockingRequestBuilder,
    ) -> Result<T, RelayClientError> {
        self.send_json_with_headers(request).map(|(body, _)| body)
    }

    #[cfg(any(test, feature = "test-support"))]
    fn send_json_with_headers<T: DeserializeOwned>(
        &self,
        request: BlockingRequestBuilder,
    ) -> Result<(T, reqwest::header::HeaderMap), RelayClientError> {
        let response = request
            .send()
            .map_err(RelayClientError::from_reqwest_transport)?;
        if !response.status().is_success() {
            return Err(relay_error_from_blocking_response(
                response,
                self.config.payload_limits,
            ));
        }

        let headers = response.headers().clone();
        let declared_length = response.content_length();
        let parsed =
            decode_bounded_relay_json(response, declared_length, self.config.payload_limits)?;
        Ok((parsed, headers))
    }

    async fn send_json_async<T: DeserializeOwned>(
        &self,
        request: AsyncRequestBuilder,
    ) -> Result<T, RelayClientError> {
        self.send_json_async_with_headers(request)
            .await
            .map(|(body, _)| body)
    }

    async fn send_json_async_with_headers<T: DeserializeOwned>(
        &self,
        request: AsyncRequestBuilder,
    ) -> Result<(T, reqwest::header::HeaderMap), RelayClientError> {
        let response = request
            .send()
            .await
            .map_err(RelayClientError::from_reqwest_transport)?;
        if !response.status().is_success() {
            return Err(
                relay_error_from_async_response(response, self.config.payload_limits).await,
            );
        }

        let headers = response.headers().clone();
        let parsed = decode_bounded_relay_json_async(response, self.config.payload_limits).await?;
        Ok((parsed, headers))
    }

    fn record_history_generation(&mut self, headers: &reqwest::header::HeaderMap) {
        self.last_history_generation = headers
            .get(HISTORY_GENERATION_HEADER)
            .and_then(|value| {
                value
                    .to_str()
                    .map_or_else(|reqwest::header::ToStrError { .. }| None, Some)
            })
            .map(str::to_owned);
    }
}

#[cfg(any(test, feature = "test-support"))]
fn relay_error_from_blocking_response(
    response: reqwest::blocking::Response,
    payload_limits: RelayPayloadLimits,
) -> RelayClientError {
    let status = response.status().as_u16();
    let declared_length = response.content_length();
    let mut coordinates = safe_relay_response_coordinates(response.headers(), declared_length);
    let body = read_limited_error_response_body_blocking(response, payload_limits);
    if let Some(body) = body.as_deref() {
        coordinates.body_bytes =
            u64::try_from(body.len()).map_or_else(|std::num::TryFromIntError { .. }| None, Some);
    }
    relay_error_from_status_body_with_coordinates(status, body.as_deref(), Some(coordinates))
}

pub async fn relay_error_from_async_response(
    response: reqwest::Response,
    payload_limits: RelayPayloadLimits,
) -> RelayClientError {
    let status = response.status().as_u16();
    let declared_length = response.content_length();
    let mut coordinates = safe_relay_response_coordinates(response.headers(), declared_length);
    let body = read_limited_error_response_body_async(response, payload_limits).await;
    if let Some(body) = body.as_deref() {
        coordinates.body_bytes =
            u64::try_from(body.len()).map_or_else(|std::num::TryFromIntError { .. }| None, Some);
    }
    relay_error_from_status_body_with_coordinates(status, body.as_deref(), Some(coordinates))
}

pub fn relay_error_from_status_body(status: u16, body: Option<&[u8]>) -> RelayClientError {
    relay_error_from_status_body_with_coordinates(status, body, None)
}

pub fn relay_error_from_status_body_with_coordinates(
    status: u16,
    body: Option<&[u8]>,
    coordinates: Option<SafeRelayResponseCoordinates>,
) -> RelayClientError {
    let Some(error) = body
        .and_then(
            |body| match serde_json::from_slice::<RelayErrorResponse>(body) {
                Ok(error) => Some(error),
                Err(serde_json::Error { .. }) => None,
            },
        )
        .filter(RelayErrorResponse::is_valid)
        .filter(|error| error.status_hint() == status)
    else {
        return RelayClientError::InvalidErrorResponse {
            status,
            coordinates,
        };
    };
    RelayClientError::relay_with_coordinates(status, error, coordinates)
}

pub fn safe_relay_response_coordinates(
    headers: &reqwest::header::HeaderMap,
    declared_body_bytes: Option<u64>,
) -> SafeRelayResponseCoordinates {
    let content_type_category = headers
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| {
            value
                .to_str()
                .map_or_else(|reqwest::header::ToStrError { .. }| None, Some)
        })
        .map(|value| {
            let essence = value.split(';').next().unwrap_or("").trim();
            if essence.eq_ignore_ascii_case("application/json") {
                "json"
            } else if essence.eq_ignore_ascii_case("text/html") {
                "html"
            } else if essence.len() >= 5 && essence[..5].eq_ignore_ascii_case("text/") {
                "text"
            } else {
                "other"
            }
        });
    let via_cloudflare = headers.contains_key("cf-ray")
        || headers
            .get(reqwest::header::SERVER)
            .and_then(|value| {
                value
                    .to_str()
                    .map_or_else(|reqwest::header::ToStrError { .. }| None, Some)
            })
            .is_some_and(|value| value.eq_ignore_ascii_case("cloudflare"));
    SafeRelayResponseCoordinates {
        content_type_category,
        body_bytes: declared_body_bytes,
        via_cloudflare,
    }
}

#[cfg(any(test, feature = "test-support"))]
fn read_limited_error_response_body_blocking(
    response: reqwest::blocking::Response,
    payload_limits: RelayPayloadLimits,
) -> Option<Vec<u8>> {
    let max_body_bytes = relay_error_response_body_limit(payload_limits);
    if response
        .content_length()
        .is_some_and(|content_length| content_length > max_body_bytes as u64)
    {
        return None;
    }

    let mut body = Vec::new();
    let mut limited = response.take((max_body_bytes as u64).saturating_add(1));
    match limited.read_to_end(&mut body) {
        Ok(_) => (body.len() <= max_body_bytes).then_some(body),
        Err(std::io::Error { .. }) => None,
    }
}

async fn read_limited_error_response_body_async(
    mut response: reqwest::Response,
    payload_limits: RelayPayloadLimits,
) -> Option<Vec<u8>> {
    let max_body_bytes = relay_error_response_body_limit(payload_limits);
    if response
        .content_length()
        .is_some_and(|content_length| content_length > max_body_bytes as u64)
    {
        return None;
    }

    let mut body = Vec::new();
    loop {
        let chunk = match response.chunk().await {
            Ok(Some(chunk)) => chunk,
            Ok(None) => return Some(body),
            Err(reqwest::Error { .. }) => return None,
        };
        if body
            .len()
            .checked_add(chunk.len())
            .is_none_or(|total| total > max_body_bytes)
        {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
}

pub fn relay_error_response_body_limit(payload_limits: RelayPayloadLimits) -> usize {
    payload_limits
        .max_response_bytes
        .min(MAX_ERROR_RESPONSE_BYTES)
}

#[cfg(any(test, feature = "test-support"))]
impl RelayTransport for HttpRelayClient {
    type Error = RelayClientError;

    fn publish(
        &mut self,
        request: PublishEnvelopeRequest,
    ) -> Result<PublishEnvelopeResponse, Self::Error> {
        let body = encode_publish_request_within_limit(&request, self.config.payload_limits)?;
        let url = format!("{}/v1/sync/envelopes", self.base_url);

        let http_request = self
            .blocking_client()?
            .post(&url)
            .header(CONTENT_TYPE, "application/json")
            .body(body.clone());
        let http_request = self.space_signed_blocking(
            http_request,
            &request.envelope.scope_id,
            "POST",
            &url,
            &body,
            true,
        )?;
        let http_request = if request.envelope.founds_space() {
            self.with_founder_account_session_blocking(http_request)
        } else {
            http_request
        };
        let http_request = self.with_history_generation(http_request);
        let (response, headers): (PublishEnvelopeResponse, reqwest::header::HeaderMap) =
            self.send_json_with_headers(http_request)?;
        self.record_history_generation(&headers);
        validate_publish_response(&response, &request)?;

        Ok(response)
    }

    fn replay(&mut self, request: ReplayRequest) -> Result<ReplayResponse, Self::Error> {
        validate_sync_path_locator(&request.scope_id, &request.stream_id)?;
        let mut query = Vec::new();
        if let Some(epoch) = request.epoch {
            query.push(format!("epoch={epoch}"));
        }
        if let Some(after_sequence) = request.after_relay_sequence {
            query.push(format!("afterRelaySequence={after_sequence}"));
        }
        if let Some(accepted_sequence) = request.accepted_relay_sequence {
            query.push(format!("acceptedRelaySequence={accepted_sequence}"));
        }
        if let Some(accepted_epoch) = request.accepted_epoch {
            query.push(format!("acceptedEpoch={accepted_epoch}"));
        }
        if let Some(limit) = request.limit {
            query.push(format!("limit={limit}"));
        }

        let mut url = format!(
            "{}/v1/sync/scopes/{}/streams/{}/replay",
            self.base_url, request.scope_id, request.stream_id
        );
        if !query.is_empty() {
            url.push('?');
            url.push_str(&query.join("&"));
        }

        let http_request = self.blocking_client()?.get(&url);
        let http_request = self.space_signed_for_device_blocking(
            http_request,
            &request.scope_id,
            request.device_label.as_deref(),
            "GET",
            &url,
            &[],
        )?;
        let http_request = self.with_history_generation(http_request);
        let (response, headers): (ReplayResponse, reqwest::header::HeaderMap) =
            self.send_json_with_headers(http_request)?;
        self.record_history_generation(&headers);
        validate_replay_response(&response)?;
        for envelope in &response.envelopes {
            validate_response_locator(
                &request.scope_id,
                &request.stream_id,
                &envelope.scope_id,
                &envelope.stream_id,
            )?;
            validate_envelope_limit(envelope, self.config.payload_limits)?;
        }

        Ok(response)
    }

    fn head(&mut self, request: StreamHeadRequest) -> Result<StreamHeadResponse, Self::Error> {
        validate_sync_path_locator(&request.scope_id, &request.stream_id)?;
        let url = format!(
            "{}/v1/sync/scopes/{}/streams/{}/head",
            self.base_url, request.scope_id, request.stream_id
        );

        let http_request = self.blocking_client()?.get(&url);
        let http_request = self.space_signed_for_device_blocking(
            http_request,
            &request.scope_id,
            request.device_label.as_deref(),
            "GET",
            &url,
            &[],
        )?;
        let (response, headers): (StreamHeadResponse, reqwest::header::HeaderMap) =
            self.send_json_with_headers(http_request)?;
        self.record_history_generation(&headers);
        validate_response_locator(
            &request.scope_id,
            &request.stream_id,
            &response.scope_id,
            &response.stream_id,
        )?;
        validate_stream_head_response(&response)?;

        Ok(response)
    }
    fn classify_publish_error(&self, error: &Self::Error) -> RelayFailureClass {
        classify_relay_client_error(error)
    }

    fn last_history_generation(&self) -> Option<&str> {
        self.last_history_generation.as_deref()
    }

    fn set_history_generation(&mut self, history_generation: Option<&str>) {
        self.last_history_generation = history_generation.map(str::to_owned);
    }

    fn supports_history_generation(&self) -> bool {
        true
    }
}

impl AsyncRelayTransport for HttpRelayClient {
    type Error = RelayClientError;

    fn publish_async(
        &mut self,
        request: PublishEnvelopeRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<PublishEnvelopeResponse, Self::Error>> {
        Box::pin(async move {
            let body = encode_publish_request_within_limit(&request, self.config.payload_limits)?;
            let url = format!("{}/v1/sync/envelopes", self.base_url);

            let http_request = self
                .async_client
                .post(&url)
                .header(CONTENT_TYPE, "application/json")
                .body(body.clone());
            let http_request = self.space_signed_async(
                http_request,
                &request.envelope.scope_id,
                "POST",
                &url,
                &body,
                true,
            )?;
            let http_request = if request.envelope.founds_space() {
                self.authorized_async(
                    self.with_configured_control_plane_headers_async(http_request),
                )
            } else {
                http_request
            };
            let http_request = self.with_history_generation_async(http_request);
            let (response, headers): (PublishEnvelopeResponse, reqwest::header::HeaderMap) =
                self.send_json_async_with_headers(http_request).await?;
            self.record_history_generation(&headers);
            validate_publish_response(&response, &request)?;

            Ok(response)
        })
    }

    fn replay_async(
        &mut self,
        request: ReplayRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<ReplayResponse, Self::Error>> {
        Box::pin(async move {
            validate_sync_path_locator(&request.scope_id, &request.stream_id)?;
            let mut query = Vec::new();
            if let Some(epoch) = request.epoch {
                query.push(format!("epoch={epoch}"));
            }
            if let Some(after_sequence) = request.after_relay_sequence {
                query.push(format!("afterRelaySequence={after_sequence}"));
            }
            if let Some(accepted_sequence) = request.accepted_relay_sequence {
                query.push(format!("acceptedRelaySequence={accepted_sequence}"));
            }
            if let Some(accepted_epoch) = request.accepted_epoch {
                query.push(format!("acceptedEpoch={accepted_epoch}"));
            }
            if let Some(limit) = request.limit {
                query.push(format!("limit={limit}"));
            }

            let mut url = format!(
                "{}/v1/sync/scopes/{}/streams/{}/replay",
                self.base_url, request.scope_id, request.stream_id
            );
            if !query.is_empty() {
                url.push('?');
                url.push_str(&query.join("&"));
            }

            let http_request = self.async_client.get(&url);
            let http_request = self.space_signed_for_device_async(
                http_request,
                &request.scope_id,
                request.device_label.as_deref(),
                "GET",
                &url,
                &[],
                false,
            )?;
            let http_request = self.with_history_generation_async(http_request);
            let (response, headers): (ReplayResponse, reqwest::header::HeaderMap) =
                self.send_json_async_with_headers(http_request).await?;
            self.record_history_generation(&headers);
            validate_replay_response(&response)?;
            for envelope in &response.envelopes {
                validate_response_locator(
                    &request.scope_id,
                    &request.stream_id,
                    &envelope.scope_id,
                    &envelope.stream_id,
                )?;
                validate_envelope_limit(envelope, self.config.payload_limits)?;
            }

            Ok(response)
        })
    }

    fn head_async(
        &mut self,
        request: StreamHeadRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<StreamHeadResponse, Self::Error>> {
        Box::pin(async move {
            validate_sync_path_locator(&request.scope_id, &request.stream_id)?;
            let url = format!(
                "{}/v1/sync/scopes/{}/streams/{}/head",
                self.base_url, request.scope_id, request.stream_id
            );

            let http_request = self.async_client.get(&url);
            let http_request = self.space_signed_for_device_async(
                http_request,
                &request.scope_id,
                request.device_label.as_deref(),
                "GET",
                &url,
                &[],
                false,
            )?;
            let (response, headers): (StreamHeadResponse, reqwest::header::HeaderMap) =
                self.send_json_async_with_headers(http_request).await?;
            self.record_history_generation(&headers);
            validate_response_locator(
                &request.scope_id,
                &request.stream_id,
                &response.scope_id,
                &response.stream_id,
            )?;
            validate_stream_head_response(&response)?;

            Ok(response)
        })
    }

    fn ensure_history_generation_async(
        &mut self,
        request: EnsureRelayHistoryGenerationRequest,
    ) -> futures_util::future::BoxFuture<'_, Result<(), Self::Error>> {
        Box::pin(async move {
            validate_sync_path_locator(&request.scope_id, &request.stream_id)?;
            if !request.is_canonical() {
                return Err(RelayClientError::InvalidEnvelope);
            }
            let body = serde_json::to_vec(&request)
                .map_err(|error| RelayClientError::Decode(error.into()))?;
            validate_request_limit(body.len(), self.config.payload_limits)?;
            let url = format!(
                "{}/v1/sync/scopes/{}/streams/{}/history-generation",
                self.base_url, request.scope_id, request.stream_id
            );
            let http_request = self
                .async_client
                .post(&url)
                .header(CONTENT_TYPE, "application/json")
                .body(body.clone());
            let http_request = self.space_signed_async(
                http_request,
                &request.scope_id,
                "POST",
                &url,
                &body,
                false,
            )?;
            let http_request = self.with_history_generation_async(http_request);
            let response = http_request
                .send()
                .await
                .map_err(RelayClientError::from_reqwest_transport)?;
            if !response.status().is_success() {
                return Err(
                    relay_error_from_async_response(response, self.config.payload_limits).await,
                );
            }
            self.record_history_generation(response.headers());
            if self
                .last_history_generation
                .as_deref()
                .is_none_or(|generation| generation.trim().is_empty())
            {
                self.last_history_generation = None;
                return Err(RelayClientError::InvalidEnvelope);
            }
            Ok(())
        })
    }
    fn classify_publish_error(&self, error: &Self::Error) -> RelayFailureClass {
        classify_relay_client_error(error)
    }

    fn refused_as_relay_behind(&self, error: &Self::Error) -> bool {
        error
            .relay_error()
            .is_some_and(|refusal| refusal.code == crate::RelayErrorCode::RelayBehind)
    }

    fn last_history_generation(&self) -> Option<&str> {
        self.last_history_generation.as_deref()
    }

    fn set_history_generation(&mut self, history_generation: Option<&str>) {
        self.last_history_generation = history_generation.map(str::to_owned);
    }

    fn supports_history_generation(&self) -> bool {
        true
    }
}

fn signed_space_request_url_refusal<E: std::error::Error>(_unparsed_url: E) -> RelayClientError {
    RelayClientError::InvalidConfig
}

pub(crate) fn normalize_base_url(
    base_url: &str,
    allow_insecure_http: bool,
) -> Result<String, RelayClientError> {
    crate::validate_configured_base_url(base_url, allow_insecure_http).map_err(
        |error| match error {
            crate::ConfiguredBaseUrlError::Parse(cause) => RelayClientError::InvalidConfig
                .with_source_diagnostic(SourceClass::SourceHttpNormalizeBaseUrl(cause)),
            crate::ConfiguredBaseUrlError::Scheme
            | crate::ConfiguredBaseUrlError::Username
            | crate::ConfiguredBaseUrlError::Password
            | crate::ConfiguredBaseUrlError::CannotBeABase
            | crate::ConfiguredBaseUrlError::Query
            | crate::ConfiguredBaseUrlError::Fragment
            | crate::ConfiguredBaseUrlError::CrLf => RelayClientError::InvalidConfig,
        },
    )?;
    Ok(base_url.trim().trim_end_matches('/').to_string())
}

fn validate_path_segment(value: &str) -> Result<(), RelayClientError> {
    if facets_crypto::is_valid_relay_path_id(value) {
        Ok(())
    } else {
        Err(RelayClientError::InvalidPathSegment)
    }
}

fn validate_sync_path_locator(
    scope_id: &crate::ScopeId,
    stream_id: &str,
) -> Result<(), RelayClientError> {
    facets_crypto::validate_sync_locator_ids(scope_id, stream_id).map_err(|error| {
        RelayClientError::InvalidPathSegment
            .with_source_diagnostic(SourceClass::SourceHttpValidateLocator(error))
    })
}

fn validate_response_locator(
    expected_scope_id: &crate::ScopeId,
    expected_stream_id: &str,
    actual_scope_id: &crate::ScopeId,
    actual_stream_id: &str,
) -> Result<(), RelayClientError> {
    if actual_scope_id != expected_scope_id || actual_stream_id != expected_stream_id {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}

fn validate_response_space(
    expected_space_id: &crate::SpaceId,
    actual_space_id: &crate::SpaceId,
) -> Result<(), RelayClientError> {
    if actual_space_id != expected_space_id {
        return Err(RelayClientError::InvalidEnvelope);
    }

    Ok(())
}

pub fn decode_bounded_relay_json<T: DeserializeOwned>(
    response: impl std::io::Read,
    declared_length: Option<u64>,
    limits: RelayPayloadLimits,
) -> Result<T, RelayClientError> {
    use std::io::Read;
    if declared_length.is_some_and(|length| length > limits.max_response_bytes as u64) {
        return Err(RelayClientError::PayloadTooLarge);
    }
    let mut body = Vec::new();
    response
        .take((limits.max_response_bytes as u64).saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|error| {
            RelayClientError::http_response_body_transport()
                .with_source_diagnostic(SourceClass::SourceHttpBoundedBodyRead(error.kind()))
        })?;
    validate_response_limit(body.len(), limits)?;
    serde_json::from_slice(&body).map_err(|error| RelayClientError::Decode(error.into()))
}

pub(crate) async fn decode_bounded_relay_json_async<T: DeserializeOwned>(
    mut response: reqwest::Response,
    limits: RelayPayloadLimits,
) -> Result<T, RelayClientError> {
    let max_response_bytes = limits.max_response_bytes;
    if response
        .content_length()
        .is_some_and(|content_length| content_length > max_response_bytes as u64)
    {
        return Err(RelayClientError::PayloadTooLarge);
    }

    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(RelayClientError::from_reqwest_transport)?
    {
        if body
            .len()
            .checked_add(chunk.len())
            .is_none_or(|total| total > max_response_bytes)
        {
            return Err(RelayClientError::PayloadTooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    validate_response_limit(body.len(), limits)?;
    serde_json::from_slice(&body).map_err(|error| RelayClientError::Decode(error.into()))
}

#[cfg(test)]
mod bounded_json_tests {
    use super::*;

    #[test]
    fn hostile_declared_lengths_cannot_bypass_the_read_budget() {
        let limits = RelayPayloadLimits {
            max_response_bytes: 16,
            ..RelayPayloadLimits::default()
        };
        for declared_length in [None, Some(1), Some(100)] {
            let mut body = std::io::Cursor::new(vec![b' '; 1024]);
            let result =
                decode_bounded_relay_json::<serde_json::Value>(&mut body, declared_length, limits);
            assert!(matches!(result, Err(RelayClientError::PayloadTooLarge)));
            if declared_length == Some(100) {
                assert_eq!(
                    body.position(),
                    0,
                    "oversized declarations must fail before reading"
                );
            } else {
                assert!(
                    body.position() <= 17,
                    "unknown or false lengths must not permit unbounded reads"
                );
            }
        }
    }
}
