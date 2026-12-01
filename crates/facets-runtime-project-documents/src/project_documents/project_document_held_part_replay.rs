use super::{ProjectDocumentsRuntimeHost, RuntimeProjectDocuments};
use std::collections::{BTreeMap, HashMap};

use facets_crypto::ProjectDocumentBodyKind;
use facets_store::{
    DocumentRouteHeldPart, DocumentRouteMultipartSettlement,
    DocumentRouteMultipartSettlementOutcome, DocumentRoutePartChunks, DocumentRoutePartGroup,
    ReceiptSettlement, ReceivedDocumentRouteOutcome, StoreError,
};
use facets_sync::{
    run_blocking_in_place as run_blocking_sync_phase, AsyncRelayTransport, ReplayApplyConfig,
    ReplayRequest, SyncAuthorityState,
};

use super::project_document_lane_replay_apply::{
    document_lane_replay_rows, document_lane_row_verdict, DocumentLaneReceiveOutcome,
    DocumentLaneReplayReport,
};
use super::project_document_update_part_codec::decode_document_update_part;
use crate::{RuntimeDiagnosticErrorClass, RuntimeStoreAccessError};
use facets_runtime_foundation::RuntimeSyncAuthorityGrantSource;

const DOCUMENT_LANE_HELD_PART_REFUSAL_REASON: &str = "document-lane-update-part-refused";

type DocumentLanePartGroupKey = (u64, String, String, [u8; 32]);

#[derive(Default)]
pub struct DocumentLanePageParts {
    chunks: HashMap<DocumentLanePartGroupKey, BTreeMap<u64, Vec<u8>>>,
}

impl DocumentLanePageParts {
    pub(crate) fn insert(
        &mut self,
        group: &DocumentRoutePartGroup,
        part_index: u64,
        chunk: Vec<u8>,
    ) {
        self.chunks
            .entry(part_group_key(group))
            .or_default()
            .insert(part_index, chunk);
    }

    fn take_chunks(
        &mut self,
        group: &DocumentRoutePartGroup,
        parts: &[DocumentRouteHeldPart],
    ) -> Option<DocumentRoutePartChunks> {
        let key = part_group_key(group);
        let held = self.chunks.get(&key)?;
        if !parts.iter().all(|part| held.contains_key(&part.part_index)) {
            return None;
        }
        let mut held = self.chunks.remove(&key)?;
        parts
            .iter()
            .map(|part| held.remove(&part.part_index))
            .collect::<Option<Vec<_>>>()
            .map(DocumentRoutePartChunks)
    }
}

fn part_group_key(group: &DocumentRoutePartGroup) -> DocumentLanePartGroupKey {
    (
        group.epoch,
        group.author_device_id.clone(),
        group.logical_document_id.clone(),
        group.group_digest,
    )
}

enum HeldPartsFetchError {
    Refused(RuntimeDiagnosticErrorClass),
    Unavailable(RuntimeDiagnosticErrorClass),
    Pruned,
}

pub(crate) fn received_outcome_from_part_group_settlement(
    settlement: DocumentRouteMultipartSettlementOutcome,
) -> ReceivedDocumentRouteOutcome {
    match settlement {
        DocumentRouteMultipartSettlementOutcome::Pending {
            accepted_cursor_sequence,
        }
        | DocumentRouteMultipartSettlementOutcome::PartsRequired {
            accepted_cursor_sequence,
            ..
        } => ReceivedDocumentRouteOutcome::PendingMultipart {
            accepted_cursor_sequence,
        },
        DocumentRouteMultipartSettlementOutcome::Refused {
            accepted_cursor_sequence,
        } => ReceivedDocumentRouteOutcome::Refused {
            accepted_cursor_sequence,
        },
        DocumentRouteMultipartSettlementOutcome::AwaitingDependency {
            dependency,
            accepted_cursor_sequence,
        } => ReceivedDocumentRouteOutcome::AwaitingDependency {
            dependency,
            accepted_cursor_sequence,
        },
        DocumentRouteMultipartSettlementOutcome::Settled {
            accepted_cursor_sequence,
        } => ReceivedDocumentRouteOutcome::Applied {
            accepted_cursor_sequence,
        },
        DocumentRouteMultipartSettlementOutcome::CoveredByCursor {
            accepted_cursor_sequence,
        } => ReceivedDocumentRouteOutcome::CoveredByCursor {
            accepted_cursor_sequence,
        },
    }
}

impl<H: ProjectDocumentsRuntimeHost> RuntimeProjectDocuments<'_, H> {
    pub(crate) fn settle_document_lane_part_group_from_page(
        &self,
        authority: &SyncAuthorityState,
        group: &DocumentRoutePartGroup,
        dependency_absence_confirmed_through: Option<u64>,
        page_parts: &mut DocumentLanePageParts,
    ) -> Result<ReceivedDocumentRouteOutcome, RuntimeStoreAccessError> {
        let mut settled = self.settle_document_lane_part_group(
            authority,
            group,
            dependency_absence_confirmed_through,
            None,
        )?;
        if let DocumentRouteMultipartSettlementOutcome::PartsRequired { parts, .. } = &settled {
            if let Some(chunks) = page_parts.take_chunks(group, parts) {
                settled = self.settle_document_lane_part_group(
                    authority,
                    group,
                    dependency_absence_confirmed_through,
                    Some(chunks),
                )?;
            }
        }
        Ok(received_outcome_from_part_group_settlement(settled))
    }

    pub(crate) async fn settle_held_document_lane_part_groups<T>(
        &self,
        transport: &mut T,
        authority: &SyncAuthorityState,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        removal_relay_cutoff: Option<u64>,
    ) -> Result<DocumentLaneReplayReport, RuntimeStoreAccessError>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let groups = run_blocking_sync_phase(|| {
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_complete_document_route_part_groups(&authority.scope_id, &authority.stream_id)
        })?;
        let mut report = DocumentLaneReplayReport::default();
        for group in groups {
            let dependency_absence_confirmed_through =
                self.dependency_absence_confirmed_through(authority, removal_relay_cutoff);
            let settled = match run_blocking_sync_phase(|| {
                self.settle_document_lane_part_group(
                    authority,
                    &group,
                    dependency_absence_confirmed_through,
                    None,
                )
            }) {
                Ok(DocumentRouteMultipartSettlementOutcome::PartsRequired { parts, .. }) => {
                    match self
                        .fetch_held_document_lane_parts(
                            transport,
                            authority,
                            authority_grant_source,
                            &group,
                            &parts,
                        )
                        .await
                    {
                        Ok(chunks) => run_blocking_sync_phase(|| {
                            self.settle_document_lane_part_group(
                                authority,
                                &group,
                                dependency_absence_confirmed_through,
                                Some(chunks),
                            )
                        }),
                        Err(HeldPartsFetchError::Refused(reason)) => {
                            match run_blocking_sync_phase(|| {
                                self.refuse_document_lane_part_group(authority, &group)
                            }) {
                                Ok(_) => {
                                    report.refused_part_groups.push(reason);
                                    self.host.note_remote_change_pending_presentation();
                                }
                                Err(error) => {
                                    report.unsettled_part_groups.push(error.diagnostic_class())
                                }
                            }
                            continue;
                        }
                        Err(HeldPartsFetchError::Unavailable(reason)) => {
                            report.unsettled_part_groups.push(reason);
                            continue;
                        }
                        Err(HeldPartsFetchError::Pruned) => {
                            self.host
                                .note_document_lane_history_gap(&authority.scope_id);
                            continue;
                        }
                    }
                }
                settled => settled,
            };
            match settled {
                Ok(settled) => {
                    let outcome = received_outcome_from_part_group_settlement(settled);
                    self.fetch_renditions_an_edit_waits_on(&outcome);
                    report.record_receive_outcome(&DocumentLaneReceiveOutcome::Received(outcome));
                    if report.settlement_progressed() {
                        self.host.note_remote_change_pending_presentation();
                    }
                }
                Err(error) => report.unsettled_part_groups.push(error.diagnostic_class()),
            }
        }
        Ok(report)
    }

    async fn fetch_held_document_lane_parts<T>(
        &self,
        transport: &mut T,
        authority: &SyncAuthorityState,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
        group: &DocumentRoutePartGroup,
        parts: &[DocumentRouteHeldPart],
    ) -> Result<DocumentRoutePartChunks, HeldPartsFetchError>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let config = ReplayApplyConfig {
            scope_id: authority.scope_id.clone(),
            stream_id: authority.stream_id.clone(),
            accepted_epoch: authority.accepted_epoch,
            after_sequence: None,
            limit: Some(1),
            authority: None,
            device_label: None,
            relay_head: facets_sync::RelayHeadAccess::Served,
        };
        let mut chunks = Vec::with_capacity(parts.len());
        for part in parts {
            let after_relay_sequence = part
                .relay_sequence
                .checked_sub(1)
                .filter(|after| *after > 0);
            let response = transport
                .replay_async(ReplayRequest {
                    scope_id: authority.scope_id.clone(),
                    stream_id: authority.stream_id.clone(),
                    epoch: None,
                    after_relay_sequence,
                    accepted_relay_sequence: None,
                    accepted_epoch: None,
                    limit: Some(1),
                    device_label: None,
                })
                .await
                .map_err(|_| {
                    HeldPartsFetchError::Unavailable(RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE)
                })?;
            let Ok(rows) = document_lane_replay_rows(&config, after_relay_sequence, response)
            else {
                return Err(HeldPartsFetchError::Unavailable(
                    RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                ));
            };
            let Some(row) = rows
                .into_iter()
                .find(|row| row.relay_sequence == part.relay_sequence)
            else {
                return Err(HeldPartsFetchError::Pruned);
            };
            if row.envelope.content_identity().map_or_else(|diagnostic_discard_error| { let diagnostic_discard_context = facets_runtime_foundation::EnvelopeFailureSite::DocumentHeldContentIdentity.class(facets_runtime_foundation::EnvelopeShapeFailureSite::DocumentHeldContentIdentityShape, Some(crate::RuntimeDiagnosticErrorClass::DOCUMENT_HELD_CONTENT_IDENTITY_STEP), &diagnostic_discard_error);
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_context, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&diagnostic_discard_error), false); None }, Some).as_deref() != Some(part.body_identity.as_str())
            {
                return Err(HeldPartsFetchError::Unavailable(
                    RuntimeDiagnosticErrorClass::RELAY_SETTLEMENT_INVALID,
                ));
            }
            let (_, public_data, body) = run_blocking_sync_phase(|| {
                self.verified_document_lane_body(
                    &authority.space_id,
                    &row.envelope,
                    row.relay_sequence,
                    authority_grant_source,
                )
            })
            .map_err(|error| match document_lane_row_verdict(&error) {
                facets_sync::RowVerdict::Refuse(_) => HeldPartsFetchError::Refused({
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        &error,
                    );
                    error.diagnostic_class()
                }),
                _ => HeldPartsFetchError::Unavailable({
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        &error,
                    );
                    error.diagnostic_class()
                }),
            })?;
            if public_data.author_device_id != group.author_device_id
                || row.envelope.epoch != group.epoch
                || body.document_id != group.logical_document_id
            {
                return Err(HeldPartsFetchError::Refused(
                    crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid.diagnostic_class(),
                ));
            }
            chunks.push(match body.kind {
                ProjectDocumentBodyKind::UpdatePart => {
                    let frame = decode_document_update_part(&body.yjs_bytes).map_err(|reason| {
                        HeldPartsFetchError::Refused(reason.diagnostic_class())
                    })?;
                    if frame.group_digest != group.group_digest
                        || frame.part_index != part.part_index
                    {
                        return Err(HeldPartsFetchError::Refused(
                            crate::SyncGateRefusal::DocumentLaneUpdatePartInvalid
                                .diagnostic_class(),
                        ));
                    }
                    frame.chunk
                }
                ProjectDocumentBodyKind::Update if part.part_index == 1 => body.yjs_bytes,
                _ => {
                    return Err(HeldPartsFetchError::Refused(
                        crate::SyncGateRefusal::DocumentLaneBodyKindUnsupported.diagnostic_class(),
                    ))
                }
            });
        }
        Ok(DocumentRoutePartChunks(chunks))
    }

    fn settle_document_lane_part_group(
        &self,
        authority: &SyncAuthorityState,
        group: &DocumentRoutePartGroup,
        dependency_absence_confirmed_through: Option<u64>,
        part_chunks: Option<DocumentRoutePartChunks>,
    ) -> Result<DocumentRouteMultipartSettlementOutcome, RuntimeStoreAccessError> {
        let settled = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .settle_document_route_multipart_for_arrival(document_lane_part_group_settlement(
                authority,
                group,
                ReceiptSettlement::Applied,
                dependency_absence_confirmed_through,
                part_chunks,
            ))
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            });
        let outcome = match settled {
            Err(StoreError::InvalidEnvelope { .. }) => {
                self.refuse_document_lane_part_group(authority, group)?
            }
            settled => settled?,
        };
        self.host.mark_document_search_stale();
        Ok(outcome)
    }

    fn refuse_document_lane_part_group(
        &self,
        authority: &SyncAuthorityState,
        group: &DocumentRoutePartGroup,
    ) -> Result<DocumentRouteMultipartSettlementOutcome, RuntimeStoreAccessError> {
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .settle_document_route_multipart_for_arrival(document_lane_part_group_settlement(
                authority,
                group,
                ReceiptSettlement::Refused,
                None,
                None,
            ))
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?)
    }
}

fn document_lane_part_group_settlement(
    authority: &SyncAuthorityState,
    group: &DocumentRoutePartGroup,
    settlement: ReceiptSettlement,
    dependency_absence_confirmed_through: Option<u64>,
    part_chunks: Option<DocumentRoutePartChunks>,
) -> DocumentRouteMultipartSettlement {
    DocumentRouteMultipartSettlement {
        scope_id: authority.scope_id.clone(),
        local_space_id: authority.space_id.clone(),
        lane_id: authority.stream_id.clone(),
        history_generation: group.history_generation.clone(),
        epoch: group.epoch,
        author_device_id: group.author_device_id.clone(),
        logical_document_id: group.logical_document_id.clone(),
        group_digest: group.group_digest,
        refusal_reason: (settlement == ReceiptSettlement::Refused)
            .then(|| DOCUMENT_LANE_HELD_PART_REFUSAL_REASON.to_string()),
        settlement,
        dependency_absence_confirmed_through,
        part_chunks,
    }
}
