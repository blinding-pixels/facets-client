use crate::StoreError;
use crate::{DocumentBaselineEpochAuthorBinding, NewSyncAuthorityState, StoredSyncAuthorityState};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SyncAuthorityStore: Send {
    fn save_sync_authority_state(
        &mut self,
        authority: NewSyncAuthorityState,
    ) -> Result<StoredSyncAuthorityState, StoreError>;

    fn load_sync_authority_state(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncAuthorityState>, StoreError>;
    fn load_sync_accepted_cursor_sequence(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<u64>, StoreError>;

    fn load_document_baseline_epoch_author_binding(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        native_stream_id: &str,
    ) -> Result<Option<DocumentBaselineEpochAuthorBinding>, StoreError>;

    fn load_document_lane_authority_view(
        &mut self,
        vault_id: &str,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<crate::DocumentLaneAuthorityView>, StoreError>;

    #[cfg(any(test, feature = "test-support"))]
    fn seed_document_baseline_epoch_author_binding_for_test(
        &mut self,
        _scope_id: & facets_sync :: ScopeId,
        _native_stream_id: &str,
        _binding: DocumentBaselineEpochAuthorBinding,
    ) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable { cause: crate::StoreUnavailableCause::Direct, prior_cause: None })
    }

    fn update_sync_accepted_cursor_sequence(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        expected_epoch: u64,
        sequence: u64,
    ) -> Result<(), StoreError>;

    fn load_sync_relay_history_generation(
        &mut self,
        _scope_id: & facets_sync :: ScopeId,
        _stream_id: &str,
    ) -> Result<Option<String>, StoreError> {
        Ok(None)
    }

    fn save_sync_relay_history_generation(
        &mut self,
        _scope_id: & facets_sync :: ScopeId,
        _stream_id: &str,
        _history_generation: &str,
    ) -> Result<(), StoreError> {
        Ok(())
    }

    fn load_relay_history_token(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<crate::RelayHistoryToken, StoreError>;

    fn stage_relay_row_identities(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        fetched_rows: &[(u64, String)],
    ) -> Result<(), StoreError>;

    fn record_relay_history_stop(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        kind: crate::RelayHistoryStopKind,
        stopped_at_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn clear_relay_history_stop(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        kind: crate::RelayHistoryStopKind,
    ) -> Result<(), StoreError>;

    fn load_relay_history_stops(&mut self) -> Result<Vec<crate::RelayHistoryStop>, StoreError>;

    fn reanchor_relay_history(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        restored_from_generation: &str,
        history_generation: &str,
        restored_head_relay_sequence: u64,
    ) -> Result<crate::RelayHistoryReanchor, StoreError>;
}
}
