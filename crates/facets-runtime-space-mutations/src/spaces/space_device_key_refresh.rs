use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::{SpaceDeviceState, SpaceMembershipReconciliationStatus};

use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;

pub use facets_store::SPACE_EPOCH_REFRESH_INTERVAL_MS;
pub(crate) const DEVICE_KEY_REFRESH_ATTEMPT_SPACING_MS: u64 = 60 * 60 * 1000;

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn device_key_refresh_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> Result<
        Option<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        RuntimeStoreAccessError,
    > {
        let Ok(grant) = self
            .host
            .current_persisted_space_grant_for_sync_path(scope_id, stream_id)
        else {
            return Ok(None);
        };
        let space_id = grant.space_id.to_string();
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let Some(authority) =
            store.load_space_authority_record(&facets_sync::SpaceId::from(space_id.as_str()))?
        else {
            return Ok(None);
        };
        if authority.sync_scope_id != *scope_id || authority.sync_stream_id != stream_id {
            return Ok(None);
        }
        let device_active = store
            .load_space_device_authority_records(&facets_sync::SpaceId::from(space_id.as_str()))?
            .into_iter()
            .any(|device| {
                device.device_id == grant.device_id
                    && device.device_state == SpaceDeviceState::Active
            });
        let Some(sync_authority) = store
            .load_sync_authority_state(scope_id, stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })?
        else {
            return Ok(None);
        };
        let epoch = sync_authority.authority.accepted_epoch;
        let may_publish = sync_authority
            .authority
            .participants
            .iter()
            .any(|participant| {
                participant.participant_id == grant.participant_id
                    && MembershipLifecycle::sync_participant_could_publish_at_epoch(
                        participant,
                        epoch,
                    )
            });
        let Some(epoch_installed) = store.load_sync_mls_group_epoch(scope_id, epoch)? else {
            return Ok(None);
        };
        if !device_active
            || !may_publish
            || self
                .host
                .spaces_epoch_owner()
                .epoch_held(&facets_sync::SpaceId::from(space_id.as_str()))
        {
            return Ok(None);
        }
        let own_jobs = store
            .list_space_membership_reconciliation_jobs(&facets_sync::SpaceId::from(
                space_id.as_str(),
            ))?
            .into_iter()
            .filter(|job| job.actor_device_id == grant.device_id)
            .collect::<Vec<_>>();
        if own_jobs.iter().any(|job| {
            matches!(
                job.status,
                SpaceMembershipReconciliationStatus::Pending
                    | SpaceMembershipReconciliationStatus::Publishing
                    | SpaceMembershipReconciliationStatus::FailedRetryable
            )
        }) {
            return Ok(None);
        }
        let last_attempt_unix_ms = own_jobs
            .iter()
            .map(|job| job.created_at_unix_ms)
            .max()
            .unwrap_or(0);
        let leaf_from_last_resort = match store
            .load_latest_sync_keying_epoch(scope_id, stream_id)?
            .map(|stored| facets_crypto::openmls_own_leaf_hpke_public_key(&stored.epoch))
        {
            Some(Ok(own_leaf)) => {
                store
                    .list_last_resort_key_package_states()?
                    .iter()
                    .any(|state| {
                        facets_crypto::openmls_key_package_leaf_hpke_public_key(
                            &state.key_package_bytes,
                        )
                        .is_ok_and(|leaf| leaf == own_leaf)
                    })
            }
            _ => false,
        };
        let due = (leaf_from_last_resort
            || now_unix_ms
                >= epoch_installed
                    .created_at_unix_ms
                    .saturating_add(SPACE_EPOCH_REFRESH_INTERVAL_MS))
            && now_unix_ms
                >= last_attempt_unix_ms.saturating_add(DEVICE_KEY_REFRESH_ATTEMPT_SPACING_MS);
        Ok(due.then_some(grant))
    }
    pub fn refresh_device_key_when_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> bool {
        let grant = match self.device_key_refresh_due(scope_id, stream_id, now_unix_ms) {
            Ok(Some(grant)) => grant,
            Ok(None) => return false,
            Err(error) => {
                self.record_device_key_refresh_failure(error.diagnostic_class());
                return false;
            }
        };
        match self.refresh_space_device_key(&grant.space_id, now_unix_ms) {
            Ok(_) => true,
            Err(error) => {
                self.record_device_key_refresh_failure(error.diagnostic_class());
                false
            }
        }
    }

    fn record_device_key_refresh_failure(&self, reason: crate::RuntimeDiagnosticErrorClass) {
        self.diagnostics.record_runtime_operation_error(
            RuntimeOperationErrorDiagnostic::sync_progress(
                crate::RuntimeDiagnosticStage::DEVICE_KEY_REFRESH,
                reason,
                true,
            ),
        );
    }
}
