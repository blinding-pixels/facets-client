use super::state::{CloudSessionState, RuntimeCloudSessionRefreshStart};
use super::types::{
    RuntimeCloudSessionCredential, RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError,
    RuntimeCloudSessionRefreshProof, RuntimeCloudSessionRefresher, RuntimeCloudSessionRequestFence,
    RuntimeCloudSessionRouteIdentity,
};
use std::sync::{Arc, Mutex};

pub struct RuntimeCloudSessionFenceVerifier<'a> {
    authority: &'a CloudSessionAuthority,
    fence: &'a RuntimeCloudSessionRequestFence,
}

impl RuntimeCloudSessionFenceVerifier<'_> {
    pub fn ensure_current(&self) -> Result<(), crate::FilesRuntimeError> {
        self.authority
            .ensure_request_fence_current(self.fence)
            .map_err(|error| {
                crate::FilesRuntimeError::RemoteObjectStoreUnavailable(
                    crate::RuntimeDiagnosticErrorClass::files_cloud_session_fence_diagnostic_class(
                        error,
                    ),
                )
            })
    }
}

struct AbandonedRefreshGuard<'a> {
    authority: &'a CloudSessionAuthority,
    generation: u64,
    attempt: u64,
    route_identity: RuntimeCloudSessionRouteIdentity,
    armed: bool,
}

impl Drop for AbandonedRefreshGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.authority
                .abandon_refresh(self.generation, self.attempt, &self.route_identity);
        }
    }
}

pub struct CloudSessionAuthority {
    state: Mutex<CloudSessionState>,
    refresher: Arc<dyn RuntimeCloudSessionRefresher>,
    diagnostics: Arc<crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder>,
    notify: Arc<tokio::sync::Notify>,
}

pub enum CloudAuthorizationStep {
    Ready(RuntimeCloudSessionAuthorization),
    Wait(CloudRefreshGeneration),
    RefreshLeader(CloudRefreshTicket),
}

pub struct RuntimeCloudSessionAuthorization {
    credential: RuntimeCloudSessionCredentialSnapshot,
}

impl RuntimeCloudSessionAuthorization {
    pub fn into_credential(self) -> RuntimeCloudSessionCredentialSnapshot {
        self.credential
    }
}

pub struct CloudRefreshGeneration {
    generation: u64,
    attempt: u64,
    route_identity: RuntimeCloudSessionRouteIdentity,
}

pub struct CloudRefreshTicket {
    generation: u64,
    attempt: u64,
    route_identity: RuntimeCloudSessionRouteIdentity,
}

impl CloudSessionAuthority {
    pub fn new(
        refresher: Arc<dyn RuntimeCloudSessionRefresher>,
        diagnostics: Arc<
            crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
        >,
    ) -> Self {
        Self {
            state: Mutex::new(CloudSessionState::default()),
            refresher,
            diagnostics,
            notify: Arc::new(tokio::sync::Notify::new()),
        }
    }

    pub(crate) fn ensure_relay_request_fence_current(
        &self,
        fence: &RuntimeCloudSessionRequestFence,
        context: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<(), facets_sync::RelayClientError> {
        self.ensure_request_fence_current(fence).map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::CLOUD_SESSION_AUTHORITY,
                context,
                crate::RuntimeDiagnosticErrorClass::files_cloud_session_fence_diagnostic_class(
                    error,
                ),
                false,
            );
            facets_sync::RelayClientError::RequestInvalidated
        })
    }

    pub fn file_fence_verifier<'a>(
        &'a self,
        fence: &'a RuntimeCloudSessionRequestFence,
    ) -> RuntimeCloudSessionFenceVerifier<'a> {
        RuntimeCloudSessionFenceVerifier {
            authority: self,
            fence,
        }
    }

    pub fn usable_until_unix_ms(&self) -> Option<u64> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .usable_until_unix_ms()
    }

    pub fn change_generation(&self) -> u64 {
        self.state
            .lock()
            .map(|state| state.change_generation())
            .unwrap_or(u64::MAX)
    }

    pub async fn wait_for_change(&self, observed_generation: u64) -> u64 {
        crate::runtime_foundation::runtime_wait_clock::changed_generation(
            &self.notify,
            || self.change_generation(),
            observed_generation,
        )
        .await
    }

    pub fn install_credential_for_route(
        &self,
        route_identity: RuntimeCloudSessionRouteIdentity,
        bearer: impl Into<String>,
        issued_at_unix_ms: u64,
        expires_at_unix_ms: u64,
    ) -> Result<(), RuntimeCloudSessionError> {
        let credential =
            RuntimeCloudSessionCredential::new(bearer, issued_at_unix_ms, expires_at_unix_ms)?;
        let mut state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        state.install_for_route(route_identity, credential);
        self.notify.notify_waiters();
        Ok(())
    }

    pub fn clear(&self) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        state.clear();
        drop(state);
        self.notify.notify_waiters();
    }

    pub fn clear_if_relay_rejected_session<R>(
        &self,
        fence: &RuntimeCloudSessionRequestFence,
        result: &Result<R, facets_sync::RelayClientError>,
    ) {
        if result
            .as_ref()
            .err()
            .is_some_and(facets_sync::RelayClientError::is_session_expired)
        {
            self.clear_if_fence_current(fence);
        }
    }

    pub fn clear_if_fence_current(&self, fence: &RuntimeCloudSessionRequestFence) {
        let cleared = self
            .state
            .lock()
            .map(|mut state| {
                if !state.request_fence_is_current(fence) {
                    return false;
                }
                state.clear();
                true
            })
            .unwrap_or(false);
        if cleared {
            self.notify.notify_waiters();
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn current_for_request(
        &self,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        self.state
            .lock()
            .map_err(|std::sync::PoisonError { .. }| RuntimeCloudSessionError::RefreshUnavailable)?
            .current_for_request(now_unix_ms)
    }

    pub fn bind_route_and_current_with_fence(
        &self,
        now_unix_ms: u64,
        route_identity: RuntimeCloudSessionRouteIdentity,
    ) -> Result<
        (
            RuntimeCloudSessionCredentialSnapshot,
            RuntimeCloudSessionRequestFence,
        ),
        RuntimeCloudSessionError,
    > {
        let mut state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        state.bind_route_identity(route_identity.clone());
        let credential = state.current_for_request(now_unix_ms)?;
        let fence = state.request_fence(&route_identity)?;
        Ok((credential, fence))
    }

    pub fn request_fence(
        &self,
        route_identity: &RuntimeCloudSessionRouteIdentity,
    ) -> Result<RuntimeCloudSessionRequestFence, RuntimeCloudSessionError> {
        self.state
            .lock()
            .map_err(|std::sync::PoisonError { .. }| RuntimeCloudSessionError::RefreshUnavailable)?
            .request_fence(route_identity)
    }

    pub fn begin_authorization(
        &self,
        now_unix_ms: u64,
        route_identity: RuntimeCloudSessionRouteIdentity,
        renewal: super::state::CloudSessionRenewal,
    ) -> Result<CloudAuthorizationStep, RuntimeCloudSessionError> {
        let mut state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        match renewal {
            super::state::CloudSessionRenewal::WhenNeeded => {
                state.bind_route_identity(route_identity.clone());
            }
            super::state::CloudSessionRenewal::Forced
            | super::state::CloudSessionRenewal::Refused => {
                state.request_fence(&route_identity)?;
            }
        }
        Ok(match state.begin_refresh(now_unix_ms, renewal)? {
            RuntimeCloudSessionRefreshStart::Ready(credential) => {
                CloudAuthorizationStep::Ready(RuntimeCloudSessionAuthorization { credential })
            }
            RuntimeCloudSessionRefreshStart::Started {
                generation,
                attempt,
            } => CloudAuthorizationStep::RefreshLeader(CloudRefreshTicket {
                generation,
                attempt,
                route_identity,
            }),
            RuntimeCloudSessionRefreshStart::InFlight {
                generation,
                attempt,
            } => CloudAuthorizationStep::Wait(CloudRefreshGeneration {
                generation,
                attempt,
                route_identity,
            }),
        })
    }

    pub async fn wait_for_refresh(
        &self,
        refresh: CloudRefreshGeneration,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if let Some(outcome) = self.settled_refresh_outcome(&refresh, now_unix_ms)? {
                return outcome;
            }
            notified.await;
        }
    }

    fn settled_refresh_outcome(
        &self,
        refresh: &CloudRefreshGeneration,
        now_unix_ms: u64,
    ) -> Result<
        Option<Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError>>,
        RuntimeCloudSessionError,
    > {
        let state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        if let Ok(snapshot) = state.current_for_request(now_unix_ms) {
            if state.route_is_current(&refresh.route_identity) {
                return Ok(Some(Ok(snapshot)));
            }
        }
        if state.generation() != refresh.generation
            || !state.route_is_current(&refresh.route_identity)
        {
            return Ok(Some(Err(RuntimeCloudSessionError::StaleRefresh)));
        }
        if state.refresh_attempt_superseded(refresh.attempt) {
            return Ok(Some(Err(RuntimeCloudSessionError::StaleRefresh)));
        }
        if let Some(error) = state.matching_refresh_error(refresh.generation) {
            return Ok(Some(Err(error)));
        }
        if state.refresh_still_in_flight(refresh.generation, refresh.attempt) {
            return Ok(None);
        }
        Ok(Some(Err(RuntimeCloudSessionError::RefreshUnavailable)))
    }

    pub async fn refresh_and_complete(
        &self,
        ticket: CloudRefreshTicket,
        proof: Result<RuntimeCloudSessionRefreshProof, RuntimeCloudSessionError>,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        let mut abandonment = AbandonedRefreshGuard {
            authority: self,
            generation: ticket.generation,
            attempt: ticket.attempt,
            route_identity: ticket.route_identity.clone(),
            armed: true,
        };
        let result = match proof {
            Ok(proof) => {
                self.refresher
                    .refresh_cloud_session(proof, diagnostics)
                    .await
            }
            Err(error) => Err(error),
        };
        abandonment.armed = false;
        let finished = self
            .state
            .lock()
            .map_err(|std::sync::PoisonError { .. }| RuntimeCloudSessionError::RefreshUnavailable)?
            .finish_refresh_for_route(
                ticket.generation,
                ticket.attempt,
                &ticket.route_identity,
                result,
            );
        self.notify.notify_waiters();
        finished
    }

    fn abandon_refresh(
        &self,
        generation: u64,
        attempt: u64,
        route_identity: &RuntimeCloudSessionRouteIdentity,
    ) {
        let mut state = self
            .state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let _settled = state.finish_refresh_for_route(
            generation,
            attempt,
            route_identity,
            Err(RuntimeCloudSessionError::RefreshUnavailable),
        );
        drop(state);
        self.notify.notify_waiters();
    }

    pub fn ensure_request_fence_current(
        &self,
        fence: &RuntimeCloudSessionRequestFence,
    ) -> Result<(), RuntimeCloudSessionError> {
        let state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            RuntimeCloudSessionError::RefreshUnavailable
        })?;
        if state.request_fence_is_current(fence) {
            Ok(())
        } else {
            Err(RuntimeCloudSessionError::StaleRequest)
        }
    }
}
