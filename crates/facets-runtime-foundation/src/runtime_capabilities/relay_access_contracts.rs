pub trait RuntimeRemoteAccountAuthority {
    fn ensure_verified_account_for_remote_authority(
        &self,
    ) -> Result<(), crate::RuntimeSyncStartError>;
    fn account_over_device_limit(&self) -> bool;
}

pub trait RuntimeFileCloudSessionFence {
    fn file_cloud_session_fence_verifier<'a>(
        &'a self,
        fence: &'a crate::cloud_session::types::RuntimeCloudSessionRequestFence,
    ) -> crate::cloud_session::authority::RuntimeCloudSessionFenceVerifier<'a>;
}

use crate::cloud_session::types::{RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError};

pub trait RuntimeRelayAccess {
    fn configured_cloud_relay_config_for_sync_context(
        &self,
    ) -> Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError>;
    fn configured_sessionless_relay_config(
        &self,
    ) -> Result<Option<facets_sync::RelayClientConfig>, facets_sync::RelayClientError>;
    fn configured_cloud_relay_config_with_fence(
        &self,
    ) -> impl std::future::Future<
        Output = Result<RuntimeCloudRelayConfig, RuntimeCloudRelayConfigError>,
    > + Send;
    fn current_relay_control_plane_headers<E>(
        &self,
    ) -> Result<
        facets_sync::RelayControlPlaneHeaders,
        crate::RuntimeIdentityAssertionPublicationError<E>,
    >;
    fn record_runtime_relay_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &impl crate::InvitePackageRelayFailure,
    );
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError>;
    fn relay_blocking_http_client(
        &self,
    ) -> Result<std::sync::Arc<facets_sync::BlockingRelayHttp>, facets_sync::RelayClientError>;
}

pub trait RuntimeLocalOpaquePublicationAccess {
    fn prepare_publish_authorized_local_opaque_update(
        &self,
        update: facets_store::NewOpaqueUpdate,
    ) -> Result<
        crate::runtime_foundation::mls_local_publication_vocabulary::PreparedLocalOpaquePublish,
        crate::RuntimeStoreAccessError,
    >;
}
