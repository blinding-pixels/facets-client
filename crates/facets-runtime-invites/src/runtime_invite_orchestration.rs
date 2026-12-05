#[path = "invites/runtime_authority_invite_api.rs"]
mod api;
#[path = "invites/runtime_invite_claim_processing.rs"]
mod claim_processing;
#[path = "invites/device_admission_relay.rs"]
mod device_admission_relay;
#[path = "invites/runtime_invite_discovery.rs"]
mod discovery;
#[path = "invites/runtime_invite_grant_provenance.rs"]
mod grant_provenance;

#[path = "invites/issuance_admission.rs"]
mod issuance_admission;
#[path = "invites/runtime_invite_join_bootstrap.rs"]
mod join_bootstrap;
#[path = "invites/runtime_invite_materialization.rs"]
mod materialization;
#[path = "invites/member_return_approval.rs"]
mod member_return_approval;
#[path = "invites/member_return_request_sealing.rs"]
mod member_return_request_sealing;
#[path = "invites/profile_key_claim.rs"]
mod profile_key_claim;
pub use member_return_approval::{
    ApproveMemberReturnRequest, MemberReturnApprovalRefusal, OwnMemberReturnRequest,
    PendingMemberReturnRequest,
};
#[path = "invites/pre_admission_relay_client.rs"]
mod pre_admission_relay_client;
pub use pre_admission_relay_client::PreAdmissionRelayClient;
#[path = "invites/account_invites_publication.rs"]
mod account_invites_publication;
#[path = "invites/pre_admitted_acceptance.rs"]
mod pre_admitted_acceptance;
#[path = "invites/pre_admitted_invite_expiry.rs"]
mod pre_admitted_invite_expiry;
#[path = "invites/runtime_invite_recipient_acceptance.rs"]
mod recipient_acceptance;
#[path = "invites/runtime_invite_relay_uploads.rs"]
mod relay_uploads;
#[path = "invites/runtime_invite_api.rs"]
mod runtime_invite_api;

use profile_key_claim::PROFILE_KEY_CAPSULE_CLAIM_HANDLE;
#[path = "invites/runtime_invite_orchestration_state.rs"]
mod state;

pub use api::{
    AcceptDeliveredSpaceInvitePackageReport, AcceptDeliveredSpaceInvitePackageRequest,
    AcceptSpaceInviteRequest, DeliveredClaimPackageGauntletStep,
    ProcessDeliveredClaimPackageReport, ProcessDeliveredClaimPackageRequest,
    RecipientInviteAdmission,
};
pub use claim_processing::{
    account_check_retries, claimed_invite_already_applied, envelope_crypto_error_diagnostic_class,
};
pub use discovery::{
    DeliveredInviteDiscoveryPackageSnapshot, DeliveredInviteDiscoveryPackageState,
    DeliveredInviteDiscoveryReport, DeliveredInviteDiscoverySnapshot,
};
pub use facets_runtime_foundation::runtime_foundation::invite_admission_refusal_vocabulary::InviteAdmissionRefusal;
pub use pre_admitted_invite_expiry::{
    is_pre_admitted_expiry_removal, ExpiredInviteSettlementOutcome,
};
pub(crate) use relay_uploads::invite_relay_claim_upload_id;
pub use relay_uploads::SpaceInviteIssuanceReport;
pub use state::InviteOrchestrationState;

#[path = "invites/invite_orchestration_runtime_host.rs"]
pub mod invite_orchestration_runtime_host;
pub use invite_orchestration_runtime_host::{
    InviteAdmissionCoordinatorHost, InviteArrivalPresentationHost, InviteOrchestrationRuntimeHost,
};

pub struct RuntimeInviteOrchestration<'a, H: InviteOrchestrationRuntimeHost + ?Sized> {
    authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
    store: &'a crate::LocalStoreHandle,
    diagnostics: &'a std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
    cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
    invite_orchestration: &'a InviteOrchestrationState,
    host: &'a H,
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized>
    crate::runtime_capabilities::RuntimeSyncProgressReportingAccess
    for RuntimeInviteOrchestration<'_, H>
{
    fn sync_service_status(&self) -> crate::RuntimeSyncServiceStatus {
        self.host.sync_service_status()
    }
    fn record_runtime_store_error_causes(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &facets_store::StoreError,
    ) {
        self.diagnostics.record_store_error_causes(stage, error);
    }
    fn record_runtime_operation_error(
        &self,
        event: crate::diagnostics::RuntimeOperationErrorDiagnostic,
    ) {
        self.diagnostics.record_runtime_operation_error(event)
    }
}

#[path = "invites/account_invite_obligations.rs"]
pub mod account_invite_obligations;
#[path = "invites/claimed_invite_relay_settlement.rs"]
pub mod claimed_invite_relay_settlement;

#[path = "invites/invite_sync_progress.rs"]
pub(crate) mod invite_sync_progress;

impl<'a, H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'a, H> {
    pub fn new(
        authority: crate::runtime_authority::RuntimeAuthorityGate<'a>,
        store: &'a crate::LocalStoreHandle,
        diagnostics: &'a std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
        cloud_session_authority: &'a std::sync::Arc<crate::CloudSessionAuthority>,
        invite_orchestration: &'a InviteOrchestrationState,
        host: &'a H,
    ) -> Self {
        Self {
            authority,
            store,
            diagnostics,
            cloud_session_authority,
            invite_orchestration,
            host,
        }
    }
}

#[path = "invites/invite_envelope_owner_keyring.rs"]
mod invite_envelope_owner_keyring;
#[path = "invites/invite_recipient_identity_verifier.rs"]
mod invite_recipient_identity_verifier;
pub(crate) use invite_envelope_owner_keyring::InviteEnvelopeOwnerKeyring;
pub use invite_recipient_identity_verifier::InviteRecipientIdentityVerifier;
