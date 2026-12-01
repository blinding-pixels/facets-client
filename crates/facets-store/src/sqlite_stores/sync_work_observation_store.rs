use crate::{
    clear_sync_lane_exchange_attempts_in_connection,
    load_sync_lane_next_exchange_attempt_unix_ms_from_connection,
    next_sync_work_attention_unix_ms_from_connection,
    observe_invite_relay_package_upload_work_without_active_space_grant_from_connection,
    observe_scoped_sync_work_from_connection, record_sync_lane_exchange_failure_in_connection,
    summarize_unsent_sync_work_from_connection, ScopedSyncWorkObservation, StoreError,
    SyncWorkItemObservation, SyncWorkObservationStore, UnsentSyncWorkSummary,
};

use super::SqlcipherLocalUpdateStore;

impl SyncWorkObservationStore for SqlcipherLocalUpdateStore {
    fn next_sync_work_attention_unix_ms(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        next_sync_work_attention_unix_ms_from_connection(&self.connection, now_unix_ms, None)
    }

    fn next_sync_work_attention_after_unix_ms(
        &mut self,
        now_unix_ms: u64,
        after_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        next_sync_work_attention_unix_ms_from_connection(
            &self.connection,
            now_unix_ms,
            Some(after_unix_ms),
        )
    }

    fn load_sync_step_retry(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
    ) -> Result<Option<crate::StoredSyncStepRetry>, StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::load_sync_step_retry_from_connection(
            &self.connection,
            kind,
            key,
        )
    }

    fn sync_step_retry_waiting(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::sync_step_retry_waiting_from_connection(
            &self.connection,
            kind,
            key,
            now_unix_ms,
        )
    }

    fn next_sync_step_retry_due_unix_ms(
        &mut self,
        kind: crate::SyncStepKind,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::next_sync_step_retry_due_from_connection(
            &self.connection,
            kind,
            now_unix_ms,
        )
    }

    fn clear_due_sync_step_retries(
        &mut self,
        kind: crate::SyncStepKind,
        now_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::clear_due_sync_step_retries_in_connection(
            &self.connection,
            kind,
            now_unix_ms,
        )
    }

    fn list_sync_step_retry_keys(
        &mut self,
        kind: crate::SyncStepKind,
    ) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::list_sync_step_retry_keys_from_connection(
            &self.connection,
            kind,
        )
    }

    fn save_sync_step_retry(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
        attempt_count: u64,
        next_attempt_unix_ms: Option<u64>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::save_sync_step_retry_in_connection(
            &self.connection,
            kind,
            key,
            attempt_count,
            next_attempt_unix_ms,
        )
    }

    fn mark_account_checks_owed(
        &mut self,
        checks: &[crate::AccountCheck],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        super::sync_step_retry_store::mark_account_checks_owed_in_connection(&transaction, checks)?;
        transaction.commit()?;
        Ok(())
    }

    fn mark_account_records_owed(
        &mut self,
        kinds: &[facets_crypto::AccountSealedRecordKind],
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let transaction = self
            .connection
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        for kind in kinds {
            super::sync_step_retry_store::mark_account_record_check_owed_in_connection(
                &transaction,
                *kind,
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn clear_sync_step_retry(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::clear_unmarked_sync_step_retry_in_connection(
            &self.connection,
            kind,
            key,
        )
    }

    fn settle_owed_sync_step(
        &mut self,
        kind: crate::SyncStepKind,
        key: &str,
        owed_mark: u64,
        repeat_at_unix_ms: Option<u64>,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        super::sync_step_retry_store::settle_owed_sync_step_in_connection(
            &self.connection,
            kind,
            key,
            owed_mark,
            repeat_at_unix_ms,
        )
    }

    fn settle_published_account_record(
        &mut self,
        key: &str,
        owed_mark: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        let transaction = self.connection.transaction()?;
        let wakes_own_phones =
            super::sync_step_retry_store::account_record_wakes_own_phones_in_connection(
                &transaction,
                key,
            )?;
        let settled = super::sync_step_retry_store::settle_owed_sync_step_in_connection(
            &transaction,
            crate::SyncStepKind::AccountSealedRecord,
            key,
            owed_mark,
            None,
        )?;
        if wakes_own_phones {
            crate::sync::owe_own_push_wake_in_connection(&transaction)?;
        }
        transaction.commit()?;
        Ok(settled)
    }

    fn summarize_unsent_sync_work(&mut self) -> Result<UnsentSyncWorkSummary, StoreError> {
        measure_store_call!();
        summarize_unsent_sync_work_from_connection(&self.connection)
    }

    fn observe_scoped_sync_work(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        document_stream_id: &str,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<ScopedSyncWorkObservation, StoreError> {
        measure_store_call!();
        observe_scoped_sync_work_from_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            document_stream_id,
            space_id,
            now_unix_ms,
        )
    }

    fn record_sync_lane_exchange_failure(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        report: facets_sync::AttemptReport,
        relay_retry_after_ms: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        record_sync_lane_exchange_failure_in_connection(
            &mut self.connection,
            scope_id,
            stream_id,
            report,
            relay_retry_after_ms,
            now_unix_ms,
        )
    }

    fn clear_sync_lane_exchange_attempts(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: Option<&str>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        clear_sync_lane_exchange_attempts_in_connection(&self.connection, scope_id, stream_id)
    }

    fn load_sync_lane_next_exchange_attempt_unix_ms(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        load_sync_lane_next_exchange_attempt_unix_ms_from_connection(
            &self.connection,
            scope_id,
            stream_id,
        )
    }

    fn observe_invite_relay_package_upload_work_without_active_space_grant(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<SyncWorkItemObservation>, StoreError> {
        measure_store_call!();
        observe_invite_relay_package_upload_work_without_active_space_grant_from_connection(
            &self.connection,
            now_unix_ms,
        )
    }
}
