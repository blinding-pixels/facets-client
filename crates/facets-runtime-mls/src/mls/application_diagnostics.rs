use super::{MlsRuntimeHost, RuntimeMls};
use std::collections::VecDeque;
use std::hash::{BuildHasher, Hash, RandomState};

use crate::diagnostics::RuntimeOpenMlsApplicationDiagnostic;

const MAX_TRACKED_CANONICAL_GROUPS: usize = 64;

pub use facets_runtime_foundation::runtime_foundation::mls_diagnostic_attempt::OpenMlsApplicationDiagnosticAttempt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PersistedAttempt {
    group_token: (u64, u64),
    stream_token: (u64, u64),
    diagnostic_ordinal: u64,
    stream_role: &'static str,
}

pub struct OpenMlsApplicationDiagnosticObserver {
    first_token_state: RandomState,
    second_token_state: RandomState,
    next_diagnostic_ordinal: u64,
    recent_persisted_attempts: VecDeque<PersistedAttempt>,
}

impl Default for OpenMlsApplicationDiagnosticObserver {
    fn default() -> Self {
        Self {
            first_token_state: RandomState::new(),
            second_token_state: RandomState::new(),
            next_diagnostic_ordinal: 1,
            recent_persisted_attempts: VecDeque::with_capacity(MAX_TRACKED_CANONICAL_GROUPS),
        }
    }
}

impl OpenMlsApplicationDiagnosticObserver {
    fn attempt(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        public_epoch: u64,
        loaded_canonical_epoch: u64,
    ) -> OpenMlsApplicationDiagnosticAttempt {
        OpenMlsApplicationDiagnosticAttempt {
            group_token: self.token(&scope_id),
            stream_token: self.token(&(scope_id, stream_id)),
            application_semantic: "unclassified",
            stream_role: if stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID {
                "canonical-root"
            } else {
                "derived-product"
            },
            public_epoch_relation: if public_epoch == loaded_canonical_epoch {
                "same"
            } else {
                "mismatched"
            },
        }
    }

    fn persisted(
        &mut self,
        attempt: OpenMlsApplicationDiagnosticAttempt,
    ) -> RuntimeOpenMlsApplicationDiagnostic {
        let event = self.terminal_event(attempt, "persisted", true, None);
        self.recent_persisted_attempts
            .retain(|prior| prior.group_token != attempt.group_token);
        if self.recent_persisted_attempts.len() == MAX_TRACKED_CANONICAL_GROUPS {
            self.recent_persisted_attempts.pop_front();
        }
        self.recent_persisted_attempts.push_back(PersistedAttempt {
            group_token: attempt.group_token,
            stream_token: attempt.stream_token,
            diagnostic_ordinal: event.diagnostic_ordinal,
            stream_role: attempt.stream_role,
        });
        event
    }

    fn rejected(
        &mut self,
        attempt: OpenMlsApplicationDiagnosticAttempt,
        rejection_code: &'static str,
    ) -> RuntimeOpenMlsApplicationDiagnostic {
        self.terminal_event(attempt, "rejected", false, Some(rejection_code))
    }

    fn terminal_event(
        &mut self,
        attempt: OpenMlsApplicationDiagnosticAttempt,
        status: &'static str,
        shared_group_state_persisted: bool,
        rejection_code: Option<&'static str>,
    ) -> RuntimeOpenMlsApplicationDiagnostic {
        let prior = self
            .recent_persisted_attempts
            .iter()
            .rev()
            .find(|prior| prior.group_token == attempt.group_token)
            .copied();
        let diagnostic_ordinal = self.next_diagnostic_ordinal;
        self.next_diagnostic_ordinal = self.next_diagnostic_ordinal.saturating_add(1);
        RuntimeOpenMlsApplicationDiagnostic {
            status,
            diagnostic_ordinal,
            application_semantic: attempt.application_semantic,
            stream_role: attempt.stream_role,
            public_epoch_relation: attempt.public_epoch_relation,
            shared_group_state_persisted,
            rejection_code,
            prior_persisted_diagnostic_ordinal: prior.map(|prior| prior.diagnostic_ordinal),
            prior_persisted_stream_relation: prior.map(|prior| {
                if prior.stream_token == attempt.stream_token {
                    "same-stream"
                } else {
                    "different-stream"
                }
            }),
            prior_persisted_stream_role: prior.map(|prior| prior.stream_role),
        }
    }

    fn token<T: Hash + ?Sized>(&self, value: &T) -> (u64, u64) {
        (
            hash_with_state(&self.first_token_state, value),
            hash_with_state(&self.second_token_state, value),
        )
    }
}

fn hash_with_state<T: Hash + ?Sized>(state: &RandomState, value: &T) -> u64 {
    state.hash_one(value)
}

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn openmls_application_diagnostic_attempt(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        public_epoch: u64,
        loaded_canonical_epoch: u64,
    ) -> Option<OpenMlsApplicationDiagnosticAttempt> {
        let observer = self
            .openmls_application_diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Some(observer.attempt(scope_id, stream_id, public_epoch, loaded_canonical_epoch))
    }

    pub fn record_openmls_application_persisted(
        &self,
        attempt: Option<OpenMlsApplicationDiagnosticAttempt>,
    ) {
        let Some(attempt) = attempt else {
            return;
        };
        let event = self
            .openmls_application_diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .persisted(attempt);
        self.diagnostics.record_runtime_openmls_application(event);
    }

    pub(crate) fn record_openmls_application_rejected(
        &self,
        attempt: Option<OpenMlsApplicationDiagnosticAttempt>,
        rejection_code: &'static str,
    ) {
        let Some(attempt) = attempt else {
            return;
        };
        let event = self
            .openmls_application_diagnostics
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .rejected(attempt, rejection_code);
        self.diagnostics.record_runtime_openmls_application(event);
    }
}
