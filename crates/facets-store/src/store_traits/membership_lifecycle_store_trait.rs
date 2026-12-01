use crate::StoreError;
use crate::{
    FreshRejoinAdmissionPreparation, FreshRejoinAdmissionPreparationOutcome,
    LocalRemovalPendingTransition, LocalSelfRemovalTransition, LocalSpaceClosureTransition,
    MembershipLifecycleMilestone, MembershipLifecycleObserverRole, NewMembershipLifecycleEvidence,
    ScopeClosedNoticeSettlement, SpaceClosureOutcome, StoredMembershipLifecycleEvidence,
    StoredScopeClosedNotice,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait MembershipLifecycleEvidenceStore: Send {
    fn record_membership_lifecycle_evidence(
        &mut self,
        evidence: NewMembershipLifecycleEvidence,
    ) -> Result<StoredMembershipLifecycleEvidence, StoreError>;

    fn list_membership_lifecycle_evidence(
        &mut self,
    ) -> Result<Vec<StoredMembershipLifecycleEvidence>, StoreError>;

    fn advance_membership_lifecycle_for_space_epoch(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        admitted_at_epoch: u64,
        observer_role: MembershipLifecycleObserverRole,
        milestone: MembershipLifecycleMilestone,
    ) -> Result<u64, StoreError>;

    fn list_stalled_membership_lifecycle_evidence(
        &mut self,
        updated_before_unix_ms: u64,
    ) -> Result<Vec<StoredMembershipLifecycleEvidence>, StoreError>;
}
}

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait MembershipLifecycleStore: Send {
    fn next_scope_closed_notice(
        &mut self,
        owner_account_id: &str,
    ) -> Result<Option<StoredScopeClosedNotice>, StoreError>;
    fn next_due_scope_closed_notice(
        &mut self,
        owner_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<Option<StoredScopeClosedNotice>, StoreError>;
    fn store_scope_closed_notice(
        &mut self,
        owner_account_id: &str,
        space_id: & facets_sync :: SpaceId,
        bytes: &[u8],
    ) -> Result<(), StoreError>;
    fn settle_scope_closed_notice(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        bytes: &[u8],
        settlement: ScopeClosedNoticeSettlement,
    ) -> Result<(), StoreError>;

    fn mark_local_removal_pending(
        &mut self,
        transition: LocalRemovalPendingTransition,
    ) -> Result<(), StoreError>;

    fn apply_local_self_removal(
        &mut self,
        transition: LocalSelfRemovalTransition,
    ) -> Result<(), StoreError>;

    fn apply_local_space_closure(
        &mut self,
        transition: LocalSpaceClosureTransition,
    ) -> Result<SpaceClosureOutcome, StoreError>;

    fn record_received_space_closure(
        &mut self,
        transition: LocalSelfRemovalTransition,
        stream_id: &str,
        evidence: crate::StoredSyncMlsProcessedCommitEvidence,
    ) -> Result<(), StoreError>;

    fn prepare_fresh_rejoin_admission(
        &mut self,
        preparation: FreshRejoinAdmissionPreparation,
    ) -> Result<FreshRejoinAdmissionPreparationOutcome, StoreError>;
}
}
