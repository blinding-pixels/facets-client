use std::{
    future::Future,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};

use tokio::sync::Notify;

use self::timing::{
    host_tick_timeout_for_scope_count, next_host_wake, HostWake, HOST_TICK_OVERHEAD_TIMEOUT,
};
use crate::{
    FacetsRuntime, RuntimeLiveSyncDrain, SyncDemand, SyncTickRequest, SCOPED_SYNC_TIMEOUT,
};

pub trait SyncServiceHostHooks: Clone + Send + Sync + 'static {
    fn runtime(&self) -> &FacetsRuntime;

    fn spawn_sync_service_run(&self, run: impl Future<Output = ()> + Send + 'static);

    fn spawn_sync_service(&self, service: impl Future<Output = ()> + Send + 'static);

    fn run_blocking<F, T>(
        &self,
        job: F,
    ) -> impl Future<Output = Result<T, crate::RuntimeDiagnosticErrorClass>> + Send
    where
        F: FnOnce() -> T + Send + 'static,
        T: Send + 'static;

    fn log_sync_service_failure(&self, cause: crate::RuntimeDiagnosticErrorClass);

    fn wait_until_unix_ms(&self, deadline_unix_ms: u64) -> impl Future<Output = ()> + Send;

    fn present_sync_round(
        &self,
        changes: SyncRoundChanges,
    ) -> impl Future<Output = Result<(), &'static str>> + Send;

    fn record_runtime_live_sync_error(
        &self,
        _stage: crate::RuntimeDiagnosticStage,
        _error: &crate::RuntimeLiveSyncError,
    ) {
    }

    fn record_runtime_operation_transition(
        &self,
        _event: crate::RuntimeOperationTransitionDiagnostic,
    ) {
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncRoundChangedArea {
    Spaces,
    Home,
    Workspace,
    AccountSettings,
    Profile,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncRoundChanges {
    changed: Vec<SyncRoundChangedArea>,
    retracted_space_ids: Vec<facets_sync::SpaceId>,
}

impl SyncRoundChanges {
    fn none() -> Self {
        Self::default()
    }

    fn invalidate(&mut self, area: SyncRoundChangedArea) {
        if !self.changed.contains(&area) {
            self.changed.push(area);
        }
    }

    fn extend(&mut self, areas: impl IntoIterator<Item = SyncRoundChangedArea>) {
        for area in areas {
            self.invalidate(area);
        }
    }

    pub fn changed_areas(&self) -> &[SyncRoundChangedArea] {
        &self.changed
    }

    pub fn retracted_space_ids(&self) -> &[facets_sync::SpaceId] {
        &self.retracted_space_ids
    }
}

const SCOPE_UNAVAILABLE_REASON: &str = "sync-scope-unavailable";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FinishedSyncRound {
    demand_generation: u64,
    pub failed: bool,
    pub changed: bool,
    settled: bool,
}

#[derive(Clone)]
pub struct SyncServiceHost {
    inner: Arc<SyncServiceHostInner>,
}

type SyncServiceRunSpawner =
    Arc<dyn Fn(&SyncServiceHost, Arc<SyncServiceRun>, Option<Arc<SyncServiceRun>>) + Send + Sync>;

struct SyncServiceHostInner {
    demand: SyncDemand,
    finished_rounds: tokio::sync::watch::Sender<FinishedSyncRound>,
    foreground_generation: tokio::sync::watch::Sender<u64>,
    spawn_run: std::sync::Mutex<Option<SyncServiceRunSpawner>>,
    current_run: std::sync::Mutex<Option<Arc<SyncServiceRun>>>,
    exit_cleanup_completed: AtomicBool,
    push_wakes: Arc<crate::bootstrap::push_wakes::PushWakeFlush>,
    drains_held_over_device_limit: AtomicBool,
    read_change_at: AtomicU64,
    read_change_armed: Notify,
}

struct SyncServiceRun {
    store_access: crate::LocalBridgeDispatchAuthority,
    stop: StopSignal,
    finished: std::sync::Mutex<bool>,
    finished_changed: std::sync::Condvar,
    finished_notify: Notify,
}

impl SyncServiceRun {
    fn live(&self) -> bool {
        !self.stop.requested() && self.store_access.generation_is_open()
    }

    fn finished(&self) -> bool {
        *self
            .finished
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    async fn wait_finished(&self) {
        loop {
            let notified = self.finished_notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.finished() {
                return;
            }
            notified.await;
        }
    }

    fn wait_finished_blocking(&self) {
        let finished = self
            .finished
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        drop(
            self.finished_changed
                .wait_while(finished, |finished| !*finished)
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
    }
}

struct SyncServiceRunCompletion(Arc<SyncServiceRun>);

impl Drop for SyncServiceRunCompletion {
    fn drop(&mut self) {
        *self
            .0
            .finished
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        self.0.finished_changed.notify_all();
        self.0.finished_notify.notify_waiters();
    }
}

fn earliest_host_wake_unix_ms(wakes: impl IntoIterator<Item = Option<u64>>) -> Option<u64> {
    wakes.into_iter().flatten().min()
}

fn clock_recovery_request(now_unix_ms: Option<u64>) -> Option<SyncTickRequest> {
    now_unix_ms.map(|_| due_work_request())
}

fn due_work_request() -> SyncTickRequest {
    SyncTickRequest {
        coordinator_due: true,
        upload_retry_due: true,
        file_deletes_due: true,
        join_bundle_sends_due: true,
        ..SyncTickRequest::default()
    }
}

#[derive(Clone, Copy)]
enum HostTimer {
    RowDue,
    Reconnect,
    StoreRetry,
    ReadChange,
}

const HOST_TIMERS: [HostTimer; 4] = [
    HostTimer::RowDue,
    HostTimer::Reconnect,
    HostTimer::StoreRetry,
    HostTimer::ReadChange,
];

#[derive(Default)]
struct HostTimers {
    armed: [Option<u64>; 4],
    last_fired: [Option<u64>; 4],
    read_change_due: bool,
}

impl HostTimers {
    fn host_timer_at(&self, timer: HostTimer) -> Option<u64> {
        self.armed[timer as usize]
    }

    fn set_host_timer(&mut self, timer: HostTimer, at_unix_ms: Option<u64>) {
        let last_fired = self.last_fired[timer as usize];
        self.armed[timer as usize] =
            at_unix_ms.filter(|at_unix_ms| last_fired.is_none_or(|fired| *at_unix_ms > fired));
    }

    fn row_due_after_unix_ms(&self, after_unix_ms: Option<u64>) -> Option<u64> {
        [after_unix_ms, self.last_fired[HostTimer::RowDue as usize]]
            .into_iter()
            .flatten()
            .max()
    }

    fn set_host_timer_earliest(&mut self, timer: HostTimer, at_unix_ms: Option<u64>) {
        let earliest = earliest_host_wake_unix_ms([self.host_timer_at(timer), at_unix_ms]);
        self.set_host_timer(timer, earliest);
    }

    fn next_host_timer_unix_ms(&self) -> Option<u64> {
        earliest_host_wake_unix_ms(self.armed)
    }

    fn take_fired_host_timers(&mut self, deadline_unix_ms: u64) -> (SyncTickRequest, bool) {
        let mut request = SyncTickRequest::default();
        let mut sync_fired = false;
        for timer in HOST_TIMERS {
            let Some(at_unix_ms) = self
                .host_timer_at(timer)
                .filter(|at_unix_ms| *at_unix_ms <= deadline_unix_ms)
            else {
                continue;
            };
            self.armed[timer as usize] = None;
            self.last_fired[timer as usize] = Some(at_unix_ms);
            sync_fired |= !matches!(timer, HostTimer::ReadChange);
            match timer {
                HostTimer::RowDue => {
                    request.coordinator_due = true;
                    request.upload_retry_due = true;
                    request.file_deletes_due = true;
                    request.join_bundle_sends_due = true;
                }
                HostTimer::Reconnect | HostTimer::StoreRetry => request.coordinator_due = true,
                HostTimer::ReadChange => self.read_change_due = true,
            }
        }
        (request, sync_fired)
    }
}

#[derive(Default)]
struct StopSignal {
    stopped: AtomicBool,
    notify: Notify,
}

impl StopSignal {
    fn request(&self) {
        self.stopped.store(true, Ordering::Release);
        self.notify.notify_waiters();
    }

    fn requested(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    async fn wait(&self) {
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.stopped.load(Ordering::Acquire) {
                return;
            }
            notified.await;
        }
    }
}

impl Default for SyncServiceHost {
    fn default() -> Self {
        Self {
            inner: Arc::new(SyncServiceHostInner {
                demand: SyncDemand::default(),
                finished_rounds: tokio::sync::watch::Sender::new(FinishedSyncRound::default()),
                foreground_generation: tokio::sync::watch::Sender::new(0),
                spawn_run: std::sync::Mutex::new(None),
                current_run: std::sync::Mutex::new(None),
                exit_cleanup_completed: AtomicBool::new(false),
                push_wakes: Arc::default(),
                drains_held_over_device_limit: AtomicBool::new(false),
                read_change_at: AtomicU64::new(u64::MAX),
                read_change_armed: Notify::new(),
            }),
        }
    }
}

impl FacetsRuntime {
    pub fn sync_service_host(&self) -> &SyncServiceHost {
        &self.sync_service_host
    }

    pub fn attach_sync_service_hooks<H: SyncServiceHostHooks>(&self, hooks: H) {
        self.sync_service_host.attach(hooks);
        self.start_sync_service_while_data_open();
    }

    pub(crate) fn detach_sync_service_hooks(&self) {
        self.sync_service_host.detach();
    }

    pub(crate) fn start_sync_service_while_data_open(&self) {
        if !self.main_store_is_open() {
            return;
        }
        let gate = self.authority.gate();
        let store_access = crate::LocalBridgeDispatchAuthority::new(
            Arc::clone(&self.store),
            gate.store_access_gate(),
            gate.store_access_generation(),
        );
        if store_access.generation_is_open() {
            self.sync_service_host.start_run(store_access);
        }
    }

    pub(crate) fn stop_sync_service_before_data_close(&self) {
        if let Some(run) = self.sync_service_host.stop_run() {
            run.wait_finished_blocking();
        }
    }
}

impl SyncServiceHost {
    fn attach<H: SyncServiceHostHooks>(&self, hooks: H) {
        let spawner: SyncServiceRunSpawner = Arc::new(move |host, run, previous| {
            let run_hooks = hooks.clone();
            let host = host.clone();
            hooks.spawn_sync_service_run(async move {
                host.run(run_hooks, run, previous).await;
            });
        });
        let mut slot = self.spawner_slot();
        if slot.is_none() {
            *slot = Some(spawner);
        }
    }

    fn detach(&self) {
        self.spawner_slot().take();
    }

    fn spawner_slot(&self) -> std::sync::MutexGuard<'_, Option<SyncServiceRunSpawner>> {
        self.inner
            .spawn_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn current_run(&self) -> std::sync::MutexGuard<'_, Option<Arc<SyncServiceRun>>> {
        self.inner
            .current_run
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn start_run(&self, store_access: crate::LocalBridgeDispatchAuthority) {
        let Some(spawn_run) = self.spawner_slot().clone() else {
            return;
        };
        let mut current = self.current_run();
        if current.as_ref().is_some_and(|run| run.live()) {
            return;
        }
        let previous = current.take();
        if let Some(previous) = previous.as_ref() {
            previous.stop.request();
        }
        let run = Arc::new(SyncServiceRun {
            store_access,
            stop: StopSignal::default(),
            finished: std::sync::Mutex::new(false),
            finished_changed: std::sync::Condvar::new(),
            finished_notify: Notify::new(),
        });
        *current = Some(Arc::clone(&run));
        drop(current);
        self.request_sync();
        spawn_run(self, run, previous);
    }

    fn stop_run(&self) -> Option<Arc<SyncServiceRun>> {
        let run = self.current_run().clone();
        if let Some(run) = run.as_ref() {
            run.stop.request();
        }
        run
    }

    pub fn request_hourly_check(&self) {
        self.inner.demand.request_hourly_check();
    }

    pub fn request_sync(&self) {
        self.inner.demand.request();
    }

    pub fn note_foreground_returned(&self) {
        self.inner
            .foreground_generation
            .send_modify(|generation| *generation = generation.wrapping_add(1));
    }

    pub fn subscribe_foreground_generation(&self) -> tokio::sync::watch::Receiver<u64> {
        self.inner.foreground_generation.subscribe()
    }

    pub fn note_read_change_at(&self, at_unix_ms: u64) {
        if at_unix_ms
            < self
                .inner
                .read_change_at
                .fetch_min(at_unix_ms, Ordering::AcqRel)
        {
            self.inner.read_change_armed.notify_one();
        }
    }

    pub async fn sync_one_round_within(
        &self,
        within: std::time::Duration,
    ) -> Option<FinishedSyncRound> {
        let deadline = tokio::time::Instant::now() + within;
        let mut finished = self.inner.finished_rounds.subscribe();
        let mut after = self.inner.demand.request();
        let mut changed = false;
        loop {
            let round = match tokio::time::timeout_at(
                deadline,
                finished.wait_for(|round| round.demand_generation >= after),
            )
            .await
            {
                Ok(Ok(round)) => *round,
                Ok(Err(tokio::sync::watch::error::RecvError { .. }))
                | Err(tokio::time::error::Elapsed { .. }) => return None,
            };
            changed |= round.changed;
            if round.failed || round.settled {
                return Some(FinishedSyncRound { changed, ..round });
            }
            after = round.demand_generation + 1;
        }
    }

    fn note_round_finished(
        &self,
        demand_generation: u64,
        failed: bool,
        changed: bool,
        settled: bool,
    ) {
        self.inner.finished_rounds.send_replace(FinishedSyncRound {
            demand_generation,
            failed,
            changed,
            settled,
        });
    }

    pub(crate) fn owe_push_wake_alone(
        &self,
        wake: facets_sync::relay::transport::push_wake::PushWake,
    ) {
        self.inner.push_wakes.owe_alone(wake);
    }

    pub fn request_account_inbox(&self) {
        self.inner.demand.request_account_inbox();
    }

    pub fn request_sync_scope(&self, scope_id: &facets_sync::ScopeId, stream_id: &str) {
        self.inner.demand.request_scope(scope_id.clone(), stream_id);
    }

    pub(crate) fn store_work_signal(&self) -> facets_store::StoreWorkSignal {
        let host = Arc::downgrade(&self.inner);
        Arc::new(move |change| {
            let Some(host) = host.upgrade() else {
                return;
            };
            match change {
                facets_store::StoreWorkChange::Lane {
                    scope_id,
                    stream_id,
                } => {
                    host.demand.request_scope(scope_id, stream_id);
                }
                facets_store::StoreWorkChange::AllScopes => host.demand.request_due_work(),
                facets_store::StoreWorkChange::FileUploads => host.demand.request_file_uploads(),
                facets_store::StoreWorkChange::FileDeletes => host.demand.request_file_deletes(),
                facets_store::StoreWorkChange::JoinBundleSends => {
                    host.demand.request_join_bundle_sends()
                }
            }
        })
    }

    pub fn mark_exit_cleanup_completed(&self) {
        self.inner
            .exit_cleanup_completed
            .store(true, Ordering::Release);
    }

    pub fn exit_cleanup_completed(&self) -> bool {
        self.inner.exit_cleanup_completed.load(Ordering::Acquire)
    }

    async fn run<H: SyncServiceHostHooks>(
        self,
        hooks: H,
        run: Arc<SyncServiceRun>,
        previous: Option<Arc<SyncServiceRun>>,
    ) {
        let _completion = SyncServiceRunCompletion(Arc::clone(&run));
        if let Some(previous) = previous {
            previous.wait_finished().await;
        }
        run.store_access.scope(self.run_rounds(hooks, &run)).await;
    }

    async fn run_rounds<H: SyncServiceHostHooks>(&self, hooks: H, run: &Arc<SyncServiceRun>) {
        let activity_callback: crate::RelayActivityCallback = {
            let host = self.clone();
            Arc::new(move || host.inner.demand.request_relay_activity())
        };
        let product_sync_wake: crate::ProductSyncWake = {
            let host = self.clone();
            Arc::new(move |lane| match lane {
                Some((scope_id, stream_id)) => {
                    host.inner.demand.request_scope(scope_id, stream_id);
                }
                None => host.inner.demand.request_relay_activity(),
            })
        };
        let mut observed_demand = 0;
        let mut observed_cloud_session = hooks
            .runtime()
            .cloud_session()
            .cloud_session_change_generation();
        let mut timers = HostTimers::default();
        let mut reconnect_attempts = 0_u64;
        let mut store_io_failures_seen = facets_store::local_store_io_failure_count();
        let mut store_retry_attempts = 0_u64;

        loop {
            let observed_unix_ms = facets_clock_entropy::positive_unix_time_ms();
            let mut request = SyncTickRequest::default();
            {
                let runtime = hooks.runtime();
                let demand = self.inner.demand.wait_for_change(observed_demand);
                let cloud_session_view = runtime.cloud_session();
                let cloud_session =
                    cloud_session_view.wait_for_cloud_session_change(observed_cloud_session);
                let stopped = run.stop.wait();
                tokio::pin!(demand, cloud_session, stopped);

                let read_change_at = self.inner.read_change_at.swap(u64::MAX, Ordering::AcqRel);
                if read_change_at != u64::MAX {
                    timers.set_host_timer_earliest(HostTimer::ReadChange, Some(read_change_at));
                }
                let next_wake_unix_ms = timers.next_host_timer_unix_ms();
                match next_host_wake(
                    next_wake_unix_ms,
                    observed_unix_ms,
                    tokio::time::Instant::now(),
                ) {
                    HostWake::Deadline(next_wake_unix_ms) => tokio::select! {
                        biased;
                        _ = &mut stopped => break,
                        _ = &mut demand => {
                            (request, observed_demand) = self.inner.demand.take();
                        },
                        generation = &mut cloud_session => {
                            observed_cloud_session = generation;
                            hooks
                                .runtime()
                                .account()
                                .reopen_refused_account_recovery_relay_work();
                            request.full_sweep = true;
                        },
                        () = self.inner.read_change_armed.notified() => continue,
                        () = hooks.wait_until_unix_ms(next_wake_unix_ms) => {
                            let sync_fired;
                            (request, sync_fired) = timers.take_fired_host_timers(next_wake_unix_ms);
                            if std::mem::take(&mut timers.read_change_due) {
                                let read_change_hooks = hooks.clone();
                                let presented = run_bounded_task(
                                    async move {
                                        let mut changes = SyncRoundChanges::none();
                                        changes.invalidate(SyncRoundChangedArea::Spaces);
                                        present_sync_round_logged(&read_change_hooks, changes).await;
                                    },
                                    &run.stop,
                                    HOST_TICK_OVERHEAD_TIMEOUT,
                                )
                                .await;
                                presented.record_runtime_local_cause(
                                    &hooks.runtime().diagnostics,
                                    crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_READ_CHANGE_PRESENTATION,
                                );
                                if matches!(presented, BoundedTaskResult::Stopped) {
                                    break;
                                }
                                if !sync_fired {
                                    continue;
                                }
                            }
                        },
                    },
                    HostWake::ClockRecovery(retry_at) => tokio::select! {
                        biased;
                        _ = &mut stopped => break,
                        _ = &mut demand => {
                            (request, observed_demand) = self.inner.demand.take();
                        },
                        generation = &mut cloud_session => {
                            observed_cloud_session = generation;
                            hooks
                                .runtime()
                                .account()
                                .reopen_refused_account_recovery_relay_work();
                            request.full_sweep = true;
                        },
                        _ = tokio::time::sleep_until(retry_at) => {
                            match clock_recovery_request(facets_clock_entropy::positive_unix_time_ms()) {
                                Some(recovered) => request = recovered,
                                None => continue,
                            }
                        },
                    },
                }
            }

            let round_started_unix_ms = facets_clock_entropy::positive_unix_time_ms();
            let full_sweep_requested = request.full_sweep;
            if let Some(started) = round_started_unix_ms.filter(|_| full_sweep_requested) {
                hooks.runtime().request_every_lane_pull(started);
            }
            let join_bundle_sends_requested = request.join_bundle_sends_due;
            let drains_settled = request.drains_settled;
            if full_sweep_requested {
                hooks.runtime().spaces().request_epoch_publication_scan();
            }
            let run_file_deletes = request.file_deletes_due || request.full_sweep;
            let run_product_sync_work = request.runs_product_sync_work();
            let run_upload_drain = request.upload_retry_due || request.full_sweep;
            let run_account_recovery_relay_work = run_product_sync_work;
            let tick_timeout = host_tick_timeout_for_scope_count(
                hooks.runtime().locally_authorized_sync_route_count(),
            );
            if run_account_recovery_relay_work {
                let recovery_hooks = hooks.clone();
                let bounded_result = run_bounded_task(
                    async move {
                        let account = recovery_hooks.runtime().account();
                        account.upload_account_recovery_wrap_when_owed().await;
                        account.confirm_account_recovery_notice_when_owed().await;
                    },
                    &run.stop,
                    tick_timeout,
                )
                .await;
                bounded_result.record_runtime_local_cause(
                    &hooks.runtime().diagnostics,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_RECOVERY_ROUND,
                );
                match bounded_result {
                    BoundedTaskResult::Completed(())
                    | BoundedTaskResult::Panicked { .. }
                    | BoundedTaskResult::TimedOut => {}
                    BoundedTaskResult::Stopped => break,
                }
            }
            let mut pass_failed = false;
            let mut follow_up_due = false;
            let refresh = if run_product_sync_work {
                let outcome = match run_sync_tick_isolated(
                    hooks.clone(),
                    activity_callback.clone(),
                    product_sync_wake.clone(),
                    request,
                    &run.stop,
                    tick_timeout,
                )
                .await
                {
                    IsolatedTickResult::Completed(outcome) => outcome,
                    IsolatedTickResult::Stopped => break,
                    IsolatedTickResult::Failed { reason } => {
                        let runtime = hooks.runtime();
                        runtime.record_product_sync_retrying(reason);
                        timers.set_host_timer(
                            HostTimer::RowDue,
                            round_started_unix_ms.and_then(|started| {
                                runtime.next_due_work_unix_ms(
                                    started,
                                    timers.row_due_after_unix_ms(None),
                                )
                            }),
                        );
                        reconnect_attempts = reconnect_attempts.saturating_add(1);
                        timers.set_host_timer(
                            HostTimer::Reconnect,
                            facets_clock_entropy::positive_unix_time_ms().and_then(|now_unix_ms| {
                                facets_sync::delivery_next_retry_unix_ms(
                                    now_unix_ms,
                                    reconnect_attempts,
                                )
                            }),
                        );
                        self.note_round_finished(observed_demand, true, false, true);
                        continue;
                    }
                };
                pass_failed = outcome.pass_failed;
                if outcome.pass_failed {
                    reconnect_attempts = reconnect_attempts.saturating_add(1);
                    timers.set_host_timer(
                        HostTimer::Reconnect,
                        facets_clock_entropy::positive_unix_time_ms().and_then(|now_unix_ms| {
                            facets_sync::delivery_next_retry_unix_ms(
                                now_unix_ms,
                                reconnect_attempts,
                            )
                        }),
                    );
                } else if outcome.follow_up_due {
                    follow_up_due = true;
                    self.inner.demand.request_due_work();
                }
                outcome.refresh
            } else {
                SyncRoundChanges::none()
            };

            let over_device_limit =
                crate::runtime_capabilities::RuntimeRemoteAccountAuthority::account_over_device_limit(
                    hooks.runtime(),
                );
            let held_drains = &self.inner.drains_held_over_device_limit;
            let resumed_drains = if over_device_limit {
                held_drains.store(true, Ordering::Release);
                false
            } else {
                held_drains.swap(false, Ordering::AcqRel)
            };
            let run_upload_drain = !over_device_limit && (run_upload_drain || resumed_drains);
            let run_join_bundle_send_drain = !over_device_limit
                && (join_bundle_sends_requested || run_product_sync_work || resumed_drains)
                && facets_clock_entropy::positive_unix_time_ms().is_some_and(|now_unix_ms| {
                    hooks.runtime().spaces().join_bundle_sends_due(now_unix_ms)
                });
            if run_upload_drain || run_join_bundle_send_drain {
                let upload_hooks = hooks.clone();
                let upload_host = self.inner.clone();
                hooks.spawn_sync_service(
                    crate::LocalBridgeDispatchAuthority::capture_current_future(async move {
                        tokio::join!(
                            async {
                                if run_upload_drain {
                                    drain_file_uploads(&upload_hooks).await;
                                }
                            },
                            async {
                                if run_join_bundle_send_drain {
                                    drain_join_bundle_sends(&upload_hooks).await;
                                }
                            },
                        );
                        upload_host.demand.note_drains_settled();
                    }),
                );
            }
            if run_product_sync_work {
                let push_wakes = Arc::clone(&self.inner.push_wakes);
                if push_wakes.begin() {
                    let wake_hooks = hooks.clone();
                    hooks.spawn_sync_service(
                        crate::LocalBridgeDispatchAuthority::capture_current_future(async move {
                            push_wakes.run(&wake_hooks.runtime()).await;
                        }),
                    );
                }
            }
            let round_changed =
                !refresh.changed_areas().is_empty() || !refresh.retracted_space_ids().is_empty();
            let presentation_hooks = hooks.clone();
            let bounded_result = run_bounded_task(
                async move {
                    finish_sync_tick_presentation(&presentation_hooks, refresh, run_file_deletes)
                        .await
                },
                &run.stop,
                tick_timeout,
            )
            .await;
            bounded_result.record_runtime_local_cause(
                &hooks.runtime().diagnostics,
                crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_PRESENTATION_ROUND,
            );
            match bounded_result {
                BoundedTaskResult::Completed(()) => {}
                BoundedTaskResult::Stopped => break,
                BoundedTaskResult::Panicked { .. } | BoundedTaskResult::TimedOut => {
                    if run_product_sync_work {
                        hooks
                            .runtime()
                            .record_product_sync_retrying("sync-presentation-unavailable");
                    }
                }
            }
            let runtime = hooks.runtime();
            let round_ran_every_drain =
                run_product_sync_work && run_upload_drain && run_file_deletes;
            let row_due_unix_ms = round_started_unix_ms.and_then(|started| {
                runtime.next_due_work_unix_ms(
                    started,
                    timers.row_due_after_unix_ms(
                        (round_ran_every_drain || drains_settled || over_device_limit)
                            .then_some(started),
                    ),
                )
            });
            if drains_settled && !round_ran_every_drain {
                let unfired_due = round_started_unix_ms.and_then(|started| {
                    timers
                        .host_timer_at(HostTimer::RowDue)
                        .filter(|at_unix_ms| *at_unix_ms <= started)
                });
                timers.set_host_timer(
                    HostTimer::RowDue,
                    earliest_host_wake_unix_ms([unfired_due, row_due_unix_ms]),
                );
            } else {
                timers.set_host_timer(HostTimer::RowDue, row_due_unix_ms);
            }
            let store_io_failures = facets_store::local_store_io_failure_count();
            if store_io_failures != store_io_failures_seen {
                store_io_failures_seen = store_io_failures;
                store_retry_attempts = store_retry_attempts.saturating_add(1);
                timers.set_host_timer(
                    HostTimer::StoreRetry,
                    facets_clock_entropy::positive_unix_time_ms().and_then(|now_unix_ms| {
                        facets_sync::delivery_next_retry_unix_ms(now_unix_ms, store_retry_attempts)
                    }),
                );
            } else if run_product_sync_work {
                store_retry_attempts = 0;
            }
            if !pass_failed && runtime.configured_live_sync_session_connected() {
                reconnect_attempts = 0;
                timers.set_host_timer(HostTimer::Reconnect, None);
            } else if !pass_failed && run_product_sync_work {
                reconnect_attempts = reconnect_attempts.saturating_add(1);
                timers.set_host_timer(
                    HostTimer::Reconnect,
                    facets_clock_entropy::positive_unix_time_ms().and_then(|now_unix_ms| {
                        facets_sync::delivery_next_retry_unix_ms(now_unix_ms, reconnect_attempts)
                    }),
                );
            }
            let settling_hooks = hooks.clone();
            hooks.spawn_sync_service(crate::LocalBridgeDispatchAuthority::capture_current_future(
                async move {
                    settling_hooks.runtime().settle_push_registration().await;
                },
            ));
            let settled = !follow_up_due
                && !runtime.sync.space_reconciles_in_flight().any_running()
                && !runtime.sync.account_sync_work_in_flight().any_running();
            self.note_round_finished(observed_demand, pass_failed, round_changed, settled);
        }
    }
}

#[derive(Clone)]
struct SyncServiceProductSyncRuntime<H>(H);

impl<H: SyncServiceHostHooks> crate::ProductSyncRuntimeHandle for SyncServiceProductSyncRuntime<H> {
    fn product_sync_runtime(&self) -> &FacetsRuntime {
        self.0.runtime()
    }
}

enum IsolatedTickResult {
    Completed(SyncTickOutcome),
    Failed { reason: &'static str },
    Stopped,
}

async fn run_sync_tick_isolated<H: SyncServiceHostHooks>(
    hooks: H,
    activity_callback: crate::RelayActivityCallback,
    product_sync_wake: crate::ProductSyncWake,
    request: SyncTickRequest,
    stop: &StopSignal,
    timeout: Duration,
) -> IsolatedTickResult {
    let tick_hooks = hooks.clone();
    let bounded_result =
        run_bounded_task(
            async move {
                run_sync_tick(&tick_hooks, activity_callback, product_sync_wake, request).await
            },
            stop,
            timeout,
        )
        .await;
    bounded_result.record_runtime_local_cause(
        &hooks.runtime().diagnostics,
        crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_PRODUCT_ROUND,
    );
    match bounded_result {
        BoundedTaskResult::Completed(outcome) => IsolatedTickResult::Completed(outcome),
        BoundedTaskResult::Panicked { .. } => IsolatedTickResult::Failed {
            reason: "sync-host-task-failed",
        },
        BoundedTaskResult::TimedOut => IsolatedTickResult::Failed {
            reason: "sync-host-task-timeout",
        },
        BoundedTaskResult::Stopped => IsolatedTickResult::Stopped,
    }
}

enum BoundedTaskResult<T> {
    Completed(T),
    Panicked {
        cause: crate::RuntimeDiagnosticErrorClass,
    },
    TimedOut,
    Stopped,
}
impl<T> BoundedTaskResult<T> {
    fn record_runtime_local_cause(
        &self,
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
        context: crate::RuntimeDiagnosticErrorClass,
    ) {
        if let Self::Panicked { cause } = self {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::DESKTOP_TASK,
                context,
                *cause,
                false,
            );
        }
    }
}

async fn run_bounded_task<F, T>(
    future: F,
    stop: &StopSignal,
    timeout: Duration,
) -> BoundedTaskResult<T>
where
    F: Future<Output = T> + Send + 'static,
    T: Send + 'static,
{
    if stop.requested() {
        return BoundedTaskResult::Stopped;
    }
    let mut task = facets_sync::launch(
        crate::LocalBridgeDispatchAuthority::capture_current_future(future),
    );
    tokio::select! {
        biased;
        _ = stop.wait() => {
            task.abort();
            let _ = task.await;
            BoundedTaskResult::Stopped
        }
        result = &mut task => match result {
            Ok(value) => BoundedTaskResult::Completed(value),
            Err(error) => BoundedTaskResult::Panicked { cause: crate::RuntimeDiagnosticErrorClass::security_sync_host_join_diagnostic_class(&error) },
        },
        _ = facets_clock_entropy::sleep(timeout) => {
            task.abort();
            let _ = task.await;
            BoundedTaskResult::TimedOut
        }
    }
}

#[derive(Default)]
struct SyncTickOutcome {
    follow_up_due: bool,
    pass_failed: bool,
    refresh: SyncRoundChanges,
}

async fn run_sync_tick<H: SyncServiceHostHooks>(
    hooks: &H,
    activity_callback: crate::RelayActivityCallback,
    product_sync_wake: crate::ProductSyncWake,
    mut request: SyncTickRequest,
) -> SyncTickOutcome {
    let runtime = hooks.runtime();
    let Some(pass_started_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
        return clock_unavailable_tick_outcome(runtime);
    };
    if let Err(error) = runtime.log_stalled_membership_lifecycles(pass_started_unix_ms) {
        let recorder = runtime.runtime_diagnostics_recorder();
        recorder.record_runtime_local_failure(
            "sync-membership-lifecycle-observation",
            crate::RuntimeDiagnosticStage::DESKTOP_TASK,
            error.diagnostic_class(),
            false,
        );
        hooks.log_sync_service_failure(
            crate::RuntimeDiagnosticErrorClass::SYNC_MEMBERSHIP_LIFECYCLE_OBSERVATION_FAILED,
        );
    }

    let live_session_was_connected = runtime.configured_live_sync_session_connected();
    let live_result = if live_session_was_connected {
        runtime
            .drain_live_sync_push_messages_async(pass_started_unix_ms)
            .await
    } else {
        runtime
            .connect_configured_live_sync_session_with_activity_callback_async(
                Some(activity_callback.clone()),
                pass_started_unix_ms,
            )
            .await
            .map(|()| RuntimeLiveSyncDrain {
                inbox_activity: false,
                wake_hints: Vec::new(),
                newly_subscribed: Vec::new(),
            })
    };
    let live_result = apply_live_session_tick_result(
        live_session_was_connected,
        live_result,
        &mut request,
        &activity_callback,
    );
    match live_result {
        Ok(drain) => {
            request.inbox_activity |= drain.inbox_activity;
            request.scopes.extend(drain.wake_hints);
            request.scopes.extend(drain.newly_subscribed);
        }
        Err(error) => {
            if let crate::RuntimeLiveSyncError::Transport(refusal) = &error {
                if refusal.relay_error().is_some_and(|refusal| {
                    refusal.code == facets_sync::RelayErrorCode::TemporarilyUnavailable
                }) {
                    runtime.request_every_lane_pull(pass_started_unix_ms);
                }
            }
            hooks.record_runtime_live_sync_error(
                if live_session_was_connected {
                    crate::RuntimeDiagnosticStage::LIVE_WAKE_DRAIN
                } else {
                    crate::RuntimeDiagnosticStage::LIVE_SESSION_CONNECT
                },
                &error,
            );
            let _ = runtime.disconnect_live_sync_session();
        }
    }
    if request.full_sweep || request.inbox_activity {
        runtime
            .courier_service()
            .owe_account_checks(pass_started_unix_ms);
    }
    let sync_progress_scope_selection = request.configured_sync_progress_scope_selection();
    if matches!(
        sync_progress_scope_selection,
        crate::ConfiguredSyncProgressScopeSelection::AllAuthorizedScopes
    ) {
        runtime.request_lane_pulls(
            request
                .scopes
                .iter()
                .map(|hint| (&hint.scope_id, hint.stream_id.as_str())),
            pass_started_unix_ms,
        );
    }
    let configured_pass = facets_clock_entropy::timeout(
        SCOPED_SYNC_TIMEOUT,
        FacetsRuntime::reconcile_product_sync_against_configured_relay_async(
            SyncServiceProductSyncRuntime(hooks.clone()),
            sync_progress_scope_selection,
            pass_started_unix_ms,
            product_sync_wake,
        ),
    )
    .await;
    let mut refresh = SyncRoundChanges::none();
    if runtime.sync.take_remote_change_pending_presentation() {
        refresh.extend([SyncRoundChangedArea::Spaces, SyncRoundChangedArea::Home]);
    }
    let configured_pass = match configured_pass {
        Ok(result) => result,
        Err(facets_clock_entropy::Elapsed { .. }) => {
            runtime.record_product_sync_retrying("sync-pass-timeout");
            return SyncTickOutcome {
                follow_up_due: false,
                pass_failed: true,
                refresh,
            };
        }
    };

    let report = match configured_pass {
        Ok(report) => report,
        Err(error) => {
            error.record_local_cause(&runtime.diagnostics);
            runtime.record_product_sync_retrying(SCOPE_UNAVAILABLE_REASON);
            return SyncTickOutcome {
                follow_up_due: false,
                pass_failed: true,
                refresh,
            };
        }
    };
    if report.configured_transport_unavailable {
        runtime.record_product_sync_retrying(SCOPE_UNAVAILABLE_REASON);
    }
    if runtime.background().background_take_home_read_model_dirty() {
        refresh.invalidate(SyncRoundChangedArea::Home);
    }
    if runtime.sync.take_account_settings_pending_presentation() {
        refresh.invalidate(SyncRoundChangedArea::AccountSettings);
    }
    if runtime
        .sync
        .take_identity_publication_pending_presentation()
    {
        refresh.invalidate(SyncRoundChangedArea::Profile);
        refresh.invalidate(SyncRoundChangedArea::Spaces);
    }
    refresh.retracted_space_ids = runtime.background().background_take_retracted_space_ids();
    if !refresh.retracted_space_ids.is_empty() {
        refresh.invalidate(SyncRoundChangedArea::Spaces);
    }
    hooks.record_runtime_operation_transition(crate::RuntimeOperationTransitionDiagnostic {
        operation: "sync-tick",
        stage: crate::RuntimeDiagnosticStage::TICK_WAKE,
        status: "scheduled",
        scope_kind: "host",
        grant_epoch: None,
        accepted_epoch: None,
        base_epoch: None,
        target_epoch: None,
        relay_head_sequence: None,
        accepted_cursor_sequence: None,
        detail: None,
    });
    if request.hourly_check {
        record_hourly_check_findings(hooks, &report.found_work);
    }
    let follow_up_due = report.continue_now;
    SyncTickOutcome {
        follow_up_due,
        pass_failed: false,
        refresh,
    }
}

fn record_hourly_check_findings<H: SyncServiceHostHooks>(hooks: &H, found_work: &[&'static str]) {
    let findings: &[&'static str] = if found_work.is_empty() {
        &["found-nothing"]
    } else {
        found_work
    };
    for finding in findings {
        hooks
            .runtime()
            .runtime_diagnostics_recorder()
            .record_runtime_operation_transition(crate::RuntimeOperationTransitionDiagnostic {
                operation: "hourly-check",
                stage: crate::RuntimeDiagnosticStage::TICK_WAKE,
                status: finding,
                scope_kind: "host",
                grant_epoch: None,
                accepted_epoch: None,
                base_epoch: None,
                target_epoch: None,
                relay_head_sequence: None,
                accepted_cursor_sequence: None,
                detail: None,
            });
    }
}

fn clock_unavailable_tick_outcome(runtime: &FacetsRuntime) -> SyncTickOutcome {
    let reason = crate::SecurityFailureCode::SystemTimeUnavailable.as_str();
    runtime.record_product_sync_retrying(reason);
    SyncTickOutcome::default()
}

fn apply_live_session_tick_result<E>(
    live_session_was_connected: bool,
    result: Result<RuntimeLiveSyncDrain, E>,
    request: &mut SyncTickRequest,
    activity_callback: &crate::RelayActivityCallback,
) -> Result<RuntimeLiveSyncDrain, E> {
    let drain = result?;
    if !live_session_was_connected {
        request.full_sweep = true;
        activity_callback();
    }
    Ok(drain)
}

async fn drain_file_uploads<H: SyncServiceHostHooks>(hooks: &H) {
    let upload_hooks = hooks.clone();
    match hooks
        .run_blocking(crate::LocalBridgeDispatchAuthority::capture_current(
            move || {
                upload_hooks
                    .runtime()
                    .files()
                    .drain_pending_file_uploads_against_configured_relay()
            },
        ))
        .await
    {
        Ok(Ok(_)) => {}
        Ok(Err(error)) => {
            record_file_upload_drain_failure(hooks.runtime(), &error);
        }
        Err(error) => {
            hooks.runtime().diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::DESKTOP_TASK,
                crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_FILE_UPLOAD_WORKER,
                error,
                false,
            );
        }
    }
}

async fn drain_join_bundle_sends<H: SyncServiceHostHooks>(hooks: &H) {
    let send_hooks = hooks.clone();
    if let Err(error) = hooks
        .run_blocking(crate::LocalBridgeDispatchAuthority::capture_current(
            move || {
                send_hooks
                    .runtime()
                    .spaces()
                    .drain_join_bundle_sends_against_configured_relay()
            },
        ))
        .await
    {
        hooks.runtime().diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::DESKTOP_TASK,
            crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_JOIN_BUNDLE_WORKER,
            error,
            false,
        );
    }
}

async fn finish_sync_tick_presentation<H: SyncServiceHostHooks>(
    hooks: &H,
    mut refresh: SyncRoundChanges,
    run_file_deletes: bool,
) {
    if run_file_deletes {
        let cleanup_hooks = hooks.clone();
        match hooks
            .run_blocking(crate::LocalBridgeDispatchAuthority::capture_current(
                move || {
                    cleanup_hooks
                        .runtime()
                        .files()
                        .drain_pending_file_deletes_against_configured_relay_if_available()
                },
            ))
            .await
        {
            Ok(Ok(report)) => {
                if report.cleanup_status_changed {
                    refresh.invalidate(SyncRoundChangedArea::Spaces);
                }
                if !report.completed_file_ids.is_empty() {
                    refresh.invalidate(SyncRoundChangedArea::Workspace);
                }
                if report.account_deletion_changed {
                    refresh.invalidate(SyncRoundChangedArea::AccountSettings);
                }
            }
            Ok(Err(error)) => hooks
                .runtime()
                .record_file_cleanup_failure(error.diagnostic_class(), true),
            Err(error) => {
                hooks.runtime().diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::DESKTOP_TASK,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_SYNC_HOST_FILE_CLEANUP_WORKER,
                    error,
                    false,
                );
                hooks.runtime().record_file_cleanup_failure(
                    crate::RuntimeDiagnosticErrorClass::FILE_CLEANUP_WORKER_JOIN_FAILED,
                    true,
                )
            }
        }
    }
    let notice_hooks = hooks.clone();
    if hooks
        .run_blocking(crate::LocalBridgeDispatchAuthority::capture_current(
            move || {
                notice_hooks
                    .runtime()
                    .files()
                    .deliver_linked_file_deletion_notices()
            },
        ))
        .await
        .unwrap_or(false)
    {
        refresh.invalidate(SyncRoundChangedArea::Home);
    }
    let unsent_hooks = hooks.clone();
    if hooks
        .run_blocking(crate::LocalBridgeDispatchAuthority::capture_current(
            move || unsent_hooks.runtime().record_unsent_retryable_work(),
        ))
        .await
        .is_err()
    {
        hooks.log_sync_service_failure(
            crate::RuntimeDiagnosticErrorClass::SYNC_UNSENT_WORK_REDUCTION_TASK_FAILED,
        );
    }
    present_sync_round_logged(hooks, refresh).await;
}

async fn present_sync_round_logged<H: SyncServiceHostHooks>(hooks: &H, refresh: SyncRoundChanges) {
    if let Err(reason) = hooks.present_sync_round(refresh).await {
        hooks.log_sync_service_failure(match reason {
            "desktop-runtime-refresh-unavailable" => {
                crate::RuntimeDiagnosticErrorClass::SYNC_ROUND_PRESENTATION_FAILED
            }
            _ => crate::RuntimeDiagnosticErrorClass::SYNC_ROUND_PRESENTATION_UNEXPECTED_REASON,
        });
    }
}

fn record_file_upload_drain_failure(runtime: &FacetsRuntime, error: &crate::FilesRuntimeError) {
    runtime.record_file_upload_failure(error.diagnostic_class(), true);
}

#[path = "sync_service_host_round/sync_service_host_round_timing.rs"]
mod timing;
