use std::collections::BTreeSet;

use crate::{
    CompleteDocumentJoinBundle, DocumentJoinBundleFetchedPart, DocumentJoinBundleInstall,
    DocumentJoinBundleInstallOutcome, DocumentJoinInstall, SpaceDocumentJoinProgress, StoreError,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait SpaceDocumentJoinInstallStore: Send {
    fn load_document_join_install(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Option<DocumentJoinInstall>, StoreError>;

    fn list_space_document_join_progress(
        &mut self,
    ) -> Result<Vec<(facets_sync::SpaceId, SpaceDocumentJoinProgress)>, StoreError>;

    fn load_document_join_bundle_part_digests(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<BTreeSet<[u8; 32]>, StoreError>;

    fn stage_document_join_bundle_parts(
        &mut self,
        space_id: &facets_sync::SpaceId,
        parts: Vec<DocumentJoinBundleFetchedPart>,
    ) -> Result<(), StoreError>;

    fn load_next_complete_document_join_bundle(
        &mut self,
        space_id: &facets_sync::SpaceId,
        held_bundle_ids: &std::collections::BTreeSet<[u8; 32]>,
    ) -> Result<Option<CompleteDocumentJoinBundle>, StoreError>;

    fn refuse_document_join_bundle(
        &mut self,
        space_id: &facets_sync::SpaceId,
        bundle_id: &[u8; 32],
    ) -> Result<(), StoreError>;

    fn install_document_join_bundle(
        &mut self,
        install: DocumentJoinBundleInstall,
    ) -> Result<DocumentJoinBundleInstallOutcome, StoreError>;

    fn finish_complete_document_join_install(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError>;

    fn begin_held_space_document_join_install(
        &mut self,
        space_id: &facets_sync::SpaceId,
        grant_epoch: u64,
        publication_epoch: u64,
    ) -> Result<bool, StoreError>;

    fn schedule_document_join_install_attempt(
        &mut self,
        space_id: &facets_sync::SpaceId,
        next_attempt_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn request_join_bundle_send(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        recipient: Option<&str>,
    ) -> Result<crate::JoinBundleSendState, StoreError>;

    fn forget_join_bundle_send(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
    ) -> Result<bool, StoreError>;

    fn upsert_join_bundle_send_obligation(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        due_at_unix_ms: u64,
        now_unix_ms: u64,
        reverify_spacing_ms: u64,
    ) -> Result<bool, StoreError>;

    fn list_due_join_bundle_send_space_ids(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<BTreeSet<facets_sync::SpaceId>, StoreError>;

    fn join_bundle_reverify_due(&mut self, now_unix_ms: u64) -> Result<bool, StoreError>;

    fn retire_join_bundle_sends_past_reverify(&mut self, now_unix_ms: u64)
        -> Result<bool, StoreError>;

    fn claim_due_join_bundle_sends(
        &mut self,
        now_unix_ms: u64,
        held_space_ids: &BTreeSet<facets_sync::SpaceId>,
    ) -> Result<Vec<crate::StoredJoinBundleSend>, StoreError>;

    fn settle_join_bundle_send(
        &mut self,
        space_id: &facets_sync::SpaceId,
        target_epoch: u64,
        settlement: crate::JoinBundleSendSettlement,
        attempt_count: u64,
        refused_over_byte_cap: bool,
    ) -> Result<(), StoreError>;

    fn list_shown_join_bundle_sends(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<crate::StoredJoinBundleSend>, StoreError>;
}
}
