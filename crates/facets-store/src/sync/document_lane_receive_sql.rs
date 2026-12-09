use super::document_join_bundle_install_sql::{
    document_is_arriving_in_connection, forget_document_join_arrival_in_transaction,
};
use super::receipt_settlement::{ReceiptDependency, ReceiptSettlement};
use crate::validation::required_text_is_invalid;
use crate::{
    from_i64, to_i64, validate_body_identity, validate_device_id, validate_locator,
    validate_participant_id, validate_scope_id, validate_stream_id, validate_ydoc_update,
    NewOpaqueUpdate, OpaqueUpdateBody, StoreError, DOCUMENT_SPARSE_BYTE_LIMIT,
    DOCUMENT_SPARSE_ROW_LIMIT, DOCUMENT_UPDATE_PART_MAX_COUNT,
};
use facets_sync::{ScopeId, SpaceId};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use super::document_lane_pending_parts_sql::{
    delete_document_part_group_in_transaction,
    delete_logical_document_pending_parts_in_transaction,
    load_document_part_group_awaiting_files_in_transaction,
    load_document_part_group_held_parts_in_transaction, load_document_pending_parts_in_transaction,
    mark_document_multipart_groups_covered_through_cursor,
    mark_document_part_group_refused_by_coordinates_in_transaction, multipart_is_covered_by_cursor,
    multipart_refusal_is_durable, prune_document_pending_parts_through_cursor_in_transaction,
    record_document_part_group_awaiting_files_in_transaction, reserve_document_pending_part,
    validate_complete_document_part_group, validate_existing_document_pending_part,
    DocumentPartGroupCoordinates, DocumentPartGroupRefusalReason, DocumentPendingPartReservation,
    DocumentRouteHeldPart, DocumentRoutePartChunks, DocumentRoutePendingPart,
    DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER, DOCUMENT_MULTIPART_IDENTITY_CONFLICT_REASON,
    SPACE_DOCUMENT_LANE_STREAM_PREFIX,
};

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentRouteReceipt {
    pub scope_id: facets_sync::ScopeId,
    pub lane_id: String,
    pub history_generation: String,
    pub relay_sequence: u64,
    pub author_participant_id: String,
    pub author_device_id: String,
    pub epoch: u64,
    pub lane_sequence: u64,
    pub body_identity: String,
    pub settlement: ReceiptSettlement,
    pub protected_body_bytes: u64,
    pub pending_part: Option<DocumentRoutePendingPart>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ReceivedDocumentRouteBody {
    pub receipt: DocumentRouteReceipt,
    pub local_space_id: facets_sync::SpaceId,
    pub logical_document_id: String,
    pub update_bytes: Option<Vec<u8>>,
    pub dependency_absence_confirmed_through: Option<u64>,
}

impl std::fmt::Debug for ReceivedDocumentRouteBody {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ReceivedDocumentRouteBody")
            .field("receipt", &self.receipt)
            .field("local_space_id", &self.local_space_id)
            .field("logical_document_id", &"redacted")
            .field("update_bytes", &"redacted")
            .field(
                "dependency_absence_confirmed_through",
                &self.dependency_absence_confirmed_through,
            )
            .finish()
    }
}

impl std::fmt::Debug for DocumentRouteReceipt {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentRouteReceipt")
            .field("scope_id", &self.scope_id)
            .field("lane_id", &self.lane_id)
            .field("history_generation", &self.history_generation)
            .field("relay_sequence", &self.relay_sequence)
            .field("author_participant_id", &"redacted")
            .field("author_device_id", &"redacted")
            .field("epoch", &self.epoch)
            .field("lane_sequence", &self.lane_sequence)
            .field("body_identity", &self.body_identity)
            .field("settlement", &self.settlement)
            .field("protected_body_bytes", &self.protected_body_bytes)
            .field("pending_part", &self.pending_part)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRouteCursor {
    pub history_generation: String,
    pub accepted_cursor_sequence: u64,
    pub applied_through_sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentRouteReceiptCommitOutcome {
    Recorded { accepted_cursor_sequence: u64 },
    ExactDuplicate { accepted_cursor_sequence: u64 },
    CoveredByCursor { accepted_cursor_sequence: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReceivedDocumentRouteOutcome {
    Applied {
        accepted_cursor_sequence: u64,
    },
    ExactDuplicate {
        accepted_cursor_sequence: u64,
    },
    CoveredByCursor {
        accepted_cursor_sequence: u64,
    },
    Tombstoned {
        accepted_cursor_sequence: u64,
    },
    PendingMultipart {
        accepted_cursor_sequence: u64,
    },
    AwaitingDependency {
        dependency: ReceiptDependency,
        accepted_cursor_sequence: u64,
    },
    Refused {
        accepted_cursor_sequence: u64,
    },
    PartGroupRefused {
        accepted_cursor_sequence: u64,
        reason: DocumentPartGroupRefusalReason,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocumentRouteMultipartSettlementOutcome {
    Settled {
        accepted_cursor_sequence: u64,
    },
    Refused {
        accepted_cursor_sequence: u64,
    },
    CoveredByCursor {
        accepted_cursor_sequence: u64,
    },
    Pending {
        accepted_cursor_sequence: u64,
    },
    PartsRequired {
        parts: Vec<DocumentRouteHeldPart>,
        accepted_cursor_sequence: u64,
    },
    AwaitingDependency {
        dependency: ReceiptDependency,
        accepted_cursor_sequence: u64,
    },
}

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentRoutePartGroup {
    pub history_generation: String,
    pub epoch: u64,
    pub author_device_id: String,
    pub logical_document_id: String,
    pub group_digest: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRouteMultipartSettlement {
    pub scope_id: facets_sync::ScopeId,
    pub local_space_id: facets_sync::SpaceId,
    pub lane_id: String,
    pub history_generation: String,
    pub epoch: u64,
    pub author_device_id: String,
    pub logical_document_id: String,
    pub group_digest: [u8; 32],
    pub settlement: ReceiptSettlement,
    pub refusal_reason: Option<String>,
    pub dependency_absence_confirmed_through: Option<u64>,
    pub part_chunks: Option<DocumentRoutePartChunks>,
}

pub(crate) fn load_document_route_cursor_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
) -> Result<Option<DocumentRouteCursor>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(lane_id)?;
    connection
        .query_row(
            "SELECT history_generation, accepted_cursor_sequence
             FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), lane_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?
        .map(|(history_generation, accepted_cursor_sequence)| {
            if required_text_is_invalid(&history_generation) {
                return Err(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct });
            }
            let accepted_cursor_sequence = from_i64(accepted_cursor_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlLoadDocumentRouteCursorFromConnectionReadAcceptedCursorSequence)?;
            Ok(DocumentRouteCursor {
                applied_through_sequence: document_route_applied_through_in_connection(
                    connection,
                    scope_id,
                    lane_id,
                    &history_generation,
                    accepted_cursor_sequence,
                )?,
                history_generation,
                accepted_cursor_sequence,
            })
        })
        .transpose()
}

pub(crate) fn load_document_route_resume_sequence_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
) -> Result<Option<u64>, StoreError> {
    let Some(cursor) = load_document_route_cursor_from_connection(connection, scope_id, lane_id)?
    else {
        return Ok(None);
    };
    let mut statement = connection.prepare(
        "SELECT receipt.relay_sequence
         FROM sync_document_route_receipts AS receipt
         WHERE receipt.scope_id = ?1
           AND receipt.lane_id = ?2
           AND receipt.history_generation = ?3
           AND receipt.relay_sequence > ?4
         ORDER BY receipt.relay_sequence",
    )?;
    let receipted = statement
        .query_map(
            params![
                scope_id.as_str(),
                lane_id,
                &cursor.history_generation,
                to_i64(cursor.accepted_cursor_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlLoadDocumentRouteResumeSequenceFromConnectionWriteCursorAcceptedCursorSequence)?,
            ],
            |row| row.get::<_, i64>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut resume_sequence = cursor.accepted_cursor_sequence;
    for relay_sequence in receipted {
        if Some(from_i64(relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlLoadDocumentRouteResumeSequenceFromConnectionReadRelaySequence)?) != resume_sequence.checked_add(1) {
            break;
        }
        resume_sequence = from_i64(relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlLoadDocumentRouteResumeSequenceFromConnectionReadRelaySequenceStep2)?;
    }
    Ok(Some(resume_sequence))
}

pub(crate) fn load_complete_document_route_part_groups_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
) -> Result<Vec<DocumentRoutePartGroup>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(lane_id)?;
    let local_space_id = lane_id
        .strip_prefix(SPACE_DOCUMENT_LANE_STREAM_PREFIX)
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    crate::validate_space_id(&facets_sync::SpaceId::from(local_space_id))?;
    let mut statement = connection.prepare(
        "SELECT receipt.history_generation, receipt.epoch, receipt.author_device_id,
                receipt.pending_logical_document_id, receipt.part_group_digest
         FROM sync_document_route_receipts AS receipt
         JOIN sync_relay_history AS history
           ON history.scope_id = receipt.scope_id
          AND history.stream_id = receipt.lane_id
          AND history.history_generation = receipt.history_generation
         WHERE receipt.scope_id = ?1
           AND receipt.lane_id = ?2
           AND receipt.settlement_kind = 'pending-multipart'
           AND substr(receipt.pending_logical_document_id, 1, length(?3)) = ?3
           AND (
             SELECT COUNT(*) = MAX(part.part_count) AND COUNT(part.refusal_reason) = 0
             FROM sync_document_pending_parts AS part
             WHERE part.scope_id = receipt.scope_id
               AND part.lane_id = receipt.lane_id
               AND part.history_generation = receipt.history_generation
               AND part.epoch = receipt.epoch
               AND part.author_device_id = receipt.author_device_id
               AND part.logical_document_id = receipt.pending_logical_document_id
               AND part.group_digest = receipt.part_group_digest
           )
         GROUP BY receipt.history_generation, receipt.epoch, receipt.author_device_id,
                  receipt.pending_logical_document_id, receipt.part_group_digest
         ORDER BY MIN(receipt.relay_sequence)",
    )?;
    let rows = statement
        .query_map(
            params![
                scope_id.as_str(),
                lane_id,
                format!("local-surface:{local_space_id}:")
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, Vec<u8>>(4)?,
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(
            |(history_generation, epoch, author_device_id, logical_document_id, group_digest)| {
                Ok(DocumentRoutePartGroup {
                    history_generation,
                    epoch: from_i64(epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlLoadCompleteDocumentRoutePartGroupsFromConnectionReadEpoch)?,
                    author_device_id,
                    logical_document_id,
                    group_digest: <[u8; 32]>::try_from(group_digest.as_slice())
                        .map_err(|std::array::TryFromSliceError { .. }| StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
                })
            },
        )
        .collect()
}

pub(crate) fn document_route_applied_through_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    history_generation: &str,
    accepted_cursor_sequence: u64,
) -> Result<u64, StoreError> {
    let earliest_pending = connection
        .query_row(
            "SELECT MIN(relay_sequence)
             FROM sync_document_route_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND settlement_kind = 'pending-multipart'",
            params![scope_id.as_str(), lane_id, history_generation],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten();
    let Some(earliest_pending) = earliest_pending else {
        return Ok(accepted_cursor_sequence);
    };
    Ok(accepted_cursor_sequence.min(
        from_i64(earliest_pending, crate::StoreNumericField::SyncDocumentLaneReceiveSqlDocumentRouteAppliedThroughInConnectionReadEarliestPending)?
            .checked_sub(1)
            .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
    ))
}

pub(crate) fn delete_logical_document_sync_state_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    logical_document_id: &str,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(logical_document_id)?;
    delete_logical_document_pending_parts_in_transaction(
        transaction,
        scope_id,
        logical_document_id,
    )?;
    forget_document_join_arrival_in_transaction(transaction, scope_id, logical_document_id)?;
    transaction.execute(
        "UPDATE sync_document_route_receipts
         SET settlement_kind = ?3,
             pending_logical_document_id = NULL,
             part_group_digest = NULL,
             part_index = NULL
         WHERE scope_id = ?1 AND pending_logical_document_id = ?2",
        params![
            scope_id.as_str(),
            logical_document_id,
            ReceiptSettlement::Tombstoned.as_str(),
        ],
    )?;
    Ok(())
}

pub(crate) fn commit_document_route_receipt_to_connection(
    connection: &mut Connection,
    receipt: DocumentRouteReceipt,
) -> Result<DocumentRouteReceiptCommitOutcome, StoreError> {
    commit_document_route_receipt_with_author_refusal(connection, receipt, true)
}

pub(crate) fn commit_unverified_document_route_refusal_to_connection(
    connection: &mut Connection,
    receipt: DocumentRouteReceipt,
) -> Result<DocumentRouteReceiptCommitOutcome, StoreError> {
    if receipt.settlement != ReceiptSettlement::Refused || receipt.pending_part.is_some() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    commit_document_route_receipt_with_author_refusal(connection, receipt, false)
}

fn commit_document_route_receipt_with_author_refusal(
    connection: &mut Connection,
    receipt: DocumentRouteReceipt,
    refusal_discards_author_pending_groups: bool,
) -> Result<DocumentRouteReceiptCommitOutcome, StoreError> {
    validate_document_route_receipt(&receipt)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let outcome = match prepare_document_route_receipt_in_transaction(
        &transaction,
        &receipt,
        refusal_discards_author_pending_groups,
    )? {
        PreparedDocumentRouteReceipt::Covered(cursor) => {
            DocumentRouteReceiptCommitOutcome::CoveredByCursor {
                accepted_cursor_sequence: cursor,
            }
        }
        PreparedDocumentRouteReceipt::ExactDuplicate { cursor, .. } => {
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &receipt, cursor)?;
            DocumentRouteReceiptCommitOutcome::ExactDuplicate {
                accepted_cursor_sequence,
            }
        }
        PreparedDocumentRouteReceipt::New(cursor) => {
            insert_document_route_receipt_in_transaction(&transaction, &receipt)?;
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &receipt, cursor)?;
            DocumentRouteReceiptCommitOutcome::Recorded {
                accepted_cursor_sequence,
            }
        }
        PreparedDocumentRouteReceipt::MultipartExactDuplicate(cursor) => {
            let terminal =
                terminal_document_route_receipt(&receipt, ReceiptSettlement::ExactDuplicate);
            insert_document_route_receipt_in_transaction(&transaction, &terminal)?;
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &terminal, cursor)?;
            DocumentRouteReceiptCommitOutcome::ExactDuplicate {
                accepted_cursor_sequence,
            }
        }
        PreparedDocumentRouteReceipt::MultipartConflict(cursor) => {
            let terminal = terminal_document_route_receipt(&receipt, ReceiptSettlement::Refused);
            insert_document_route_receipt_in_transaction(&transaction, &terminal)?;
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &terminal, cursor)?;
            DocumentRouteReceiptCommitOutcome::Recorded {
                accepted_cursor_sequence,
            }
        }
        PreparedDocumentRouteReceipt::PartGroupRefusal { cursor, group } => {
            let accepted_cursor_sequence = settle_document_part_group_refusal_in_transaction(
                &transaction,
                &receipt,
                &group,
                cursor,
            )?;
            DocumentRouteReceiptCommitOutcome::Recorded {
                accepted_cursor_sequence,
            }
        }
    };
    transaction.commit()?;
    Ok(outcome)
}

pub(crate) fn commit_received_document_route_body_to_connection(
    connection: &mut Connection,
    mut body: ReceivedDocumentRouteBody,
) -> Result<ReceivedDocumentRouteOutcome, StoreError> {
    validate_received_document_route_body(&body)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let held = hold_single_update_by_reference_in_transaction(&transaction, &mut body)?;
    let prepared =
        prepare_document_route_receipt_in_transaction(&transaction, &body.receipt, true)?;
    let outcome = match prepared {
        PreparedDocumentRouteReceipt::Covered(cursor) => {
            ReceivedDocumentRouteOutcome::CoveredByCursor {
                accepted_cursor_sequence: cursor,
            }
        }
        PreparedDocumentRouteReceipt::ExactDuplicate { cursor, settlement } => {
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &body.receipt, cursor)?;
            if settlement == ReceiptSettlement::PendingMultipart {
                ReceivedDocumentRouteOutcome::PendingMultipart {
                    accepted_cursor_sequence,
                }
            } else {
                ReceivedDocumentRouteOutcome::ExactDuplicate {
                    accepted_cursor_sequence,
                }
            }
        }
        PreparedDocumentRouteReceipt::New(cursor) => {
            let durable_outcome = match body.receipt.settlement {
                ReceiptSettlement::Applied => match local_document_route_in_transaction(
                    &transaction,
                    &body.local_space_id,
                    &body.logical_document_id,
                )? {
                    LocalDocumentRoute::Unknown | LocalDocumentRoute::Arriving => {
                        return Err(StoreError::InvalidAuthorityState {
                            cause: crate::StoreSyncAuthorityCause::Direct,
                        })
                    }
                    LocalDocumentRoute::Installed | LocalDocumentRoute::Tombstoned => {
                        persist_document_route_single_effect(
                            &transaction,
                            format!(
                                "document-route-single:{}:{}:{}:{}",
                                body.receipt.lane_id,
                                body.receipt.history_generation,
                                body.receipt.relay_sequence,
                                body.receipt.body_identity,
                            ),
                            &body.local_space_id,
                            &body.logical_document_id,
                            body.update_bytes
                                .take()
                                .ok_or(StoreError::InvalidEnvelope {
                                    cause: crate::StoreEnvelopeCause::Direct,
                                })?,
                        )?
                    }
                },
                ReceiptSettlement::PendingMultipart => {
                    ReceivedDocumentRouteOutcome::PendingMultipart {
                        accepted_cursor_sequence: cursor,
                    }
                }
                ReceiptSettlement::Refused => ReceivedDocumentRouteOutcome::Refused {
                    accepted_cursor_sequence: cursor,
                },
                ReceiptSettlement::ExactDuplicate
                | ReceiptSettlement::Tombstoned
                | ReceiptSettlement::Held => {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    })
                }
            };
            body.receipt.settlement = match durable_outcome {
                ReceivedDocumentRouteOutcome::Applied { .. } => ReceiptSettlement::Applied,
                ReceivedDocumentRouteOutcome::ExactDuplicate { .. } => {
                    ReceiptSettlement::ExactDuplicate
                }
                ReceivedDocumentRouteOutcome::Tombstoned { .. } => ReceiptSettlement::Tombstoned,
                ReceivedDocumentRouteOutcome::PendingMultipart { .. } => {
                    ReceiptSettlement::PendingMultipart
                }
                ReceivedDocumentRouteOutcome::Refused { .. } => ReceiptSettlement::Refused,
                ReceivedDocumentRouteOutcome::PartGroupRefused { .. }
                | ReceivedDocumentRouteOutcome::AwaitingDependency { .. }
                | ReceivedDocumentRouteOutcome::CoveredByCursor { .. } => {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    })
                }
            };
            insert_document_route_receipt_in_transaction(&transaction, &body.receipt)?;
            if let (Some(held), Some(part)) = (held.as_ref(), body.receipt.pending_part.as_ref()) {
                record_document_part_group_awaiting_files_in_transaction(
                    &transaction,
                    &DocumentPartGroupCoordinates {
                        scope_id: &body.receipt.scope_id,
                        lane_id: &body.receipt.lane_id,
                        history_generation: &body.receipt.history_generation,
                        epoch: body.receipt.epoch,
                        author_device_id: &body.receipt.author_device_id,
                        logical_document_id: &part.logical_document_id,
                        group_digest: part.group_digest,
                    },
                    &held.embedded_file_ids,
                )?;
            }
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &body.receipt, cursor)?;
            match durable_outcome {
                ReceivedDocumentRouteOutcome::Applied { .. } => {
                    ReceivedDocumentRouteOutcome::Applied {
                        accepted_cursor_sequence,
                    }
                }
                ReceivedDocumentRouteOutcome::ExactDuplicate { .. } => {
                    ReceivedDocumentRouteOutcome::ExactDuplicate {
                        accepted_cursor_sequence,
                    }
                }
                ReceivedDocumentRouteOutcome::Tombstoned { .. } => {
                    ReceivedDocumentRouteOutcome::Tombstoned {
                        accepted_cursor_sequence,
                    }
                }
                ReceivedDocumentRouteOutcome::PendingMultipart { .. } => {
                    match held.and_then(|held| held.dependency) {
                        Some(dependency) => ReceivedDocumentRouteOutcome::AwaitingDependency {
                            dependency,
                            accepted_cursor_sequence,
                        },
                        None => ReceivedDocumentRouteOutcome::PendingMultipart {
                            accepted_cursor_sequence,
                        },
                    }
                }
                ReceivedDocumentRouteOutcome::Refused { .. } => {
                    ReceivedDocumentRouteOutcome::Refused {
                        accepted_cursor_sequence,
                    }
                }
                ReceivedDocumentRouteOutcome::PartGroupRefused { .. }
                | ReceivedDocumentRouteOutcome::AwaitingDependency { .. }
                | ReceivedDocumentRouteOutcome::CoveredByCursor { .. } => {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    })
                }
            }
        }
        PreparedDocumentRouteReceipt::MultipartExactDuplicate(cursor) => {
            let terminal =
                terminal_document_route_receipt(&body.receipt, ReceiptSettlement::ExactDuplicate);
            insert_document_route_receipt_in_transaction(&transaction, &terminal)?;
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &terminal, cursor)?;
            ReceivedDocumentRouteOutcome::ExactDuplicate {
                accepted_cursor_sequence,
            }
        }
        PreparedDocumentRouteReceipt::MultipartConflict(cursor) => {
            let terminal =
                terminal_document_route_receipt(&body.receipt, ReceiptSettlement::Refused);
            insert_document_route_receipt_in_transaction(&transaction, &terminal)?;
            let accepted_cursor_sequence =
                advance_document_route_cursor_for_arrival(&transaction, &terminal, cursor)?;
            ReceivedDocumentRouteOutcome::Refused {
                accepted_cursor_sequence,
            }
        }
        PreparedDocumentRouteReceipt::PartGroupRefusal { cursor, group } => {
            let settlement = group.settlement;
            let reason = group.refusal_reason;
            let accepted_cursor_sequence = settle_document_part_group_refusal_in_transaction(
                &transaction,
                &body.receipt,
                &group,
                cursor,
            )?;
            if settlement == ReceiptSettlement::Tombstoned {
                ReceivedDocumentRouteOutcome::Tombstoned {
                    accepted_cursor_sequence,
                }
            } else {
                ReceivedDocumentRouteOutcome::PartGroupRefused {
                    accepted_cursor_sequence,
                    reason,
                }
            }
        }
    };
    transaction.commit()?;
    Ok(outcome)
}

enum PreparedDocumentRouteReceipt {
    Covered(u64),
    ExactDuplicate {
        cursor: u64,
        settlement: ReceiptSettlement,
    },
    New(u64),
    MultipartExactDuplicate(u64),
    MultipartConflict(u64),
    PartGroupRefusal {
        cursor: u64,
        group: SettledDocumentPartGroupRefusal,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SettledDocumentPartGroupRefusal {
    logical_document_id: String,
    group_digest: [u8; 32],
    settlement: ReceiptSettlement,
    refusal_reason: DocumentPartGroupRefusalReason,
}

fn prepare_document_route_receipt_in_transaction(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    refusal_discards_author_pending_groups: bool,
) -> Result<PreparedDocumentRouteReceipt, StoreError> {
    let cursor = require_document_route_generation_in_transaction(
        transaction,
        &receipt.scope_id,
        &receipt.lane_id,
        &receipt.history_generation,
    )?;
    if refusal_discards_author_pending_groups
        && receipt.settlement == ReceiptSettlement::Refused
        && receipt.pending_part.is_none()
    {
        refuse_author_pending_part_groups_in_transaction(transaction, receipt)?;
    }
    if receipt.relay_sequence <= cursor {
        if receipt.pending_part.is_some()
            && matches!(
                document_route_receipt_duplicate_settlement(transaction, receipt)?,
                Some(DocumentRouteReceiptDuplicate::Settled(
                    ReceiptSettlement::PendingMultipart
                ))
            )
        {
            return Ok(PreparedDocumentRouteReceipt::ExactDuplicate {
                cursor,
                settlement: ReceiptSettlement::PendingMultipart,
            });
        }
        return Ok(PreparedDocumentRouteReceipt::Covered(cursor));
    }
    match document_route_receipt_duplicate_settlement(transaction, receipt)? {
        Some(DocumentRouteReceiptDuplicate::Settled(settlement)) => {
            return Ok(PreparedDocumentRouteReceipt::ExactDuplicate { cursor, settlement })
        }
        Some(DocumentRouteReceiptDuplicate::PartGroupRefusal(group)) => {
            return Ok(PreparedDocumentRouteReceipt::PartGroupRefusal { cursor, group })
        }
        None => {}
    }
    reject_document_route_receipt_conflict(transaction, receipt)?;
    if let Some(part) = receipt.pending_part.as_ref() {
        if crate::is_deleted_surface_stream_in_connection(
            transaction,
            &receipt.scope_id,
            &part.logical_document_id,
        )? {
            reserve_document_route_receipt(transaction, receipt, cursor)?;
            return Ok(PreparedDocumentRouteReceipt::PartGroupRefusal {
                cursor,
                group: SettledDocumentPartGroupRefusal {
                    logical_document_id: part.logical_document_id.clone(),
                    group_digest: part.group_digest,
                    settlement: ReceiptSettlement::Tombstoned,
                    refusal_reason: DocumentPartGroupRefusalReason::DocumentTombstoned,
                },
            });
        }
        if let Some(refusal_reason) = refused_document_part_group_reason_in_transaction(
            transaction,
            receipt,
            part.logical_document_id.as_str(),
            part.group_digest,
        )? {
            reserve_document_route_receipt(transaction, receipt, cursor)?;
            return Ok(PreparedDocumentRouteReceipt::PartGroupRefusal {
                cursor,
                group: SettledDocumentPartGroupRefusal {
                    logical_document_id: part.logical_document_id.clone(),
                    group_digest: part.group_digest,
                    settlement: ReceiptSettlement::Refused,
                    refusal_reason,
                },
            });
        }
    }
    if let Some(part) = receipt.pending_part.as_ref() {
        match reserve_document_pending_part(transaction, receipt, part)? {
            DocumentPendingPartReservation::Reserved => {}
            DocumentPendingPartReservation::ExactDuplicate => {
                reserve_document_route_receipt(transaction, receipt, cursor)?;
                return Ok(PreparedDocumentRouteReceipt::MultipartExactDuplicate(
                    cursor,
                ));
            }
            DocumentPendingPartReservation::Conflicting => {
                refuse_conflicting_document_part_group(transaction, receipt, part)?;
                let advanced = advance_document_route_cursor_in_transaction(
                    transaction,
                    &receipt.scope_id,
                    &receipt.lane_id,
                    &receipt.history_generation,
                    cursor,
                )?;
                reserve_document_route_receipt(transaction, receipt, advanced)?;
                return Ok(PreparedDocumentRouteReceipt::MultipartConflict(advanced));
            }
        }
    }
    reserve_document_route_receipt(transaction, receipt, cursor)?;
    Ok(PreparedDocumentRouteReceipt::New(cursor))
}

fn refuse_author_pending_part_groups_in_transaction(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
) -> Result<(), StoreError> {
    let groups = {
        let mut statement = transaction.prepare(
            "SELECT DISTINCT epoch, pending_logical_document_id, part_group_digest
             FROM sync_document_route_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND author_device_id = ?4
               AND settlement_kind = 'pending-multipart'
               AND relay_sequence <= ?5",
        )?;
        let groups = statement
            .query_map(
                params![
                    receipt.scope_id.as_str(),
                    &receipt.lane_id,
                    &receipt.history_generation,
                    &receipt.author_device_id,
                    to_i64(receipt.relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefuseAuthorPendingPartGroupsInTransactionWriteReceiptRelaySequence)?,
                ],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Vec<u8>>(2)?,
                    ))
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        groups
    };
    for (epoch, logical_document_id, group_digest) in groups {
        let epoch = from_i64(epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefuseAuthorPendingPartGroupsInTransactionReadEpoch)?;
        let group_digest = <[u8; 32]>::try_from(group_digest.as_slice()).map_err(
            |std::array::TryFromSliceError { .. }| StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            },
        )?;
        mark_document_part_group_refused_by_coordinates_in_transaction(
            transaction,
            &DocumentPartGroupCoordinates {
                scope_id: &receipt.scope_id,
                lane_id: &receipt.lane_id,
                history_generation: &receipt.history_generation,
                epoch,
                author_device_id: &receipt.author_device_id,
                logical_document_id: &logical_document_id,
                group_digest,
            },
            Some(DocumentPartGroupRefusalReason::AuthorityRefused.as_str()),
        )?;
        transaction.execute(
            "UPDATE sync_document_route_receipts
             SET settlement_kind = ?1
             WHERE scope_id = ?2
               AND lane_id = ?3
               AND history_generation = ?4
               AND epoch = ?5
               AND author_device_id = ?6
               AND pending_logical_document_id = ?7
               AND part_group_digest = ?8
               AND settlement_kind = 'pending-multipart'",
            params![
                ReceiptSettlement::Refused.as_str(),
                receipt.scope_id.as_str(),
                &receipt.lane_id,
                &receipt.history_generation,
                to_i64(epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefuseAuthorPendingPartGroupsInTransactionWriteEpoch)?,
                &receipt.author_device_id,
                &logical_document_id,
                group_digest.as_slice(),
            ],
        )?;
    }
    Ok(())
}

fn refused_document_part_group_reason_in_transaction(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    logical_document_id: &str,
    group_digest: [u8; 32],
) -> Result<Option<DocumentPartGroupRefusalReason>, StoreError> {
    let marker = transaction
        .query_row(
            "SELECT refusal_reason
             FROM sync_document_pending_parts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND epoch = ?4
               AND author_device_id = ?5
               AND logical_document_id = ?6
               AND group_digest = ?7
               AND refusal_reason IS NOT NULL
               AND refusal_reason != ?8
             ORDER BY part_index
             LIMIT 1",
            params![
                receipt.scope_id.as_str(),
                &receipt.lane_id,
                &receipt.history_generation,
                to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefusedDocumentPartGroupReasonInTransactionWriteEpoch)?,
                &receipt.author_device_id,
                logical_document_id,
                group_digest.as_slice(),
                DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER,
            ],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten();
    Ok(marker
        .as_deref()
        .and_then(DocumentPartGroupRefusalReason::from_marker))
}

fn settle_document_part_group_refusal_in_transaction(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    group: &SettledDocumentPartGroupRefusal,
    cursor: u64,
) -> Result<u64, StoreError> {
    transaction.execute(
        "UPDATE sync_document_route_receipts
         SET settlement_kind = ?1
         WHERE scope_id = ?2
           AND lane_id = ?3
           AND history_generation = ?4
           AND epoch = ?5
           AND author_device_id = ?6
           AND pending_logical_document_id = ?7
           AND part_group_digest = ?8
           AND settlement_kind = 'pending-multipart'",
        params![
            group.settlement.as_str(),
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlSettleDocumentPartGroupRefusalInTransactionWriteEpoch)?,
            &receipt.author_device_id,
            &group.logical_document_id,
            group.group_digest.as_slice(),
        ],
    )?;
    mark_document_part_group_refused_by_coordinates_in_transaction(
        transaction,
        &DocumentPartGroupCoordinates {
            scope_id: &receipt.scope_id,
            lane_id: &receipt.lane_id,
            history_generation: &receipt.history_generation,
            epoch: receipt.epoch,
            author_device_id: &receipt.author_device_id,
            logical_document_id: &group.logical_document_id,
            group_digest: group.group_digest,
        },
        Some(group.refusal_reason.as_str()),
    )?;
    let receipted = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM sync_document_route_receipts
           WHERE scope_id = ?1
             AND lane_id = ?2
             AND history_generation = ?3
             AND relay_sequence = ?4
         )",
        params![
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(receipt.relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlSettleDocumentPartGroupRefusalInTransactionWriteReceiptRelaySequence)?,
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if !receipted {
        let settled = if group.settlement == ReceiptSettlement::Refused {
            let mut settled = receipt.clone();
            settled.settlement = ReceiptSettlement::Refused;
            settled
        } else {
            terminal_document_route_receipt(receipt, group.settlement)
        };
        insert_document_route_receipt_in_transaction(transaction, &settled)?;
    }
    advance_document_route_cursor_in_transaction(
        transaction,
        &receipt.scope_id,
        &receipt.lane_id,
        &receipt.history_generation,
        cursor,
    )
}

fn terminal_document_route_receipt(
    receipt: &DocumentRouteReceipt,
    settlement: ReceiptSettlement,
) -> DocumentRouteReceipt {
    let mut terminal = receipt.clone();
    terminal.settlement = settlement;
    terminal.pending_part = None;
    terminal
}

fn refuse_conflicting_document_part_group(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    part: &DocumentRoutePendingPart,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE sync_document_route_receipts
         SET settlement_kind = 'refused'
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND history_generation = ?3
           AND epoch = ?4
           AND author_device_id = ?5
           AND pending_logical_document_id = ?6
           AND part_group_digest = ?7
           AND settlement_kind = 'pending-multipart'",
        params![
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefuseConflictingDocumentPartGroupWriteEpoch)?,
            &receipt.author_device_id,
            &part.logical_document_id,
            part.group_digest.as_slice(),
        ],
    )?;
    transaction.execute(
        "UPDATE sync_document_pending_parts
         SET refusal_reason = ?1,
             awaiting_file_ids = NULL
         WHERE scope_id = ?2
           AND lane_id = ?3
           AND history_generation = ?4
           AND epoch = ?5
           AND author_device_id = ?6
           AND logical_document_id = ?7
           AND group_digest = ?8",
        params![
            DOCUMENT_MULTIPART_IDENTITY_CONFLICT_REASON,
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefuseConflictingDocumentPartGroupWriteEpochStep2)?,
            &receipt.author_device_id,
            &part.logical_document_id,
            part.group_digest.as_slice(),
        ],
    )?;
    Ok(())
}

fn insert_document_route_receipt_in_transaction(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT INTO sync_document_route_receipts
          (scope_id, lane_id, history_generation, relay_sequence,
           author_participant_id, author_device_id, epoch, lane_sequence,
           body_identity, pending_logical_document_id, part_group_digest, part_index,
           settlement_kind, protected_body_bytes, received_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(receipt.relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlInsertDocumentRouteReceiptInTransactionWriteReceiptRelaySequence)?,
            &receipt.author_participant_id,
            &receipt.author_device_id,
            to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlInsertDocumentRouteReceiptInTransactionWriteEpoch)?,
            to_i64(receipt.lane_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlInsertDocumentRouteReceiptInTransactionWriteReceiptLaneSequence)?,
            &receipt.body_identity,
            receipt
                .pending_part
                .as_ref()
                .map(|part| part.logical_document_id.as_str()),
            receipt
                .pending_part
                .as_ref()
                .map(|part| part.group_digest.as_slice()),
            receipt
                .pending_part
                .as_ref()
                .map(|part| to_i64(part.part_index, crate::StoreNumericField::SyncDocumentLaneReceiveSqlInsertDocumentRouteReceiptInTransactionWritePartPartIndex))
                .transpose()?,
            receipt.settlement.as_str(),
            to_i64(receipt.protected_body_bytes, crate::StoreNumericField::SyncDocumentLaneReceiveSqlInsertDocumentRouteReceiptInTransactionWriteReceiptProtectedBodyBytes)?,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLaneReceiveSqlInsertDocumentRouteReceiptInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncDocumentLaneReceiveSqlInsertDocumentRouteReceiptInTransactionWriteValue)?,
        ],
    )?;
    Ok(())
}

struct HeldSingleUpdate {
    dependency: Option<ReceiptDependency>,
    embedded_file_ids: std::collections::BTreeSet<String>,
}

fn hold_single_update_by_reference_in_transaction(
    transaction: &Transaction<'_>,
    body: &mut ReceivedDocumentRouteBody,
) -> Result<Option<HeldSingleUpdate>, StoreError> {
    if body.receipt.settlement != ReceiptSettlement::Applied || body.receipt.pending_part.is_some()
    {
        return Ok(None);
    }
    let update = body
        .update_bytes
        .as_deref()
        .ok_or(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        })?;
    let embedded_file_ids =
        super::document_file_references::embedded_file_ids_in_ydoc_update(update);
    let absence_confirmed = dependency_absence_confirmed(
        body.dependency_absence_confirmed_through,
        body.receipt.relay_sequence,
    );
    let already_held = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM sync_document_route_receipts
           WHERE scope_id = ?1
             AND lane_id = ?2
             AND history_generation = ?3
             AND relay_sequence = ?4
             AND settlement_kind = 'pending-multipart'
         )",
        params![
            body.receipt.scope_id.as_str(),
            &body.receipt.lane_id,
            &body.receipt.history_generation,
            to_i64(body.receipt.relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlHoldSingleUpdateByReferenceInTransactionWriteReceiptRelaySequence)?,
        ],
        |row| row.get::<_, bool>(0),
    )?;
    let dependency = match local_document_route_in_transaction(
        transaction,
        &body.local_space_id,
        &body.logical_document_id,
    )? {
        _ if already_held => None,
        LocalDocumentRoute::Unknown if !absence_confirmed => Some(ReceiptDependency::Binding),
        LocalDocumentRoute::Arriving | LocalDocumentRoute::Unknown => None,
        LocalDocumentRoute::Installed
            if embedded_files_hold(transaction, &embedded_file_ids, absence_confirmed)? =>
        {
            Some(ReceiptDependency::File {
                embedded_file_ids: embedded_file_ids.clone(),
            })
        }
        LocalDocumentRoute::Installed | LocalDocumentRoute::Tombstoned => return Ok(None),
    };
    let group_digest = facets_crypto::document_lane_update_sha256(update);
    body.update_bytes = None;
    body.receipt.pending_part = Some(DocumentRoutePendingPart {
        logical_document_id: body.logical_document_id.clone(),
        group_digest,
        part_index: 1,
        part_count: 1,
    });
    body.receipt.settlement = ReceiptSettlement::PendingMultipart;
    validate_document_route_receipt(&body.receipt)?;
    Ok(Some(HeldSingleUpdate {
        dependency,
        embedded_file_ids,
    }))
}

fn advance_document_route_cursor_for_arrival(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    cursor: u64,
) -> Result<u64, StoreError> {
    advance_document_route_cursor_in_transaction(
        transaction,
        &receipt.scope_id,
        &receipt.lane_id,
        &receipt.history_generation,
        cursor,
    )
}

pub(crate) fn commit_replayed_document_route_receipt_in_transaction(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
) -> Result<u64, StoreError> {
    validate_document_route_receipt(receipt)?;
    match prepare_document_route_receipt_in_transaction(transaction, receipt, true)? {
        PreparedDocumentRouteReceipt::Covered(cursor) => Ok(cursor),
        PreparedDocumentRouteReceipt::ExactDuplicate { cursor, .. } => {
            advance_document_route_cursor_for_arrival(transaction, receipt, cursor)
        }
        PreparedDocumentRouteReceipt::New(cursor) => {
            insert_document_route_receipt_in_transaction(transaction, receipt)?;
            advance_document_route_cursor_for_arrival(transaction, receipt, cursor)
        }
        PreparedDocumentRouteReceipt::MultipartExactDuplicate(cursor) => {
            let terminal =
                terminal_document_route_receipt(receipt, ReceiptSettlement::ExactDuplicate);
            insert_document_route_receipt_in_transaction(transaction, &terminal)?;
            advance_document_route_cursor_for_arrival(transaction, &terminal, cursor)
        }
        PreparedDocumentRouteReceipt::MultipartConflict(cursor) => {
            let terminal = terminal_document_route_receipt(receipt, ReceiptSettlement::Refused);
            insert_document_route_receipt_in_transaction(transaction, &terminal)?;
            advance_document_route_cursor_for_arrival(transaction, &terminal, cursor)
        }
        PreparedDocumentRouteReceipt::PartGroupRefusal { cursor, group } => {
            settle_document_part_group_refusal_in_transaction(transaction, receipt, &group, cursor)
        }
    }
}

pub(crate) fn settle_document_route_multipart_for_arrival_to_connection(
    connection: &mut Connection,
    request: DocumentRouteMultipartSettlement,
) -> Result<DocumentRouteMultipartSettlementOutcome, StoreError> {
    validate_document_route_multipart_settlement(&request)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let cursor = require_document_route_generation_in_transaction(
        &transaction,
        &request.scope_id,
        &request.lane_id,
        &request.history_generation,
    )?;
    let parts = load_document_pending_parts_in_transaction(&transaction, &request)?;
    if multipart_is_covered_by_cursor(&parts)? {
        transaction.commit()?;
        return Ok(DocumentRouteMultipartSettlementOutcome::CoveredByCursor {
            accepted_cursor_sequence: cursor,
        });
    }
    if parts.is_empty() {
        if request.settlement == ReceiptSettlement::Applied
            && multipart_effect_is_durable(&transaction, &request)?
        {
            let accepted_cursor_sequence = advance_document_route_cursor_in_transaction(
                &transaction,
                &request.scope_id,
                &request.lane_id,
                &request.history_generation,
                cursor,
            )?;
            transaction.commit()?;
            return Ok(DocumentRouteMultipartSettlementOutcome::Settled {
                accepted_cursor_sequence,
            });
        }
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if request.settlement == ReceiptSettlement::Refused
        && multipart_refusal_is_durable(&request, &parts)?
    {
        transaction.commit()?;
        return Ok(DocumentRouteMultipartSettlementOutcome::Refused {
            accepted_cursor_sequence: cursor,
        });
    }
    if request.settlement == ReceiptSettlement::Applied {
        let part_count = parts
            .first()
            .ok_or(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })?
            .1;
        if part_count == 0
            || part_count > DOCUMENT_UPDATE_PART_MAX_COUNT
            || parts.iter().any(|part| part.1 != part_count)
            || u64::try_from(parts.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLaneReceiveSqlSettleDocumentRouteMultipartForArrivalToConnectionCheckPartsLen, prior_cause: None })? > part_count
        {
            return Err(StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct });
        }
        if u64::try_from(parts.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLaneReceiveSqlSettleDocumentRouteMultipartForArrivalToConnectionCheckPartsLen2, prior_cause: None })? < part_count {
            transaction.commit()?;
            return Ok(DocumentRouteMultipartSettlementOutcome::Pending {
                accepted_cursor_sequence: cursor,
            });
        }
    }
    let refusal_reason = request.refusal_reason.clone();
    let effective_settlement = match request.settlement {
        ReceiptSettlement::Applied => {
            let absence_confirmed = dependency_absence_confirmed(
                request.dependency_absence_confirmed_through,
                last_document_part_group_relay_sequence(&transaction, &request)?,
            );
            match local_document_route_in_transaction(
                &transaction,
                &request.local_space_id,
                &request.logical_document_id,
            )? {
                LocalDocumentRoute::Unknown if !absence_confirmed => {
                    return Ok(
                        DocumentRouteMultipartSettlementOutcome::AwaitingDependency {
                            dependency: ReceiptDependency::Binding,
                            accepted_cursor_sequence: cursor,
                        },
                    );
                }
                LocalDocumentRoute::Arriving | LocalDocumentRoute::Unknown => {
                    return Ok(DocumentRouteMultipartSettlementOutcome::Pending {
                        accepted_cursor_sequence: cursor,
                    });
                }
                LocalDocumentRoute::Tombstoned => ReceiptSettlement::Tombstoned,
                LocalDocumentRoute::Installed => {
                    if let Some(embedded_file_ids) =
                        load_document_part_group_awaiting_files_in_transaction(
                            &transaction,
                            &request,
                        )?
                    {
                        if embedded_files_hold(&transaction, &embedded_file_ids, absence_confirmed)?
                        {
                            return Ok(
                                DocumentRouteMultipartSettlementOutcome::AwaitingDependency {
                                    dependency: ReceiptDependency::File { embedded_file_ids },
                                    accepted_cursor_sequence: cursor,
                                },
                            );
                        }
                    }
                    let Some(part_chunks) = request.part_chunks.as_ref() else {
                        return Ok(DocumentRouteMultipartSettlementOutcome::PartsRequired {
                            parts: load_document_part_group_held_parts_in_transaction(
                                &transaction,
                                &request,
                            )?,
                            accepted_cursor_sequence: cursor,
                        });
                    };
                    let update =
                        validate_complete_document_part_group(&request, &parts, part_chunks)?;
                    let embedded_file_ids =
                        super::document_file_references::embedded_file_ids_in_ydoc_update(&update);
                    if embedded_files_hold(&transaction, &embedded_file_ids, absence_confirmed)? {
                        record_document_part_group_awaiting_files_in_transaction(
                            &transaction,
                            &DocumentPartGroupCoordinates {
                                scope_id: &request.scope_id,
                                lane_id: &request.lane_id,
                                history_generation: &request.history_generation,
                                epoch: request.epoch,
                                author_device_id: &request.author_device_id,
                                logical_document_id: &request.logical_document_id,
                                group_digest: request.group_digest,
                            },
                            &embedded_file_ids,
                        )?;
                        transaction.commit()?;
                        return Ok(
                            DocumentRouteMultipartSettlementOutcome::AwaitingDependency {
                                dependency: ReceiptDependency::File { embedded_file_ids },
                                accepted_cursor_sequence: cursor,
                            },
                        );
                    }
                    persist_document_multipart_effect(&transaction, &request, update)?
                }
            }
        }
        _ => ReceiptSettlement::Refused,
    };
    let clear_part_coordinates = effective_settlement != ReceiptSettlement::Refused;
    let changed = transaction.execute(
        "UPDATE sync_document_route_receipts
         SET settlement_kind = ?1,
             pending_logical_document_id = CASE WHEN ?2 THEN NULL ELSE pending_logical_document_id END,
             part_group_digest = CASE WHEN ?2 THEN NULL ELSE part_group_digest END,
             part_index = CASE WHEN ?2 THEN NULL ELSE part_index END
         WHERE scope_id = ?3
           AND lane_id = ?4
           AND history_generation = ?5
           AND author_device_id = ?6
           AND epoch = ?7
           AND pending_logical_document_id = ?8
           AND part_group_digest = ?9
           AND settlement_kind = 'pending-multipart'",
        params![
            effective_settlement.as_str(),
            clear_part_coordinates,
            request.scope_id.as_str(),
            &request.lane_id,
            &request.history_generation,
            &request.author_device_id,
            to_i64(request.epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlSettleDocumentRouteMultipartForArrivalToConnectionWriteEpoch)?,
            &request.logical_document_id,
            request.group_digest.as_slice(),
        ],
    )?;
    if changed != parts.len() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if effective_settlement == ReceiptSettlement::Refused {
        mark_document_part_group_refused_by_coordinates_in_transaction(
            &transaction,
            &DocumentPartGroupCoordinates {
                scope_id: &request.scope_id,
                lane_id: &request.lane_id,
                history_generation: &request.history_generation,
                epoch: request.epoch,
                author_device_id: &request.author_device_id,
                logical_document_id: &request.logical_document_id,
                group_digest: request.group_digest,
            },
            refusal_reason.as_deref(),
        )?;
    } else {
        delete_document_part_group_in_transaction(&transaction, &request)?;
    }
    let accepted_cursor_sequence = advance_document_route_cursor_in_transaction(
        &transaction,
        &request.scope_id,
        &request.lane_id,
        &request.history_generation,
        cursor,
    )?;
    transaction.commit()?;
    Ok(if effective_settlement == ReceiptSettlement::Refused {
        DocumentRouteMultipartSettlementOutcome::Refused {
            accepted_cursor_sequence,
        }
    } else {
        DocumentRouteMultipartSettlementOutcome::Settled {
            accepted_cursor_sequence,
        }
    })
}

fn last_document_part_group_relay_sequence(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
) -> Result<u64, StoreError> {
    transaction
        .query_row(
            "SELECT MAX(relay_sequence)
             FROM sync_document_route_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND author_device_id = ?4
               AND epoch = ?5
               AND pending_logical_document_id = ?6
               AND part_group_digest = ?7",
            params![
                request.scope_id.as_str(),
                &request.lane_id,
                &request.history_generation,
                &request.author_device_id,
                to_i64(request.epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlLastDocumentPartGroupRelaySequenceWriteEpoch)?,
                &request.logical_document_id,
                request.group_digest.as_slice(),
            ],
            |row| row.get::<_, Option<i64>>(0),
        )?
        .map(|value| from_i64(value, crate::StoreNumericField::SyncDocumentLaneReceiveSqlLastDocumentPartGroupRelaySequenceReadValue))
        .transpose()?
        .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })
}

fn embedded_files_hold(
    transaction: &Transaction<'_>,
    embedded_file_ids: &std::collections::BTreeSet<String>,
    absence_confirmed: bool,
) -> Result<bool, StoreError> {
    use super::document_file_references::EmbeddedFilesReadiness;
    Ok(
        match super::document_file_references::embedded_files_readiness_in_transaction(
            transaction,
            embedded_file_ids,
        )? {
            EmbeddedFilesReadiness::Ready => false,
            EmbeddedFilesReadiness::Unknown => !absence_confirmed,
            EmbeddedFilesReadiness::BytesMissing => true,
        },
    )
}

fn dependency_absence_confirmed(confirmed_through: Option<u64>, relay_sequence: u64) -> bool {
    confirmed_through.is_some_and(|confirmed_through| relay_sequence <= confirmed_through)
}

enum LocalDocumentRoute {
    Installed,
    Arriving,
    Tombstoned,
    Unknown,
}

fn local_document_route_in_transaction(
    transaction: &Transaction<'_>,
    local_space_id: &facets_sync::SpaceId,
    logical_document_id: &str,
) -> Result<LocalDocumentRoute, StoreError> {
    let scope_id = ScopeId::for_space(local_space_id);
    if crate::is_deleted_surface_stream_in_connection(transaction, &scope_id, logical_document_id)?
    {
        return Ok(LocalDocumentRoute::Tombstoned);
    }
    let installed = crate::load_surface_binding_by_stream_from_connection(
        transaction,
        &scope_id,
        logical_document_id,
    )?
    .is_some_and(|binding| {
        binding
            .binding_key
            .starts_with(crate::PROJECT_DOCUMENT_BINDING_PREFIX)
    });
    Ok(if installed {
        if document_is_arriving_in_connection(transaction, &scope_id, logical_document_id)? {
            LocalDocumentRoute::Arriving
        } else {
            LocalDocumentRoute::Installed
        }
    } else {
        LocalDocumentRoute::Unknown
    })
}

pub(crate) fn cross_document_route_history_gone_before_removal_cutoff_to_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    through_relay_sequence: u64,
) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let cursor = load_document_route_cursor_from_connection(&transaction, scope_id, lane_id)?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    advance_document_route_cursor_to_in_transaction(
        &transaction,
        scope_id,
        lane_id,
        &cursor.history_generation,
        through_relay_sequence,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn advance_document_route_cursor_to_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    history_generation: &str,
    covered_through_sequence: u64,
) -> Result<u64, StoreError> {
    let current = require_document_route_generation_in_transaction(
        transaction,
        scope_id,
        lane_id,
        history_generation,
    )?;
    mark_document_multipart_groups_covered_through_cursor(
        transaction,
        scope_id,
        lane_id,
        history_generation,
        covered_through_sequence,
    )?;
    advance_document_route_cursor_in_transaction(
        transaction,
        scope_id,
        lane_id,
        history_generation,
        current.max(covered_through_sequence),
    )
}

fn validate_document_route_receipt(receipt: &DocumentRouteReceipt) -> Result<(), StoreError> {
    validate_scope_id(&receipt.scope_id)?;
    validate_stream_id(&receipt.lane_id)?;
    validate_participant_id(&receipt.author_participant_id)?;
    validate_device_id(&receipt.author_device_id)?;
    validate_body_identity(&receipt.body_identity)?;
    if required_text_is_invalid(&receipt.history_generation)
        || receipt.relay_sequence == 0
        || receipt.epoch == 0
        || receipt.lane_sequence == 0
        || receipt.protected_body_bytes == 0
        || receipt.protected_body_bytes > facets_sync::RELAY_MAX_ENVELOPE_BYTES as u64
        || (receipt.settlement == ReceiptSettlement::PendingMultipart)
            != receipt.pending_part.is_some()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if let Some(part) = receipt.pending_part.as_ref() {
        validate_stream_id(&part.logical_document_id)?;
        if part.part_index == 0
            || part.part_index > part.part_count
            || part.part_count > DOCUMENT_UPDATE_PART_MAX_COUNT
        {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }
    Ok(())
}

fn validate_received_document_route_body(
    body: &ReceivedDocumentRouteBody,
) -> Result<(), StoreError> {
    validate_document_route_receipt(&body.receipt)?;
    crate::validate_space_id(&facets_sync::SpaceId::from(body.local_space_id.as_str()))?;
    validate_stream_id(&body.logical_document_id)?;
    validate_local_document_route(
        &body.local_space_id,
        &body.receipt.lane_id,
        &body.logical_document_id,
    )?;
    match body.receipt.settlement {
        ReceiptSettlement::Applied if body.update_bytes.is_some() => {}
        ReceiptSettlement::PendingMultipart | ReceiptSettlement::Refused
            if body.update_bytes.is_none() => {}
        _ => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })
        }
    }
    if body.receipt.settlement == ReceiptSettlement::PendingMultipart
        && body
            .receipt
            .pending_part
            .as_ref()
            .is_none_or(|part| part.logical_document_id != body.logical_document_id)
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if let Some(update_bytes) = body.update_bytes.as_deref() {
        validate_ydoc_update(update_bytes)?;
    }
    Ok(())
}

fn validate_document_route_multipart_settlement(
    request: &DocumentRouteMultipartSettlement,
) -> Result<(), StoreError> {
    validate_scope_id(&request.scope_id)?;
    crate::validate_space_id(&facets_sync::SpaceId::from(request.local_space_id.as_str()))?;
    validate_stream_id(&request.lane_id)?;
    validate_device_id(&request.author_device_id)?;
    validate_stream_id(&request.logical_document_id)?;
    validate_local_document_route(
        &request.local_space_id,
        &request.lane_id,
        &request.logical_document_id,
    )?;
    if required_text_is_invalid(&request.history_generation)
        || request.epoch == 0
        || !matches!(
            request.settlement,
            ReceiptSettlement::Applied | ReceiptSettlement::Refused
        )
        || (request.settlement == ReceiptSettlement::Refused)
            != request
                .refusal_reason
                .as_deref()
                .is_some_and(|reason| !required_text_is_invalid(reason))
        || request.refusal_reason.as_deref() == Some(DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_local_document_route(
    local_space_id: &facets_sync::SpaceId,
    lane_id: &str,
    logical_document_id: &str,
) -> Result<(), StoreError> {
    if lane_id != format!("{SPACE_DOCUMENT_LANE_STREAM_PREFIX}{local_space_id}")
        || !logical_document_id.starts_with(&format!("local-surface:{local_space_id}:"))
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

fn require_document_route_generation_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    history_generation: &str,
) -> Result<u64, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(lane_id)?;
    if required_text_is_invalid(history_generation) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let row = transaction
        .query_row(
            "SELECT history_generation, accepted_cursor_sequence
             FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), lane_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?
        .ok_or(StoreError::DocumentLaneAuthorityGap(
            crate::DocumentLaneAuthorityGap::DocumentHistoryGenerationMissing,
        ))?;
    if row.0 != history_generation {
        return Err(StoreError::RelayHistoryReplaced);
    }
    from_i64(
        row.1,
        crate::StoreNumericField::SyncDocumentLaneReceiveSqlRequireDocumentRouteGenerationInTransactionReadRow1,
    )
}

enum DocumentRouteReceiptDuplicate {
    Settled(ReceiptSettlement),
    PartGroupRefusal(SettledDocumentPartGroupRefusal),
}

fn document_route_receipt_duplicate_settlement(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
) -> Result<Option<DocumentRouteReceiptDuplicate>, StoreError> {
    let existing = transaction
        .query_row(
            "SELECT author_participant_id, author_device_id, epoch, lane_sequence,
                    body_identity, settlement_kind, protected_body_bytes,
                    pending_logical_document_id, part_group_digest, part_index
             FROM sync_document_route_receipts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND relay_sequence = ?4",
            params![
                receipt.scope_id.as_str(),
                &receipt.lane_id,
                &receipt.history_generation,
                to_i64(receipt.relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlDocumentRouteReceiptDuplicateSettlementWriteReceiptRelaySequence)?,
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, Option<String>>(7)?,
                    row.get::<_, Option<Vec<u8>>>(8)?,
                    row.get::<_, Option<i64>>(9)?,
                ))
            },
        )
        .optional()?;
    let Some(existing) = existing else {
        return Ok(None);
    };
    let existing_settlement = ReceiptSettlement::from_str(&existing.5)?;
    let same_outer_body = existing.0 == receipt.author_participant_id
        && existing.1 == receipt.author_device_id
        && from_i64(existing.2, crate::StoreNumericField::SyncDocumentLaneReceiveSqlDocumentRouteReceiptDuplicateSettlementReadExisting2)? == receipt.epoch
        && from_i64(existing.3, crate::StoreNumericField::SyncDocumentLaneReceiveSqlDocumentRouteReceiptDuplicateSettlementReadExisting3)? == receipt.lane_sequence
        && existing.4 == receipt.body_identity
        && from_i64(existing.6, crate::StoreNumericField::SyncDocumentLaneReceiveSqlDocumentRouteReceiptDuplicateSettlementReadExisting6)? == receipt.protected_body_bytes;
    if !same_outer_body {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if receipt.settlement == ReceiptSettlement::Refused
        && existing_settlement == ReceiptSettlement::PendingMultipart
    {
        let logical_document_id =
            existing
                .7
                .as_deref()
                .map(str::to_string)
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                })?;
        let group_digest = existing
            .8
            .as_deref()
            .map(<[u8; 32]>::try_from)
            .transpose()
            .map_err(
                |std::array::TryFromSliceError { .. }| StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                },
            )?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })?;
        return Ok(Some(DocumentRouteReceiptDuplicate::PartGroupRefusal(
            SettledDocumentPartGroupRefusal {
                logical_document_id,
                group_digest,
                settlement: ReceiptSettlement::Refused,
                refusal_reason: DocumentPartGroupRefusalReason::AuthorityRefused,
            },
        )));
    }
    let refused_single_transition = existing_settlement == ReceiptSettlement::Refused
        && receipt.settlement == ReceiptSettlement::Applied
        && existing.7.is_none()
        && existing.8.is_none()
        && existing.9.is_none();
    let pending_transition = receipt.settlement == ReceiptSettlement::PendingMultipart
        && matches!(
            existing_settlement,
            ReceiptSettlement::PendingMultipart
                | ReceiptSettlement::Applied
                | ReceiptSettlement::Tombstoned
                | ReceiptSettlement::Refused
        );
    if existing_settlement != receipt.settlement
        && receipt.settlement != ReceiptSettlement::ExactDuplicate
        && !pending_transition
        && !refused_single_transition
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if refused_single_transition {
        return Ok(Some(DocumentRouteReceiptDuplicate::Settled(
            existing_settlement,
        )));
    }
    if existing_settlement == ReceiptSettlement::PendingMultipart {
        let part = receipt
            .pending_part
            .as_ref()
            .ok_or(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })?;
        if existing.7.as_deref() != Some(part.logical_document_id.as_str())
            || existing.8.as_deref() != Some(part.group_digest.as_slice())
            || existing.9.map(|value| from_i64(value, crate::StoreNumericField::SyncDocumentLaneReceiveSqlDocumentRouteReceiptDuplicateSettlementReadValue)).transpose()? != Some(part.part_index)
        {
            return Err(StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct });
        }
        validate_existing_document_pending_part(transaction, receipt, part)?;
    } else if existing_settlement == ReceiptSettlement::Refused
        && receipt.settlement == ReceiptSettlement::PendingMultipart
    {
        let part = receipt
            .pending_part
            .as_ref()
            .ok_or(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })?;
        if existing.7.as_deref() != Some(part.logical_document_id.as_str())
            || existing.8.as_deref() != Some(part.group_digest.as_slice())
            || existing.9.map(|value| from_i64(value, crate::StoreNumericField::SyncDocumentLaneReceiveSqlDocumentRouteReceiptDuplicateSettlementReadValueStep2)).transpose()? != Some(part.part_index)
        {
            return Err(StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct });
        }
    } else if !(existing_settlement == receipt.settlement
        && matches!(
            existing_settlement,
            ReceiptSettlement::Refused | ReceiptSettlement::Tombstoned
        ))
        && (existing.7.is_some() || existing.8.is_some() || existing.9.is_some())
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(Some(DocumentRouteReceiptDuplicate::Settled(
        existing_settlement,
    )))
}

fn reject_document_route_receipt_conflict(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
) -> Result<(), StoreError> {
    let competing = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM sync_document_route_receipts
           WHERE scope_id = ?1
             AND lane_id = ?2
             AND history_generation = ?3
             AND author_device_id = ?4
             AND lane_sequence = ?5
         )",
        params![
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            &receipt.author_device_id,
            to_i64(receipt.lane_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRejectDocumentRouteReceiptConflictWriteReceiptLaneSequence)?,
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if competing {
        Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        })
    } else {
        Ok(())
    }
}

fn reserve_document_route_receipt(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    cursor: u64,
) -> Result<(), StoreError> {
    let pending_between = transaction.query_row(
        "SELECT COUNT(*)
         FROM sync_document_route_receipts
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND history_generation = ?3
           AND relay_sequence > ?4
           AND relay_sequence < ?5
           AND settlement_kind = ?6",
        params![
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(cursor, crate::StoreNumericField::SyncDocumentLaneReceiveSqlReserveDocumentRouteReceiptWriteCursor)?,
            to_i64(receipt.relay_sequence, crate::StoreNumericField::SyncDocumentLaneReceiveSqlReserveDocumentRouteReceiptWriteReceiptRelaySequence)?,
            ReceiptSettlement::PendingMultipart.as_str(),
        ],
        |row| row.get::<_, i64>(0),
    )?;
    if from_i64(
        pending_between,
        crate::StoreNumericField::SyncDocumentLaneReceiveSqlReserveDocumentRouteReceiptReadPendingBetween,
    )?
    .checked_add(cursor)
    .and_then(|prefix_end| prefix_end.checked_add(1))
        == Some(receipt.relay_sequence)
    {
        return Ok(());
    }
    let (rows, bytes) = transaction.query_row(
        "SELECT COUNT(*), COALESCE(SUM(protected_body_bytes), 0)
         FROM sync_document_route_receipts
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND history_generation = ?3
           AND relay_sequence > ?4",
        params![
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(
                cursor,
                crate::StoreNumericField::SyncDocumentLaneReceiveSqlReserveDocumentRouteReceiptWriteCursorStep2
            )?,
        ],
        |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
    )?;
    if from_i64(
        rows,
        crate::StoreNumericField::SyncDocumentLaneReceiveSqlReserveDocumentRouteReceiptReadRows,
    )? >= DOCUMENT_SPARSE_ROW_LIMIT
        || from_i64(
            bytes,
            crate::StoreNumericField::SyncDocumentLaneReceiveSqlReserveDocumentRouteReceiptReadBytes,
        )?
        .checked_add(receipt.protected_body_bytes)
        .ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SyncDocumentLaneReceiveSqlReserveDocumentRouteReceiptCheckRange, prior_cause: None })? > DOCUMENT_SPARSE_BYTE_LIMIT
    {
        return Err(StoreError::SyncSparseReceiptLimitExceeded);
    }
    Ok(())
}

fn persist_document_multipart_effect(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
    update_bytes: Vec<u8>,
) -> Result<ReceiptSettlement, StoreError> {
    if crate::is_deleted_surface_stream_in_connection(
        transaction,
        &facets_sync::ScopeId::for_space(&request.local_space_id),
        &request.logical_document_id,
    )? {
        return Ok(ReceiptSettlement::Tombstoned);
    }
    let origin_id = multipart_effect_origin(request);
    if let Some(existing) = load_multipart_effect(transaction, request, &origin_id)? {
        if existing != update_bytes {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        return Ok(ReceiptSettlement::ExactDuplicate);
    }
    if let Some(sequence) = exact_document_update_sequence(
        transaction,
        &facets_sync::ScopeId::for_space(&request.local_space_id),
        &request.logical_document_id,
        &update_bytes,
    )? {
        crate::record_opaque_update_provenance_in_transaction(
            transaction,
            &facets_sync::ScopeId::for_space(&request.local_space_id),
            &request.logical_document_id,
            sequence,
            &origin_id,
        )?;
        return Ok(ReceiptSettlement::ExactDuplicate);
    }
    let sequence = crate::read_head_sequence(
        transaction,
        &facets_sync::ScopeId::for_space(&request.local_space_id),
        &request.logical_document_id,
    )?
    .unwrap_or(0)
    .checked_add(1)
    .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncDocumentLaneReceiveSqlPersistDocumentMultipartEffectCheckRange, prior_cause: None })?;
    crate::insert_update_in_transaction(
        transaction,
        NewOpaqueUpdate {
            scope_id: ScopeId::for_space(&SpaceId::from(request.local_space_id.as_str())),
            stream_id: request.logical_document_id.clone(),
            expected_after_sequence: None,
            update_bytes,
            origin_id: Some(origin_id),
        },
        sequence,
        OpaqueUpdateBody::ReconstructableYdocHistory,
    )?;
    Ok(ReceiptSettlement::Applied)
}

fn persist_document_route_single_effect(
    transaction: &Transaction<'_>,
    origin_id: String,
    local_space_id: &facets_sync::SpaceId,
    logical_document_id: &str,
    update_bytes: Vec<u8>,
) -> Result<ReceivedDocumentRouteOutcome, StoreError> {
    if crate::is_deleted_surface_stream_in_connection(
        transaction,
        &facets_sync::ScopeId::for_space(local_space_id),
        logical_document_id,
    )? {
        return Ok(ReceivedDocumentRouteOutcome::Tombstoned {
            accepted_cursor_sequence: 0,
        });
    }
    let existing = transaction
        .query_row(
            "SELECT updates.update_bytes
             FROM opaque_updates AS updates
             JOIN opaque_update_provenance AS provenance
               ON provenance.scope_id = updates.scope_id
              AND provenance.stream_id = updates.stream_id
              AND provenance.sequence = updates.sequence
             WHERE updates.scope_id = ?1
               AND updates.stream_id = ?2
               AND provenance.origin_id = ?3",
            params![local_space_id.as_str(), logical_document_id, &origin_id],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()?;
    if let Some(existing) = existing {
        if existing != update_bytes {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        return Ok(ReceivedDocumentRouteOutcome::ExactDuplicate {
            accepted_cursor_sequence: 0,
        });
    }
    if let Some(sequence) = exact_document_update_sequence(
        transaction,
        &facets_sync::ScopeId::for_space(local_space_id),
        logical_document_id,
        &update_bytes,
    )? {
        crate::record_opaque_update_provenance_in_transaction(
            transaction,
            &facets_sync::ScopeId::for_space(local_space_id),
            logical_document_id,
            sequence,
            &origin_id,
        )?;
        return Ok(ReceivedDocumentRouteOutcome::ExactDuplicate {
            accepted_cursor_sequence: 0,
        });
    }
    let sequence = crate::read_head_sequence(
        transaction,
        &facets_sync::ScopeId::for_space(local_space_id),
        logical_document_id,
    )?
    .unwrap_or(0)
    .checked_add(1)
    .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncDocumentLaneReceiveSqlPersistDocumentRouteSingleEffectCheckRange, prior_cause: None })?;
    crate::insert_update_in_transaction(
        transaction,
        NewOpaqueUpdate {
            scope_id: ScopeId::for_space(&(local_space_id).clone()),
            stream_id: logical_document_id.to_string(),
            expected_after_sequence: None,
            update_bytes,
            origin_id: Some(origin_id),
        },
        sequence,
        OpaqueUpdateBody::ReconstructableYdocHistory,
    )?;
    Ok(ReceivedDocumentRouteOutcome::Applied {
        accepted_cursor_sequence: 0,
    })
}

fn exact_document_update_sequence(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    update_bytes: &[u8],
) -> Result<Option<u64>, StoreError> {
    transaction
        .query_row(
            "SELECT sequence FROM opaque_updates
             WHERE scope_id = ?1 AND stream_id = ?2 AND update_bytes = ?3
             ORDER BY sequence
             LIMIT 1",
            params![scope_id.as_str(), stream_id, update_bytes],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncDocumentLaneReceiveSqlExactDocumentUpdateSequenceReadValue,
            )
        })
        .transpose()
}

fn multipart_effect_is_durable(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
) -> Result<bool, StoreError> {
    if crate::is_deleted_surface_stream_in_connection(
        transaction,
        &facets_sync::ScopeId::for_space(&request.local_space_id),
        &request.logical_document_id,
    )? {
        return Ok(true);
    }
    let origin_id = multipart_effect_origin(request);
    let Some(existing) = load_multipart_effect(transaction, request, &origin_id)? else {
        return Ok(false);
    };
    let digest = facets_crypto::document_lane_update_sha256(&existing);
    if digest != request.group_digest {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    validate_ydoc_update(&existing)?;
    Ok(true)
}

fn load_multipart_effect(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
    origin_id: &str,
) -> Result<Option<Vec<u8>>, StoreError> {
    let rows = transaction
        .prepare(
            "SELECT updates.update_bytes
             FROM opaque_updates AS updates
             JOIN opaque_update_provenance AS provenance
               ON provenance.scope_id = updates.scope_id
              AND provenance.stream_id = updates.stream_id
              AND provenance.sequence = updates.sequence
             WHERE updates.scope_id = ?1
               AND updates.stream_id = ?2
               AND provenance.origin_id = ?3
             ORDER BY updates.sequence",
        )?
        .query_map(
            params![
                request.local_space_id.as_str(),
                &request.logical_document_id,
                origin_id
            ],
            |row| row.get::<_, Vec<u8>>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    match rows.as_slice() {
        [] => Ok(None),
        [bytes] => Ok(Some(bytes.clone())),
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

fn document_group_digest_hex(group_digest: &[u8; 32]) -> String {
    group_digest
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()
}

fn multipart_effect_origin(request: &DocumentRouteMultipartSettlement) -> String {
    let group_digest = document_group_digest_hex(&request.group_digest);
    format!(
        "document-route-multipart:{}:{}:{}:{}:{}",
        request.lane_id,
        request.history_generation,
        request.epoch,
        request.author_device_id,
        group_digest,
    )
}

fn advance_document_route_cursor_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    history_generation: &str,
    mut cursor: u64,
) -> Result<u64, StoreError> {
    loop {
        let Some(next) = cursor.checked_add(1) else {
            return Err(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLaneReceiveSqlAdvanceDocumentRouteCursorInTransactionCheckCursor, prior_cause: None });
        };
        let settlement = transaction
            .query_row(
                "SELECT settlement_kind
                 FROM sync_document_route_receipts
                 WHERE scope_id = ?1
                   AND lane_id = ?2
                   AND history_generation = ?3
                   AND relay_sequence = ?4",
                params![
                    scope_id.as_str(),
                    lane_id,
                    history_generation,
                    to_i64(next, crate::StoreNumericField::SyncDocumentLaneReceiveSqlAdvanceDocumentRouteCursorInTransactionWriteNext)?
                ],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        match settlement
            .as_deref()
            .map(ReceiptSettlement::from_str)
            .transpose()?
        {
            Some(_) => cursor = next,
            None => break,
        }
    }
    transaction.execute(
        "UPDATE sync_relay_history
         SET accepted_cursor_sequence = ?1,
             updated_at_unix_ms = ?2
         WHERE scope_id = ?3
           AND stream_id = ?4
           AND history_generation = ?5",
        params![
            to_i64(cursor, crate::StoreNumericField::SyncDocumentLaneReceiveSqlAdvanceDocumentRouteCursorInTransactionWriteCursor)?,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLaneReceiveSqlAdvanceDocumentRouteCursorInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncDocumentLaneReceiveSqlAdvanceDocumentRouteCursorInTransactionWriteValue)?,
            scope_id.as_str(),
            lane_id,
            history_generation,
        ],
    )?;
    prune_document_route_state_through_cursor(
        transaction,
        scope_id,
        lane_id,
        history_generation,
        cursor,
    )?;
    Ok(cursor)
}

fn prune_document_route_state_through_cursor(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    history_generation: &str,
    cursor: u64,
) -> Result<(), StoreError> {
    prune_document_pending_parts_through_cursor_in_transaction(
        transaction,
        scope_id,
        lane_id,
        history_generation,
        cursor,
    )?;
    transaction.execute(
        "DELETE FROM sync_document_route_receipts
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND history_generation = ?3
           AND relay_sequence <= ?4
           AND (
             settlement_kind != 'pending-multipart'
             OR EXISTS (
               SELECT 1
               FROM sync_document_pending_parts AS covered
               WHERE covered.scope_id = sync_document_route_receipts.scope_id
                 AND covered.lane_id = sync_document_route_receipts.lane_id
                 AND covered.history_generation = sync_document_route_receipts.history_generation
                 AND covered.epoch = sync_document_route_receipts.epoch
                 AND covered.author_device_id = sync_document_route_receipts.author_device_id
                 AND covered.logical_document_id = sync_document_route_receipts.pending_logical_document_id
                 AND covered.group_digest = sync_document_route_receipts.part_group_digest
                 AND covered.refusal_reason = ?5
             )
           )",
        params![
            scope_id.as_str(),
            lane_id,
            history_generation,
            to_i64(cursor, crate::StoreNumericField::SyncDocumentLaneReceiveSqlPruneDocumentRouteStateThroughCursorWriteCursor)?,
            DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER,
        ],
    )?;
    Ok(())
}

pub(crate) fn save_sync_relay_history_generation_to_connection(
    connection: &mut rusqlite::Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    history_generation: &str,
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    if required_text_is_invalid(history_generation) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction()?;
    transaction.execute(
        r#"
        INSERT INTO sync_relay_history
          (scope_id, stream_id, history_generation, updated_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT (scope_id, stream_id) DO UPDATE SET
          history_generation = excluded.history_generation,
          accepted_cursor_sequence = CASE
            WHEN sync_relay_history.history_generation = excluded.history_generation
              THEN sync_relay_history.accepted_cursor_sequence
            ELSE 0
          END,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            scope_id.as_str(),
            stream_id,
            history_generation,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLaneReceiveSqlSaveSyncRelayHistoryGenerationToConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncDocumentLaneReceiveSqlSaveSyncRelayHistoryGenerationToConnectionWriteValue)?,
        ],
    )?;
    transaction.execute(
        "DELETE FROM sync_document_route_receipts
         WHERE scope_id = ?1 AND lane_id = ?2 AND history_generation != ?3",
        params![scope_id.as_str(), stream_id, history_generation],
    )?;
    transaction.execute(
        "DELETE FROM sync_document_pending_parts
         WHERE scope_id = ?1 AND lane_id = ?2 AND history_generation != ?3",
        params![scope_id.as_str(), stream_id, history_generation],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn carry_document_lane_generation_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    restored_from_generation: &str,
    history_generation: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE sync_document_route_receipts SET history_generation = ?4
         WHERE scope_id = ?1 AND lane_id = ?2 AND history_generation = ?3",
        params![
            scope_id.as_str(),
            lane_id,
            restored_from_generation,
            history_generation
        ],
    )?;
    transaction.execute(
        "UPDATE sync_document_pending_parts SET history_generation = ?4
         WHERE scope_id = ?1 AND lane_id = ?2 AND history_generation = ?3",
        params![
            scope_id.as_str(),
            lane_id,
            restored_from_generation,
            history_generation
        ],
    )?;
    Ok(())
}
