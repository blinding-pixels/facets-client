use super::types::{
    RuntimeCloudSessionCredential, RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError,
    RuntimeCloudSessionRequestFence, RuntimeCloudSessionRouteIdentity,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RuntimeCloudSessionRefreshStart {
    Ready(RuntimeCloudSessionCredentialSnapshot),
    Started { generation: u64, attempt: u64 },
    InFlight { generation: u64, attempt: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudSessionRenewal {
    WhenNeeded,
    Forced,
    Refused,
}

#[derive(Default)]
pub(super) struct CloudSessionState {
    current: Option<RuntimeCloudSessionCredential>,
    refresh_in_flight: bool,
    generation: u64,
    change_generation: u64,
    last_refresh_error: Option<(u64, RuntimeCloudSessionError)>,
    route_identity: Option<RuntimeCloudSessionRouteIdentity>,
    refresh_attempt: u64,
}

impl CloudSessionState {
    pub(super) fn generation(&self) -> u64 {
        self.generation
    }

    pub(super) fn usable_until_unix_ms(&self) -> Option<u64> {
        self.current
            .as_ref()
            .map(RuntimeCloudSessionCredential::usable_until_unix_ms)
    }

    pub(super) fn change_generation(&self) -> u64 {
        self.change_generation
    }

    fn advance_fence(&mut self) {
        self.generation = self.generation.saturating_add(1);
        self.change_generation = self.change_generation.saturating_add(1);
    }

    pub(super) fn bind_route_identity(&mut self, route_identity: RuntimeCloudSessionRouteIdentity) {
        if self.route_identity.as_ref() == Some(&route_identity) {
            return;
        }
        self.current = None;
        self.refresh_in_flight = false;
        self.last_refresh_error = None;
        self.route_identity = Some(route_identity);
        self.advance_fence();
    }

    pub(super) fn request_fence(
        &self,
        route_identity: &RuntimeCloudSessionRouteIdentity,
    ) -> Result<RuntimeCloudSessionRequestFence, RuntimeCloudSessionError> {
        if self.route_identity.as_ref() != Some(route_identity) {
            return Err(RuntimeCloudSessionError::StaleRequest);
        }
        Ok(RuntimeCloudSessionRequestFence::new(
            self.generation,
            route_identity.clone(),
        ))
    }

    pub(super) fn request_fence_is_current(&self, fence: &RuntimeCloudSessionRequestFence) -> bool {
        self.generation == fence.generation()
            && self.route_identity.as_ref() == Some(fence.route_identity())
    }

    pub(super) fn route_is_current(
        &self,
        route_identity: &RuntimeCloudSessionRouteIdentity,
    ) -> bool {
        self.route_identity.as_ref() == Some(route_identity)
    }

    pub(super) fn current_for_request(
        &self,
        now_unix_ms: u64,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        match self.current.as_ref() {
            Some(credential) if credential.is_usable_at(now_unix_ms) => {
                Ok(credential.snapshot(self.generation))
            }
            Some(_) => Err(RuntimeCloudSessionError::Expired),
            None => Err(RuntimeCloudSessionError::Missing),
        }
    }

    pub(super) fn refresh_still_in_flight(&self, generation: u64, attempt: u64) -> bool {
        self.refresh_in_flight && self.generation == generation && self.refresh_attempt == attempt
    }

    pub(super) fn refresh_attempt_superseded(&self, attempt: u64) -> bool {
        self.refresh_attempt != attempt
    }

    pub(super) fn begin_refresh(
        &mut self,
        now_unix_ms: u64,
        renewal: CloudSessionRenewal,
    ) -> Result<RuntimeCloudSessionRefreshStart, RuntimeCloudSessionError> {
        let current = self.current_for_request(now_unix_ms);
        match renewal {
            CloudSessionRenewal::Forced => {}
            CloudSessionRenewal::Refused => {
                return current.map(RuntimeCloudSessionRefreshStart::Ready);
            }
            CloudSessionRenewal::WhenNeeded => {
                if let Ok(snapshot) = current {
                    return Ok(RuntimeCloudSessionRefreshStart::Ready(snapshot));
                }
            }
        }
        Ok(self.start_refresh())
    }

    fn start_refresh(&mut self) -> RuntimeCloudSessionRefreshStart {
        if self.refresh_in_flight {
            return RuntimeCloudSessionRefreshStart::InFlight {
                generation: self.generation,
                attempt: self.refresh_attempt,
            };
        }
        self.refresh_in_flight = true;
        self.last_refresh_error = None;
        self.refresh_attempt = self.refresh_attempt.saturating_add(1);
        RuntimeCloudSessionRefreshStart::Started {
            generation: self.generation,
            attempt: self.refresh_attempt,
        }
    }

    pub(super) fn finish_refresh(
        &mut self,
        generation: u64,
        result: Result<RuntimeCloudSessionCredential, RuntimeCloudSessionError>,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        if generation != self.generation {
            self.last_refresh_error = None;
            return Err(RuntimeCloudSessionError::StaleRefresh);
        }
        self.refresh_in_flight = false;
        let credential = match result {
            Ok(credential) => credential,
            Err(error) => {
                self.last_refresh_error = Some((generation, error));
                return Err(error);
            }
        };
        self.change_generation = self.change_generation.saturating_add(1);
        let snapshot = credential.snapshot(self.generation);
        self.current = Some(credential);
        self.last_refresh_error = None;
        Ok(snapshot)
    }

    pub(super) fn finish_refresh_for_route(
        &mut self,
        generation: u64,
        attempt: u64,
        route_identity: &RuntimeCloudSessionRouteIdentity,
        result: Result<RuntimeCloudSessionCredential, RuntimeCloudSessionError>,
    ) -> Result<RuntimeCloudSessionCredentialSnapshot, RuntimeCloudSessionError> {
        if generation != self.generation
            || attempt != self.refresh_attempt
            || !self.route_is_current(route_identity)
        {
            return Err(RuntimeCloudSessionError::StaleRefresh);
        }
        self.finish_refresh(generation, result)
    }

    pub(super) fn install_for_route(
        &mut self,
        route_identity: RuntimeCloudSessionRouteIdentity,
        credential: RuntimeCloudSessionCredential,
    ) {
        self.route_identity = Some(route_identity);
        self.current = Some(credential);
        self.refresh_in_flight = false;
        self.last_refresh_error = None;
        self.advance_fence();
    }

    pub(super) fn clear(&mut self) {
        self.current = None;
        self.refresh_in_flight = false;
        self.last_refresh_error = None;
        self.route_identity = None;
        self.advance_fence();
    }

    pub(super) fn matching_refresh_error(
        &self,
        generation: u64,
    ) -> Option<RuntimeCloudSessionError> {
        self.last_refresh_error
            .as_ref()
            .filter(|(error_generation, _)| *error_generation == generation)
            .map(|(_, error)| *error)
    }
}

impl std::fmt::Debug for CloudSessionState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CloudSessionState")
            .field("current", &self.current.as_ref().map(|_| "redacted"))
            .field("refresh_in_flight", &self.refresh_in_flight)
            .field("generation", &self.generation)
            .field("route_identity", &self.route_identity)
            .finish()
    }
}

#[cfg(feature = "test-support")]
pub mod cloud_state_program_fixture {
    use super::*;

    #[derive(Default)]
    pub struct RuntimeCloudStateFixture(CloudSessionState);

    impl std::fmt::Debug for RuntimeCloudStateFixture {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            std::fmt::Debug::fmt(&self.0, formatter)
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RuntimeCloudCredentialFixture(RuntimeCloudSessionCredentialSnapshot);

    pub struct RuntimeCloudBearerProbe<'a>(&'a RuntimeCloudSessionCredentialSnapshot);

    impl std::fmt::Debug for RuntimeCloudBearerProbe<'_> {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("RuntimeCloudBearerProbe(..)")
        }
    }

    impl PartialEq<String> for RuntimeCloudBearerProbe<'_> {
        fn eq(&self, other: &String) -> bool {
            self.0.bearer_for_request() == *other
        }
    }

    impl RuntimeCloudCredentialFixture {
        pub fn bearer_for_request(&self) -> RuntimeCloudBearerProbe<'_> {
            RuntimeCloudBearerProbe(&self.0)
        }
    }

    impl From<RuntimeCloudSessionCredentialSnapshot> for RuntimeCloudCredentialFixture {
        fn from(value: RuntimeCloudSessionCredentialSnapshot) -> Self {
            Self(value)
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RuntimeCloudRefreshFixtureStart {
        Ready(RuntimeCloudCredentialFixture),
        Started { generation: u64, attempt: u64 },
        InFlight { generation: u64, attempt: u64 },
    }

    impl From<RuntimeCloudSessionRefreshStart> for RuntimeCloudRefreshFixtureStart {
        fn from(value: RuntimeCloudSessionRefreshStart) -> Self {
            match value {
                RuntimeCloudSessionRefreshStart::Ready(snapshot) => Self::Ready(snapshot.into()),
                RuntimeCloudSessionRefreshStart::Started {
                    generation,
                    attempt,
                } => Self::Started {
                    generation,
                    attempt,
                },
                RuntimeCloudSessionRefreshStart::InFlight {
                    generation,
                    attempt,
                } => Self::InFlight {
                    generation,
                    attempt,
                },
            }
        }
    }

    impl RuntimeCloudStateFixture {
        pub fn generation(&self) -> u64 {
            self.0.generation()
        }
        pub fn usable_until_unix_ms(&self) -> Option<u64> {
            self.0.usable_until_unix_ms()
        }
        pub fn change_generation(&self) -> u64 {
            self.0.change_generation()
        }
        pub fn bind_route_identity(&mut self, route_identity: RuntimeCloudSessionRouteIdentity) {
            self.0.bind_route_identity(route_identity)
        }
        pub fn request_fence(
            &self,
            route_identity: &RuntimeCloudSessionRouteIdentity,
        ) -> Result<RuntimeCloudSessionRequestFence, RuntimeCloudSessionError> {
            self.0.request_fence(route_identity)
        }
        pub fn request_fence_is_current(&self, fence: &RuntimeCloudSessionRequestFence) -> bool {
            self.0.request_fence_is_current(fence)
        }
        pub fn route_is_current(&self, route_identity: &RuntimeCloudSessionRouteIdentity) -> bool {
            self.0.route_is_current(route_identity)
        }
        pub fn current_for_request(
            &self,
            now_unix_ms: u64,
        ) -> Result<RuntimeCloudCredentialFixture, RuntimeCloudSessionError> {
            self.0.current_for_request(now_unix_ms).map(Into::into)
        }
        pub fn refresh_still_in_flight(&self, generation: u64, attempt: u64) -> bool {
            self.0.refresh_still_in_flight(generation, attempt)
        }
        pub fn refresh_attempt_superseded(&self, attempt: u64) -> bool {
            self.0.refresh_attempt_superseded(attempt)
        }
        pub fn begin_refresh(
            &mut self,
            now_unix_ms: u64,
            renewal: CloudSessionRenewal,
        ) -> Result<RuntimeCloudRefreshFixtureStart, RuntimeCloudSessionError> {
            self.0.begin_refresh(now_unix_ms, renewal).map(Into::into)
        }
        pub fn finish_refresh(
            &mut self,
            generation: u64,
            result: Result<RuntimeCloudSessionCredential, RuntimeCloudSessionError>,
        ) -> Result<RuntimeCloudCredentialFixture, RuntimeCloudSessionError> {
            self.0.finish_refresh(generation, result).map(Into::into)
        }
        pub fn finish_refresh_for_route(
            &mut self,
            generation: u64,
            attempt: u64,
            route_identity: &RuntimeCloudSessionRouteIdentity,
            result: Result<RuntimeCloudSessionCredential, RuntimeCloudSessionError>,
        ) -> Result<RuntimeCloudCredentialFixture, RuntimeCloudSessionError> {
            self.0
                .finish_refresh_for_route(generation, attempt, route_identity, result)
                .map(Into::into)
        }
        pub fn install_for_route(
            &mut self,
            route_identity: RuntimeCloudSessionRouteIdentity,
            credential: RuntimeCloudSessionCredential,
        ) {
            self.0.install_for_route(route_identity, credential)
        }
        pub fn clear(&mut self) {
            self.0.clear()
        }
        pub fn matching_refresh_error(&self, generation: u64) -> Option<RuntimeCloudSessionError> {
            self.0.matching_refresh_error(generation)
        }
    }
}
