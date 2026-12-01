use std::sync::Arc;

pub trait RuntimeUnixClock: Send + Sync {
    fn now_unix_ms(&self) -> Option<u64>;
}

pub struct SystemRuntimeUnixClock;

impl RuntimeUnixClock for SystemRuntimeUnixClock {
    fn now_unix_ms(&self) -> Option<u64> {
        facets_sync::positive_unix_time_ms()
    }
}

pub type RuntimeUnixClockHandle = Arc<dyn RuntimeUnixClock>;

pub fn system_runtime_unix_clock() -> RuntimeUnixClockHandle {
    Arc::new(SystemRuntimeUnixClock)
}
