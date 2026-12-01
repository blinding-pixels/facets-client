use facets_runtime_foundation::runtime_foundation::spaces_membership_reconciliation_transport::AsyncMembershipReconciliationTransport;
use facets_runtime_foundation::{
    AccountRecordPublication, AccountRecordPublished, AccountSealedRecordPublicationError,
    QuickThoughtsContents,
};
use facets_store::QuickThought;

use crate::{RuntimeSharedSurfaces, RuntimeStoreAccessError, SharedSurfacesRuntimeHost};

impl<H: SharedSurfacesRuntimeHost + ?Sized> RuntimeSharedSurfaces<'_, H> {
    pub async fn publish_quick_thoughts_async<T>(
        &self,
        transport: &mut T,
    ) -> Result<AccountRecordPublished, AccountSealedRecordPublicationError>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        if self.authority.required_account_binding().is_err() {
            return Ok(AccountRecordPublished::Settled);
        }
        facets_runtime_foundation::publish_account_record(
            &QuickThoughtsPublication(self),
            self.host,
            self.diagnostics,
            transport,
        )
        .await
    }

    fn quick_thoughts_store_list(&self) -> Result<Vec<QuickThought>, RuntimeStoreAccessError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .list_quick_thoughts()
            .map_err(RuntimeStoreAccessError::from)
    }
}

struct QuickThoughtsPublication<'r, 'a, H: SharedSurfacesRuntimeHost + ?Sized>(
    &'r RuntimeSharedSurfaces<'a, H>,
);

impl<H: SharedSurfacesRuntimeHost + ?Sized> AccountRecordPublication
    for QuickThoughtsPublication<'_, '_, H>
{
    type Contents = QuickThoughtsContents;

    fn local_contents(
        &self,
        _: &QuickThoughtsContents,
    ) -> Result<QuickThoughtsContents, AccountSealedRecordPublicationError> {
        Ok(QuickThoughtsContents::from_thoughts(
            self.0.quick_thoughts_store_list()?,
        ))
    }

    fn apply_merged(
        &self,
        merged: &QuickThoughtsContents,
    ) -> Result<(), AccountSealedRecordPublicationError> {
        let changed = self
            .0
            .store
            .main_store_handle_lock_or_record_unavailable(self.0.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .merge_quick_thoughts(merged.thoughts.clone())?;
        if changed > 0 {
            self.0.host.note_remote_change_pending_presentation();
        }
        Ok(())
    }
}
