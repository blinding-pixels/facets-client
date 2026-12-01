use super::current_iso_timestamp;
use crate::shared_surfaces::SharedSurfacesRuntimeHost;
use crate::{RuntimeSharedSurfaces, RuntimeStoreAccessError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkShellNotificationReadRequest {
    pub notification_id: String,
}

impl<H: SharedSurfacesRuntimeHost + ?Sized> RuntimeSharedSurfaces<'_, H> {
    pub fn mark_shell_notification_read(
        &self,
        request: MarkShellNotificationReadRequest,
    ) -> Result<(), RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        let read_at = current_iso_timestamp()?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .mark_account_notification_read(&request.notification_id, &read_at)
            .map_err(RuntimeStoreAccessError::from)
    }
}
