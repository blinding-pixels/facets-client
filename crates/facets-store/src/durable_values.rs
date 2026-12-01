use crate::{StoreError, StoreNumericField};

pub(crate) fn to_i64(value: u64, field: StoreNumericField) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(
        |std::num::TryFromIntError { .. }| StoreError::NumericRange {
            field,
            prior_cause: None,
        },
    )
}

pub(crate) fn from_i64(value: i64, field: StoreNumericField) -> Result<u64, StoreError> {
    u64::try_from(value).map_err(
        |std::num::TryFromIntError { .. }| StoreError::NumericRange {
            field,
            prior_cause: None,
        },
    )
}
