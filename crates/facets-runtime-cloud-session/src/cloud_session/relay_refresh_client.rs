use super::{
    configured_relay_base_url_for_cloud_session_refresh,
    runtime_cloud_session_refresh_error_from_relay, RuntimeCloudSessionCredential,
    RuntimeCloudSessionError, RuntimeCloudSessionRefreshFuture, RuntimeCloudSessionRefreshProof,
    RuntimeCloudSessionRefreshResponse, RuntimeCloudSessionRefresher,
};

pub struct RuntimeRelayCloudSessionRefresher;

impl RuntimeCloudSessionRefresher for RuntimeRelayCloudSessionRefresher {
    fn refresh_cloud_session<'a>(
        &'a self,
        proof: RuntimeCloudSessionRefreshProof,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    ) -> RuntimeCloudSessionRefreshFuture<'a> {
        Box::pin(async move {
            let base_url = configured_relay_base_url_for_cloud_session_refresh(diagnostics)?;
            let mut url = facets_sync::validate_configured_base_url(
                &base_url,
                cfg!(any(debug_assertions, feature = "test-support")),
            )
            .map_err(refresh_unavailable)?;
            url.set_path("/v1/link/cloud-session");
            url.set_query(None);
            url.set_fragment(None);

            let response = cloud_session_http_client()?
                .post(url)
                .json(&proof)
                .send()
                .await
                .map_err(refresh_unavailable)?;
            if response.status() != reqwest::StatusCode::OK {
                let error = facets_sync::relay_error_from_async_response(
                    response,
                    facets_sync::RelayPayloadLimits::default(),
                )
                .await;
                return Err(runtime_cloud_session_refresh_error_from_relay(error));
            }
            let response: RuntimeCloudSessionRefreshResponse =
                response.json().await.map_err(refresh_unavailable)?;
            runtime_cloud_session_credential_from_wire(response)
        })
    }
}

fn refresh_unavailable<E>(_: E) -> RuntimeCloudSessionError {
    RuntimeCloudSessionError::RefreshUnavailable
}

pub(super) fn runtime_cloud_session_credential_from_wire(
    response: RuntimeCloudSessionRefreshResponse,
) -> Result<RuntimeCloudSessionCredential, RuntimeCloudSessionError> {
    if response.status != "completed" {
        return Err(RuntimeCloudSessionError::RefreshUnavailable);
    }
    let credential = response
        .cloud_session
        .ok_or(RuntimeCloudSessionError::RefreshUnavailable)?;
    RuntimeCloudSessionCredential::new(
        credential.bearer,
        credential.issued_at_unix_ms,
        credential.expires_at_unix_ms,
    )
}

pub(super) fn cloud_session_http_client() -> Result<reqwest::Client, RuntimeCloudSessionError> {
    reqwest::Client::builder()
        .default_headers(facets_sync::relay_client_default_headers())
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(refresh_unavailable)
}
