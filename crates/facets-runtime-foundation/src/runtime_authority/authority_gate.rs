use std::ops::Deref;
use std::sync::{LockResult, MutexGuard, PoisonError};

use super::{RuntimeAuthorityCore, StoreAccessTicket};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{RuntimeStoreAccessError, RuntimeSyncStartError};

#[derive(Clone, Copy)]
pub struct RuntimeAuthorityGate<'a> {
    core: &'a RuntimeAuthorityCore,
}

pub struct RuntimeAuthorityReadGuard<'a, T>(MutexGuard<'a, T>);

impl<T> Deref for RuntimeAuthorityReadGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<'a> RuntimeAuthorityReadGuard<'a, LocalRuntimeState> {
    pub fn provider_available_or_lock_state(
        self,
        host: &(impl crate::runtime_capabilities::RuntimeProviderAvailability + ?Sized),
    ) -> Result<Self, (LocalRuntimeState, crate::SyncGateRefusal)> {
        host.provider_available_or_lock_state(self.0).map(Self)
    }
}

impl<'a> RuntimeAuthorityGate<'a> {
    pub(super) fn new(core: &'a RuntimeAuthorityCore) -> Self {
        Self { core }
    }

    pub fn lock_state(&self) -> LockResult<RuntimeAuthorityReadGuard<'_, LocalRuntimeState>> {
        self.core
            .state
            .lock()
            .map(RuntimeAuthorityReadGuard)
            .map_err(|error| PoisonError::new(RuntimeAuthorityReadGuard(error.into_inner())))
    }

    pub fn lock_account_binding(
        &self,
    ) -> LockResult<RuntimeAuthorityReadGuard<'_, Option<RuntimeAccountBinding>>> {
        self.core
            .account_binding
            .lock()
            .map(RuntimeAuthorityReadGuard)
            .map_err(|error| PoisonError::new(RuntimeAuthorityReadGuard(error.into_inner())))
    }

    pub fn lock_runtime_selection(
        &self,
    ) -> LockResult<RuntimeAuthorityReadGuard<'_, super::RuntimeSelectionState>> {
        self.core
            .runtime_selection
            .lock()
            .map(RuntimeAuthorityReadGuard)
            .map_err(|error| PoisonError::new(RuntimeAuthorityReadGuard(error.into_inner())))
    }

    pub fn lock_fence(&self) -> super::RuntimeLockFence {
        self.core.runtime_lock_fence()
    }

    pub fn state(&self) -> LocalRuntimeState {
        self.core.state()
    }

    pub fn presentation_locked(&self) -> bool {
        self.core.presentation_locked()
    }

    pub fn presentation_lock_pauses_background_work(&self) -> bool {
        self.core.presentation_lock_pauses_background_work()
    }

    pub fn current_account_scope_id(&self) -> Result<Option<String>, RuntimeStoreAccessError> {
        self.core.current_account_scope_id()
    }

    pub fn required_account_binding(&self) -> Result<RuntimeAccountBinding, RuntimeSyncStartError> {
        self.core.required_account_binding()
    }

    pub fn local_bridge_authority_fingerprint(&self) -> String {
        self.core.local_bridge_authority_fingerprint()
    }

    pub fn enter_store_access(&self) -> Option<StoreAccessTicket> {
        self.core.teardown_gate.enter_store_access()
    }

    pub fn store_access_generation(&self) -> u64 {
        self.core.teardown_gate.store_access_generation()
    }

    pub fn store_access_generation_is_open(&self, generation: u64) -> bool {
        self.core
            .teardown_gate
            .store_access_generation_is_open(generation)
    }

    pub fn enter_store_access_in_generation(&self, generation: u64) -> Option<StoreAccessTicket> {
        self.core
            .teardown_gate
            .enter_store_access_in_generation(generation)
    }

    pub fn store_access_gate(&self) -> super::teardown_gate::RuntimeStoreAccessGate {
        self.core.teardown_gate.store_access_gate()
    }
}
