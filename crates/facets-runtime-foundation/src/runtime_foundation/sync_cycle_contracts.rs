use crate::RuntimeSyncStartError;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RuntimeSyncCycleKey {
    scope_id: facets_sync::ScopeId,
    stream_id: String,
}

impl RuntimeSyncCycleKey {
    pub fn scope_id(&self) -> &facets_sync::ScopeId {
        &self.scope_id
    }
    pub fn stream_id(&self) -> &str {
        &self.stream_id
    }

    pub fn new(scope_id: facets_sync::ScopeId, stream_id: impl Into<String>) -> Self {
        Self {
            scope_id,
            stream_id: stream_id.into(),
        }
    }
}

use facets_crypto::validate_openmls_persisted_epoch;
use facets_crypto::OpenMlsPersistedEpoch;
pub fn validate_openmls_replay_guard_locator(
    diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    persisted_epoch: &OpenMlsPersistedEpoch,
    expected_scope_id: &facets_sync::ScopeId,
    expected_stream_id: &str,
    expected_mls_epoch: u64,
) -> Result<(), RuntimeSyncStartError> {
    if persisted_epoch.scope_id != *expected_scope_id
        || persisted_epoch.stream_id != expected_stream_id
        || persisted_epoch.epoch != expected_mls_epoch
    {
        return Err(RuntimeSyncStartError::SpaceGrantMismatch);
    }
    validate_openmls_persisted_epoch(persisted_epoch).map_err(|error| {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::SECURITY_REPLAY_FALLBACK_KEYING_VALIDATE,
            crate::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
        RuntimeSyncStartError::SyncKeyingStateMismatch
    })?;
    Ok(())
}

pub struct ClaimedOutboxEpochReauthorContext {
    pub outbox_id: u64,
    pub scope_id: facets_sync::ScopeId,
    pub carrier_epoch: u64,
    pub envelope_kind: facets_crypto::EnvelopeKind,
    pub logical_stream_id: Option<String>,
    pub local_update_sequence: Option<u64>,
    pub author_device_id: Option<String>,
    pub published_relay_sequence: Option<u64>,
    pub pending_payload_present: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileTreeOperationEpochResign {
    Resigned(facets_store::FileTreeOperationReseal),
    Cancelled,
}

impl From<&facets_store::StoredSyncOutboxItem> for ClaimedOutboxEpochReauthorContext {
    fn from(claimed: &facets_store::StoredSyncOutboxItem) -> Self {
        Self {
            outbox_id: claimed.outbox_id,
            scope_id: claimed.authorship.envelope().scope_id.clone(),
            carrier_epoch: claimed.authorship.envelope().epoch,
            envelope_kind: claimed.authorship.envelope().kind,
            logical_stream_id: claimed.native_logical_stream_id.clone(),
            local_update_sequence: claimed.local_update_sequence,
            author_device_id: claimed.author_device_id.clone(),
            published_relay_sequence: claimed.published_relay_sequence,
            pending_payload_present: claimed.authorship.is_pending(),
        }
    }
}

use facets_sync::{RelayClientError, SpaceMembershipReconciliationResponse};
use std::{future::Future, pin::Pin};
pub type MembershipReconciliationFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, RelayClientError>> + Send + 'a>>;

pub fn reconciliation_response_diagnostic_status(
    response: &SpaceMembershipReconciliationResponse,
) -> &'static str {
    match response.status {
        facets_sync::SpaceMembershipReconciliationStatus::Accepted => "accepted",
        facets_sync::SpaceMembershipReconciliationStatus::Duplicate => "duplicate",
    }
}
