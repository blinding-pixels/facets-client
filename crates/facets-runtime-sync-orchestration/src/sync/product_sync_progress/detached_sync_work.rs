use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub type ProductSyncWake =
    Arc<dyn Fn(Option<(facets_sync::ScopeId, String)>) + Send + Sync + 'static>;

struct DetachedSyncHandoff {
    finished: bool,
    awaited_by_pass: bool,
}

#[derive(Clone)]
pub struct DetachedSyncCompletion(Arc<(Mutex<DetachedSyncHandoff>, tokio::sync::Notify)>);

impl DetachedSyncCompletion {
    pub fn new() -> Self {
        Self(Arc::new((
            Mutex::new(DetachedSyncHandoff {
                finished: false,
                awaited_by_pass: true,
            }),
            tokio::sync::Notify::new(),
        )))
    }

    fn handoff(&self) -> std::sync::MutexGuard<'_, DetachedSyncHandoff> {
        self.0
             .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn detached_sync_work_finished_wakes_sync(&self) -> bool {
        let wakes_sync = {
            let mut handoff = self.handoff();
            handoff.finished = true;
            !handoff.awaited_by_pass
        };
        self.0 .1.notify_waiters();
        wakes_sync
    }

    fn finished(&self) -> bool {
        self.handoff().finished
    }

    fn start_awaiting(&self) {
        let mut handoff = self.handoff();
        if !handoff.finished {
            handoff.awaited_by_pass = true;
        }
    }

    fn stop_awaiting(&self) -> bool {
        let mut handoff = self.handoff();
        if !handoff.finished {
            handoff.awaited_by_pass = false;
        }
        handoff.finished
    }

    async fn finished_or_deadline(&self, deadline: tokio::time::Instant) {
        loop {
            let notified = self.0 .1.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.finished() || tokio::time::timeout_at(deadline, notified).await.is_err() {
                return;
            }
        }
    }
}

struct PassStopsAwaiting<'a>(&'a DetachedSyncCompletion);

impl Drop for PassStopsAwaiting<'_> {
    fn drop(&mut self) {
        self.0.stop_awaiting();
    }
}

pub struct DetachedSyncTask<T> {
    pub task: tokio::task::JoinHandle<T>,
    pub completion: DetachedSyncCompletion,
}

pub enum DetachedSyncWork<T> {
    Idle,
    Running,
    Finished(T),
}

struct TrackedDetachedSyncTask<T> {
    task: DetachedSyncTask<T>,
    runtime: Option<tokio::runtime::Handle>,
}

fn current_tokio_handle() -> Option<tokio::runtime::Handle> {
    match tokio::runtime::Handle::try_current() {
        Ok(handle) => Some(handle),
        Err(error) => {
            debug_assert!(error.is_missing_context() || error.is_thread_local_destroyed());
            None
        }
    }
}

pub struct DetachedSyncTasks<K, T> {
    running: Mutex<BTreeMap<K, TrackedDetachedSyncTask<T>>>,
}

impl<K, T> Default for DetachedSyncTasks<K, T> {
    fn default() -> Self {
        Self {
            running: Mutex::new(BTreeMap::new()),
        }
    }
}

impl<K: Ord, T> DetachedSyncTasks<K, T> {
    fn running(&self) -> std::sync::MutexGuard<'_, BTreeMap<K, TrackedDetachedSyncTask<T>>> {
        self.running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    async fn take_finished(&self, key: &K) -> DetachedSyncWork<T> {
        let finished = self.running().remove(key);
        match finished {
            Some(finished) => finished
                .task
                .task
                .await
                .map_or(DetachedSyncWork::Idle, DetachedSyncWork::Finished),
            None => DetachedSyncWork::Idle,
        }
    }

    pub async fn detached_sync_work(&self, key: &K) -> DetachedSyncWork<T> {
        match self.running().get(key) {
            None => return DetachedSyncWork::Idle,
            Some(tracked) if !tracked.task.completion.finished() => {
                return DetachedSyncWork::Running
            }
            Some(_) => {}
        }
        self.take_finished(key).await
    }

    pub fn any_running(&self) -> bool {
        self.running()
            .values()
            .any(|tracked| !tracked.task.completion.finished())
    }

    pub fn start_detached_sync_work(&self, key: K, task: DetachedSyncTask<T>) {
        self.running().insert(
            key,
            TrackedDetachedSyncTask {
                task,
                runtime: current_tokio_handle(),
            },
        );
    }

    pub fn start_detached_sync_work_woken_on_finish(
        &self,
        key: K,
        task: DetachedSyncTask<T>,
    ) -> bool {
        let finished = task.completion.stop_awaiting();
        self.start_detached_sync_work(key, task);
        finished
    }

    pub async fn await_detached_sync_work_until(
        &self,
        key: &K,
        pass_deadline: tokio::time::Instant,
    ) -> DetachedSyncWork<T> {
        let Some(completion) = self
            .running()
            .get(key)
            .map(|tracked| tracked.task.completion.clone())
        else {
            return DetachedSyncWork::Idle;
        };
        completion.start_awaiting();
        let stops_awaiting = PassStopsAwaiting(&completion);
        completion.finished_or_deadline(pass_deadline).await;
        let finished = completion.stop_awaiting();
        drop(stops_awaiting);
        if !finished {
            return DetachedSyncWork::Running;
        }
        self.take_finished(key).await
    }

    pub fn abort_detached_sync_tasks(&self) {
        let tasks = std::mem::take(&mut *self.running())
            .into_values()
            .collect::<Vec<_>>();
        for tracked in &tasks {
            tracked.task.task.abort();
        }
        if tasks.is_empty() {
            return;
        }
        match current_tokio_handle() {
            Some(handle)
                if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread =>
            {
                tokio::task::block_in_place(|| {
                    handle.block_on(async move {
                        for tracked in tasks {
                            let can_await = tracked.runtime.as_ref().is_none_or(|task_handle| {
                                task_handle.runtime_flavor()
                                    == tokio::runtime::RuntimeFlavor::MultiThread
                            });
                            if can_await {
                                let _ = tracked.task.task.await;
                            }
                        }
                    });
                });
            }
            Some(_) => {}
            None => {
                for tracked in tasks {
                    let Some(task_handle) = tracked.runtime.as_ref() else {
                        continue;
                    };
                    if task_handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
                        task_handle.block_on(async {
                            let _ = tracked.task.task.await;
                        });
                    }
                }
            }
        }
    }
}
