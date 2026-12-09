use std::collections::BTreeMap;
use std::time::Duration;

use facets_runtime::{BackgroundPlatformAction, BackgroundReminderScheduleRequest, FacetsRuntime};
use tauri::{AppHandle, Manager, Runtime};
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::Instant;

use super::{
    authorization_recorder, deliver_notification, deliver_reminder, due_after,
    BackgroundNotificationBridge, NotificationDeliveryOutcome,
};

#[async_trait::async_trait]
pub(super) trait NotificationClock: Send + Sync {
    fn wall_time(&self) -> std::time::SystemTime;
    fn now(&self) -> Instant;
    async fn wait_until(&self, deadline: Option<Instant>);
}

pub(super) struct SystemNotificationClock;

#[async_trait::async_trait]
impl NotificationClock for SystemNotificationClock {
    fn wall_time(&self) -> std::time::SystemTime {
        facets_clock_entropy::wall_now()
    }
    fn now(&self) -> Instant {
        Instant::now()
    }
    async fn wait_until(&self, deadline: Option<Instant>) {
        match deadline {
            Some(deadline) => tokio::time::sleep_until(deadline).await,
            None => std::future::pending().await,
        }
    }
}

struct NativeReminderTimer {
    request: BackgroundReminderScheduleRequest,
    deadline: Instant,
}

#[derive(Default)]
struct NotificationWorker {
    timers: BTreeMap<String, NativeReminderTimer>,
    notifications: BTreeMap<String, facets_runtime::BackgroundNotificationShowRequest>,
    reconcile_at: Option<Instant>,
    attempt: u32,
}

impl NotificationWorker {
    fn retry(&mut self, clock: &dyn NotificationClock) {
        self.attempt = self.attempt.saturating_add(1);
        self.reconcile_at = Some(clock.now() + Duration::from_secs(1_u64 << self.attempt.min(5)));
    }

    fn apply_notification_action<R: Runtime>(
        &mut self,
        _app: &AppHandle<R>,
        bridge: &dyn BackgroundNotificationBridge,
        action: BackgroundPlatformAction,
        clock: &dyn NotificationClock,
    ) {
        match action {
            BackgroundPlatformAction::ReconcileReminders => {
                self.reconcile_at = Some(clock.now());
                self.attempt = 0;
            }
            BackgroundPlatformAction::ScheduleReminder(request) => {
                self.timers
                    .entry(request.notification_id.clone())
                    .or_insert_with(|| NativeReminderTimer {
                        deadline: clock.now() + due_after(&request.remind_at, clock.wall_time()),
                        request,
                    });
            }
            BackgroundPlatformAction::CancelReminder(request) => {
                self.timers.remove(&request.notification_id);
                self.notifications.remove(&request.notification_id);
                let _ = bridge.clear_reminder(&request.notification_id);
            }
            BackgroundPlatformAction::WithdrawAllReminders => {
                let ids = std::mem::take(&mut self.timers)
                    .into_keys()
                    .chain(std::mem::take(&mut self.notifications).into_keys());
                for id in ids {
                    let _ = bridge.clear_reminder(&id);
                }
            }
            BackgroundPlatformAction::ShowNotification(request) => {
                self.timers.remove(&request.notification_id);
                self.notifications
                    .insert(request.notification_id.clone(), request);
                self.reconcile_at = Some(clock.now());
                self.attempt = 0;
            }
        }
    }

    fn dispatch_committed<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        bridge: &dyn BackgroundNotificationBridge,
        clock: &dyn NotificationClock,
    ) {
        for action in app
            .state::<FacetsRuntime>()
            .background()
            .background_take_pending_actions()
        {
            self.apply_notification_action(app, bridge, action, clock);
        }
    }

    fn run_ready<R: Runtime>(
        &mut self,
        app: &AppHandle<R>,
        bridge: &dyn BackgroundNotificationBridge,
        clock: &dyn NotificationClock,
    ) {
        let runtime = app.state::<FacetsRuntime>();
        if self
            .reconcile_at
            .is_some_and(|deadline| deadline <= clock.now())
        {
            self.reconcile_at = None;
            let now = clock.now();
            let wall_time = clock.wall_time();
            for timer in self.timers.values_mut() {
                timer.deadline = now + due_after(&timer.request.remind_at, wall_time);
            }
            let native_ids = self.timers.keys().cloned().collect();
            let result = runtime
                .background()
                .reconcile_background_reminder_timers(Some(&native_ids));
            self.dispatch_committed(app, bridge, clock);
            let pending = std::mem::take(&mut self.notifications);
            let mut retry_notifications = false;
            for (id, request) in pending {
                if deliver_notification(&runtime, bridge, authorization_recorder(app), &request)
                    == NotificationDeliveryOutcome::Retryable
                {
                    self.notifications.insert(id, request);
                    retry_notifications = true;
                }
            }
            if retry_notifications {
                self.retry(clock);
            }
            if let Err(error) = result {
                self.retry(clock);
                runtime
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_REMINDER_RECONCILE_RETRY
                        .as_str(),
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_REMINDER_RECONCILE_RETRY,
                    true,
                );
                runtime
                    .runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_REMINDER_RECONCILE_RETRY
                        .as_str(),
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    error.diagnostic_class(),
                    true,
                );
            }
        }
        let due = self
            .timers
            .iter()
            .filter(|(_, timer)| timer.deadline <= clock.now())
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for id in due {
            let Some(timer) = self.timers.remove(&id) else {
                continue;
            };
            if deliver_reminder(
                &runtime,
                bridge,
                authorization_recorder(app),
                &timer.request,
            ) == NotificationDeliveryOutcome::Retryable
            {
                self.retry(clock);
            }
            self.dispatch_committed(app, bridge, clock);
        }
        let _ = crate::shell::emit_background_status(app, &runtime);
        if self.reconcile_at.is_none() {
            self.attempt = 0;
        }
    }

    fn deadline(&self) -> Option<Instant> {
        self.timers
            .values()
            .map(|timer| timer.deadline)
            .chain(self.reconcile_at)
            .min()
    }
}

pub(super) async fn run_notification_worker<R: Runtime>(
    app: &AppHandle<R>,
    bridge: &dyn BackgroundNotificationBridge,
    mut receiver: UnboundedReceiver<()>,
    clock: &dyn NotificationClock,
) {
    let mut worker = NotificationWorker::default();
    loop {
        while receiver.try_recv().is_ok() {}
        worker.dispatch_committed(app, bridge, clock);
        worker.run_ready(app, bridge, clock);
        let action = tokio::select! {
            biased;
            action = receiver.recv() => action,
            _ = clock.wait_until(worker.deadline()) => continue,
        };
        let Some(()) = action else {
            return;
        };
    }
}
