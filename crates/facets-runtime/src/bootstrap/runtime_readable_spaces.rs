use std::collections::BTreeSet;

use crate::{FacetsRuntime, RuntimeStoreAccessError};
use facets_store::{NewBackgroundReminderIntent, StoreError, StoredBackgroundReminderIntent};

impl FacetsRuntime {
    pub fn replace_background_reminder_intents(
        &self,
        space_id: &facets_sync::SpaceId,
        intents: Vec<NewBackgroundReminderIntent>,
    ) -> Result<Vec<StoredBackgroundReminderIntent>, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        let stored = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .replace_background_reminder_intents(space_id, intents)
            .map_err(RuntimeStoreAccessError::from)?;
        self.background().refresh_background_reminders()?;
        Ok(stored)
    }

    pub fn load_home_read(
        &self,
    ) -> Result<crate::shared_surfaces::HomeRead, RuntimeStoreAccessError> {
        self.shared_surfaces().load_home_read()
    }

    pub(crate) fn readable_space_ids(
        &self,
    ) -> Result<BTreeSet<facets_sync::SpaceId>, RuntimeStoreAccessError> {
        let grants = self.locally_authorized_space_grants().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::RuntimeDiagnosticErrorClass::SECURITY_HOME_AUTHORIZED_GRANTS_LOAD,
                error.diagnostic_class(),
                false,
            );
            RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            })
        })?;
        Ok(grants
            .into_iter()
            .map(|grant| grant.space_id)
            .filter(|space_id| self.current_local_surface_grant(space_id).is_ok())
            .collect())
    }
}
