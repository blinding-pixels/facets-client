use crate::{NewLocalAccountBootstrapRecord, StoredLocalAccountBootstrapRecord};
use crate::{SignedProviderCleanupRequest, StoreError, StoredAccountDeletionRequest};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait LocalAccountBootstrapStore: Send {
    fn save_local_account_bootstrap_record(
        &mut self,
        record: NewLocalAccountBootstrapRecord,
        expected: Option<&StoredLocalAccountBootstrapRecord>,
    ) -> Result<StoredLocalAccountBootstrapRecord, StoreError>;

    fn load_local_account_bootstrap_record(
        &mut self,
        facets_account_id: &str,
    ) -> Result<Option<StoredLocalAccountBootstrapRecord>, StoreError>;

    fn load_any_local_account_bootstrap_record(
        &mut self,
    ) -> Result<Option<StoredLocalAccountBootstrapRecord>, StoreError>;

    fn finish_first_run_step(
        &mut self,
        facets_account_id: &str,
        step: crate::FirstRunStep,
    ) -> Result<(), StoreError>;

    fn load_account_deletion_request(
        &mut self,
        facets_account_id: &str,
    ) -> Result<Option<StoredAccountDeletionRequest>, StoreError>;

    fn account_deletion_relay_step_due(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn account_backup_cleanup_due(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn request_account_deletion(
        &mut self,
        facets_account_id: &str,
        client_mutation_id: &facets_crypto::ClientMutationId,
        signed_backup_cleanup_request: SignedProviderCleanupRequest,
        requested_at_unix_ms: u64,
    ) -> Result<StoredAccountDeletionRequest, StoreError>;

    fn settle_account_deletion_step(
        &mut self,
        expected: &StoredAccountDeletionRequest,
        next_state: crate::AccountDeletionState,
        outcome: &str,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<StoredAccountDeletionRequest, StoreError>;

    fn record_account_deleted_owing_backup_cleanup(
        &mut self,
        expected: &StoredAccountDeletionRequest,
        outcome: &str,
        retired_at_unix_ms: u64,
        never_sent_rows: Option<facets_sync::RowSettlement>,
    ) -> Result<StoredAccountDeletionRequest, StoreError>;

    fn settle_owed_account_backup_cleanup(
        &mut self,
        expected: &StoredAccountDeletionRequest,
        complete: bool,
        outcome: &str,
        next_retry_unix_ms: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<StoredAccountDeletionRequest, StoreError>;

    fn settle_local_unlinked_owing_final_backup_sweep(
        &mut self,
        expected: &StoredAccountDeletionRequest,
        outcome: &str,
        now_unix_ms: u64,
    ) -> Result<StoredAccountDeletionRequest, StoreError>;

    fn record_owned_space_closure(
        &mut self,
        scope_id: &str,
        facets_account_id: &str,
        signed_closure_notice: &[u8],
        signed_cleanup_request: SignedProviderCleanupRequest,
    ) -> Result<crate::StoredOwnedSpaceClosure, StoreError>;

    fn list_owned_space_closures(
        &mut self,
        facets_account_id: &str,
    ) -> Result<Vec<crate::StoredOwnedSpaceClosure>, StoreError>;

    fn list_due_owned_space_cleanups(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<Vec<crate::StoredOwnedSpaceClosure>, StoreError>;

    fn mark_owned_space_closed(&mut self, scope_id: &str) -> Result<(), StoreError>;

    fn settle_owned_space_cleanup(
        &mut self,
        expected: &crate::StoredOwnedSpaceClosure,
        complete: bool,
        outcome: &str,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<(), StoreError>;

    fn load_account_recovery_relay_work(
        &mut self,
        facets_account_id: &str,
        kind: crate::AccountRecoveryRelayWorkKind,
    ) -> Result<Option<crate::StoredAccountRecoveryRelayWork>, StoreError>;

    fn account_recovery_relay_work_due(
        &mut self,
        facets_account_id: &str,
        kind: crate::AccountRecoveryRelayWorkKind,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn settle_account_recovery_relay_work(
        &mut self,
        facets_account_id: &str,
        kind: crate::AccountRecoveryRelayWorkKind,
        request_id: &str,
        state: crate::AccountRecoveryRelayWorkState,
        attempt_count: u64,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<(), StoreError>;

    fn reopen_refused_account_recovery_relay_work(&mut self) -> Result<(), StoreError>;

    fn record_recipient_join_attempt(&mut self, attempted_at_unix_ms: u64)
        -> Result<(), StoreError>;

    fn load_recipient_join_last_attempt(&mut self) -> Result<Option<u64>, StoreError>;

    fn schedule_recipient_join_poll(
        &mut self,
        next_attempt_unix_ms: Option<u64>,
    ) -> Result<(), StoreError>;

    fn load_device_retirement(&mut self) -> Result<Option<crate::DeviceRetirementReason>, StoreError>;

    fn device_retirement_in_effect(
        &mut self,
    ) -> Result<Option<crate::DeviceRetirementReason>, StoreError>;

    fn complete_device_handover(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn record_device_retirement(
        &mut self,
        facets_account_id: &str,
        reason: crate::DeviceRetirementReason,
        retired_at_unix_ms: u64,
        never_sent_rows: Option<facets_sync::RowSettlement>,
    ) -> Result<crate::DeviceRetirementReason, StoreError>;

    fn clear_relay_deleted_account_deletion_request(
        &mut self,
        facets_account_id: &str,
    ) -> Result<(), StoreError>;

    fn save_account_relay_billing_status(
        &mut self,
        status: crate::StoredAccountRelayBillingStatus,
        quota_parked_failure: &str,
    ) -> Result<bool, StoreError>;

    fn load_account_relay_billing_status(
        &mut self,
    ) -> Result<Option<crate::StoredAccountRelayBillingStatus>, StoreError>;

    fn mark_account_relay_billing_refresh_due(
        &mut self,
        observed_before_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn account_relay_billing_refresh_due(&mut self) -> Result<bool, StoreError>;
}
}
