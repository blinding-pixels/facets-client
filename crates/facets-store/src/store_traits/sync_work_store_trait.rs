use crate::StoreError;
use crate::{ScopedSyncWorkObservation, SyncWorkItemObservation, UnsentSyncWorkSummary};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SyncWorkObservationStore: Send {
    fn next_sync_work_attention_unix_ms(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError>;

    fn next_sync_work_attention_after_unix_ms(
        &mut self,
        now_unix_ms: u64,
        after_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError>;

    fn summarize_unsent_sync_work(&mut self) -> Result<UnsentSyncWorkSummary, StoreError>;

    fn load_sync_step_retry(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
    ) -> Result<Option<crate::StoredSyncStepRetry>, StoreError>;

    fn sync_step_retry_waiting(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn next_sync_step_retry_due_unix_ms(
        &mut self,
        kind: crate::SyncStepKind,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError>;

    fn clear_due_sync_step_retries(
        &mut self,
        kind: crate::SyncStepKind,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn list_sync_step_retry_keys(
        &mut self,
        kind: crate::SyncStepKind,
    ) -> Result<Vec<String>, StoreError>;

    fn save_sync_step_retry(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
        attempt_count: u64,
        next_attempt_unix_ms: Option<u64>,
    ) -> Result<(), StoreError>;

    fn mark_account_checks_owed(
        &mut self,
        checks: &[crate::AccountCheck],
    ) -> Result<(), StoreError>;

    fn mark_account_records_owed(
        &mut self,
        kinds: &[facets_crypto::AccountSealedRecordKind],
    ) -> Result<(), StoreError>;

    fn clear_sync_step_retry(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
    ) -> Result<(), StoreError>;

    fn settle_owed_sync_step(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
        owed_mark: u64,
        repeat_at_unix_ms: Option<u64>,
    ) -> Result<bool, StoreError>;

    fn settle_published_account_record(
        &mut self,
        key: &str,
        owed_mark: u64,
    ) -> Result<bool, StoreError>;

    fn observe_scoped_sync_work(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        document_stream_id: &str,
        space_id: & facets_sync :: SpaceId,
        now_unix_ms: u64,
    ) -> Result<ScopedSyncWorkObservation, StoreError>;

    fn record_sync_lane_exchange_failure(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        report: facets_sync::AttemptReport,
        relay_retry_after_ms: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError>;

    fn clear_sync_lane_exchange_attempts(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: Option<&str>,
    ) -> Result<(), StoreError>;

    fn load_sync_lane_next_exchange_attempt_unix_ms(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<u64>, StoreError>;

    fn observe_invite_relay_package_upload_work_without_active_space_grant(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<SyncWorkItemObservation>, StoreError>;
}
}
