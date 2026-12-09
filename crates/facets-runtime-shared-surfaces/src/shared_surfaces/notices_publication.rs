use facets_runtime_foundation::runtime_foundation::spaces_membership_reconciliation_transport::AsyncMembershipReconciliationTransport;
use facets_runtime_foundation::{
    AccountRecordPublication, AccountRecordPublished, AccountSealedRecordPublicationError,
    NoticesContents,
};

use crate::{RuntimeSharedSurfaces, RuntimeStoreAccessError, SharedSurfacesRuntimeHost};

impl<H: SharedSurfacesRuntimeHost + ?Sized> RuntimeSharedSurfaces<'_, H> {
    pub async fn publish_notices_async<T>(
        &self,
        transport: &mut T,
    ) -> Result<AccountRecordPublished, AccountSealedRecordPublicationError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        facets_runtime_foundation::publish_own_account_record(
            &self.authority,
            &NoticesPublication(self),
            self.host,
            self.diagnostics,
            transport,
        )
        .await
    }
}

struct NoticesPublication<'r, 'a, H: SharedSurfacesRuntimeHost + ?Sized>(
    &'r RuntimeSharedSurfaces<'a, H>,
);

impl<H: SharedSurfacesRuntimeHost + ?Sized> AccountRecordPublication
    for NoticesPublication<'_, '_, H>
{
    type Contents = NoticesContents;

    fn local_contents(
        &self,
        _: &NoticesContents,
    ) -> Result<NoticesContents, AccountSealedRecordPublicationError> {
        let notices = self
            .0
            .store
            .main_store_handle_lock_or_record_unavailable(self.0.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .list_account_notifications()
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(NoticesContents::from_notices(notices))
    }

    fn apply_merged(
        &self,
        merged: &NoticesContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        let (arrived, changed) = self
            .0
            .store
            .main_store_handle_lock_or_record_unavailable(self.0.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .merge_account_notifications(&merged.notices)?;
        if !changed {
            return Ok(());
        }
        self.0.host.note_remote_change_pending_presentation();
        self.0.host.show_arrived_notices(
            merged
                .notices
                .iter()
                .filter(|notice| {
                    notice.read_at.is_none() && arrived.contains(&notice.notification_id)
                })
                .cloned()
                .collect(),
        );
        Ok(())
    }
}
