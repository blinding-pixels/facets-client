use crate::{
    ComposedYdocState, IdempotentOpaqueUpdateAppend, NewOpaqueUpdate, OpaqueUpdateAppendStatus,
    OpaqueUpdateCompaction, OpaqueUpdateCompactionReport, ReceivedMlsOpaqueUpdate,
    StoredOpaqueUpdate,
};
use crate::{NewSyncOutboxItem, ReceivedMlsApplicationOutcome, StoreError, StoredSyncOutboxItem};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait OpaqueUpdateStore: Send {
    fn append_update(&mut self, update: NewOpaqueUpdate) -> Result<StoredOpaqueUpdate, StoreError>;

    fn mark_opaque_update_alerts_members(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        client_mutation_id: &str,
        only_accounts: &[String],
    ) -> Result<(), StoreError>;

    fn commit_received_mls_opaque_update(
        &mut self,
        received: ReceivedMlsOpaqueUpdate,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError>;

    fn commit_received_mls_opaque_snapshot(
        &mut self,
        received: ReceivedMlsOpaqueUpdate,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError>;

    fn commit_received_mls_application_without_effect(
        &mut self,
        state: crate::ReceivedMlsApplicationState,
    ) -> Result<ReceivedMlsApplicationOutcome, StoreError>;

    fn append_idempotent_update(
        &mut self,
        update: NewOpaqueUpdate,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<IdempotentOpaqueUpdateAppend, StoreError> {
        let update = self.append_update(update)?;
        let _ = client_mutation_id;
        Ok(IdempotentOpaqueUpdateAppend {
            status: OpaqueUpdateAppendStatus::Applied,
            update,
        })
    }

    fn append_idempotent_ydoc_update(
        &mut self,
        update: NewOpaqueUpdate,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<IdempotentOpaqueUpdateAppend, StoreError> {
        crate::validate_ydoc_update(&update.update_bytes)?;
        self.append_idempotent_update(update, client_mutation_id)
    }

    fn replay_idempotent_update(
        &mut self,
        update: &NewOpaqueUpdate,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<Option<IdempotentOpaqueUpdateAppend>, StoreError> {
        let _ = (update, client_mutation_id);
        Ok(None)
    }

    fn load_idempotent_update(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<Option<StoredOpaqueUpdate>, StoreError> {
        let _ = (scope_id, stream_id, client_mutation_id);
        Ok(None)
    }

    fn load_confirmed_local_updates(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Vec<StoredOpaqueUpdate>, StoreError>;

    fn compact_opaque_update_history(
        &mut self,
        compaction: OpaqueUpdateCompaction,
    ) -> Result<OpaqueUpdateCompactionReport, StoreError>;

    fn append_update_and_sync_outbox_item(
        &mut self,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
    ) -> Result<(StoredOpaqueUpdate, StoredSyncOutboxItem), StoreError>;

    fn append_idempotent_update_and_sync_outbox_item(
        &mut self,
        update: NewOpaqueUpdate,
        outbox_item: NewSyncOutboxItem,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<(IdempotentOpaqueUpdateAppend, Option<StoredSyncOutboxItem>), StoreError> {
        let (update, outbox_item) = self.append_update_and_sync_outbox_item(update, outbox_item)?;
        let _ = client_mutation_id;
        Ok((
            IdempotentOpaqueUpdateAppend {
                status: OpaqueUpdateAppendStatus::Applied,
                update,
            },
            Some(outbox_item),
        ))
    }

    fn append_idempotent_document_update_and_sync_outbox_item(
        &mut self,
        update: NewOpaqueUpdate,
        outbox: crate::DocumentSaveOutbox,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<(IdempotentOpaqueUpdateAppend, Vec<StoredSyncOutboxItem>), StoreError>;

    fn document_save_placement(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        logical_document_id: &str,
        lane_id: &str,
        author_device_id: &str,
        update_bytes: &[u8],
        merge_within_bytes: Option<usize>,
    ) -> Result<crate::DocumentSavePlacement, StoreError>;

    fn refuse_local_document_growth_past_ceiling(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        update_bytes: &[u8],
    ) -> Result<(), StoreError>;

    fn head_sequence(&mut self, scope_id: & facets_sync :: ScopeId, stream_id: &str)
        -> Result<Option<u64>, StoreError>;

    fn load_composed_ydoc_state(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        held_version: Option<&str>,
    ) -> Result<ComposedYdocState, StoreError>;

    fn replay_updates(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<StoredOpaqueUpdate>, StoreError>;

    fn load_opaque_update_shapes(
        &mut self,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Vec<crate::OpaqueUpdateShape>, StoreError>;
}
}
