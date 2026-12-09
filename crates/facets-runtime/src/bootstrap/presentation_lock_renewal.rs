use crate::runtime_authority::presentation_lock::data_open;
use crate::runtime_foundation::command_status::{LocalRuntimeState, RuntimeCommandReport};
use crate::FacetsRuntime;

const LOGIN_END_RECHECK: std::time::Duration = std::time::Duration::from_secs(60);

impl FacetsRuntime {
    pub async fn hold_lock_until_login_ends<C, F>(&self, locked_generation: u64, mut close: C)
    where
        C: FnMut() -> F,
        F: std::future::Future<Output = RuntimeCommandReport>,
    {
        let still_locked = || {
            self.authority.presentation_locked()
                && self.authority.authority_generation() == locked_generation
        };
        self.cloud_session().renew_cloud_session_at_lock().await;
        while still_locked() {
            let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().unwrap_or(u64::MAX);
            match self.cloud_session().cloud_session_usable_until_unix_ms() {
                Some(usable_until_unix_ms) if now_unix_ms < usable_until_unix_ms => {
                    facets_clock_entropy::sleep(LOGIN_END_RECHECK.min(
                        std::time::Duration::from_millis(usable_until_unix_ms - now_unix_ms),
                    ))
                    .await;
                }
                _ => {
                    self.authority
                        .close_data_while(&still_locked, &mut close)
                        .await;
                    return;
                }
            }
        }
    }

    pub fn unlock_presentation_with_platform_unlock_response(
        &self,
        request: crate::RuntimePlatformUnlockProofRequest,
        response: &[u8],
        locked_generation: u64,
    ) -> RuntimeCommandReport {
        if let Err(report) = self.account().verify_platform_unlock_proof(
            request,
            response,
            crate::RuntimePlatformUnlockPurpose::PresentationUnlock,
        ) {
            return report;
        }
        self.ensure_background_wrap_for_open_data();
        let (state, _) = self.authority.runtime_state_for_authority_teardown();
        if !data_open(*state)
            || !self.authority.presentation_locked()
            || self.authority.authority_generation() != locked_generation
        {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Locked,
                crate::RuntimeDiagnosticErrorClass::LOCKED,
            );
        }
        self.authority.complete_presentation_unlock();
        self.background()
            .request_background_reminder_reconciliation();
        RuntimeCommandReport::applied(*state)
    }
}
