use std::{collections::BTreeMap, sync::Mutex};

use crate::RuntimeSyncServicePhase;
use crate::RuntimeSyncServiceStatus;
use crate::RuntimeSyncStartError;
use facets_runtime_foundation::RuntimeSyncCycleError;
use facets_runtime_foundation::SyncProgressExecutorHandoff;
use facets_sync::RelayClientError;

use super::{ProductSyncCycleStart, RuntimeSyncCycleKey};

pub(crate) struct ProductSyncCycleFailure<'a> {
    pub(crate) error: &'a RuntimeSyncCycleError<RelayClientError>,
    pub(crate) handoff: &'a SyncProgressExecutorHandoff,
}

pub(crate) enum ProductSyncCycleOutcome<'a> {
    Completed,
    AwaitingAuthorityCatchup { since_unix_ms: u64 },
    Failed(ProductSyncCycleFailure<'a>),
}

impl ProductSyncCycleOutcome<'_> {
    pub(crate) fn for_completed_cycle(
        report: &facets_runtime_foundation::RuntimeSyncCycleReport,
        now_unix_ms: u64,
    ) -> Self {
        if report.replay.authority_catchup_required {
            Self::AwaitingAuthorityCatchup {
                since_unix_ms: now_unix_ms,
            }
        } else {
            Self::Completed
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProductSyncActiveCycle {
    generation: u64,
    pending_reconnect: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProductSyncServiceState {
    generation: u64,
    incarnation: u64,
    phase: RuntimeSyncServicePhase,
    unavailable_reason: Option<&'static str>,
    stopped: bool,
    pending_reconnect: bool,
    active_cycles: BTreeMap<RuntimeSyncCycleKey, ProductSyncActiveCycle>,
    authority_catchup_lanes: BTreeMap<RuntimeSyncCycleKey, u64>,
    completed_cycles: u64,
    coalesced_reconnects: u64,
    unsent_work: crate::RuntimeUnsentWorkCounts,
    update_required: bool,
}

impl Default for ProductSyncServiceState {
    fn default() -> Self {
        Self {
            generation: 0,
            incarnation: 0,
            phase: RuntimeSyncServicePhase::Stopped,
            unavailable_reason: RuntimeSyncServicePhase::Stopped.reason(),
            stopped: false,
            pending_reconnect: false,
            active_cycles: BTreeMap::new(),
            authority_catchup_lanes: BTreeMap::new(),
            completed_cycles: 0,
            coalesced_reconnects: 0,
            unsent_work: crate::RuntimeUnsentWorkCounts::default(),
            update_required: false,
        }
    }
}

impl ProductSyncServiceState {
    fn status(&self) -> RuntimeSyncServiceStatus {
        let sync_work_active = !self.active_cycles.is_empty();
        let pending_reconnect = self.pending_reconnect
            || self
                .active_cycles
                .values()
                .any(|cycle| cycle.pending_reconnect);
        let (phase, unavailable_reason) = if self.update_required {
            (
                RuntimeSyncServicePhase::UpdateRequired,
                RuntimeSyncServicePhase::UpdateRequired.reason(),
            )
        } else {
            (self.phase, self.unavailable_reason)
        };
        RuntimeSyncServiceStatus {
            phase,
            unavailable_reason,
            sync_work_active,
            pending_reconnect,
            completed_cycles: self.completed_cycles,
            coalesced_reconnects: self.coalesced_reconnects,
            unsent_work: self.unsent_work,
            waits: Vec::new(),
        }
    }

    fn record_app_wide_online(&mut self) {
        self.phase = RuntimeSyncServicePhase::Online;
        self.unavailable_reason = None;
    }

    fn record_app_wide_phase(&mut self, phase: RuntimeSyncServicePhase, reason: &'static str) {
        self.phase = phase;
        self.unavailable_reason = Some(reason);
    }

    fn record_start_phase(
        &mut self,
        error: &RuntimeSyncStartError,
        handoff: &SyncProgressExecutorHandoff,
    ) -> bool {
        let Some(phase) = phase_from_start_error(error) else {
            return false;
        };
        if !matches!(handoff, SyncProgressExecutorHandoff::GlobalRetry)
            || !self.active_cycles.is_empty()
        {
            return false;
        }
        self.record_app_wide_phase(phase, phase.reason().unwrap_or(error.reason()));
        true
    }

    fn record_cycle_failure(&mut self, failure: ProductSyncCycleFailure<'_>) {
        self.update_required |= cycle_error_requires_update(failure.error);
        if let RuntimeSyncCycleError::Start(error) = failure.error {
            self.record_start_phase(error, failure.handoff);
            return;
        }
        let reason = facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::runtime_sync_cycle_error_class(failure.error)
            .as_str();
        match failure.handoff {
            SyncProgressExecutorHandoff::GlobalRetry => {
                self.record_app_wide_phase(RuntimeSyncServicePhase::Backoff, reason);
            }
            SyncProgressExecutorHandoff::ScopeRetry
            | SyncProgressExecutorHandoff::ReclassifyDurableState
                if cycle_error_found_relay_unreachable(failure.error) =>
            {
                self.record_app_wide_phase(RuntimeSyncServicePhase::Backoff, reason);
            }
            SyncProgressExecutorHandoff::ScopeDenied
            | SyncProgressExecutorHandoff::ScopeRetry
            | SyncProgressExecutorHandoff::ReclassifyDurableState => {
                if self.phase == RuntimeSyncServicePhase::Connecting {
                    self.record_app_wide_online();
                }
            }
        }
    }
}

fn cycle_error_requires_update(error: &RuntimeSyncCycleError<RelayClientError>) -> bool {
    match error {
        RuntimeSyncCycleError::Drain(facets_sync::DrainError::Transport(transport))
        | RuntimeSyncCycleError::Replay(facets_sync::ReplayApplyError::Transport(transport)) => {
            transport
                .relay_error()
                .is_some_and(|error| error.code == facets_sync::RelayErrorCode::UpdateRequired)
        }
        _ => false,
    }
}

fn cycle_error_found_relay_unreachable(error: &RuntimeSyncCycleError<RelayClientError>) -> bool {
    match error {
        RuntimeSyncCycleError::Drain(facets_sync::DrainError::Transport(transport))
        | RuntimeSyncCycleError::Replay(facets_sync::ReplayApplyError::Transport(transport)) => {
            transport.relay_error().is_none() && transport.is_retryable()
        }
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct ProductSyncService {
    state: Mutex<ProductSyncServiceState>,
}

impl ProductSyncService {
    pub(super) fn status(&self) -> RuntimeSyncServiceStatus {
        self.state
            .lock()
            .map(|state| state.status())
            .unwrap_or(RuntimeSyncServiceStatus {
                phase: RuntimeSyncServicePhase::Error,
                unavailable_reason: Some("sync-service-state-unavailable"),
                sync_work_active: false,
                pending_reconnect: false,
                completed_cycles: 0,
                coalesced_reconnects: 0,
                unsent_work: crate::RuntimeUnsentWorkCounts::default(),
                waits: Vec::new(),
            })
    }

    pub(super) fn authority_catchup_scopes(&self) -> Vec<(facets_sync::ScopeId, u64)> {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let mut scopes = BTreeMap::<facets_sync::ScopeId, u64>::new();
        for (key, since_unix_ms) in &state.authority_catchup_lanes {
            let since = scopes
                .entry(key.scope_id().clone())
                .or_insert(*since_unix_ms);
            *since = (*since).min(*since_unix_ms);
        }
        scopes.into_iter().collect()
    }

    pub(super) fn forget_authority_catchup_for_scope(&self, scope_id: &facets_sync::ScopeId) {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .authority_catchup_lanes
            .retain(|key, _| key.scope_id() != scope_id);
    }

    pub(super) fn record_unsent_work(&self, unsent_work: crate::RuntimeUnsentWorkCounts) {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .unsent_work = unsent_work;
    }

    pub(super) fn stop(&self, reason: &'static str) -> RuntimeSyncServiceStatus {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.generation = state.generation.saturating_add(1);
        state.incarnation = state.incarnation.saturating_add(1);
        state.stopped = true;
        state.pending_reconnect = false;
        state.active_cycles.clear();
        state.phase = RuntimeSyncServicePhase::Stopped;
        state.unavailable_reason = Some(reason);
        state.status()
    }

    pub(super) fn resume_after_cancelled_exit(
        &self,
        live_session_connected: bool,
    ) -> RuntimeSyncServiceStatus {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.incarnation = state.incarnation.saturating_add(1);
        state.stopped = false;
        state.phase = if live_session_connected {
            RuntimeSyncServicePhase::Online
        } else {
            RuntimeSyncServicePhase::Connecting
        };
        state.unavailable_reason = None;
        state.pending_reconnect = true;
        state.status()
    }

    pub(super) fn generation_matches(&self, generation: u64) -> bool {
        self.state
            .lock()
            .map(|state| {
                !state.stopped
                    && state
                        .active_cycles
                        .values()
                        .any(|cycle| cycle.generation == generation)
            })
            .unwrap_or(false)
    }

    pub(super) fn record_waiting_for_relay(
        &self,
        reason: &'static str,
    ) -> RuntimeSyncServiceStatus {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if state.stopped || !state.active_cycles.is_empty() {
            return state.status();
        }
        state.phase = RuntimeSyncServicePhase::WaitingForRelay;
        state.unavailable_reason = Some(reason);
        state.pending_reconnect = false;
        state.status()
    }

    pub(super) fn record_retrying(&self, reason: &'static str) -> RuntimeSyncServiceStatus {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if state.stopped
            || !state.active_cycles.is_empty()
            || matches!(
                state.phase,
                RuntimeSyncServicePhase::Disabled
                    | RuntimeSyncServicePhase::LocalOnly
                    | RuntimeSyncServicePhase::Paused
                    | RuntimeSyncServicePhase::Error
            )
        {
            return state.status();
        }
        state.phase = RuntimeSyncServicePhase::Backoff;
        state.unavailable_reason = Some(reason);
        state.pending_reconnect = true;
        state.status()
    }

    pub(super) fn settle_ready_pass(&self) -> RuntimeSyncServiceStatus {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if state.stopped
            || !state.active_cycles.is_empty()
            || matches!(
                state.phase,
                RuntimeSyncServicePhase::Disabled
                    | RuntimeSyncServicePhase::LocalOnly
                    | RuntimeSyncServicePhase::Paused
                    | RuntimeSyncServicePhase::Error
            )
        {
            return state.status();
        }
        state.phase = RuntimeSyncServicePhase::Online;
        state.unavailable_reason = None;
        state.pending_reconnect = false;
        state.status()
    }

    pub(super) fn is_stopped(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .stopped
    }

    pub(super) fn begin_after_gate(&self, key: RuntimeSyncCycleKey) -> ProductSyncCycleStart {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        if state.stopped {
            return ProductSyncCycleStart::DeferredByGate;
        }
        if let Some(active) = state.active_cycles.get_mut(&key) {
            active.pending_reconnect = true;
            state.coalesced_reconnects = state.coalesced_reconnects.saturating_add(1);
            return ProductSyncCycleStart::CoalescedReconnect;
        }

        state.generation = state.generation.saturating_add(1);
        let generation = state.generation;
        state.pending_reconnect = false;
        state.active_cycles.insert(
            key,
            ProductSyncActiveCycle {
                generation,
                pending_reconnect: false,
            },
        );
        if state.phase != RuntimeSyncServicePhase::Online {
            state.phase = RuntimeSyncServicePhase::Connecting;
        }
        state.unavailable_reason = None;
        ProductSyncCycleStart::Started { generation }
    }

    pub(super) fn finish(&self, generation: u64, outcome: ProductSyncCycleOutcome<'_>) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let Some(key) = state
            .active_cycles
            .iter()
            .find_map(|(key, cycle)| (cycle.generation == generation).then(|| key.clone()))
        else {
            return;
        };
        state.active_cycles.remove(&key);
        state.completed_cycles = state.completed_cycles.saturating_add(1);
        state.pending_reconnect = false;
        match outcome {
            ProductSyncCycleOutcome::Completed => {
                state.authority_catchup_lanes.remove(&key);
                state.record_app_wide_online();
            }
            ProductSyncCycleOutcome::AwaitingAuthorityCatchup { since_unix_ms } => {
                state
                    .authority_catchup_lanes
                    .entry(key)
                    .or_insert(since_unix_ms);
                state.record_app_wide_online();
            }
            ProductSyncCycleOutcome::Failed(failure) => state.record_cycle_failure(failure),
        }
    }

    pub(super) fn discard_stale_cloud_result(&self, generation: u64) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let Some(key) = state
            .active_cycles
            .iter()
            .find_map(|(key, cycle)| (cycle.generation == generation).then(|| key.clone()))
        else {
            return;
        };
        state.active_cycles.remove(&key);
        state.pending_reconnect = true;
    }

    pub(super) fn abort_after_unwind(&self, generation: u64) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let Some(key) = state
            .active_cycles
            .iter()
            .find_map(|(key, cycle)| (cycle.generation == generation).then(|| key.clone()))
        else {
            return;
        };
        state.active_cycles.remove(&key);
        state.generation = state.generation.saturating_add(1);
        state.pending_reconnect = false;
    }

    pub(super) fn set_waiting_for_scope(
        &self,
        key: &RuntimeSyncCycleKey,
        error: &RuntimeSyncStartError,
        handoff: &SyncProgressExecutorHandoff,
    ) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        if state.stopped {
            return;
        }
        if state.active_cycles.remove(key).is_some() {
            state.generation = state.generation.saturating_add(1);
            state.pending_reconnect = state.pending_reconnect
                || state
                    .active_cycles
                    .values()
                    .any(|cycle| cycle.pending_reconnect);
        }
        if state.record_start_phase(error, handoff) && state.active_cycles.is_empty() {
            state.pending_reconnect = false;
        }
    }

    pub(super) fn record_existing_device_unlock(
        &self,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            crate::RuntimeDiagnosticErrorClass::SYNC_SERVICE_STATE_UNAVAILABLE
        })?;
        if !state.stopped {
            state.phase = RuntimeSyncServicePhase::Online;
            state.unavailable_reason = None;
            state.pending_reconnect = true;
        }
        Ok(())
    }
}

fn phase_from_start_error(error: &RuntimeSyncStartError) -> Option<RuntimeSyncServicePhase> {
    let phase = match error {
        RuntimeSyncStartError::LocalStoreNotOpen { .. } => {
            RuntimeSyncServicePhase::WaitingForUnlock
        }
        RuntimeSyncStartError::InvalidSyncLocator => RuntimeSyncServicePhase::Error,
        RuntimeSyncStartError::AccountBindingRequired => RuntimeSyncServicePhase::WaitingForAccount,
        RuntimeSyncStartError::AccountVerificationRequired
        | RuntimeSyncStartError::AccountVerificationUnavailable
        | RuntimeSyncStartError::AccountFrozen
        | RuntimeSyncStartError::AccountSessionInvalid
        | RuntimeSyncStartError::AccountSessionExpired => {
            RuntimeSyncServicePhase::WaitingForVerification
        }
        RuntimeSyncStartError::SpaceGrantRequired
        | RuntimeSyncStartError::SpaceGrantMismatch
        | RuntimeSyncStartError::SpaceCapabilityRequired
        | RuntimeSyncStartError::SpaceCapabilityMismatch => {
            RuntimeSyncServicePhase::WaitingForGrant
        }
        RuntimeSyncStartError::RuntimeMaterialRequired
        | RuntimeSyncStartError::RuntimeMaterialMismatch
        | RuntimeSyncStartError::SyncKeyingStateMismatch
        | RuntimeSyncStartError::SyncAuthorityRequired
        | RuntimeSyncStartError::AcceptedEpochMismatch { .. } => {
            RuntimeSyncServicePhase::WaitingForRuntimeMaterial
        }
        RuntimeSyncStartError::RuntimePaused => RuntimeSyncServicePhase::Paused,
        RuntimeSyncStartError::ScopeSyncBusy => {
            return None;
        }
        RuntimeSyncStartError::UnknownSyncGate { .. } => RuntimeSyncServicePhase::Error,
    };
    Some(phase)
}
