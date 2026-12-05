use super::{ProjectDocumentsRuntimeHost, RuntimeProjectDocuments};

use facets_runtime_foundation::AsyncMembershipReconciliationTransport;
use facets_store::StoreError;
use facets_sync::SpaceAdmissionDocumentPartsListRequest;

use super::project_document_join_installation::DocumentJoinBundleInstallError;

impl<H: ProjectDocumentsRuntimeHost> RuntimeProjectDocuments<'_, H> {
    pub async fn probe_pruned_history_snapshot_async<T>(
        &self,
        transport: &mut T,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        Option<facets_runtime_foundation::PrunedHistorySnapshot>,
        DocumentJoinBundleInstallError,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized,
    {
        let grant = self
            .host
            .persisted_active_space_grant_for_stream(
                space_id,
                facets_sync::SPACE_AUTHORITY_STREAM_ID,
            )?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        let roster = transport
            .space_members_async(space_id)
            .await
            .map_err(|error| DocumentJoinBundleInstallError::Relay(Box::new(error)))?;
        let searches = &self.join_publication_searches;
        let first_epoch = searches
            .resume_pruned_history_probe(space_id, roster.current_epoch)
            .unwrap_or(roster.current_epoch);
        for epoch in (grant.grant_epoch.max(2)..=first_epoch).rev() {
            let page = transport
                .list_space_admission_document_parts_async(
                    space_id,
                    SpaceAdmissionDocumentPartsListRequest {
                        target_epoch: epoch,
                        after: None,
                    },
                )
                .await
                .map_err(|error| DocumentJoinBundleInstallError::Relay(Box::new(error)))?;
            let Some(covers) = page.covers else {
                searches.record_pruned_history_probe(
                    space_id,
                    Some(
                        super::project_document_join_publication_search::PrunedHistoryProbe {
                            roster_epoch: roster.current_epoch,
                            next_epoch: epoch.saturating_sub(1),
                        },
                    ),
                );
                continue;
            };
            searches.record_pruned_history_probe(space_id, None);
            let (native_cursor, document_cursor) = {
                let mut store = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
                let scope_id = facets_sync::ScopeId::for_space(space_id);
                (
                    store
                        .load_sync_accepted_cursor_sequence(
                            &scope_id,
                            facets_sync::SPACE_AUTHORITY_STREAM_ID,
                        )?
                        .unwrap_or(0),
                    store
                        .load_document_route_cursor(
                            &scope_id,
                            &facets_sync::space_document_lane_stream_id(space_id),
                        )?
                        .map_or(0, |cursor| cursor.applied_through_sequence),
                )
            };
            if native_cursor >= covers.native_relay_sequence
                && document_cursor >= covers.document_relay_sequence
            {
                return Ok(None);
            }
            if epoch > grant.grant_epoch {
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .begin_held_space_document_join_install(space_id, grant.grant_epoch, epoch)?;
            }
            return Ok(Some(facets_runtime_foundation::PrunedHistorySnapshot {
                publication_epoch: epoch,
                covers,
            }));
        }
        searches.record_pruned_history_probe(space_id, None);
        Ok(None)
    }
}
