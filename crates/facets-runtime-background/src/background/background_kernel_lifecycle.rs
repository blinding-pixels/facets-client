use std::sync::Mutex;

use super::attach::{attach_window, detach_window, kernel_mode};
use super::state::BackgroundKernelState;
use super::store::BackgroundStoreHandle;
use super::types::{
    BackgroundContinuityState, BackgroundKernelStatus, BackgroundNotificationShowRequest,
    BackgroundPlatformAction,
};

pub struct BackgroundKernel {
    state: Mutex<BackgroundKernelState>,
    pub(super) store: BackgroundStoreHandle,
}

impl BackgroundKernel {
    pub fn new(store: BackgroundStoreHandle) -> Self {
        Self {
            state: Mutex::new(BackgroundKernelState::default()),
            store,
        }
    }

    pub(super) fn restart_reconciled(&self) -> Result<bool, ()> {
        self.state
            .lock()
            .map(|state| state.restart_reconciled)
            .map_err(|error| {
                drop(error);
                self.store.diagnostics().record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_STATE_READ_POISONED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_STATE_READ_POISONED,
                    false,
                );
            })
    }

    pub(super) fn note_restart_reconciled(&self) -> Result<(), ()> {
        self.state
            .lock()
            .map(|mut state| state.restart_reconciled = true)
            .map_err(|error| {
                drop(error);
                self.store.diagnostics().record_runtime_local_failure(
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_STATE_WRITE_POISONED
                        .as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::NOTIFICATION_RESTART_STATE_WRITE_POISONED,
                    false,
                );
            })
    }

    pub(super) fn status(
        &self,
        runtime_authority_live: bool,
        sync_ready: bool,
    ) -> BackgroundKernelStatus {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let sync_state = match (sync_ready, runtime_authority_live) {
            (false, _) => BackgroundContinuityState::Inactive,
            (true, true) => BackgroundContinuityState::Ready,
            (true, false) => BackgroundContinuityState::Denied,
        };
        let keepalive_active = runtime_authority_live
            && (matches!(sync_state, BackgroundContinuityState::Ready)
                || state.reminder_scheduler_active
                || state.notification_router_active);
        BackgroundKernelStatus {
            mode: kernel_mode(
                &state.attached_windows,
                state.window_session_seen,
                keepalive_active,
            ),
            keepalive_active,
            attached_windows: state.attached_windows.iter().cloned().collect(),
            services: state.services_snapshot(sync_state, runtime_authority_live),
            notifications_blocked: state.notifications_blocked,
        }
    }

    pub(super) fn attach_window(&self, window_id: &str) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.window_session_seen = true;
        attach_window(&mut state.attached_windows, window_id);
    }

    pub(super) fn detach_window(&self, window_id: &str) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        detach_window(&mut state.attached_windows, window_id);
    }

    pub(super) fn set_notifications_blocked(&self, blocked: bool) -> bool {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let changed = state.notifications_blocked != blocked;
        state.notifications_blocked = blocked;
        changed
    }

    pub(super) fn take_pending_actions(&self) -> Vec<BackgroundPlatformAction> {
        self.state
            .lock()
            .map(|mut state| state.pending_actions.drain(..).collect())
            .unwrap_or_default()
    }

    pub(super) fn take_reconcile_reminders(&self) -> bool {
        self.state
            .lock()
            .map(|mut state| {
                let pending = state.pending_actions.len();
                state
                    .pending_actions
                    .retain(|action| *action != BackgroundPlatformAction::ReconcileReminders);
                state.pending_actions.len() != pending
            })
            .unwrap_or(false)
    }

    pub(super) fn take_pending_actions_while_locked(&self) -> Vec<BackgroundPlatformAction> {
        self.take_pending_cancellations(true)
    }

    pub(super) fn take_pending_actions_without_store(&self) -> Vec<BackgroundPlatformAction> {
        self.take_pending_cancellations(false)
    }

    fn take_pending_cancellations(&self, preserve_deferred: bool) -> Vec<BackgroundPlatformAction> {
        self.state
            .lock()
            .map(|mut state| {
                let mut cancellations = Vec::new();
                let mut deferred = std::collections::VecDeque::new();
                for action in state.pending_actions.drain(..) {
                    if matches!(
                        action,
                        BackgroundPlatformAction::CancelReminder(_)
                            | BackgroundPlatformAction::WithdrawAllReminders
                    ) {
                        cancellations.push(action);
                    } else if preserve_deferred {
                        deferred.push_back(action);
                    }
                }
                state.pending_actions = deferred;
                cancellations
            })
            .unwrap_or_default()
    }

    pub(super) fn note_scheduler_flags(
        &self,
        reminder_scheduler_active: bool,
        notification_router_active: bool,
    ) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.reminder_scheduler_active = reminder_scheduler_active;
        state.notification_router_active = notification_router_active;
    }

    pub(super) fn note_home_read_model_dirty(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.home_read_model_dirty = true;
    }

    pub(super) fn take_home_read_model_dirty(&self) -> bool {
        self.state
            .lock()
            .map(|mut state| {
                let dirty = state.home_read_model_dirty;
                state.home_read_model_dirty = false;
                dirty
            })
            .unwrap_or(false)
    }

    pub(super) fn note_space_local_work_retracted(&self, space_id: facets_sync::SpaceId) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.retracted_space_ids.insert(space_id);
    }

    pub(super) fn take_retracted_space_ids(&self) -> Vec<facets_sync::SpaceId> {
        self.state
            .lock()
            .map(|mut state| {
                std::mem::take(&mut state.retracted_space_ids)
                    .into_iter()
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(super) fn enqueue_action(&self, action: BackgroundPlatformAction) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if action == BackgroundPlatformAction::ReconcileReminders
            && state.pending_actions.contains(&action)
        {
            return;
        }
        if action == BackgroundPlatformAction::WithdrawAllReminders {
            state.pending_actions.retain(|pending| {
                !matches!(
                    pending,
                    BackgroundPlatformAction::ScheduleReminder(_)
                        | BackgroundPlatformAction::ShowNotification(_)
                )
            });
        }
        if let BackgroundPlatformAction::CancelReminder(cancel) = &action {
            state.pending_actions.retain(|pending| {
                !matches!(
                    pending,
                    BackgroundPlatformAction::ShowNotification(show)
                        if show.notification_id == cancel.notification_id
                )
            });
        }
        state.pending_actions.push_back(action);
    }

    pub(super) fn enqueue_show_notification_action(
        &self,
        request: BackgroundNotificationShowRequest,
    ) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.pending_actions.iter().any(|action| {
            matches!(
                action,
                BackgroundPlatformAction::ShowNotification(existing)
                    if existing.notification_id == request.notification_id
            )
        }) {
            return;
        }
        state
            .pending_actions
            .push_back(BackgroundPlatformAction::ShowNotification(request));
    }

    pub fn reset_for_process_exit(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        *state = BackgroundKernelState::default();
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn poison_state_for_test(&self) {
        let _guard = self
            .state
            .lock()
            .expect("background state should be available before poison");
        panic!("poison background kernel for recovery coverage");
    }
}

#[cfg(feature = "test-support")]
impl BackgroundKernel {
    pub fn store_allocation_identity_for_test(&self) -> usize {
        self.store.allocation_identity()
    }
}

impl BackgroundKernel {
    #[cfg(feature = "test-support")]
    pub fn enqueue_action_for_test(&self, action: BackgroundPlatformAction) {
        self.enqueue_action(action)
    }
    #[cfg(feature = "test-support")]
    pub fn take_pending_actions_while_locked_for_test(&self) -> Vec<BackgroundPlatformAction> {
        self.take_pending_actions_while_locked()
    }
    #[cfg(feature = "test-support")]
    pub fn take_pending_actions_for_test(&self) -> Vec<BackgroundPlatformAction> {
        self.take_pending_actions()
    }
    #[cfg(feature = "test-support")]
    pub fn enqueue_show_notification_action_for_test(
        &self,
        request: BackgroundNotificationShowRequest,
    ) {
        self.enqueue_show_notification_action(request)
    }
}
