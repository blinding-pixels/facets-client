use super::{
    authority::CloudAuthorizationStep,
    relay_config::{
        cloud_session_route_identity, configured_relay_base_url, runtime_cloud_relay_config,
    },
    RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError, RuntimeCloudSessionCredentialSnapshot,
    RuntimeCloudSessionError, RuntimeCloudSessionFenceVerifier, RuntimeCloudSessionRequestFence,
    RuntimeCloudSessionRouteIdentity,
};
use super::{CloudSessionRuntimeHost, RuntimeCloudSession};
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_sync::RelayControlPlaneHeaders;

impl<'a, H: CloudSessionRuntimeHost + ?Sized> RuntimeCloudSession<'a, H> {
    pub fn cloud_session_usable_until_unix_ms(&self) -> Option<u64> {
        self.cloud_session_authority.usable_until_unix_ms()
    }

    pub fn cloud_session_change_generation(&self) -> u64 {
        self.cloud_session_authority.change_generation()
    }

    pub async fn wait_for_cloud_session_change(&self, observed_generation: u64) -> u64 {
        self.cloud_session_authority
            .wait_for_change(observed_generation)
            .await
    }

    pub fn install_cloud_session_credential(
        &self,
        bearer: impl Into<String>,
        issued_at_unix_ms: u64,
        expires_at_unix_ms: u64,
    ) -> Result<(), RuntimeCloudSessionError> {
        let base_url = self.configured_relay_base_url().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_INSTALL_RELAY_CONFIG,
                error.diagnostic_class(),
                true,
            );
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        self.install_cloud_session_credential_for_base_url(
            &base_url,
            bearer,
            issued_at_unix_ms,
            expires_at_unix_ms,
        )
    }

    pub fn install_sync_link_cloud_session_credential(
        &self,
        facets_account_id: &str,
        device_id: &str,
        account_public_key: &str,
        bearer: impl Into<String>,
        issued_at_unix_ms: u64,
        expires_at_unix_ms: u64,
    ) -> Result<(), RuntimeCloudSessionError> {
        let _store_access = self.authority.enter_store_access().ok_or_else(|| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_INSTALL_AUTHORITY_TRANSITION,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                true,
            );
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        match self.host.sync_link_challenge_matches_current_authority(
            facets_account_id,
            device_id,
            account_public_key,
        ) {
            Ok(true) => {}
            Ok(false) => return Err(RuntimeCloudSessionError::AccountLinkRequired),
            Err(report) => return Err(self.sync_link_authority_unreadable(&report)),
        }
        self.install_cloud_session_credential(bearer, issued_at_unix_ms, expires_at_unix_ms)
    }

    pub(crate) fn install_cloud_session_credential_for_base_url(
        &self,
        base_url: &str,
        bearer: impl Into<String>,
        issued_at_unix_ms: u64,
        expires_at_unix_ms: u64,
    ) -> Result<(), RuntimeCloudSessionError> {
        let headers = self
            .control_plane_headers_for_cloud_relay_config()
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_INSTALL_HEADERS,
                    error.diagnostic_class(),
                    true,
                );
                RuntimeCloudSessionError::RefreshUnavailable
            })?;
        let route_identity = cloud_session_route_identity(base_url, &headers);
        self.cloud_session_authority.install_credential_for_route(
            route_identity,
            bearer,
            issued_at_unix_ms,
            expires_at_unix_ms,
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn restore_cloud_session_for_route_at_for_test(
        &self,
        base_url: String,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudSessionRequestFence, RuntimeCloudSessionError> {
        self.restore_cloud_session_for_route_at(base_url, now_unix_ms)
            .await
    }
    #[cfg(any(test, feature = "test-support"))]
    pub async fn configured_cloud_relay_config_from_base_url_at_async_with_fence_for_test(
        &self,
        base_url: String,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        self.configured_cloud_relay_config_from_base_url_at_async_with_fence(base_url, now_unix_ms)
            .await
    }
    pub(crate) async fn restore_cloud_session_for_route_at(
        &self,
        base_url: String,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudSessionRequestFence, RuntimeCloudSessionError> {
        let headers = self
            .control_plane_headers_for_cloud_relay_config()
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_RESTORE_HEADERS,
                    error.diagnostic_class(),
                    true,
                );
                RuntimeCloudSessionError::RefreshUnavailable
            })?;
        let route_identity = cloud_session_route_identity(&base_url, &headers);
        self.cloud_session_for_async_request_at(now_unix_ms, route_identity.clone())
            .await?;
        self.cloud_session_authority.request_fence(&route_identity)
    }

    pub(crate) async fn restore_sync_link_cloud_session_for_challenge(
        &self,
        facets_account_id: &str,
        device_id: &str,
        account_public_key: &str,
    ) -> Result<(), RuntimeCloudSessionError> {
        match self.host.sync_link_challenge_matches_current_authority(
            facets_account_id,
            device_id,
            account_public_key,
        ) {
            Ok(true) => {}
            Ok(false) => return Err(RuntimeCloudSessionError::AccountLinkRequired),
            Err(report) => return Err(self.sync_link_authority_unreadable(&report)),
        }
        let base_url = self.configured_relay_base_url().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_RESTORE_RELAY_CONFIG,
                error.diagnostic_class(),
                true,
            );
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(RuntimeCloudSessionError::RefreshUnavailable)?;
        let fence = self
            .restore_cloud_session_for_route_at(base_url, now_unix_ms)
            .await?;
        let still_current = self.host.sync_link_challenge_matches_current_authority(
            facets_account_id,
            device_id,
            account_public_key,
        );
        if matches!(still_current, Ok(true)) {
            return Ok(());
        }
        self.clear_cloud_session_if_fence_current(&fence);
        match still_current {
            Err(report) => Err(self.sync_link_authority_unreadable(&report)),
            Ok(_) => Err(RuntimeCloudSessionError::StaleRefresh),
        }
    }

    fn sync_link_authority_unreadable(
        &self,
        report: &RuntimeCommandReport,
    ) -> RuntimeCloudSessionError {
        self.diagnostics.record_runtime_local_failure(
            "sync-link",
            crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
            report
                .reason
                .unwrap_or(crate::RuntimeDiagnosticErrorClass::SYNC_LINK_AUTHORITY_UNAVAILABLE),
            true,
        );
        RuntimeCloudSessionError::RefreshUnavailable
    }

    pub fn clear_cloud_session(&self) {
        self.cloud_session_authority.clear();
    }

    pub fn clear_cloud_session_if_fence_current(&self, fence: &RuntimeCloudSessionRequestFence) {
        self.cloud_session_authority.clear_if_fence_current(fence);
    }

    pub fn file_cloud_session_fence_verifier(
        &self,
        fence: &'a RuntimeCloudSessionRequestFence,
    ) -> RuntimeCloudSessionFenceVerifier<'a> {
        self.cloud_session_authority.file_fence_verifier(fence)
    }

    pub async fn configured_cloud_relay_config_with_fence(
        &self,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(RuntimeCloudRelayConfigError::AccountVerification)?;
        let base_url = self.configured_relay_base_url()?;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
            RuntimeCloudRelayConfigError::CloudSession(
                RuntimeCloudSessionError::RefreshUnavailable,
            ),
        )?;
        self.configured_cloud_relay_config_from_base_url_at_async_with_fence(base_url, now_unix_ms)
            .await
    }

    pub fn configured_cloud_relay_config_for_sync_context(
        &self,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        let base_url = self.configured_relay_base_url()?;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
            RuntimeCloudRelayConfigError::CloudSession(
                RuntimeCloudSessionError::RefreshUnavailable,
            ),
        )?;
        self.configured_cloud_relay_config_from_base_url_at(base_url, now_unix_ms)
    }

    pub fn relay_url_configured(&self) -> bool {
        self.configured_relay_base_url().is_ok()
    }

    pub fn configured_cloud_relay_config_from_base_url_at(
        &self,
        base_url: String,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(RuntimeCloudRelayConfigError::AccountVerification)?;
        let headers = self.control_plane_headers_for_cloud_relay_config()?;
        let route_identity = cloud_session_route_identity(&base_url, &headers);
        let (credential, cloud_session_fence) = self
            .cloud_session_authority
            .bind_route_and_current_with_fence(now_unix_ms, route_identity)
            .map_err(RuntimeCloudRelayConfigError::CloudSession)?;
        runtime_cloud_relay_config(
            base_url,
            headers,
            self.host.space_request_signer(),
            credential,
            cloud_session_fence,
        )
    }

    pub(crate) async fn configured_cloud_relay_config_from_base_url_at_async_with_fence(
        &self,
        base_url: String,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
        let headers = self.control_plane_headers_for_cloud_relay_config()?;
        let route_identity = cloud_session_route_identity(&base_url, &headers);
        let credential = self
            .cloud_session_for_async_request_at(now_unix_ms, route_identity.clone())
            .await
            .map_err(RuntimeCloudRelayConfigError::CloudSession)?;
        let cloud_session_fence = self
            .cloud_session_authority
            .request_fence(&route_identity)
            .map_err(RuntimeCloudRelayConfigError::CloudSession)?;
        runtime_cloud_relay_config(
            base_url,
            headers,
            self.host.space_request_signer(),
            credential,
            cloud_session_fence,
        )
    }

    fn control_plane_headers_for_cloud_relay_config(
        &self,
    ) -> Result<RelayControlPlaneHeaders, RuntimeCloudRelayConfigError> {
        let lock_error_state = self.authority.state();
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeCloudRelayConfigError::account_gate(
                    lock_error_state,
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                )
            })?
            .clone()
            .ok_or_else(|| {
                RuntimeCloudRelayConfigError::account_gate(
                    lock_error_state,
                    crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                )
            })?;
        let account_public_key = self
            .host
            .with_host_local_root(|local_root| {
                STANDARD.encode(facets_crypto::account_binding_public_key_bytes(local_root))
            })
            .map_err(RuntimeCloudRelayConfigError::from_host_local_root)?;
        let state = lock_error_state;
        let device_id = self
            .host
            .current_local_device_id_for_state(&binding.account_id, state)
            .map_err(|error| RuntimeCloudRelayConfigError::AccountVerification(error.into()))?;
        Ok(RelayControlPlaneHeaders {
            facets_account_id: binding.account_id,
            device_id,
            account_public_key,
        })
    }

    async fn cloud_session_for_async_request_at(
        &self,
        now_unix_ms: u64,
        route_identity: RuntimeCloudSessionRouteIdentity,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        let renewal = if self.authority.presentation_lock_pauses_background_work() {
            super::state::CloudSessionRenewal::Refused
        } else {
            super::state::CloudSessionRenewal::WhenNeeded
        };
        self.cloud_session_with_renewal(now_unix_ms, route_identity, renewal)
            .await
    }

    pub async fn renew_cloud_session_at_lock(&self) -> bool {
        if !self.host.take_lock_renewal_permit() {
            return false;
        }
        self.forced_cloud_session_renewal().await.is_ok()
    }

    async fn forced_cloud_session_renewal(&self) -> Result<(), RuntimeCloudRelayConfigError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(RuntimeCloudRelayConfigError::AccountVerification)?;
        let base_url = self.configured_relay_base_url()?;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
            RuntimeCloudRelayConfigError::CloudSession(
                RuntimeCloudSessionError::RefreshUnavailable,
            ),
        )?;
        let headers = self.control_plane_headers_for_cloud_relay_config()?;
        self.cloud_session_with_renewal(
            now_unix_ms,
            cloud_session_route_identity(&base_url, &headers),
            super::state::CloudSessionRenewal::Forced,
        )
        .await
        .map(|_| ())
        .map_err(RuntimeCloudRelayConfigError::CloudSession)
    }

    async fn cloud_session_with_renewal(
        &self,
        now_unix_ms: u64,
        route_identity: RuntimeCloudSessionRouteIdentity,
        renewal: super::state::CloudSessionRenewal,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        match self.cloud_session_authority.begin_authorization(
            now_unix_ms,
            route_identity,
            renewal,
        )? {
            CloudAuthorizationStep::Ready(authorization) => Ok(authorization.into_credential()),
            CloudAuthorizationStep::RefreshLeader(ticket) => {
                let proof = self.host.sign_cloud_session_refresh_request();
                self.cloud_session_authority
                    .refresh_and_complete(ticket, proof, self.diagnostics)
                    .await
            }
            CloudAuthorizationStep::Wait(refresh) => {
                self.cloud_session_authority
                    .wait_for_refresh(refresh, now_unix_ms)
                    .await
            }
        }
    }

    pub fn ensure_cloud_session_request_fence_current(
        &self,
        fence: &RuntimeCloudSessionRequestFence,
    ) -> Result<(), RuntimeCloudSessionError> {
        self.cloud_session_authority
            .ensure_request_fence_current(fence)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn cloud_session_current_for_request(
        &self,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        self.cloud_session_authority
            .current_for_request(now_unix_ms)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn capture_cloud_session_request_fence_for_test(
        &self,
        base_url: &str,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudSessionRequestFence, RuntimeCloudRelayConfigError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(RuntimeCloudRelayConfigError::AccountVerification)?;
        let headers = self.control_plane_headers_for_cloud_relay_config()?;
        let route_identity = cloud_session_route_identity(base_url, &headers);
        self.cloud_session_authority
            .bind_route_and_current_with_fence(now_unix_ms, route_identity)
            .map(|(_, fence)| fence)
            .map_err(RuntimeCloudRelayConfigError::CloudSession)
    }

    pub(crate) fn configured_relay_base_url(&self) -> Result<String, RuntimeCloudRelayConfigError> {
        configured_relay_base_url()
    }
}
