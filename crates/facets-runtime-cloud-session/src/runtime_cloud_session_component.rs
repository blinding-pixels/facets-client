pub use facets_runtime_foundation::cloud_session::authority;
#[path = "cloud_session/blocking_membership_transport.rs"]
mod blocking_membership_transport;
#[path = "cloud_session/relay_config.rs"]
mod relay_config;
#[path = "cloud_session/relay_refresh_client.rs"]
mod relay_refresh_client;
#[path = "cloud_session/cloud_session_runtime_facade.rs"]
mod runtime_facade;
pub use facets_runtime_foundation::cloud_session::state;
#[path = "cloud_session/sync_link_completion.rs"]
mod sync_link_completion;
pub(crate) use facets_runtime_foundation::cloud_session::transport;
pub(crate) use facets_runtime_foundation::cloud_session::types;

pub use authority::{CloudSessionAuthority, RuntimeCloudSessionFenceVerifier};
pub use blocking_membership_transport::{
    BlockingAdmissionDocumentPartsUploadClient, BlockingEpochReservationClient,
    BlockingMembershipPreflightClient, BlockingMembershipReconciliationClient,
};
pub use relay_config::{
    configured_account_recovery_relay_config, configured_relay_base_url_for_cloud_session_refresh,
};
pub use relay_refresh_client::RuntimeRelayCloudSessionRefresher;
pub use sync_link_completion::{
    RuntimeSyncLinkCompletion, RuntimeSyncLinkCompletionTarget, RuntimeSyncLinkRelayFailure,
};
pub use transport::{
    BlockingAdmissionDocumentPartsUploadTransport, BlockingEpochReservationTransport,
    BlockingMembershipPreflightTransport, BlockingMembershipReconciliationTransport,
    CloudSessionFencedSyncTransport, CloudSessionFencedTransport,
};
pub use types::RuntimeCloudSessionError;
pub use types::{
    runtime_cloud_session_refresh_error_from_relay, RuntimeCloudRelayConfig,
    RuntimeCloudRelayConfigError, RuntimeCloudSessionCredential,
    RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionRefreshFuture,
    RuntimeCloudSessionRefreshProof, RuntimeCloudSessionRefreshResponse,
    RuntimeCloudSessionRefresher, RuntimeCloudSessionRequestFence,
    RuntimeCloudSessionRouteIdentity, UnavailableRuntimeCloudSessionRefresher,
};

#[path = "cloud_session/cloud_session_runtime_host.rs"]
mod cloud_session_runtime_host;
pub use cloud_session_runtime_host::CloudSessionRuntimeHost;

pub struct RuntimeCloudSession<'a, H: CloudSessionRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    cloud_session_authority: &'a std::sync::Arc<CloudSessionAuthority>,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    host: &'a H,
}

impl<'a, H: CloudSessionRuntimeHost + ?Sized> RuntimeCloudSession<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        cloud_session_authority: &'a std::sync::Arc<CloudSessionAuthority>,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            cloud_session_authority,
            diagnostics,
            host,
        }
    }
}
