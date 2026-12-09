use std::{future::Future, sync::OnceLock};

use tokio::{
    runtime::{Handle, RuntimeFlavor},
    task::JoinHandle,
};

static PROCESS_RUNTIME: OnceLock<fn() -> Handle> = OnceLock::new();

pub fn set_process_runtime(runtime: fn() -> Handle) {
    let _ = PROCESS_RUNTIME.set(runtime);
}

fn runtime() -> Handle {
    Handle::try_current().unwrap_or_else(|_| {
        PROCESS_RUNTIME
            .get()
            .map_or_else(Handle::current, |runtime| runtime())
    })
}

#[track_caller]
pub fn launch<F>(work: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    runtime().spawn(work)
}

#[track_caller]
pub fn run_blocking<F, T>(job: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    runtime().spawn_blocking(job)
}

pub fn run_blocking_in_place<T>(operation: impl FnOnce() -> T) -> T {
    if Handle::try_current()
        .is_ok_and(|handle| handle.runtime_flavor() == RuntimeFlavor::MultiThread)
    {
        tokio::task::block_in_place(operation)
    } else {
        operation()
    }
}

#[cfg(test)]
mod tests {
    use super::run_blocking_in_place;
    use std::{
        sync::{
            atomic::{AtomicBool, Ordering},
            mpsc, Arc,
        },
        time::Duration,
    };

    #[test]
    fn in_place_replay_apply_releases_a_single_async_worker() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .build()
            .expect("test runtime should build");
        runtime.block_on(async {
            let wake = Arc::new(tokio::sync::Notify::new());
            let progressed = Arc::new(AtomicBool::new(false));
            let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
            let (done_tx, done_rx) = mpsc::channel();
            let wake_for_task = wake.clone();
            let progressed_for_task = progressed.clone();
            tokio::spawn(async move {
                let _ = ready_tx.send(());
                wake_for_task.notified().await;
                progressed_for_task.store(true, Ordering::Release);
                let _ = done_tx.send(());
            });
            ready_rx.await.expect("async task should start");

            run_blocking_in_place(|| {
                wake.notify_one();
                done_rx
                    .recv_timeout(Duration::from_secs(5))
                    .expect("the async worker must remain available during synchronous sync work");
                assert!(progressed.load(Ordering::Acquire));
            });
        });
    }
}
