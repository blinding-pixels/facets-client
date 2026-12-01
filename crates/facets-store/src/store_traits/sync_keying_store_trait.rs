use crate::{
    NewAuthorityGrantProvenanceRecord, NewSyncAuthorityState, NewSyncOutboxItem, StoreError,
    StoredAuthorityGrantProvenanceRecord, StoredSyncAuthorityState, StoredSyncOutboxItem,
    TrustPinStoreError,
};
use crate::{
    NewDerivedSyncStreamEnrollment, NewSyncEpochTransition, NewSyncKeyingEpoch,
    NewSyncMlsGroupEpoch, ReceivedMlsAuthorityTransition, ReceivedMlsAuthorityTransitionOutcome,
    ReceivedMlsJoinerAuthorityBootstrap, StoredDerivedSyncStreamEnrollment,
    StoredSyncEpochTransition, StoredSyncKeyingEpoch, StoredSyncMlsGroupEpoch,
    StoredSyncMlsProcessedCommitEvidence,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SyncKeyingStateStore: Send {
    fn save_sync_mls_group_epoch(
        &mut self,
        group: NewSyncMlsGroupEpoch,
    ) -> Result<StoredSyncMlsGroupEpoch, StoreError>;

    fn load_sync_mls_group_epoch(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        epoch: u64,
    ) -> Result<Option<StoredSyncMlsGroupEpoch>, StoreError>;

    fn load_sync_mls_processed_commit_evidence(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<Option<StoredSyncMlsProcessedCommitEvidence>, StoreError>;

    fn load_applied_removal_frozen_heads(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        removal_epoch: u64,
    ) -> Result<Vec<facets_sync::ScopeFrozenRelayHead>, StoreError>;

    fn save_sync_keying_epoch(
        &mut self,
        epoch: NewSyncKeyingEpoch,
    ) -> Result<StoredSyncKeyingEpoch, StoreError>;

    fn load_sync_keying_epoch(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        epoch: u64,
    ) -> Result<Option<StoredSyncKeyingEpoch>, StoreError>;

    fn load_latest_sync_keying_epoch(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncKeyingEpoch>, StoreError>;

    fn enroll_derived_sync_stream(
        &mut self,
        enrollment: NewDerivedSyncStreamEnrollment,
    ) -> Result<StoredDerivedSyncStreamEnrollment, StoreError>;

    fn save_sync_keying_epoch_and_outbox_item(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        item: NewSyncOutboxItem,
    ) -> Result<(StoredSyncKeyingEpoch, StoredSyncOutboxItem), StoreError>;

    fn save_sync_keying_epoch_and_authority(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        authority: NewSyncAuthorityState,
    ) -> Result<(StoredSyncKeyingEpoch, StoredSyncAuthorityState), StoreError>;

    fn save_sync_keying_epoch_authority_and_outbox_item(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        authority: NewSyncAuthorityState,
        item: NewSyncOutboxItem,
    ) -> Result<
        (
            StoredSyncKeyingEpoch,
            StoredSyncAuthorityState,
            StoredSyncOutboxItem,
        ),
        StoreError,
    >;

    fn save_sync_keying_epoch_authority_outbox_item_and_grant_provenance(
        &mut self,
        epoch: NewSyncKeyingEpoch,
        authority: NewSyncAuthorityState,
        item: NewSyncOutboxItem,
        provenance: NewAuthorityGrantProvenanceRecord,
    ) -> Result<
        (
            StoredSyncKeyingEpoch,
            StoredSyncAuthorityState,
            StoredSyncOutboxItem,
            StoredAuthorityGrantProvenanceRecord,
        ),
        StoreError,
    >;

    fn save_sync_epoch_transition_with_derived_fanout(
        &mut self,
        transition: NewSyncEpochTransition,
    ) -> Result<StoredSyncEpochTransition, StoreError>;

    fn commit_received_mls_authority_transition_with_derived_fanout(
        &mut self,
        transition: ReceivedMlsAuthorityTransition,
    ) -> Result<ReceivedMlsAuthorityTransitionOutcome, TrustPinStoreError>;

    fn commit_received_mls_joiner_authority_bootstrap(
        &mut self,
        bootstrap: ReceivedMlsJoinerAuthorityBootstrap,
    ) -> Result<ReceivedMlsAuthorityTransitionOutcome, TrustPinStoreError>;
}
}
