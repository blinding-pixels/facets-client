use crate::StoreError;
use crate::{
    NewSyncOutboxItem, PublishedEnvelopeReplayReceiptOutcome,
    ReplayedDocumentLanePublicationOutcome, StoredSyncOutboxItem,
    SyncOutboxDocumentAuthoringOutcome, SyncOutboxNativeAuthoringOutcome, SyncOutboxPruneReport,
    SyncOutboxStreamState, DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID,
};
use facets_sync::SyncEnvelope;

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SyncOutboxStore: Send {
    fn load_document_route_cursor(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
    ) -> Result<Option<crate::DocumentRouteCursor>, StoreError>;

    fn document_lane_holds_whole_group_before_epoch(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
    ) -> Result<bool, StoreError>;

    fn own_publications_fill_relay_range(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        after_relay_sequence: u64,
        through_relay_sequence: u64,
    ) -> Result<bool, StoreError>;

    fn own_native_publication_confirmed(
        &mut self,
        publication: &crate::OwnNativePublication<'_>,
    ) -> Result<bool, StoreError>;

    fn load_document_route_resume_sequence(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
    ) -> Result<Option<u64>, StoreError>;

    fn load_complete_document_route_part_groups(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
    ) -> Result<Vec<crate::DocumentRoutePartGroup>, StoreError>;

    fn commit_document_route_receipt(
        &mut self,
        receipt: crate::DocumentRouteReceipt,
    ) -> Result<crate::DocumentRouteReceiptCommitOutcome, StoreError>;

    fn commit_unverified_document_route_refusal(
        &mut self,
        receipt: crate::DocumentRouteReceipt,
    ) -> Result<crate::DocumentRouteReceiptCommitOutcome, StoreError>;

    fn commit_received_document_route_body(
        &mut self,
        body: crate::ReceivedDocumentRouteBody,
    ) -> Result<crate::ReceivedDocumentRouteOutcome, StoreError>;

    fn settle_document_route_multipart_for_arrival(
        &mut self,
        settlement: crate::DocumentRouteMultipartSettlement,
    ) -> Result<crate::DocumentRouteMultipartSettlementOutcome, StoreError>;

    fn append_sync_outbox_item(
        &mut self,
        item: NewSyncOutboxItem,
    ) -> Result<StoredSyncOutboxItem, StoreError>;

    fn load_sync_outbox_stream_state(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<SyncOutboxStreamState, StoreError>;

    fn next_document_lane_sequence(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        author_device_id: &str,
    ) -> Result<u64, StoreError>;

    fn next_native_lane_sequence(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        epoch: u64,
        author_device_id: &str,
    ) -> Result<u64, StoreError>;

    fn load_sync_lane_sender_state(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        protection_profile: facets_sync::SyncProtectionProfile,
        generation_epoch: u64,
        author_device_id: &str,
    ) -> Result<Option<crate::SyncLaneSenderState>, StoreError>;

    fn load_native_receive_frontier(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        epoch: u64,
        author_device_id: &str,
    ) -> Result<Option<crate::NativeReceiveFrontier>, StoreError>;

    fn list_native_receive_lane_frontiers(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        epoch: u64,
    ) -> Result<Vec<crate::NativeReceiveFrontier>, StoreError>;

    fn record_authenticated_native_lane_observations(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        epoch: u64,
        observations: &[(String, u64)],
    ) -> Result<(), StoreError>;

    fn load_native_receive_receipt(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        epoch: u64,
        author_device_id: &str,
        lane_sequence: u64,
    ) -> Result<Option<crate::NativeReceiveReceipt>, StoreError>;

    #[cfg(any(test, feature = "test-support"))]
    fn seed_native_lane_join_position_for_test(
        &mut self,
        _scope_id: &facets_sync::ScopeId,
        _lane_id: &str,
        _relay_sequence: u64,
    ) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable { cause: crate::StoreUnavailableCause::Direct, prior_cause: None })
    }

    fn load_native_receive_epoch_at(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        relay_sequence: u64,
    ) -> Result<Option<u64>, StoreError>;

    fn max_native_lane_durable_evidence_relay_sequence(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
    ) -> Result<Option<u64>, StoreError>;

    fn cross_relay_history_gone_before_removal_cutoff(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        through_relay_sequence: u64,
    ) -> Result<(), StoreError>;

    fn commit_exact_native_receive_cursor(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        authority_epoch: u64,
        message_epoch: u64,
        author_device_id: &str,
        lane_sequence: u64,
        relay_sequence: u64,
        body_identity: &str,
        safe_cursor_sequence: Option<u64>,
    ) -> Result<crate::NativeSettlementProgress, StoreError>;

    fn commit_refused_native_receive_receipt(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        lane_id: &str,
        authority_epoch: u64,
        message_epoch: u64,
        author_device_id: &str,
        lane_sequence: u64,
        relay_sequence: u64,
        body_identity: &str,
        safe_cursor_sequence: Option<u64>,
    ) -> Result<crate::NativeSettlementProgress, StoreError>;

    #[cfg(any(test, feature = "test-support"))]
    fn list_published_sync_outbox_items_for_epoch_for_test(
        &mut self,
        _scope_id: & facets_sync :: ScopeId,
        _stream_id: &str,
        _epoch: u64,
    ) -> Result<Vec<StoredSyncOutboxItem>, StoreError> {
        Err(StoreError::StoreUnavailable { cause: crate::StoreUnavailableCause::Direct, prior_cause: None })
    }

    fn load_native_local_update_publication(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        local_update_sequence: u64,
    ) -> Result<Option<crate::SyncOutboxLocalUpdatePublication>, StoreError>;

    fn claim_next_sync_outbox_item(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
        self.claim_next_sync_outbox_item_for_owner(now_unix_ms, DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID)
    }

    fn claim_next_sync_outbox_item_for_owner(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError>;

    fn claim_next_sync_outbox_item_for_owner_and_stream(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError>;

    fn claim_membership_control_prerequisite(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError>;

    fn claim_document_sync_outbox_item_for_owner(
        &mut self,
        now_unix_ms: u64,
        claim_owner_id: &str,
        outbox_id: u64,
    ) -> Result<Option<StoredSyncOutboxItem>, StoreError>;

    fn reset_sync_outbox_claims_for_owner(
        &mut self,
        claim_owner_id: &str,
        now_unix_ms: u64,
    ) -> Result<u64, StoreError>;

    fn release_sync_outbox_claim(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        wait_kind: Option<&str>,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;


    fn requeue_claimed_sync_outbox_update_for_reauthor(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        rebound_epoch: u64,
        reseal: crate::SyncOutboxReseal,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn prepare_sync_outbox_transmission(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        sent_retry: bool,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn owed_push_wakes(
        &mut self,
        own_account_subject: &str,
    ) -> Result<Option<crate::OwedPushWakes>, StoreError>;

    fn clear_owed_push_wakes(&mut self, through_owed_id: u64) -> Result<(), StoreError>;

    fn mark_sync_outbox_published_with_relay_receipt(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        expected_epoch: u64,
        relay_sequence: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn envelope_published_locally(
        &mut self,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
    ) -> Result<bool, StoreError>;

    fn commit_replayed_published_envelope_receipt(
        &mut self,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        accepted_authority_epoch: u64,
        native_receive: Option<&crate::NativeReceiveCoordinates>,
        now_unix_ms: u64,
    ) -> Result<PublishedEnvelopeReplayReceiptOutcome, StoreError>;

    fn commit_replayed_published_document_lane_receipt(
        &mut self,
        envelope: &SyncEnvelope,
        relay_sequence: u64,
        accepted_history_generation: &str,
        now_unix_ms: u64,
    ) -> Result<ReplayedDocumentLanePublicationOutcome, StoreError>;

    fn mark_sync_outbox_waiting(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        next_retry_unix_ms: Option<u64>,
        wait_kind: Option<&str>,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn wake_sent_sync_outbox_rows_awaiting_lane_read_through(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn refuse_claimed_sync_outbox_for_lost_publish(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        next_retry_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn retract_claimed_sent_sync_outbox_row_that_never_landed(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        next_retry_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;



    fn list_sync_outbox_space_waits(
        &mut self,
    ) -> Result<Vec<crate::SyncOutboxSpaceWait>, StoreError>;

    fn space_membership_change_holds_sends(
        &mut self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<bool, StoreError>;

    fn commit_claimed_sync_outbox_native_message(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        now_unix_ms: u64,
        expected_epoch: facets_crypto::OpenMlsPersistedEpoch,
        updated_epoch: facets_crypto::OpenMlsPersistedEpoch,
        envelope: SyncEnvelope,
    ) -> Result<SyncOutboxNativeAuthoringOutcome, StoreError>;

    fn commit_claimed_sync_outbox_document_message(
        &mut self,
        outbox_id: u64,
        claim_owner_id: &str,
        now_unix_ms: u64,
        envelope: SyncEnvelope,
    ) -> Result<SyncOutboxDocumentAuthoringOutcome, StoreError>;

    fn prune_settled_sync_outbox_rows(
        &mut self,
        now_unix_ms: u64,
        batch_size: u64,
    ) -> Result<SyncOutboxPruneReport, StoreError>;
}
}
