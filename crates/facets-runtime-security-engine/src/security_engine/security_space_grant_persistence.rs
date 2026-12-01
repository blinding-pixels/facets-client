use super::{status::map_store_failure, SecurityEngine, SecurityFailure, SecurityGrantOutcome};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::LocalStoreHandle;
use facets_crypto::{VaultPortabilityClass, VaultProviderContext};
use facets_store::{
    NewSpaceGrantRecord, NewVaultSessionCheckpoint, StoredSpaceGrantRecord,
    StoredVaultDeviceBinding,
};
use facets_store::{SpaceGrantState, VaultLockState};

impl SecurityEngine {
    pub fn persist_space_grant(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
    ) -> Result<SecurityGrantOutcome, SecurityFailure> {
        let context = self.current_context()?;
        if context.account_subject != binding.account_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::AccountMismatch,
            ));
        }
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        validate_grant_mutation_account_binding(
            store.as_mut(),
            &binding.vault_id,
            &context.account_subject,
        )
        .map_err(|failure| self.record_deferred_security_failure(failure))?;
        let stored_device_binding = store
            .load_vault_device_binding(&binding.vault_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(
                    crate::SecurityFailureCode::GrantPersistenceDeviceBindingMissing,
                )
            })?;
        if !grant_mutation_context_matches(&stored_device_binding, &context) {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::DeviceMismatch,
            ));
        }
        self.validate_space_capability_snapshot_for_grant(
            store.as_mut(),
            binding,
            grant,
            &context.device_binding_id,
        )?;
        store
            .save_space_grant_record(NewSpaceGrantRecord {
                vault_id: binding.vault_id.clone(),
                space_id: Some(grant.space_id.clone()),
                scope_id: grant.scope_id.clone(),
                stream_id: grant.stream_id.clone(),
                account_subject: binding.account_id.clone(),
                participant_id: grant.participant_id.clone(),
                space_device_label: grant.device_id.clone(),
                local_device_id: binding.device_id.clone(),
                accepted_epoch: grant.accepted_epoch,
                grant_epoch: grant.grant_epoch,
                grant_state: SpaceGrantState::Active,
            })
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        Ok(SecurityGrantOutcome {
            binding: binding.clone(),
            device_binding_id: context.device_binding_id,
        })
    }

    #[cfg(feature = "test-support")]
    pub fn revoke_space_grant(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), SecurityFailure> {
        let context = self.current_context()?;
        if context.account_subject != binding.account_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::AccountMismatch,
            ));
        }
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        validate_grant_mutation_account_binding(
            store.as_mut(),
            &binding.vault_id,
            &context.account_subject,
        )
        .map_err(|failure| self.record_deferred_security_failure(failure))?;
        let existing = store
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::GrantMissing))?;
        if existing.account_subject != context.account_subject {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::AccountMismatch,
            ));
        }
        let stored_device_binding = store
            .load_vault_device_binding(&binding.vault_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(
                    crate::SecurityFailureCode::GrantRevocationDeviceBindingMissing,
                )
            })?;
        if !grant_mutation_context_matches(&stored_device_binding, &context) {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::DeviceMismatch,
            ));
        }
        store
            .save_space_grant_record(NewSpaceGrantRecord {
                vault_id: existing.vault_id,
                space_id: existing.space_id,
                scope_id: existing.scope_id,
                stream_id: existing.stream_id,
                account_subject: existing.account_subject,
                participant_id: existing.participant_id,
                space_device_label: existing.space_device_label,
                local_device_id: existing.local_device_id,
                accepted_epoch: existing.accepted_epoch,
                grant_epoch: existing.grant_epoch,
                grant_state: SpaceGrantState::Revoked,
            })
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        Ok(())
    }

    pub fn persist_checkpoint(
        &self,
        store: &LocalStoreHandle,
        vault_id: &str,
        lock_state: VaultLockState,
        last_unlock_at_unix_ms: Option<u64>,
        last_lock_reason: Option<&str>,
    ) -> Result<(), SecurityFailure> {
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        store
            .save_vault_session_checkpoint(NewVaultSessionCheckpoint {
                vault_id: vault_id.to_string(),
                lock_state,
                last_unlock_at_unix_ms,
                last_lock_reason: last_lock_reason.map(str::to_string),
            })
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        Ok(())
    }
}

pub fn runtime_grant_from_stored(
    grant: StoredSpaceGrantRecord,
) -> Result<SpaceSyncGrant, SecurityFailure> {
    Ok(SpaceSyncGrant {
        space_id: grant.space_id.ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::StoredGrantSpaceMissing)
        })?,
        scope_id: grant.scope_id,
        stream_id: grant.stream_id,
        accepted_epoch: grant.accepted_epoch,
        participant_id: grant.participant_id,
        device_id: grant.space_device_label,
        grant_epoch: grant.grant_epoch,
    })
}

fn grant_mutation_context_matches(
    stored_device_binding: &StoredVaultDeviceBinding,
    context: &VaultProviderContext,
) -> bool {
    stored_device_binding.provider_kind == context.provider_kind
        && stored_device_binding.portability_class == context.portability_class
        && (stored_device_binding.portability_class == VaultPortabilityClass::Portable
            || stored_device_binding.device_binding_id == context.device_binding_id)
}

fn validate_grant_mutation_account_binding(
    store: &mut dyn facets_store::VaultAuthorityStore,
    vault_id: &str,
    account_subject: &str,
) -> Result<(), SecurityFailure> {
    let stored_account_binding = store
        .load_vault_account_binding(vault_id)
        .map_err(map_store_failure)?
        .ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::GrantMutationAccountBindingMissing)
        })?;
    if stored_account_binding.account_subject != account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::GrantMutationAccountMismatch,
        ));
    }
    Ok(())
}
