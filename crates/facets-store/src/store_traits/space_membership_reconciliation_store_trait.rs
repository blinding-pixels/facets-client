use crate::StoreError;
use crate::{
    NewSpaceMembershipReconciliationJob, NewSpaceMembershipRelayRosterProjection,
    SpaceMembershipEpochTransition, SpaceMembershipReconciliationFailure,
    StoredSpaceMembershipReconciliationJob, StoredSpaceMembershipRelayRosterProjection,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SpaceMembershipReconciliationStore: Send {
    fn reset_queued_membership_intent_after_epoch_conflict(
        &mut self,
        job_id: &str,
    ) -> Result<(), StoreError>;

    fn reset_expired_space_admission_candidate(
        &mut self,
        job_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn local_publish_denied(
        &mut self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<bool, StoreError>;

    fn stage_space_membership_reconciliation_intent(
        &mut self,
        job: NewSpaceMembershipReconciliationJob,
        mutation: Option<crate::NewShellMutationLedgerEntry>,
    ) -> Result<StoredSpaceMembershipReconciliationJob, StoreError>;

    fn stage_space_membership_epoch_transition_candidate(
        &mut self,
        transition: SpaceMembershipEpochTransition,
    ) -> Result<(), StoreError>;

    fn another_membership_change_holds_space_epoch(
        &mut self,
        space_id: &facets_sync::SpaceId,
        client_mutation_id: &str,
    ) -> Result<bool, StoreError>;

    fn load_space_membership_epoch_transition_candidate(
        &mut self,
        job_id: &str,
    ) -> Result<Option<SpaceMembershipEpochTransition>, StoreError>;

    fn load_retained_authored_membership_commits(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<crate::RetainedAuthoredMembershipCommit>, StoreError>;

    fn staged_space_membership_commit_is_held(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        epoch: u64,
        commit_bytes: &[u8],
    ) -> Result<bool, StoreError>;

    fn refresh_space_membership_removal_manifest(
        &mut self,
        job_id: &str,
        removal_manifest_bytes: Vec<u8>,
    ) -> Result<(), StoreError>;

    fn promote_space_membership_epoch_transition_candidate(
        &mut self,
        job_id: &str,
        control_relay_sequence: u64,
    ) -> Result<crate::StoredSyncEpochTransition, StoreError>;

    fn terminalize_space_membership_epoch_transition_candidate(
        &mut self,
        job_id: &str,
        failure: SpaceMembershipReconciliationFailure,
    ) -> Result<(), StoreError>;

    fn start_space_membership_job_send(
        &mut self,
        job_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn space_membership_job_send_started(&mut self, job_id: &str) -> Result<bool, StoreError>;

    fn claim_next_space_membership_reconciliation_job(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<StoredSpaceMembershipReconciliationJob>, StoreError>;

    fn mark_space_membership_reconciliation_accepted(
        &mut self,
        job_id: &str,
    ) -> Result<(), StoreError>;

    fn mark_space_membership_reconciliation_retryable_failure(
        &mut self,
        job_id: &str,
        failure: SpaceMembershipReconciliationFailure,
    ) -> Result<(), StoreError>;

    fn mark_space_membership_reconciliation_terminal_failure(
        &mut self,
        job_id: &str,
        failure: SpaceMembershipReconciliationFailure,
    ) -> Result<(), StoreError>;

    fn mark_space_membership_reconciliation_waiting(
        &mut self,
        job_id: &str,
        error_class: &str,
        wait_kind: &str,
    ) -> Result<(), StoreError>;

    fn list_space_membership_reconciliation_jobs(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<StoredSpaceMembershipReconciliationJob>, StoreError>;

    fn upsert_space_membership_relay_roster_projection(
        &mut self,
        projection: NewSpaceMembershipRelayRosterProjection,
    ) -> Result<StoredSpaceMembershipRelayRosterProjection, StoreError>;

    fn load_space_membership_relay_roster_projection(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Option<StoredSpaceMembershipRelayRosterProjection>, StoreError>;
}
}

crate::store_traits::unavailable_store::fail_closed_store_trait! {
#[cfg(any(test, feature = "test-support"))]
pub trait SpaceMembershipReconciliationTestStore: Send {
    fn test_fixture_insert_space_membership_reconciliation_job(
        &mut self,
        job: NewSpaceMembershipReconciliationJob,
    ) -> Result<StoredSpaceMembershipReconciliationJob, StoreError>;

    fn test_fixture_duplicate_sync_outbox_control_for_epoch(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<(), StoreError>;

    fn test_fixture_discard_unpublishable_space_work(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        scope_id: & facets_sync :: ScopeId,
    ) -> Result<(), StoreError>;
}
}
