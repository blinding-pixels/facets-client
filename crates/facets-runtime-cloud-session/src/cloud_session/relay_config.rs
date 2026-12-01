use super::types::{
    RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError, RuntimeCloudSessionCredentialSnapshot,
    RuntimeCloudSessionError, RuntimeCloudSessionRequestFence, RuntimeCloudSessionRouteIdentity,
};
use facets_sync::{RelayClientConfig, RelayControlPlaneHeaders};

pub(super) fn cloud_session_route_identity(
    relay_base_url: &str,
    headers: &RelayControlPlaneHeaders,
) -> RuntimeCloudSessionRouteIdentity {
    RuntimeCloudSessionRouteIdentity::new(
        relay_base_url.to_string(),
        headers.facets_account_id.clone(),
        headers.device_id.clone(),
    )
}

pub(super) fn runtime_cloud_relay_config(
    base_url: String,
    headers: RelayControlPlaneHeaders,
    space_request_signer: Option<facets_sync::SharedSpaceRequestSigner>,
    credential: RuntimeCloudSessionCredentialSnapshot,
    cloud_session_fence: RuntimeCloudSessionRequestFence,
) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError> {
    if cloud_session_fence.generation() != credential.generation() {
        return Err(RuntimeCloudRelayConfigError::CloudSession(
            RuntimeCloudSessionError::StaleRequest,
        ));
    }
    let mut relay_config =
        RelayClientConfig::from_host_values(base_url, Some(credential.bearer_for_request()))
            .with_control_plane_headers(headers);
    relay_config.object_edge_origin = RelayClientConfig::object_edge_origin_from_env()
        .map_err(RuntimeCloudRelayConfigError::RelayConfig)?;
    relay_config.space_request_signer = space_request_signer;
    Ok(RuntimeCloudRelayConfig {
        relay_config: local_dev_configured_cloud_relay_config(relay_config),
        cloud_session_fence,
    })
}

pub(super) fn configured_relay_base_url() -> Result<String, RuntimeCloudRelayConfigError> {
    RelayClientConfig::base_url_from_env()
        .map_err(RuntimeCloudRelayConfigError::RelayConfig)?
        .ok_or(RuntimeCloudRelayConfigError::MissingRelayConfig)
}

pub fn configured_relay_base_url_for_cloud_session_refresh(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<String, RuntimeCloudSessionError> {
    RelayClientConfig::base_url_from_env()
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_REFRESH_RELAY_CONFIG,
                facets_runtime_foundation::diagnostics::runtime_relay_diagnostic_class(
                    error.source_diagnostic_class(),
                ),
                true,
            );
            RuntimeCloudSessionError::RefreshUnavailable
        })?
        .ok_or(RuntimeCloudSessionError::RefreshUnavailable)
}

pub fn configured_account_recovery_relay_config(
) -> Result<Option<RelayClientConfig>, facets_sync::RelayClientError> {
    Ok(RelayClientConfig::from_env()?.map(local_dev_configured_cloud_relay_config))
}

fn local_dev_configured_cloud_relay_config(config: RelayClientConfig) -> RelayClientConfig {
    #[cfg(any(debug_assertions, feature = "test-support"))]
    {
        if facets_sync::validate_configured_base_url(&config.base_url, true)
            .is_ok_and(|url| url.scheme() == "http")
        {
            return config.allow_insecure_http_for_local_dev();
        }
    }
    config
}
