const TRANSIENT_RETRY_BASE: std::time::Duration = std::time::Duration::from_secs(1);
pub(crate) const TRANSIENT_RETRY_MAX: std::time::Duration = std::time::Duration::from_secs(30);

pub fn transient_retry_delay_ms(attempt: u32, jitter_seed: u64) -> u64 {
    let exponent = attempt.saturating_sub(1).min(5);
    let base_ms = TRANSIENT_RETRY_BASE
        .saturating_mul(1_u32 << exponent)
        .min(TRANSIENT_RETRY_MAX)
        .as_millis() as u64;
    let spread = base_ms / 5;
    let mixed = jitter_seed
        .wrapping_add(u64::from(attempt))
        .wrapping_mul(0x9e37_79b9_7f4a_7c15);
    base_ms
        .saturating_sub(spread)
        .saturating_add(mixed % spread.saturating_mul(2).saturating_add(1))
        .min(TRANSIENT_RETRY_MAX.as_millis() as u64)
}
