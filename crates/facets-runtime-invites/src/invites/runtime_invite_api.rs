use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::{ProcessDeliveredClaimPackageReport, ProcessDeliveredClaimPackageRequest};

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(crate) fn process_claimed_space_invite(
        &self,
        invite_id: &str,
        authority_event_id: &str,
    ) -> RuntimeCommandReport {
        self.orchestrate_claimed_space_invite(invite_id, authority_event_id)
    }

    pub fn process_delivered_claim_package_from_relay(
        &self,
        request: ProcessDeliveredClaimPackageRequest,
    ) -> ProcessDeliveredClaimPackageReport {
        self.process_delivered_claim_package(request)
    }
}
