use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::{SpaceGrantState, SpaceMembershipReconciliationStatus, SyncDeviceState};

use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::RuntimeStoreAccessError;

pub enum OwnEntryDue {
    RetireDevice(String),
    WriteProfileKey,
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn own_entry_reconcile_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<(facets_sync::SpaceId, OwnEntryDue)>, RuntimeStoreAccessError> {
        let Ok(grant) = self
            .host
            .current_persisted_space_grant_for_sync_path(scope_id, stream_id)
        else {
            return Ok(None);
        };
        let Ok(binding) = self.authority.required_account_binding() else {
            return Ok(None);
        };
        let Ok(profile_key) = self.host.with_host_local_root(|root| {
            facets_crypto::ProfileKey::of_account(root).bytes().to_vec()
        }) else {
            return Ok(None);
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let devices = <facets_runtime_foundation::DeviceListContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)?;
        let retires_devices = devices.device_is_active(&binding.device_id);
        let active_here = store
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)?
            .is_some_and(|stored| {
                stored.space_device_label == grant.device_id
                    && stored.local_device_id == binding.device_id
                    && stored.grant_state == SpaceGrantState::Active
            });
        if !active_here {
            return Ok(None);
        }
        let space_id = facets_sync::SpaceId::from(grant.space_id.as_str());
        if store
            .list_space_membership_reconciliation_jobs(&space_id)?
            .iter()
            .any(|job| {
                matches!(
                    job.status,
                    SpaceMembershipReconciliationStatus::Pending
                        | SpaceMembershipReconciliationStatus::Publishing
                        | SpaceMembershipReconciliationStatus::FailedRetryable
                )
            })
        {
            return Ok(None);
        }
        let Some(authority) = store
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
        let mut removed = authority
            .authority
            .devices
            .iter()
            .filter(|device| {
                retires_devices
                    && device.participant_id == grant.participant_id
                    && device.device_id != grant.device_id
                    && device.device_state == SyncDeviceState::Active
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_unset(
                        device.revoked_at_epoch,
                    )
                    && devices.device_is_removed(&device.device_binding_id)
            })
            .map(|device| device.device_id.clone())
            .collect::<Vec<_>>();
        removed.sort();
        let due = match removed.into_iter().next() {
            Some(removed) => OwnEntryDue::RetireDevice(removed),
            None if authority.authority.participants.iter().any(|participant| {
                participant.participant_id == grant.participant_id
                    && participant.profile_key != profile_key
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::sync_participant_could_publish_at_epoch(
                        participant,
                        authority.authority.accepted_epoch,
                    )
            }) =>
            {
                OwnEntryDue::WriteProfileKey
            }
            None => return Ok(None),
        };
        let own_join_unfinished = store.list_membership_lifecycle_evidence()?.iter().any(|evidence| {
            evidence.space_id == space_id
                && evidence.participant_id == grant.participant_id
                && evidence.observer_role == facets_store::MembershipLifecycleObserverRole::Recipient
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::epochs_match(
                    evidence.admitted_at_epoch,
                    grant.grant_epoch,
                )
                && !facets_runtime_foundation::membership_policy::MembershipLifecycle::recipient_lifecycle_is_terminal(
                    evidence,
                    &space_id,
                    Some(&grant.participant_id),
                    grant.grant_epoch,
                )
        });
        if own_join_unfinished || store.load_document_join_install(&space_id)?.is_some() {
            return Ok(None);
        }
        Ok(Some((space_id, due)))
    }

    pub fn reconcile_own_entry_when_due(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> bool {
        let (space_id, due) = match self.own_entry_reconcile_due(scope_id, stream_id) {
            Ok(Some(due)) => due,
            Ok(None) => return false,
            Err(error) => {
                self.record_removed_device_retirement_failure(error.diagnostic_class());
                return false;
            }
        };
        let outcome = match due {
            OwnEntryDue::RetireDevice(prior_device_id) => {
                self.retire_removed_device(&space_id, &prior_device_id)
            }
            OwnEntryDue::WriteProfileKey => self.refresh_space_device_key(
                &space_id,
                facets_clock_entropy::positive_unix_time_ms().unwrap_or_default(),
            ),
        };
        match outcome {
            Ok(_) => true,
            Err(error) => {
                self.record_removed_device_retirement_failure(error.diagnostic_class());
                false
            }
        }
    }

    fn record_removed_device_retirement_failure(&self, reason: crate::RuntimeDiagnosticErrorClass) {
        self.diagnostics.record_runtime_operation_error(
            RuntimeOperationErrorDiagnostic::sync_progress(
                crate::RuntimeDiagnosticStage::DEVICE_KEY_REFRESH,
                reason,
                true,
            ),
        );
    }
}
