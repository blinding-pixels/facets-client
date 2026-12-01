#[path = "identity/clerk_jwks_trust.rs"]
pub mod clerk_jwks_trust;
#[path = "identity/identity_assertion_publication.rs"]
pub mod identity_assertion_publication;
#[path = "identity/identity_member_presentation.rs"]
pub mod member_presentation;
#[path = "identity/member_profile.rs"]
pub mod member_profile;

pub use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ClerkJwksTrustFetch;
pub use identity_assertion_publication::{
    record_identity_assertion_acquisition_failure, HttpIdentityAssertionPublicationClient,
    IdentityAssertionPublicationTransport, IdentityAssertionPublicationTransportError,
    RuntimeClerkCountersignatureIssue, RuntimeIdentityAssertionPublicationError,
    RuntimeIdentityAssertionPublicationProcessReport, RuntimeIdentityAssertionPublicationSnapshot,
    RuntimeIdentityAssertionPublicationUpload, RuntimeIdentityAssertionSessionContext,
    RuntimePublishedIdentityAssertion,
};

pub struct RuntimeIdentity<'a, H: IdentityRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
    identity_assertion_source: &'a crate::IdentityAssertionSourceHandle,
    diagnostics: &'a std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
    host: &'a H,
}

impl<'a, H: IdentityRuntimeHost + ?Sized> RuntimeIdentity<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
        identity_assertion_source: &'a crate::IdentityAssertionSourceHandle,
        diagnostics: &'a std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            cloud_session_authority,
            identity_assertion_source,
            diagnostics,
            host,
        }
    }
}

#[path = "identity/identity_admission_assertion_gate.rs"]
pub mod identity_admission_assertion_gate;

#[path = "identity/identity_recipient_key_package_client.rs"]
mod identity_recipient_key_package_client;

pub use identity_recipient_key_package_client::IdentityInviteEnvelopeAdmissionLookup;

pub trait RuntimeIdentityAssertionSource: Send + Sync {
    fn countersigned_identity_assertion(&self, account_subject: &str) -> Option<Vec<u8>>;
}

#[derive(Debug, Default)]
pub struct UnavailableRuntimeIdentityAssertionSource;

impl RuntimeIdentityAssertionSource for UnavailableRuntimeIdentityAssertionSource {
    fn countersigned_identity_assertion(&self, _account_subject: &str) -> Option<Vec<u8>> {
        None
    }
}

use crate::runtime_capabilities::{
    RuntimeHostLocalRoot, RuntimeRelayAccess, RuntimeRemoteAccountAuthority,
};

pub trait IdentityRuntimeHost:
    RuntimeHostLocalRoot + RuntimeRelayAccess + RuntimeRemoteAccountAuthority + Sync
{
    fn locally_authorized_space_grants(
        &self,
    ) -> Result<
        Vec<facets_runtime_foundation::SpaceSyncGrant>,
        facets_runtime_foundation::RuntimeSyncStartError,
    >;
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError>;
}
