use std::{
    cell::RefCell,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Default)]
pub struct StoreCallTiming {
    pub elapsed: Duration,
    pub calls: u64,
}

#[derive(Default)]
struct Capture {
    timing: StoreCallCapture,
    depth: u64,
}

thread_local! {
    static CAPTURE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}

#[derive(Clone, Default)]
pub struct StoreCallCapture(Arc<Mutex<StoreCallTiming>>);

impl StoreCallCapture {
    pub fn capture<T>(&self, operation: impl FnOnce() -> T) -> T {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                CAPTURE.with(|capture| *capture.borrow_mut() = None);
            }
        }
        CAPTURE.with(|capture| {
            assert!(capture.borrow().is_none(), "nested store timing capture");
            *capture.borrow_mut() = Some(Capture {
                timing: self.clone(),
                depth: 0,
            });
        });
        let _reset = Reset;
        operation()
    }

    pub fn timing(&self) -> StoreCallTiming {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

pub fn current_store_call_capture() -> Option<StoreCallCapture> {
    CAPTURE.with(|capture| {
        capture
            .borrow()
            .as_ref()
            .map(|capture| capture.timing.clone())
    })
}

pub fn measure_store_calls<T>(operation: impl FnOnce() -> T) -> (T, StoreCallTiming) {
    let capture = StoreCallCapture::default();
    let result = capture.capture(operation);
    (result, capture.timing())
}

pub(crate) struct StoreCallTimer(Option<Instant>);

impl StoreCallTimer {
    pub(crate) fn start() -> Self {
        Self(CAPTURE.with(|capture| {
            let mut capture = capture.borrow_mut();
            let capture = capture.as_mut()?;
            capture.depth += 1;
            capture
                .timing
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .calls += 1;
            Some(facets_clock_entropy::monotonic_now())
        }))
    }
}

impl Drop for StoreCallTimer {
    fn drop(&mut self) {
        if let Some(started) = self.0 {
            CAPTURE.with(|capture| {
                if let Some(capture) = capture.borrow_mut().as_mut() {
                    capture.depth -= 1;
                    if capture.depth == 0 {
                        capture
                            .timing
                            .0
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner)
                            .elapsed += started.elapsed();
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_excludes_outside_work_and_nested_calls_and_resets_after_unwind() {
        let inactive = StoreCallTimer::start();
        assert!(inactive.0.is_none());
        let (_, timing) = measure_store_calls(|| {
            let worker = current_store_call_capture().unwrap();
            std::thread::spawn(move || {
                worker.capture(|| {
                    let mut timer = StoreCallTimer::start();
                    timer.0 =
                        Some(facets_clock_entropy::monotonic_now() - Duration::from_secs(600));
                })
            })
            .join()
            .unwrap();
            let mut outer = StoreCallTimer::start();
            outer.0 = Some(facets_clock_entropy::monotonic_now() - Duration::from_secs(3600));
            let mut inner = StoreCallTimer::start();
            inner.0 = Some(facets_clock_entropy::monotonic_now() - Duration::from_secs(1800));
        });
        assert_eq!(timing.calls, 3);
        assert!(timing.elapsed >= Duration::from_secs(4200));
        assert!(timing.elapsed < Duration::from_secs(4201));
        let panic = std::panic::catch_unwind(|| measure_store_calls(|| panic!("fixture")));
        assert!(panic.is_err());
        let (_, empty) = measure_store_calls(|| {});
        assert_eq!(empty.calls, 0);
        assert_eq!(empty.elapsed, Duration::ZERO);
    }
}
