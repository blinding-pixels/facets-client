use facets_store::StoredLocalAccountBootstrapRecord;
use std::sync::Mutex;

#[derive(Default)]
pub struct OnboardingSessionRegistry {
    record: Mutex<Option<StoredLocalAccountBootstrapRecord>>,
}

impl OnboardingSessionRegistry {
    pub(crate) fn begin(
        &self,
        record: StoredLocalAccountBootstrapRecord,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut current = self
            .record
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                crate::RuntimeDiagnosticErrorClass::ONBOARDING_SESSION_UNAVAILABLE
            })?;
        if current.is_some() {
            return Err(crate::RuntimeDiagnosticErrorClass::LOCAL_ACCOUNT_BOOTSTRAP_EXISTS);
        }
        *current = Some(record);
        Ok(())
    }

    pub(crate) fn snapshot(
        &self,
    ) -> Result<Option<StoredLocalAccountBootstrapRecord>, crate::SyncGateRefusal> {
        self.record.lock().map(|record| record.clone()).map_err(
            |std::sync::PoisonError { .. }| crate::SyncGateRefusal::OnboardingSessionUnavailable,
        )
    }

    pub(crate) fn clear(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut record = self
            .record
            .lock()
            .map_err(|std::sync::PoisonError { .. }| {
                crate::RuntimeDiagnosticErrorClass::ONBOARDING_SESSION_UNAVAILABLE
            })?;
        *record = None;
        Ok(())
    }
}

#[cfg(feature = "test-support")]
impl OnboardingSessionRegistry {
    pub fn poison_record_for_test(&self) {
        facets_runtime_foundation::test_support::poison_mutex_for_test(&self.record);
    }
}
