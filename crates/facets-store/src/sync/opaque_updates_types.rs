use facets_sync::ScopeId;

use crate::StoreError;

#[derive(Clone, PartialEq, Eq)]
pub struct NewOpaqueUpdate {
    pub scope_id: ScopeId,
    pub stream_id: String,
    pub expected_after_sequence: Option<u64>,
    pub update_bytes: Vec<u8>,
    pub origin_id: Option<String>,
}

impl std::fmt::Debug for NewOpaqueUpdate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewOpaqueUpdate")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("expected_after_sequence", &self.expected_after_sequence)
            .field("update_bytes", &"redacted")
            .field("origin_id", &self.origin_id)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct BootstrapOpaqueSnapshot {
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub remote_sequence: u64,
    pub update_bytes: Vec<u8>,
    pub origin_id: Option<String>,
}

impl BootstrapOpaqueSnapshot {
    pub(crate) fn validate(&self) -> Result<(), StoreError> {
        crate::validate_locator(&self.scope_id, &self.stream_id)?;
        if self.remote_sequence == 0 {
            return Err(StoreError::NumericRange {
                field:
                    crate::StoreNumericField::SyncOpaqueUpdatesTypesValidateCheckSelfRemoteSequence,
                prior_cause: None,
            });
        }
        if self.update_bytes.is_empty() {
            return Err(StoreError::EmptyUpdate);
        }
        Ok(())
    }
}

impl std::fmt::Debug for BootstrapOpaqueSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("BootstrapOpaqueSnapshot")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("remote_sequence", &self.remote_sequence)
            .field("update_bytes", &"redacted")
            .field("origin_id", &self.origin_id)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct StoredOpaqueUpdate {
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub sequence: u64,
    pub update_bytes: Vec<u8>,
    pub origin_id: Option<String>,
    pub stored_at_unix_ms: u64,
    pub checkpoint_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueUpdateShape {
    pub sequence: u64,
    pub update_len: u64,
}

impl StoredOpaqueUpdate {
    pub fn shape(&self) -> OpaqueUpdateShape {
        OpaqueUpdateShape {
            sequence: self.sequence,
            update_len: self.update_bytes.len() as u64,
        }
    }
}

impl std::fmt::Debug for StoredOpaqueUpdate {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredOpaqueUpdate")
            .field("scope_id", &self.scope_id)
            .field("stream_id", &self.stream_id)
            .field("sequence", &self.sequence)
            .field("update_bytes", &"redacted")
            .field("origin_id", &self.origin_id)
            .field("stored_at_unix_ms", &self.stored_at_unix_ms)
            .field("checkpoint_id", &self.checkpoint_id)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct ComposedYdocState {
    pub state: Option<Vec<u8>>,
    pub latest_sequence: Option<u64>,
    pub latest_stored_at_unix_ms: Option<u64>,
    pub writer_client_id: u64,
}

impl std::fmt::Debug for ComposedYdocState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ComposedYdocState")
            .field("state", &self.state.as_ref().map(|_| "redacted"))
            .field("latest_sequence", &self.latest_sequence)
            .field("latest_stored_at_unix_ms", &self.latest_stored_at_unix_ms)
            .field("writer_client_id", &self.writer_client_id)
            .finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpaqueUpdateAppendStatus {
    Applied,
    Replayed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdempotentOpaqueUpdateAppend {
    pub status: OpaqueUpdateAppendStatus,
    pub update: StoredOpaqueUpdate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueUpdateCompactionCandidate {
    pub covered_through_sequence: u64,
    pub required_update_set_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueUpdateCompactionState {
    pub persisted_updates_since_baseline: u64,
    pub candidate: Option<OpaqueUpdateCompactionCandidate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueUpdateCompactionView {
    pub updates: Vec<StoredOpaqueUpdate>,
    pub state: OpaqueUpdateCompactionState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueUpdateCompaction {
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpaqueUpdateCompactionStatus {
    Applied,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueUpdateCompositionQuarantine {
    pub composition_failure: Option<crate::StoreError>,
    pub scope_id: facets_sync::ScopeId,
    pub stream_id: String,
    pub sequence: u64,
    pub reason: Option<&'static str>,
    pub failed_attempts: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpaqueUpdateCompactionReport {
    NotDue,
    Applied(OpaqueUpdateCompactionOutcome),
    QuarantinedComposition(OpaqueUpdateCompositionQuarantine),
}

impl OpaqueUpdateCompactionReport {
    pub fn applied_outcome(self) -> Option<OpaqueUpdateCompactionOutcome> {
        match self {
            Self::Applied(outcome) => Some(outcome),
            Self::NotDue | Self::QuarantinedComposition(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpaqueUpdateCompactionOutcome {
    pub status: OpaqueUpdateCompactionStatus,
    pub baseline: StoredOpaqueUpdate,
    pub latest: StoredOpaqueUpdate,
    pub deleted_update_count: u64,
    pub retained_outbox_update_count: u64,
}

#[derive(PartialEq, Eq)]
pub struct ReceivedMlsOpaqueUpdate {
    pub state: crate::ReceivedMlsApplicationState,
    pub update: NewOpaqueUpdate,
}

#[cfg(test)]
mod tests {
    use super::{NewOpaqueUpdate, StoredOpaqueUpdate};

    const PLAINTEXT_SENTINEL: &[u8] = b"opaque-body-plaintext-sentinel-must-not-render";

    #[test]
    fn opaque_update_debug_redacts_body_bytes_and_keeps_coordinates() {
        let new_update = NewOpaqueUpdate {
            scope_id: "scope-a".into(),
            stream_id: "stream-a".to_string(),
            expected_after_sequence: Some(7),
            update_bytes: PLAINTEXT_SENTINEL.to_vec(),
            origin_id: Some("origin-a".to_string()),
        };
        let stored_update = StoredOpaqueUpdate {
            scope_id: "scope-a".into(),
            stream_id: "stream-a".to_string(),
            sequence: 8,
            update_bytes: PLAINTEXT_SENTINEL.to_vec(),
            origin_id: Some("origin-a".to_string()),
            stored_at_unix_ms: 1_700_000_000,
            checkpoint_id: "checkpoint-a".to_string(),
        };

        for debug in [format!("{new_update:?}"), format!("{stored_update:?}")] {
            assert!(
                !debug
                    .as_bytes()
                    .windows(PLAINTEXT_SENTINEL.len())
                    .any(|window| window == PLAINTEXT_SENTINEL),
                "opaque body plaintext must never render through Debug: {debug}"
            );
            assert!(
                debug.contains("redacted"),
                "body field must show a redaction marker: {debug}"
            );
            assert!(
                debug.contains("scope-a"),
                "non-secret coordinates must survive: {debug}"
            );
        }
    }
}
