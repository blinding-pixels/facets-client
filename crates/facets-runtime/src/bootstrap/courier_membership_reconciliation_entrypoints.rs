use crate::*;
use facets_runtime_foundation::MembershipReconciliationDrainReport;
use facets_store::NewSpaceMembershipReconciliationJob;
use facets_sync::RelayClientError;

impl FacetsRuntime {
    pub async fn drain_pending_space_membership_reconciliation_with_transport_async<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<
        MembershipReconciliationDrainReport,
        MembershipReconciliationDrainError<RelayClientError>,
    >
    where
        T: AsyncMembershipReconciliationTransport
            + facets_sync::AsyncRelayTransport<Error = RelayClientError>
            + ?Sized,
    {
        self.spaces()
            .drain_pending_space_membership_reconciliation_with_transport_async(
                space_id,
                transport,
                now_unix_ms,
            )
            .await
    }

    pub(crate) fn reserve_atomic_admission_epoch(
        &self,
        binding: &RuntimeAccountBinding,
        space_id: &facets_sync::SpaceId,
        base_epoch: u64,
        client_mutation_id: &str,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, InviteAdmissionRefusal> {
        self.invites().reserve_atomic_admission_epoch(
            binding,
            space_id,
            base_epoch,
            client_mutation_id,
            relay_base_url,
        )
    }

    pub(crate) fn settle_staged_atomic_admission(
        &self,
        binding: &RuntimeAccountBinding,
        job: &NewSpaceMembershipReconciliationJob,
        relay_base_url: Option<&str>,
    ) -> Result<facets_sync::SpaceMembershipRosterResponse, InviteAdmissionRefusal> {
        self.invites()
            .settle_staged_atomic_admission(binding, job, relay_base_url)
    }
}
