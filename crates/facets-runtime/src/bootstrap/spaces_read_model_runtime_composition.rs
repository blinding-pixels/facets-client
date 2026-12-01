use crate::runtime_authority::SpaceInviteIssuanceReport;
use crate::spaces_read_model::{RuntimeSpacesReadModel, SpacesReadModelRuntimeHost};
use crate::FacetsRuntime;
use crate::{
    BeginManualVerificationReport, BeginManualVerificationRequest, DeliveredInviteDiscoverySnapshot,
};
use facets_runtime_foundation::runtime_foundation::member_presentation_contracts::MemberPresentation;
use facets_store::NewInviteAuthorityRecord;

impl FacetsRuntime {
    pub fn spaces_read_model(&self) -> RuntimeSpacesReadModel<'_, Self> {
        RuntimeSpacesReadModel::new(self.authority.gate(), &self.store, &self.diagnostics, self)
    }
}

impl SpacesReadModelRuntimeHost for FacetsRuntime {
    type ConfiguredInviteTransport =
        <Self as facets_runtime_invites::InviteOrchestrationRuntimeHost>::PreAdmissionTransport;

    fn read_model_device_binding_id(&self) -> Result<String, crate::SecurityFailure> {
        self.security
            .current_context()
            .map(|context| context.device_binding_id)
    }

    fn read_model_member_presentation(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &crate::RuntimeAccountBinding,
        member: &facets_store::StoredSpaceMemberAuthorityRecord,
    ) -> Result<MemberPresentation, facets_store::StoreError> {
        crate::identity::member_presentation::member_presentation(store, binding, member)
    }

    fn read_model_jpeg_data_url(&self, bytes: &[u8]) -> String {
        crate::profile_avatar::jpeg_data_url(bytes)
    }

    fn read_model_claimed_invite_already_applied(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        invite: &facets_store::StoredClaimedInviteAuthoritySummary,
    ) -> Result<bool, facets_store::StoreError> {
        crate::runtime_authority::claimed_invite_already_applied(store, invite)
    }

    fn delivered_invite_discovery_snapshot(
        &self,
    ) -> Result<Option<DeliveredInviteDiscoverySnapshot>, crate::SyncGateRefusal> {
        self.invites().delivered_invite_discovery_snapshot()
    }

    fn begin_manual_verification(
        &self,
        request: BeginManualVerificationRequest,
    ) -> BeginManualVerificationReport {
        self.security_engine().begin_manual_verification(request)
    }

    fn save_space_invite(
        &self,
        record: NewInviteAuthorityRecord,
        expected_authority_fingerprint: Option<&str>,
    ) -> SpaceInviteIssuanceReport {
        self.invites()
            .save_space_invite_for_delivery(record, expected_authority_fingerprint)
    }
}
