#![deny(unreachable_pub)]

mod clock;
mod entropy;

#[cfg(feature = "test-support")]
pub use clock::install_clock;
pub use clock::{
    monotonic_now, positive_unix_time_ms, positive_unix_time_ms_result, recv_until, sleep, timeout,
    unix_time_since_epoch, wait_once, wait_while, wall_now, Clock, Elapsed, PositiveUnixTimeError,
};
#[cfg(feature = "test-support")]
pub use entropy::install_entropy;
pub use entropy::{fill_bytes, try_fill_bytes, Entropy, EntropyUnavailable, OsEntropy};
