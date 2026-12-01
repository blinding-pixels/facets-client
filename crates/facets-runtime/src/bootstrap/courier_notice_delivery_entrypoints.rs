use crate::spaces::scope_closed_notice_delivery::*;
use crate::*;
use facets_store::StoredScopeClosedNotice;

impl FacetsRuntime {
    pub(crate) fn due_scope_closed_notice(
        &self,
        now_unix_ms: u64,
    ) -> Result<Option<StoredScopeClosedNotice>, NoticeDeliveryError> {
        self.spaces().due_scope_closed_notice(now_unix_ms)
    }
    pub(crate) async fn drain_scope_closed_notice_with_transport_async<
        T: AsyncMembershipReconciliationTransport + ?Sized,
    >(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<bool, NoticeDeliveryError> {
        self.spaces()
            .drain_scope_closed_notice_with_transport_async(transport, now_unix_ms)
            .await
    }
}
