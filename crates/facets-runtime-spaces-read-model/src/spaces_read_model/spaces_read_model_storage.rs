use super::{RuntimeSpacesReadModel, SpacesReadModelRuntimeHost};
use crate::RuntimeStoreAccessError;

const SPACE_STORAGE_FRESHNESS_MS: u64 = 60_000;

impl<H: SpacesReadModelRuntimeHost + ?Sized> RuntimeSpacesReadModel<'_, H> {
    pub fn load_space_storage(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<facets_store::StoredSpaceStorageUsage>, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        self.host.current_local_space_read_grant(space_id)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let stored = store.load_space_storage_usage(space_id)?;
        if let Some(now_unix_ms) =
            facets_clock_entropy::positive_unix_time_ms().filter(|_| stored.is_some())
        {
            store.mark_space_storage_usage_due(
                space_id,
                now_unix_ms.saturating_sub(SPACE_STORAGE_FRESHNESS_MS),
            )?;
        }
        Ok(stored)
    }
}
