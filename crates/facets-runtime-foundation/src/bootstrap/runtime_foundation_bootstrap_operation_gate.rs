use std::sync::{Mutex, TryLockError};

use facets_store::StoreError;

#[derive(Default)]
pub struct OperationGate(Mutex<()>);

impl OperationGate {
    pub const fn new() -> Self {
        Self(Mutex::new(()))
    }

    pub fn serialize<T>(&self, body: impl FnOnce() -> T) -> Result<T, StoreError> {
        let _serialized = self
            .0
            .lock()
            .map_err(|std::sync::PoisonError { .. }| poisoned())?;
        Ok(body())
    }

    pub fn try_serialize<T>(&self, body: impl FnOnce() -> T) -> Result<Option<T>, StoreError> {
        match self.0.try_lock() {
            Ok(_serialized) => Ok(Some(body())),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Poisoned(_)) => Err(poisoned()),
        }
    }
}

fn poisoned() -> StoreError {
    StoreError::StoreUnavailable {
        cause: facets_store::StoreUnavailableCause::Direct,
        prior_cause: None,
    }
}
