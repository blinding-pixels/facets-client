use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PositiveUnixTimeError {
    BeforeUnixEpoch,
    NumericRange,
    NotPositive,
}

pub fn system_time_now() -> SystemTime {
    SystemTime::now()
}

fn unix_time_since_epoch_result() -> Result<Duration, std::time::SystemTimeError> {
    system_time_now().duration_since(UNIX_EPOCH)
}

pub fn unix_time_since_epoch() -> Option<Duration> {
    match unix_time_since_epoch_result() {
        Ok(duration) => Some(duration),
        Err(std::time::SystemTimeError { .. }) => None,
    }
}

pub fn positive_unix_time_ms_result() -> Result<u64, PositiveUnixTimeError> {
    let Ok(millis) = u64::try_from(
        unix_time_since_epoch_result()
            .map_err(|std::time::SystemTimeError { .. }| PositiveUnixTimeError::BeforeUnixEpoch)?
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
