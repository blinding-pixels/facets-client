use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;
use std::time::Duration;

use crate::runtime_foundation::runtime_wait_clock::{RuntimeWait, RuntimeWaits};

const OS_HANDOFF_SETTLE_WAIT: Duration = Duration::from_millis(200);

pub(crate) type PendingNotificationWithdrawal = Arc<dyn Fn() + Send + Sync>;

#[derive(Clone, Copy)]
enum TeardownGateEntry {
    OsHandoff,
    StoreAccess,
    Presentation,
}

#[derive(Default)]
struct TeardownGateState {
    closing: usize,
    close_generation: u64,
    os_handoffs_in_flight: usize,
    store_accesses_in_flight: usize,
    store_accesses_by_thread: HashMap<ThreadId, usize>,
    store_accesses_held_by_settling_threads: usize,
    presentations_in_flight: usize,
    withdraw_pending: Option<PendingNotificationWithdrawal>,
}

impl TeardownGateState {
    fn enter_store_access_on_this_thread(&mut self) {
        self.store_accesses_in_flight += 1;
        *self
            .store_accesses_by_thread
            .entry(std::thread::current().id())
            .or_default() += 1;
    }

    fn leave_store_access_on_this_thread(&mut self) {
        self.store_accesses_in_flight = self.store_accesses_in_flight.saturating_sub(1);
        let thread = std::thread::current().id();
        if let Some(held) = self.store_accesses_by_thread.get_mut(&thread) {
            *held = held.saturating_sub(1);
            if *held == 0 {
                self.store_accesses_by_thread.remove(&thread);
            }
        }
    }

    fn store_accesses_held_by_this_thread(&self) -> usize {
        self.store_accesses_by_thread
            .get(&std::thread::current().id())
            .copied()
            .unwrap_or_default()
    }
}

#[derive(Default)]
pub struct TeardownGate {
    state: Mutex<TeardownGateState>,
    settled: Condvar,
    waits: RuntimeWaits,
}

#[derive(Clone)]
pub struct RuntimeStoreAccessGate {
    gate: Arc<TeardownGate>,
}

impl RuntimeStoreAccessGate {
    pub fn store_access_generation(&self) -> u64 {
        self.gate.store_access_generation()
    }

    pub fn store_access_generation_is_open(&self, generation: u64) -> bool {
        self.gate.store_access_generation_is_open(generation)
    }

    pub fn enter_store_access_in_generation(&self, generation: u64) -> Option<StoreAccessTicket> {
        self.gate.enter_store_access_in_generation(generation)
    }
}

pub struct TeardownGateTicket {
    gate: Arc<TeardownGate>,
    kind: TeardownGateEntry,
    entered_generation: u64,
}

pub struct StoreAccessTicket {
    _ticket: TeardownGateTicket,
    _not_send: PhantomData<MutexGuard<'static, ()>>,
}

pub struct TeardownGateClosed<'a> {
    gate: &'a TeardownGate,
}

impl TeardownGate {
    pub fn new(waits: RuntimeWaits) -> Self {
        Self {
            state: Mutex::default(),
            settled: Condvar::new(),
            waits,
        }
    }

    pub fn store_access_gate(self: &Arc<Self>) -> RuntimeStoreAccessGate {
        RuntimeStoreAccessGate {
            gate: Arc::clone(self),
        }
    }

    pub fn enter_store_access(self: &Arc<Self>) -> Option<StoreAccessTicket> {
        let generation = self.store_access_generation();
        self.enter_store_access_in_generation(generation)
    }

    pub fn store_access_generation(&self) -> u64 {
        self.state().close_generation
    }

    pub fn store_access_generation_is_open(&self, generation: u64) -> bool {
        let state = self.state();
        state.closing == 0 && state.close_generation == generation
    }

    pub fn enter_store_access_in_generation(
        self: &Arc<Self>,
        generation: u64,
    ) -> Option<StoreAccessTicket> {
        let mut state = self.state();
        if state.closing > 0 || state.close_generation != generation {
            return None;
        }
        state.enter_store_access_on_this_thread();
        Some(StoreAccessTicket::new(TeardownGateTicket {
            gate: Arc::clone(self),
            kind: TeardownGateEntry::StoreAccess,
            entered_generation: generation,
        }))
    }

    pub fn enter_os_handoff(self: &Arc<Self>) -> Option<TeardownGateTicket> {
        let mut state = self.state();
        if state.closing > 0 {
            return None;
        }
        state.os_handoffs_in_flight += 1;
        Some(TeardownGateTicket {
            gate: Arc::clone(self),
            kind: TeardownGateEntry::OsHandoff,
            entered_generation: state.close_generation,
        })
    }

    pub fn close(&self) -> TeardownGateClosed<'_> {
        let mut state = self.state();
        state.closing += 1;
        state.close_generation = state.close_generation.wrapping_add(1);
        TeardownGateClosed { gate: self }
    }

    pub fn enter_presentation(self: &Arc<Self>) -> TeardownGateTicket {
        let mut state = self.state();
        state.presentations_in_flight += 1;
        TeardownGateTicket {
            gate: Arc::clone(self),
            kind: TeardownGateEntry::Presentation,
            entered_generation: state.close_generation,
        }
    }

    pub fn settle_presentation_lock(&self) {
        let state = self.state();
        let (state, _) = self.waits.wait_while(
            RuntimeWait::PresentationLockSettle,
            &self.settled,
            state,
            None,
            |state| state.presentations_in_flight > 0,
        );
        let (state, _) = self.settle_os_handoffs(state);
        let withdraw = state.withdraw_pending.clone();
        drop(state);
        withdraw_detached(withdraw);
    }

    pub fn install_withdrawal(&self, withdraw: PendingNotificationWithdrawal) {
        self.state().withdraw_pending = Some(withdraw);
    }

    fn settle_os_handoffs<'a>(
        &self,
        state: MutexGuard<'a, TeardownGateState>,
    ) -> (MutexGuard<'a, TeardownGateState>, bool) {
        let deadline = self.waits.deadline(OS_HANDOFF_SETTLE_WAIT);
        self.waits.wait_while(
            RuntimeWait::TeardownOsHandoffSettle,
            &self.settled,
            state,
            deadline,
            |state| state.os_handoffs_in_flight > 0,
        )
    }

    fn state(&self) -> MutexGuard<'_, TeardownGateState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl StoreAccessTicket {
    fn new(ticket: TeardownGateTicket) -> Self {
        Self {
            _ticket: ticket,
            _not_send: PhantomData,
        }
    }
}

impl TeardownGateTicket {
    pub(crate) fn still_open(&self) -> bool {
        let state = self.gate.state();
        state.closing == 0 && state.close_generation == self.entered_generation
    }
}

impl TeardownGateClosed<'_> {
    pub fn settle(&self) {
        let mut state = self.gate.state();
        let held_here = state.store_accesses_held_by_this_thread();
        state.store_accesses_held_by_settling_threads += held_here;
        self.gate.settled.notify_all();
        let (mut state, _) = self.gate.waits.wait_while(
            RuntimeWait::TeardownStoreAccessSettle,
            &self.gate.settled,
            state,
            None,
            |state| {
                state.store_accesses_in_flight > state.store_accesses_held_by_settling_threads
                    || state.presentations_in_flight > 0
            },
        );
        state.store_accesses_held_by_settling_threads -= held_here;
        let _settled = self.gate.settle_os_handoffs(state);
    }
}

impl Drop for TeardownGateClosed<'_> {
    fn drop(&mut self) {
        let mut state = self.gate.state();
        state.closing = state.closing.saturating_sub(1);
        let withdraw = state.withdraw_pending.clone();
        drop(state);
        withdraw_detached(withdraw);
    }
}

impl Drop for TeardownGateTicket {
    fn drop(&mut self) {
        let mut state = self.gate.state();
        match self.kind {
            TeardownGateEntry::StoreAccess => state.leave_store_access_on_this_thread(),
            TeardownGateEntry::OsHandoff => {
                state.os_handoffs_in_flight = state.os_handoffs_in_flight.saturating_sub(1);
            }
            TeardownGateEntry::Presentation => {
                state.presentations_in_flight = state.presentations_in_flight.saturating_sub(1);
            }
        }
        let withdraw = (state.close_generation != self.entered_generation)
            .then(|| state.withdraw_pending.clone())
            .flatten();
        drop(state);
        self.gate.settled.notify_all();
        withdraw_detached(withdraw);
    }
}

fn withdraw_detached(withdraw: Option<PendingNotificationWithdrawal>) {
    if let Some(withdraw) = withdraw {
        let _ = std::thread::Builder::new()
            .name("facets-notification-withdrawal".to_string())
            .spawn(move || withdraw());
    }
}
