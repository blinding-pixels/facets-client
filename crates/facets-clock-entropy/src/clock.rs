use std::future::{Future, IntoFuture};
use std::pin::{pin, Pin};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError};
use std::sync::{Condvar, MutexGuard, OnceLock, PoisonError};
use std::task::Poll;
use std::time::{Duration, Instant, SystemTime, SystemTimeError, UNIX_EPOCH};

pub trait Clock: Send + Sync {
    fn wall_now(&self) -> SystemTime;

    fn monotonic_now(&self) -> Instant;

    fn sleep(&self, duration: Duration) -> Pin<Box<dyn Future<Output = ()> + Send>>;
}

static INSTALLED: OnceLock<Box<dyn Clock>> = OnceLock::new();

#[cfg(feature = "test-support")]
pub fn install_clock(clock: Box<dyn Clock>) -> Result<(), Box<dyn Clock>> {
    INSTALLED.set(clock)
}

fn installed() -> Option<&'static dyn Clock> {
    INSTALLED.get().map(Box::as_ref)
}

pub fn wall_now() -> SystemTime {
    installed().map_or_else(SystemTime::now, |clock| clock.wall_now())
}

pub fn monotonic_now() -> Instant {
    installed().map_or_else(Instant::now, |clock| clock.monotonic_now())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositiveUnixTimeError {
    BeforeUnixEpoch,
    NumericRange,
    NotPositive,
}

fn unix_time_since_epoch_result() -> Result<Duration, SystemTimeError> {
    wall_now().duration_since(UNIX_EPOCH)
}

pub fn unix_time_since_epoch() -> Option<Duration> {
    match unix_time_since_epoch_result() {
        Ok(duration) => Some(duration),
        Err(SystemTimeError { .. }) => None,
    }
}

pub fn positive_unix_time_ms_result() -> Result<u64, PositiveUnixTimeError> {
    let Ok(millis) = u64::try_from(
        unix_time_since_epoch_result()
            .map_err(|SystemTimeError { .. }| PositiveUnixTimeError::BeforeUnixEpoch)?
            .as_millis(),
    ) else {
        return Err(PositiveUnixTimeError::NumericRange);
    };
    if millis == 0 {
        return Err(PositiveUnixTimeError::NotPositive);
    }
    Ok(millis)
}

pub fn positive_unix_time_ms() -> Option<u64> {
    match positive_unix_time_ms_result() {
        Ok(millis) => Some(millis),
        Err(
            PositiveUnixTimeError::BeforeUnixEpoch
            | PositiveUnixTimeError::NumericRange
            | PositiveUnixTimeError::NotPositive,
        ) => None,
    }
}

enum Sleeping {
    System(tokio::time::Sleep),
    Installed(Pin<Box<dyn Future<Output = ()> + Send>>),
}

pub fn sleep(duration: Duration) -> impl Future<Output = ()> + Send + 'static {
    let sleeping = match installed() {
        None => Sleeping::System(tokio::time::sleep(duration)),
        Some(clock) => Sleeping::Installed(clock.sleep(duration)),
    };
    async move {
        match sleeping {
            Sleeping::System(sleep) => sleep.await,
            Sleeping::Installed(sleep) => sleep.await,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Elapsed;

enum Timing<F> {
    System(tokio::time::Timeout<F>),
    Installed(F, Pin<Box<dyn Future<Output = ()> + Send>>),
}

pub fn timeout<F: IntoFuture>(
    duration: Duration,
    future: F,
) -> impl Future<Output = Result<F::Output, Elapsed>> {
    let timing = match installed() {
        None => Timing::System(tokio::time::timeout(duration, future)),
        Some(clock) => Timing::Installed(future.into_future(), clock.sleep(duration)),
    };
    async move {
        match timing {
            Timing::System(timeout) => timeout
                .await
                .map_err(|tokio::time::error::Elapsed { .. }| Elapsed),
            Timing::Installed(future, mut sleep) => {
                let mut future = pin!(future);
                std::future::poll_fn(|context| {
                    if let Poll::Ready(output) = future.as_mut().poll(context) {
                        return Poll::Ready(Ok(output));
                    }
                    sleep.as_mut().poll(context).map(|()| Err(Elapsed))
                })
                .await
            }
        }
    }
}

pub fn wait_while<'a, T>(
    settled: &Condvar,
    mut state: MutexGuard<'a, T>,
    deadline: Option<Instant>,
    mut blocked: impl FnMut(&mut T) -> bool,
) -> (MutexGuard<'a, T>, bool) {
    while blocked(&mut state) {
        if deadline.is_some_and(|deadline| monotonic_now() >= deadline) {
            return (state, true);
        }
        state = park(settled, state, deadline);
    }
    (state, false)
}

pub fn wait_once<'a, T>(
    settled: &Condvar,
    state: MutexGuard<'a, T>,
    deadline: Instant,
) -> MutexGuard<'a, T> {
    park(settled, state, Some(deadline))
}

fn park<'a, T>(
    settled: &Condvar,
    state: MutexGuard<'a, T>,
    deadline: Option<Instant>,
) -> MutexGuard<'a, T> {
    match deadline {
        None => settled.wait(state).unwrap_or_else(PoisonError::into_inner),
        Some(deadline) => {
            settled
                .wait_timeout(state, deadline.saturating_duration_since(monotonic_now()))
                .unwrap_or_else(PoisonError::into_inner)
                .0
        }
    }
}

pub fn recv_until<T>(receiver: &Receiver<T>, deadline: Instant) -> Result<T, RecvTimeoutError> {
    loop {
        if monotonic_now() >= deadline {
            return receiver.try_recv().map_err(|error| match error {
                TryRecvError::Empty => RecvTimeoutError::Timeout,
                TryRecvError::Disconnected => RecvTimeoutError::Disconnected,
            });
        }
        return match receiver.recv_timeout(deadline.saturating_duration_since(monotonic_now())) {
            Ok(value) => Ok(value),
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => Err(RecvTimeoutError::Disconnected),
        };
    }
}
