use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::FacetsRuntime;
use facets_runtime_foundation::runtime_authority::selection_lifecycle::reset_runtime_space_projections;
use facets_store::FileAuthorityState;

impl FacetsRuntime {
    pub(crate) fn provider_available_or_lock_state<'a>(
        &self,
        state: std::sync::MutexGuard<'a, LocalRuntimeState>,
    ) -> Result<
        std::sync::MutexGuard<'a, LocalRuntimeState>,
        (LocalRuntimeState, crate::SyncGateRefusal),
    > {
        if *state == LocalRuntimeState::Locked && !self.store.is_unlocked() {
            if let Err(error) = self.security.current_context() {
                return Err((*state, error.into()));
            }
            return Ok(state);
        }
        let provider_context = match self.security.current_context() {
            Ok(context) => context,
            Err(error) => {
                return Err(self.force_lock_after_provider_authority_loss_state(state, error.into()))
            }
        };
        let provider_authority_error = match self.authority.lock_transition_binding() {
            Ok(binding) => match binding.as_ref() {
                Some(binding) if provider_context.account_subject != binding.account_id => Some(
                    crate::SyncGateRefusal::Security(crate::SecurityFailureCode::AccountMismatch),
                ),
                Some(binding) if provider_context.device_binding_id != binding.device_id => Some(
                    crate::SyncGateRefusal::Security(crate::SecurityFailureCode::DeviceMismatch),
                ),
                Some(_) => None,
                None => Some(crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                )),
            },
            Err(std::sync::PoisonError { .. }) => {
                Some(crate::SyncGateRefusal::RuntimeAccountBindingUnavailable)
            }
        };
        let Some(reason) = provider_authority_error else {
            return Ok(state);
        };

        Err(self.force_lock_after_provider_authority_loss_state(state, reason))
    }

    pub(crate) fn main_store_transition_already_locked(&self, state: LocalRuntimeState) -> bool {
        state == LocalRuntimeState::Locked && !self.store.is_unlocked()
    }

    pub(crate) fn clear_account_and_host_vault_authority(&self) -> Option<crate::SyncGateRefusal> {
        let (removed_binding, account_binding_was_poisoned) =
            match self.authority.lock_transition_binding() {
                Ok(mut binding) => (binding.take(), false),
                Err(poisoned) => (poisoned.into_inner().take(), true),
            };
        self.authority.clear_transition_binding_poison();
        drop(removed_binding);

        let (removed_host_material, host_material_was_poisoned) =
            match self.host_vault_material.lock() {
                Ok(mut host_material) => (host_material.take(), false),
                Err(poisoned) => (poisoned.into_inner().take(), true),
            };
        self.host_vault_material.clear_poison();
        drop(removed_host_material);

        if account_binding_was_poisoned {
            Some(crate::SyncGateRefusal::RuntimeAccountBindingUnavailable)
        } else if host_material_was_poisoned {
            Some(crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::HostLocalRoot(
                    crate::runtime_foundation::local_authority_contracts::HostLocalRootReason::HostMaterialUnavailable,
                ),
            ))
        } else {
            None
        }
    }

    fn force_lock_after_provider_authority_loss_state(
        &self,
        mut state: std::sync::MutexGuard<'_, LocalRuntimeState>,
        authority_reason: crate::SyncGateRefusal,
    ) -> (LocalRuntimeState, crate::SyncGateRefusal) {
        let state_before = *state;
        let transition_already_locked = self.main_store_transition_already_locked(state_before);
        let closed_state = LocalRuntimeState::Locked;
        let teardown_gate_closed = self.authority.close_teardown_gate();
        self.authority.set_authority_state(&mut state, closed_state);
        drop(state);
        teardown_gate_closed.settle();

        let recovery_session_cleanup_error = self
            .recovery_phrase_sessions
            .reset_after_provider_loss()
            .err();
        let host_authority_cleanup_error = self.clear_account_and_host_vault_authority();
        self.invites().clear_delivered_invite_discovery_snapshot();
        let mut selection = self
            .authority
            .lock_transition_selection()
            .unwrap_or_else(|error| error.into_inner());
        reset_runtime_space_projections(&mut selection);
        drop(selection);
        let cleanup_result = if transition_already_locked {
            Ok(())
        } else {
            self.files().cleanup_all_file_plaintext(
                FileAuthorityState::ProviderUnavailable,
                "provider-unavailable",
            )
        };
        if !transition_already_locked {
            self.store.close();
        }
        let (mut state, runtime_state_cleanup_error) =
            self.authority.runtime_state_for_authority_teardown();
        self.authority.set_authority_state(&mut state, closed_state);
        let reported_state = *state;
        drop(state);
        let reason = match (
            runtime_state_cleanup_error,
            cleanup_result,
            recovery_session_cleanup_error,
            host_authority_cleanup_error,
        ) {
            (Some(reason), _, _, _) => reason,
            (None, Err(error), _, _) => error.into(),
            (None, Ok(()), Some(reason), _) => reason,
            (None, Ok(()), None, Some(reason)) => reason,
            (None, Ok(()), None, None) => authority_reason,
        };
        (reported_state, reason)
    }
}
