use super::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::SpaceMembershipState;

use crate::{RuntimeStoreAccessError, SpaceSyncGrant};

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn space_storage_usage_refresh_due(
        &self,
        membership: &SpaceSyncGrant,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        if !store
            .load_space_member_authority_record(&membership.space_id, &membership.participant_id)?
            .is_some_and(|member| member.membership_state == SpaceMembershipState::Active)
        {
            return Ok(false);
        }
        Ok(store.space_storage_usage_refresh_due(&membership.space_id)?)
    }

    pub fn save_space_storage_usage(
        &self,
        space_id: &facets_sync::SpaceId,
        usage: &facets_sync::relay::transport::object_broker::SpaceStorageUsage,
        observed_at_unix_ms: u64,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .save_space_storage_usage(space_id, usage, observed_at_unix_ms)?;
        self.host.note_remote_change_pending_presentation();
        Ok(())
    }
}
