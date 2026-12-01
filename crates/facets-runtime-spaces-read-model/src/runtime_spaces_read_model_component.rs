#[path = "spaces_read_model/spaces_read_model_invites.rs"]
mod invites;
#[path = "spaces_read_model/spaces_read_model_membership.rs"]
mod membership;
#[path = "spaces_read_model/spaces_read_model_projection.rs"]
mod projection;
#[path = "spaces_read_model/spaces_read_model_storage.rs"]
mod storage;

pub use invites::SpaceInviteMutationError;

pub use projection::member_is_visible;

pub struct RuntimeSpacesReadModel<'a, H: SpacesReadModelRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
    host: &'a H,
}

impl<'a, H: SpacesReadModelRuntimeHost + ?Sized> RuntimeSpacesReadModel<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a crate::RuntimeDiagnosticsRecorder,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            host,
        }
    }
}

#[cfg(feature = "test-support")]
pub fn test_support_resolve_current_read_model_member<'a>(
    snapshot: &'a facets_store::StoredSpaceCapabilitySnapshot,
    account_subject: &str,
    participant_id: Option<&str>,
) -> Option<&'a facets_store::StoredSpaceMemberAuthorityRecord> {
    projection::resolve_current_member(snapshot, account_subject, participant_id)
}
#[cfg(feature = "test-support")]
pub fn test_support_claimed_invite_has_readable_space(
    store: &mut dyn crate::LocalRuntimeStore,
    invite: &facets_store::StoredClaimedInviteAuthoritySummary,
) -> Result<bool, facets_store::StoreError> {
    invites::claimed_invite_has_readable_space(store, invite)
}

pub use facets_runtime_foundation::runtime_foundation::spaces_read_model_query_vocabulary::{
    QuerySpacesReadModelResponse, SpaceDetailReadModel, SpacesReadModelAdmissionStatus,
    SpacesReadModelBillingStatus, SpacesReadModelInvitePolicy, SpacesReadModelLifecycleStatus,
    SpacesReadModelMember, SpacesReadModelOpenInvite, SpacesReadModelProject, SpacesReadModelSpace,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSpaceInvite {
    pub invite_id: String,
    pub space_id: facets_sync::SpaceId,
    pub rejoining: bool,
    pub display_space_name: String,
    pub role: String,
    pub inviter_display_name: Option<String>,
    pub expires_at_unix_ms: u64,
    pub invite_state: facets_store::InviteState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessingSpaceInvite {
    pub invite_id: String,
    pub space_id: facets_sync::SpaceId,
    pub display_space_name: String,
    pub inviter_display_name: Option<String>,
    pub role: String,
    pub accepted_at_unix_ms: u64,
    pub expires_at_unix_ms: u64,
    pub processing_state: String,
    pub invite_state: facets_store::InviteState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPendingSpaceInvitesResponse {
    pub invites: Vec<PendingSpaceInvite>,
    pub processing: Vec<ProcessingSpaceInvite>,
    pub identity_assertion_publication: Option<facets_store::IdentityAssertionPublicationStatus>,
    pub delivered_invite_discovery: Option<crate::DeliveredInviteDiscoverySnapshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InviteSpaceMemberRequest {
    pub space_id: facets_sync::SpaceId,
    pub email: String,
    pub role: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelSpaceInviteRequest {
    pub space_id: facets_sync::SpaceId,
    pub invite_id: String,
}

pub use facets_runtime_foundation::runtime_foundation::space_grant_contracts::ProjectedSpaceAuthority;

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_mutation_contracts::{
    CloseSpaceRequest, RemoveSpaceMemberRequest, RetryMembershipActionRequest,
    SpaceMembershipMutationOutcome, UpdateSpaceMemberRoleRequest,
};

use crate::runtime_capabilities::RuntimeSpaceAccess;
use crate::{
    BeginManualVerificationReport, BeginManualVerificationRequest,
    DeliveredInviteDiscoverySnapshot, IdentityAssertionPublicationTransport,
};
use facets_runtime_foundation::runtime_foundation::member_presentation_contracts::MemberPresentation;
use facets_runtime_foundation::runtime_foundation::space_mutation_contracts::SpaceInviteIssuanceReport;
use facets_store::NewInviteAuthorityRecord;
pub trait SpacesReadModelRuntimeHost:
    RuntimeSpaceAccess
    + crate::runtime_capabilities::RuntimeRemoteAccountAuthority
    + crate::runtime_capabilities::RuntimeProviderAvailability
    + crate::runtime_capabilities::RuntimeInvitedParticipantDerivation
{
    type ConfiguredInviteTransport: IdentityAssertionPublicationTransport<Error = facets_sync::RelayClientError>
        + crate::RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError>
        + crate::InvitePackageRelayTransport<Error = facets_sync::RelayClientError>;

    fn read_model_device_binding_id(
        &self,
    ) -> Result<String, facets_runtime_foundation::SecurityFailure>;

    fn read_model_member_presentation(
        &self,
        store: &mut dyn facets_runtime_foundation::LocalRuntimeStore,
        binding: &facets_runtime_foundation::RuntimeAccountBinding,
        member: &facets_store::StoredSpaceMemberAuthorityRecord,
    ) -> Result<MemberPresentation, facets_store::StoreError>;

    fn read_model_jpeg_data_url(&self, bytes: &[u8]) -> String;

    fn read_model_claimed_invite_already_applied(
        &self,
        store: &mut dyn facets_runtime_foundation::LocalRuntimeStore,
        invite: &facets_store::StoredClaimedInviteAuthoritySummary,
    ) -> Result<bool, facets_store::StoreError>;

    fn delivered_invite_discovery_snapshot(
        &self,
    ) -> Result<Option<DeliveredInviteDiscoverySnapshot>, crate::SyncGateRefusal>;

    fn begin_manual_verification(
        &self,
        request: BeginManualVerificationRequest,
    ) -> BeginManualVerificationReport;

    fn save_space_invite(
        &self,
        record: NewInviteAuthorityRecord,
        expected_authority_fingerprint: Option<&str>,
    ) -> SpaceInviteIssuanceReport;
}
