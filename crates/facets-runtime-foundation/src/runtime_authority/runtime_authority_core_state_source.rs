use std::collections::BTreeMap;
use std::sync::{atomic::Ordering, Arc, Mutex};

use super::presentation_lock::data_open;
use crate::membership_policy::MembershipLifecycle;
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::local_authority_contracts::RuntimeMaterialHandle;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::runtime_foundation::sync_gate_match::SyncGateMatch;
use crate::{RuntimeCommandReport, RuntimeStoreAccessError, RuntimeSyncStartError};
use facets_store::{NewSyncAuthorityState, StoreError, SyncDeviceState};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeSyncEnrollment {
    pub(super) scope_id: facets_sync::ScopeId,
    pub(super) stream_id: String,
}

impl RuntimeSyncEnrollment {
    pub fn new(scope_id: &facets_sync::ScopeId, stream_id: &str) -> Self {
        Self {
            scope_id: scope_id.clone(),
            stream_id: stream_id.to_string(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct SpaceRuntimeProjection {
    pub(super) grant: SpaceSyncGrant,
    pub(super) sync_enrolled: Option<RuntimeSyncEnrollment>,
    pub(super) runtime_material: Option<RuntimeMaterialHandle>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct RuntimeSelectionState {
    pub(super) space_grant: Option<SpaceSyncGrant>,
    pub(super) sync_enrolled: Option<RuntimeSyncEnrollment>,
    pub(super) runtime_material: Option<RuntimeMaterialHandle>,
    pub(super) space_runtime_projections: BTreeMap<facets_sync::SpaceId, SpaceRuntimeProjection>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuntimeLockFence(u64);

pub struct RuntimeAuthorityCore {
    pub(super) state: Mutex<LocalRuntimeState>,
    pub(super) authority_generation: std::sync::atomic::AtomicU64,
    pub(super) lock_epoch: std::sync::atomic::AtomicU64,
    pub(super) presentation_locked: std::sync::atomic::AtomicBool,
    pub(super) startup_unavailable_reason: Option<&'static str>,
    pub(super) lock_renewal_permit: std::sync::atomic::AtomicBool,
    pub(super) background_work_kept_behind_lock: std::sync::atomic::AtomicBool,
    pub(super) teardown_gate: std::sync::Arc<crate::runtime_authority::TeardownGate>,
    pub(super) account_binding: Mutex<Option<RuntimeAccountBinding>>,
    pub(super) runtime_selection: Mutex<RuntimeSelectionState>,
}

const REFUSED_CLOSE_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

impl RuntimeAuthorityCore {
    pub fn new(waits: crate::runtime_foundation::runtime_wait_clock::RuntimeWaits) -> Self {
        Self {
            state: Mutex::new(LocalRuntimeState::Locked),
            authority_generation: std::sync::atomic::AtomicU64::new(0),
            lock_epoch: std::sync::atomic::AtomicU64::new(0),
            presentation_locked: std::sync::atomic::AtomicBool::new(false),
            startup_unavailable_reason: None,
            lock_renewal_permit: std::sync::atomic::AtomicBool::new(false),
            background_work_kept_behind_lock: std::sync::atomic::AtomicBool::new(false),
            teardown_gate: Arc::new(crate::runtime_authority::TeardownGate::new(waits)),
            account_binding: Mutex::new(None),
            runtime_selection: Mutex::new(RuntimeSelectionState::default()),
        }
    }

    pub fn set_startup_unavailable_reason(&mut self, reason: &'static str) {
        self.startup_unavailable_reason = Some(reason);
    }

    pub fn lock_transition_state(
        &self,
    ) -> std::sync::LockResult<std::sync::MutexGuard<'_, LocalRuntimeState>> {
        self.state.lock()
    }

    pub fn lock_transition_binding(
        &self,
    ) -> std::sync::LockResult<std::sync::MutexGuard<'_, Option<RuntimeAccountBinding>>> {
        self.account_binding.lock()
    }

    pub fn lock_transition_selection(
        &self,
    ) -> std::sync::LockResult<std::sync::MutexGuard<'_, RuntimeSelectionState>> {
        self.runtime_selection.lock()
    }

    pub fn clear_transition_state_poison(&self) {
        self.state.clear_poison();
    }
    pub fn clear_transition_binding_poison(&self) {
        self.account_binding.clear_poison();
    }
    pub fn clear_transition_selection_poison(&self) {
        self.runtime_selection.clear_poison();
    }
    pub fn runtime_lock_fence(&self) -> RuntimeLockFence {
        RuntimeLockFence(self.lock_epoch.load(Ordering::SeqCst))
    }

    pub fn lock_fence_holds(
        &self,
        _state: &std::sync::MutexGuard<'_, LocalRuntimeState>,
        fence: RuntimeLockFence,
    ) -> bool {
        fence == self.runtime_lock_fence()
    }

    pub fn authority_generation(&self) -> u64 {
        self.authority_generation.load(Ordering::SeqCst)
    }
    pub fn complete_presentation_unlock(&self) {
        self.presentation_locked.store(false, Ordering::SeqCst);
        self.lock_renewal_permit.store(false, Ordering::SeqCst);
        self.authority_generation.fetch_add(1, Ordering::SeqCst);
    }

    pub fn install_notification_withdrawal(
        &self,
        withdraw: std::sync::Arc<dyn Fn() + Send + Sync>,
    ) {
        self.teardown_gate.install_withdrawal(withdraw);
    }
    pub fn enter_os_handoff(&self) -> Option<super::TeardownGateTicket> {
        self.teardown_gate.enter_os_handoff()
    }
    pub fn close_teardown_gate(&self) -> super::TeardownGateClosed<'_> {
        self.teardown_gate.close()
    }

    pub fn gate(&self) -> super::RuntimeAuthorityGate<'_> {
        super::RuntimeAuthorityGate::new(self)
    }

    pub fn startup_unavailable_reason(&self) -> Option<&'static str> {
        self.startup_unavailable_reason
    }

    pub fn state(&self) -> LocalRuntimeState {
        self.state
            .lock()
            .map(|state| *state)
            .unwrap_or(LocalRuntimeState::Error)
    }

    pub fn current_account_scope_id(&self) -> Result<Option<String>, RuntimeStoreAccessError> {
        Ok(self
            .account_binding
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?
            .as_ref()
            .map(|binding| binding.account_id.clone()))
    }

    pub fn selected_space_grant(&self) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        let lock_error_state = self.state();
        self.runtime_selection
            .lock()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::SpaceGrantMismatch,
                },
            )?
            .space_grant
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            })
    }

    pub fn local_bridge_authority_fingerprint(&self) -> String {
        let mut hasher = facets_crypto::BridgeAuthorityFingerprintHasher::new();
        hasher.update(format!(
            "state:{:?};",
            self.presented_authority_snapshot().0
        ));

        match self.account_binding.lock() {
            Ok(binding) => match binding.as_ref() {
                Some(binding) => {
                    hasher.update(b"account:");
                    hasher.update(binding.account_id.as_bytes());
                    hasher.update(b";vault:");
                    hasher.update(binding.vault_id.as_bytes());
                    hasher.update(b";");
                }
                None => hasher.update(b"account:none;"),
            },
            Err(std::sync::PoisonError { .. }) => hasher.update(b"account:unavailable;"),
        }

        match self.runtime_selection.lock() {
            Ok(selection) => match selection.space_grant.as_ref() {
                Some(grant) => {
                    hasher.update(b"workspace:");
                    hasher.update(grant.space_id.as_bytes());
                    hasher.update(b";scope:");
                    hasher.update(grant.scope_id.as_bytes());
                    hasher.update(b";stream:");
                    hasher.update(grant.stream_id.as_bytes());
                    hasher.update(format!(";grant:{};", grant.grant_epoch));
                    hasher.update(b"participant:");
                    hasher.update(grant.participant_id.as_bytes());
                    hasher.update(b";device:");
                    hasher.update(grant.device_id.as_bytes());
                    hasher.update(b";");
                }
                None => hasher.update(b"workspace:none;"),
            },
            Err(std::sync::PoisonError { .. }) => hasher.update(b"workspace:unavailable;"),
        }

        hasher.finalize_hex()
    }

    pub fn presentation_locked(&self) -> bool {
        self.presentation_locked.load(Ordering::SeqCst)
    }

    pub fn keep_background_work_behind_presentation_lock(&self) {
        self.background_work_kept_behind_lock
            .store(true, Ordering::SeqCst);
    }

    pub fn keeps_background_work_behind_presentation_lock(&self) -> bool {
        self.background_work_kept_behind_lock.load(Ordering::SeqCst)
    }

    pub fn presentation_lock_pauses_background_work(&self) -> bool {
        self.presentation_locked() && !self.background_work_kept_behind_lock.load(Ordering::SeqCst)
    }

    pub fn presented_authority_snapshot(&self) -> (LocalRuntimeState, LocalRuntimeState, u64) {
        let (state, _) = self.runtime_state_for_authority_teardown();
        let generation = self.authority_generation.load(Ordering::SeqCst);
        let presented = if self.presentation_locked() {
            LocalRuntimeState::Locked
        } else {
            *state
        };
        (presented, *state, generation)
    }

    pub fn lock_presentation(&self) -> RuntimeCommandReport {
        let state = {
            let (state, _) = self.runtime_state_for_authority_teardown();
            self.lock_epoch.fetch_add(1, Ordering::SeqCst);
            if data_open(*state) {
                self.authority_generation.fetch_add(1, Ordering::SeqCst);
                if !self.presentation_locked.swap(true, Ordering::SeqCst) {
                    self.lock_renewal_permit.store(true, Ordering::SeqCst);
                }
            }
            *state
        };
        self.teardown_gate.settle_presentation_lock();
        RuntimeCommandReport::applied(if data_open(state) {
            LocalRuntimeState::Locked
        } else {
            state
        })
    }

    pub async fn close_data_behind_lock<C, F>(&self, mut close: C)
    where
        C: FnMut() -> F,
        F: std::future::Future<Output = RuntimeCommandReport>,
    {
        self.close_data_while(&|| self.presentation_locked(), &mut close)
            .await;
    }

    pub async fn close_data_while<C, F>(
        &self,
        still_owed: &(dyn Fn() -> bool + Sync),
        close: &mut C,
    ) where
        C: FnMut() -> F,
        F: std::future::Future<Output = RuntimeCommandReport>,
    {
        while still_owed() {
            if close().await.status
                == crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied
            {
                return;
            }
            tokio::time::sleep(REFUSED_CLOSE_RETRY).await;
        }
    }

    pub fn take_lock_renewal_permit(&self) -> bool {
        self.presentation_locked() && self.lock_renewal_permit.swap(false, Ordering::SeqCst)
    }

    pub fn present_unless_locked<R>(&self, present: impl FnOnce() -> R) -> Option<R> {
        let _ticket = self.teardown_gate.enter_presentation();
        if self.presentation_locked() {
            return None;
        }
        Some(present())
    }

    pub fn set_authority_state(
        &self,
        state: &mut std::sync::MutexGuard<'_, LocalRuntimeState>,
        next: LocalRuntimeState,
    ) {
        self.set_authority_state_presented(state, next, false);
    }

    pub fn set_authority_state_behind_presentation_lock(
        &self,
        state: &mut std::sync::MutexGuard<'_, LocalRuntimeState>,
        next: LocalRuntimeState,
    ) {
        self.set_authority_state_presented(state, next, true);
    }

    fn set_authority_state_presented(
        &self,
        state: &mut std::sync::MutexGuard<'_, LocalRuntimeState>,
        next: LocalRuntimeState,
        behind_lock: bool,
    ) {
        if data_open(**state) != data_open(next) {
            let locked = behind_lock && data_open(next);
            self.authority_generation
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            self.presentation_locked
                .store(locked, std::sync::atomic::Ordering::SeqCst);
            if locked {
                self.lock_renewal_permit
                    .store(true, std::sync::atomic::Ordering::SeqCst);
            }
        }
        **state = next;
    }

    pub fn runtime_state_for_authority_teardown(
        &self,
    ) -> (
        std::sync::MutexGuard<'_, LocalRuntimeState>,
        Option<crate::SyncGateRefusal>,
    ) {
        match self.state.lock() {
            Ok(state) => (state, None),
            Err(poisoned) => {
                let state = poisoned.into_inner();
                self.state.clear_poison();
                (state, Some(crate::SyncGateRefusal::RuntimeStateUnavailable))
            }
        }
    }

    pub fn rollback_existing_device_resume_to_space_granted(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *state == LocalRuntimeState::LocalStoreOpen {
            *state = LocalRuntimeState::SpaceGranted;
        }
    }

    pub fn refresh_runtime_selection_for_authority(
        &self,
        authority: &NewSyncAuthorityState,
    ) -> Result<(), StoreError> {
        let next_epoch = authority.authority.accepted_epoch;
        let still_active = |participant_id: &str, device_id: &str| {
            let participant_active = authority
                .authority
                .participants
                .iter()
                .find(|participant| participant.participant_id == participant_id)
                .is_some_and(|participant| {
                    MembershipLifecycle::epoch_is_active(
                        participant.granted_at_epoch,
                        participant.removed_at_epoch,
                        next_epoch,
                    )
                });
            let device_active = authority
                .authority
                .devices
                .iter()
                .find(|device| {
                    device.device_id == device_id
                        && device.participant_id == participant_id
                        && MembershipLifecycle::epoch_is_active(
                            device.granted_at_epoch,
                            device.revoked_at_epoch,
                            next_epoch,
                        )
                })
                .is_some_and(|device| device.device_state == SyncDeviceState::Active);
            participant_active && device_active
        };
        let authority_covers_grant = |grant: &SpaceSyncGrant| {
            grant.space_id == authority.authority.space_id
                && grant.scope_id == authority.authority.scope_id
                && still_active(&grant.participant_id, &grant.device_id)
        };

        let mut selection =
            self.runtime_selection
                .lock()
                .map_err(
                    |std::sync::PoisonError { .. }| StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    },
                )?;
        if let Some(grant) = selection.space_grant.as_mut() {
            if authority_covers_grant(grant) {
                let grant_scope_id = grant.scope_id.clone();
                let grant_stream_id = grant.stream_id.clone();
                grant.accepted_epoch = next_epoch;
                if let Some(material) = selection.runtime_material.as_mut() {
                    if material.scope_id == grant_scope_id && material.stream_id == grant_stream_id
                    {
                        material.epoch = next_epoch;
                    }
                }
            }
        }
        for projection in selection.space_runtime_projections.values_mut() {
            if authority_covers_grant(&projection.grant) {
                projection.grant.accepted_epoch = next_epoch;
                if let Some(material) = projection.runtime_material.as_mut() {
                    material.epoch = next_epoch;
                }
            }
        }
        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_runtime_material_snapshot(&self) -> Option<RuntimeMaterialHandle> {
        let Ok(selection) = self.runtime_selection.lock() else {
            return None;
        };
        selection.runtime_material.clone()
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn runtime_material_ready_for_space(&self, space_id: &facets_sync::SpaceId) -> bool {
        let Ok(selection) = self.runtime_selection.lock() else {
            return false;
        };
        selection
            .space_runtime_projections
            .get(space_id)
            .is_some_and(|projection| projection.runtime_material.is_some())
    }

    pub fn clear_deleted_space_selection(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), &'static str> {
        let mut selection = self
            .runtime_selection
            .lock()
            .map_err(|std::sync::PoisonError { .. }| "runtime-selection-unavailable")?;
        if selection
            .space_grant
            .as_ref()
            .is_some_and(|grant| grant.space_id == *space_id)
        {
            selection.space_grant = None;
            selection.sync_enrolled = None;
            selection.runtime_material = None;
        }
        selection.space_runtime_projections.remove(space_id);
        Ok(())
    }

    pub fn space_grant_matches(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: Option<u64>,
    ) -> bool {
        self.space_grant_match(scope_id, stream_id, accepted_epoch) == SyncGateMatch::Matched
    }

    fn space_grant_match(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: Option<u64>,
    ) -> SyncGateMatch {
        let Ok(selection) = self.runtime_selection.lock() else {
            return SyncGateMatch::Missing;
        };
        match selection.space_grant.as_ref() {
            None => SyncGateMatch::Missing,
            Some(grant)
                if grant.scope_id == *scope_id
                    && grant.stream_id == stream_id
                    && accepted_epoch.is_none_or(|epoch| grant.accepted_epoch == epoch) =>
            {
                SyncGateMatch::Matched
            }
            Some(_) => SyncGateMatch::Mismatch,
        }
    }

    pub fn required_account_binding(&self) -> Result<RuntimeAccountBinding, RuntimeSyncStartError> {
        self.account_binding
            .lock()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeSyncStartError::UnknownSyncGate {
                    state: LocalRuntimeState::Error,
                    reason: crate::SyncGateRefusal::RuntimeAccountBindingUnavailable,
                },
            )?
            .clone()
            .ok_or(RuntimeSyncStartError::AccountBindingRequired)
    }
}

impl Default for RuntimeAuthorityCore {
    fn default() -> Self {
        Self::new(Default::default())
    }
}

impl RuntimeSelectionState {
    pub fn space_grant(&self) -> &Option<SpaceSyncGrant> {
        &self.space_grant
    }
    pub fn replace_space_grant(&mut self, value: Option<SpaceSyncGrant>) {
        self.space_grant = value;
    }
    pub fn sync_enrolled(&self) -> &Option<RuntimeSyncEnrollment> {
        &self.sync_enrolled
    }
    pub fn replace_sync_enrolled(&mut self, value: Option<RuntimeSyncEnrollment>) {
        self.sync_enrolled = value;
    }
    pub fn runtime_material(&self) -> &Option<RuntimeMaterialHandle> {
        &self.runtime_material
    }
    pub fn replace_runtime_material(&mut self, value: Option<RuntimeMaterialHandle>) {
        self.runtime_material = value;
    }
    pub fn space_runtime_projections(
        &self,
    ) -> &BTreeMap<facets_sync::SpaceId, SpaceRuntimeProjection> {
        &self.space_runtime_projections
    }
    pub fn replace_space_runtime_projections(
        &mut self,
        value: BTreeMap<facets_sync::SpaceId, SpaceRuntimeProjection>,
    ) {
        self.space_runtime_projections = value;
    }
}

impl SpaceRuntimeProjection {
    #[cfg(any(test, feature = "test-support"))]
    pub fn new(
        grant: SpaceSyncGrant,
        sync_enrolled: Option<RuntimeSyncEnrollment>,
        runtime_material: Option<RuntimeMaterialHandle>,
    ) -> Self {
        Self {
            grant,
            sync_enrolled,
            runtime_material,
        }
    }
}
impl RuntimeSelectionState {
    #[cfg(any(test, feature = "test-support"))]
    pub fn insert_space_runtime_projection(
        &mut self,
        space_id: facets_sync::SpaceId,
        projection: SpaceRuntimeProjection,
    ) {
        self.space_runtime_projections.insert(space_id, projection);
    }
}

impl SpaceRuntimeProjection {
    pub fn runtime_material(&self) -> &Option<RuntimeMaterialHandle> {
        &self.runtime_material
    }
}
