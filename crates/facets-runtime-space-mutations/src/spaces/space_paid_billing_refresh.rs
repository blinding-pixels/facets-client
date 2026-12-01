use super::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::{SpaceMembershipState, SpaceRole};

use crate::{RuntimeStoreAccessError, SpaceSyncGrant};

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn reread_paid_space_billing_observed_before(
        &self,
        observed_before_unix_ms: u64,
    ) -> Result<bool, RuntimeStoreAccessError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .mark_space_relay_billing_refresh_due(observed_before_unix_ms)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn paid_space_billing_refresh_due(
        &self,
        membership: &SpaceSyncGrant,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?;
        let role = store
            .load_space_member_authority_record(&membership.space_id, &membership.participant_id)?
            .filter(|member| member.membership_state == SpaceMembershipState::Active)
            .map(|member| member.role);
        let reads_billing = match role {
            Some(SpaceRole::Owner) => true,
            Some(SpaceRole::Admin) => store.space_has_seat_parked_invite(&membership.space_id)?,
            _ => false,
        };
        if !reads_billing {
            return Ok(false);
        }
        Ok(store.space_relay_billing_refresh_due(&membership.space_id)?)
    }

    pub fn save_paid_space_billing_observation(
        &self,
        space_id: &facets_sync::SpaceId,
        freeze_reason: Option<facets_sync::RelayFreezeReason>,
        seat_limit: Option<u64>,
        observed_at_unix_ms: u64,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let changed = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .save_space_relay_billing_status(
                space_id,
                freeze_reason,
                seat_limit,
                observed_at_unix_ms,
            )?;
        if changed {
            self.host.note_remote_change_pending_presentation();
        }
        Ok(changed)
    }
}
