use std::time::Duration;

use crate::SCOPED_SYNC_TIMEOUT;
use tokio::time::Instant;

pub(super) const HOST_TICK_OVERHEAD_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) const CLOCK_RECOVERY_RETRY: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HostWake {
    Deadline(u64),
    ClockRecovery(Instant),
}

pub(super) fn next_host_wake(
    deadline_unix_ms: Option<u64>,
    now_unix_ms: Option<u64>,
    now: Instant,
) -> HostWake {
    match now_unix_ms {
        Some(_) => HostWake::Deadline(deadline_unix_ms.unwrap_or(u64::MAX)),
        None => HostWake::ClockRecovery(now + CLOCK_RECOVERY_RETRY),
    }
}

pub(super) fn host_tick_timeout_for_scope_count(scope_count: usize) -> Duration {
    let concurrency = crate::PRODUCT_SYNC_MAX_CONCURRENT_SCOPES.max(1);
    let batches = scope_count.max(1).div_ceil(concurrency);
    SCOPED_SYNC_TIMEOUT
        .saturating_mul(u32::try_from(batches).unwrap_or(u32::MAX))
        .saturating_add(HOST_TICK_OVERHEAD_TIMEOUT)
}
