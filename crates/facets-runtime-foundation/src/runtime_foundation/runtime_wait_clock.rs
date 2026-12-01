use std::sync::{Arc, Condvar, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeWait {
    TeardownStoreAccessSettle,
    TeardownOsHandoffSettle,
    PresentationLockSettle,
    PdfPreviewRender,
}

pub trait RuntimeWaitClock: Send + Sync {
    fn now(&self) -> Instant;

    fn park(&self, wait: RuntimeWait, deadline: Option<Instant>) -> Option<Duration>;
}

struct SystemRuntimeWaitClock;

impl RuntimeWaitClock for SystemRuntimeWaitClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn park(&self, _wait: RuntimeWait, deadline: Option<Instant>) -> Option<Duration> {
        deadline.map(|deadline| deadline.saturating_duration_since(Instant::now()))
    }
}

#[derive(Clone)]
pub struct RuntimeWaits {
    clock: Arc<dyn RuntimeWaitClock>,
}

impl Default for RuntimeWaits {
    fn default() -> Self {
        Self::new(Arc::new(SystemRuntimeWaitClock))
    }
}

impl std::fmt::Debug for RuntimeWaits {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RuntimeWaits")
    }
}

impl RuntimeWaits {
    pub fn new(clock: Arc<dyn RuntimeWaitClock>) -> Self {
        Self { clock }
    }

    pub fn now(&self) -> Instant {
        self.clock.now()
    }

    pub fn deadline(&self, budget: Duration) -> Option<Instant> {
        self.now().checked_add(budget)
    }

    pub fn wait_while<'a, T>(
        &self,
        wait: RuntimeWait,
        settled: &Condvar,
        mut state: MutexGuard<'a, T>,
        deadline: Option<Instant>,
        mut blocked: impl FnMut(&mut T) -> bool,
    ) -> (MutexGuard<'a, T>, bool) {
        while blocked(&mut state) {
            if deadline.is_some_and(|deadline| self.now() >= deadline) {
                return (state, true);
            }
            state = self.park(wait, settled, state, deadline);
        }
        (state, false)
    }

    pub fn wait_once<'a, T>(
        &self,
        wait: RuntimeWait,
        settled: &Condvar,
        state: MutexGuard<'a, T>,
        deadline: Instant,
    ) -> MutexGuard<'a, T> {
        self.park(wait, settled, state, Some(deadline))
    }

    fn park<'a, T>(
        &self,
        wait: RuntimeWait,
        settled: &Condvar,
        state: MutexGuard<'a, T>,
        deadline: Option<Instant>,
    ) -> MutexGuard<'a, T> {
        match self.clock.park(wait, deadline) {
            None => settled.wait(state).unwrap_or_else(PoisonError::into_inner),
            Some(timeout) => {
                settled
                    .wait_timeout(state, timeout)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0
            }
        }
    }

    pub fn recv<T>(
        &self,
        wait: RuntimeWait,
        receiver: &std::sync::mpsc::Receiver<T>,
        deadline: Instant,
    ) -> Result<T, std::sync::mpsc::RecvTimeoutError> {
        loop {
            if self.now() >= deadline {
                return receiver.try_recv().map_err(|error| match error {
                    std::sync::mpsc::TryRecvError::Empty => {
                        std::sync::mpsc::RecvTimeoutError::Timeout
                    }
                    std::sync::mpsc::TryRecvError::Disconnected => {
                        std::sync::mpsc::RecvTimeoutError::Disconnected
                    }
                });
            }
            let received = match self.clock.park(wait, Some(deadline)) {
                None => receiver.recv().map_err(|std::sync::mpsc::RecvError| {
                    std::sync::mpsc::RecvTimeoutError::Disconnected
                }),
                Some(timeout) => match receiver.recv_timeout(timeout) {
                    Ok(value) => Ok(value),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected)
                    }
                },
            };
            return received;
        }
    }
}

pub async fn changed_generation(
    notify: &tokio::sync::Notify,
    generation: impl Fn() -> u64,
    observed_generation: u64,
) -> u64 {
    loop {
        let notified = notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        let generation = generation();
        if generation != observed_generation {
            return generation;
        }
        notified.await;
    }
}
