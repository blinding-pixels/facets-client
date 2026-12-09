use crate::{from_i64, to_i64, validate_ydoc_update, StoreError};
use rusqlite::{params, OptionalExtension, Transaction};

use super::document_lane_receive_sql::{DocumentRouteMultipartSettlement, DocumentRouteReceipt};

pub use facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX;
pub(crate) const DOCUMENT_SPARSE_ROW_LIMIT: u64 = 1_000;
pub const DOCUMENT_SPARSE_BYTE_LIMIT: u64 = 32 * facets_sync::RELAY_MAX_ENVELOPE_BYTES as u64;
pub const DOCUMENT_UPDATE_PART_MAX_COUNT: u64 = 32;

pub(crate) const DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER: &str = "publisher-cursor-covered";
pub(crate) const DOCUMENT_MULTIPART_IDENTITY_CONFLICT_REASON: &str =
    "document-lane-multipart-identity-conflict";
const DOCUMENT_MULTIPART_TOMBSTONED_REASON: &str = "document-lane-multipart-document-tombstoned";
const DOCUMENT_MULTIPART_AUTHORITY_REFUSED_REASON: &str =
    "document-lane-multipart-authority-refused";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentPartGroupRefusalReason {
    DocumentTombstoned,
    AuthorityRefused,
    IdentityConflict,
}

impl DocumentPartGroupRefusalReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DocumentTombstoned => DOCUMENT_MULTIPART_TOMBSTONED_REASON,
            Self::AuthorityRefused => DOCUMENT_MULTIPART_AUTHORITY_REFUSED_REASON,
            Self::IdentityConflict => DOCUMENT_MULTIPART_IDENTITY_CONFLICT_REASON,
        }
    }

    pub(crate) fn from_marker(marker: &str) -> Option<Self> {
        match marker {
            DOCUMENT_MULTIPART_TOMBSTONED_REASON => Some(Self::DocumentTombstoned),
            DOCUMENT_MULTIPART_AUTHORITY_REFUSED_REASON => Some(Self::AuthorityRefused),
            DOCUMENT_MULTIPART_IDENTITY_CONFLICT_REASON => Some(Self::IdentityConflict),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocumentPendingPartReservation {
    Reserved,
    ExactDuplicate,
    Conflicting,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentUpdatePart {
    pub group_digest: [u8; 32],
    pub part_index: u64,
    pub part_count: u64,
}

impl std::fmt::Debug for DocumentUpdatePart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentUpdatePart")
            .field("group_digest", &"redacted")
            .field("part_index", &self.part_index)
            .field("part_count", &self.part_count)
            .finish()
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentRoutePendingPart {
    pub logical_document_id: String,
    pub group_digest: [u8; 32],
    pub part_index: u64,
    pub part_count: u64,
}

impl std::fmt::Debug for DocumentRoutePendingPart {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentRoutePendingPart")
            .field("logical_document_id", &self.logical_document_id)
            .field("group_digest", &"redacted")
            .field("part_index", &self.part_index)
            .field("part_count", &self.part_count)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRouteHeldPart {
    pub relay_sequence: u64,
    pub part_index: u64,
    pub body_identity: String,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DocumentRoutePartChunks(pub Vec<Vec<u8>>);

impl std::fmt::Debug for DocumentRoutePartChunks {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DocumentRoutePartChunks")
            .field("count", &self.0.len())
            .field("chunks", &"redacted")
            .finish()
    }
}

pub(crate) type DocumentPendingPartRow = (u64, u64, Option<String>);

pub(crate) fn delete_logical_document_pending_parts_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    logical_document_id: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_document_pending_parts
         WHERE scope_id = ?1 AND logical_document_id = ?2",
        params![scope_id.as_str(), logical_document_id],
    )?;
    Ok(())
}

pub(crate) fn reserve_document_pending_part(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    part: &DocumentRoutePendingPart,
) -> Result<DocumentPendingPartReservation, StoreError> {
    let existing = transaction
        .query_row(
            "SELECT part_count, protected_body_bytes, refusal_reason
             FROM sync_document_pending_parts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND epoch = ?4
               AND author_device_id = ?5
               AND logical_document_id = ?6
               AND group_digest = ?7
               AND part_index = ?8",
            params![
                receipt.scope_id.as_str(),
                &receipt.lane_id,
                &receipt.history_generation,
                to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartWriteReceiptEpoch)?,
                &receipt.author_device_id,
                &part.logical_document_id,
                part.group_digest.as_slice(),
                to_i64(part.part_index, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartWritePartPartIndex)?,
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?;
    if let Some(existing) = existing {
        return Ok(
            if from_i64(existing.0, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartReadExisting0)? == part.part_count
                && from_i64(existing.1, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartReadExisting1)? == receipt.protected_body_bytes
                && existing.2.is_none()
            {
                DocumentPendingPartReservation::ExactDuplicate
            } else {
                DocumentPendingPartReservation::Conflicting
            },
        );
    }
    transaction.execute(
        "INSERT INTO sync_document_pending_parts
          (scope_id, lane_id, history_generation, epoch, author_device_id,
           logical_document_id, group_digest, part_index, part_count,
           protected_body_bytes, refusal_reason, received_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11)",
        params![
            receipt.scope_id.as_str(),
            &receipt.lane_id,
            &receipt.history_generation,
            to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartWriteReceiptEpochStep2)?,
            &receipt.author_device_id,
            &part.logical_document_id,
            part.group_digest.as_slice(),
            to_i64(part.part_index, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartWritePartPartIndexStep2)?,
            to_i64(part.part_count, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartWritePartPartCount)?,
            to_i64(receipt.protected_body_bytes, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartWriteReceiptProtectedBodyBytes)?,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlReserveDocumentPendingPartWriteValue)?,
        ],
    )?;
    Ok(DocumentPendingPartReservation::Reserved)
}

pub(crate) fn validate_existing_document_pending_part(
    transaction: &Transaction<'_>,
    receipt: &DocumentRouteReceipt,
    part: &DocumentRoutePendingPart,
) -> Result<(), StoreError> {
    let pending = transaction
        .query_row(
            "SELECT part_count, protected_body_bytes, refusal_reason
             FROM sync_document_pending_parts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND epoch = ?4
               AND author_device_id = ?5
               AND logical_document_id = ?6
               AND group_digest = ?7
               AND part_index = ?8",
            params![
                receipt.scope_id.as_str(),
                &receipt.lane_id,
                &receipt.history_generation,
                to_i64(receipt.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlValidateExistingDocumentPendingPartWriteReceiptEpoch)?,
                &receipt.author_device_id,
                &part.logical_document_id,
                part.group_digest.as_slice(),
                to_i64(part.part_index, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlValidateExistingDocumentPendingPartWritePartPartIndex)?,
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )
        .optional()?
        .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?;
    if from_i64(pending.0, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlValidateExistingDocumentPendingPartReadPending0)? != part.part_count
        || from_i64(pending.1, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlValidateExistingDocumentPendingPartReadPending1)? != receipt.protected_body_bytes
        || pending.2.is_some()
    {
        return Err(StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct });
    }
    Ok(())
}

pub(crate) fn load_document_pending_parts_in_transaction(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
) -> Result<Vec<DocumentPendingPartRow>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT part_index, part_count, refusal_reason
         FROM sync_document_pending_parts
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND history_generation = ?3
           AND epoch = ?4
           AND author_device_id = ?5
           AND logical_document_id = ?6
           AND group_digest = ?7
         ORDER BY part_index",
    )?;
    let rows = statement
        .query_map(
            params![
                request.scope_id.as_str(),
                &request.lane_id,
                &request.history_generation,
                to_i64(request.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlLoadDocumentPendingPartsInTransactionWriteReceiptEpoch)?,
                &request.author_device_id,
                &request.logical_document_id,
                request.group_digest.as_slice(),
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(index, count, refusal)| Ok((from_i64(index, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlLoadDocumentPendingPartsInTransactionReadIndex)?, from_i64(count, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlLoadDocumentPendingPartsInTransactionReadCount)?, refusal)))
        .collect()
}

pub(crate) fn load_document_part_group_held_parts_in_transaction(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
) -> Result<Vec<DocumentRouteHeldPart>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT relay_sequence, part_index, body_identity
         FROM sync_document_route_receipts
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND history_generation = ?3
           AND epoch = ?4
           AND author_device_id = ?5
           AND pending_logical_document_id = ?6
           AND part_group_digest = ?7
           AND settlement_kind = 'pending-multipart'
         ORDER BY part_index, relay_sequence",
    )?;
    let rows = statement
        .query_map(
            params![
                request.scope_id.as_str(),
                &request.lane_id,
                &request.history_generation,
                to_i64(request.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlLoadDocumentPartGroupHeldPartsInTransactionWriteReceiptEpoch)?,
                &request.author_device_id,
                &request.logical_document_id,
                request.group_digest.as_slice(),
            ],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(relay_sequence, part_index, body_identity)| {
            Ok(DocumentRouteHeldPart {
                relay_sequence: from_i64(relay_sequence, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlLoadDocumentPartGroupHeldPartsInTransactionReadRelaySequence)?,
                part_index: from_i64(part_index, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlLoadDocumentPartGroupHeldPartsInTransactionReadPartIndex)?,
                body_identity,
            })
        })
        .collect()
}

pub(crate) fn record_document_part_group_awaiting_files_in_transaction(
    transaction: &Transaction<'_>,
    group: &DocumentPartGroupCoordinates<'_>,
    file_ids: &std::collections::BTreeSet<String>,
) -> Result<(), StoreError> {
    let awaiting_file_ids = (!file_ids.is_empty()).then(|| {
        file_ids
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" ")
    });
    transaction.execute(
        "UPDATE sync_document_pending_parts
         SET awaiting_file_ids = ?1
         WHERE scope_id = ?2
           AND lane_id = ?3
           AND history_generation = ?4
           AND epoch = ?5
           AND author_device_id = ?6
           AND logical_document_id = ?7
           AND group_digest = ?8
           AND refusal_reason IS NULL",
        params![
            awaiting_file_ids,
            group.scope_id.as_str(),
            group.lane_id,
            group.history_generation,
            to_i64(group.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlRecordDocumentPartGroupAwaitingFilesInTransactionWriteReceiptEpoch)?,
            group.author_device_id,
            group.logical_document_id,
            group.group_digest.as_slice(),
        ],
    )?;
    Ok(())
}

pub(crate) fn load_document_part_group_awaiting_files_in_transaction(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
) -> Result<Option<std::collections::BTreeSet<String>>, StoreError> {
    Ok(transaction
        .query_row(
            "SELECT awaiting_file_ids
             FROM sync_document_pending_parts
             WHERE scope_id = ?1
               AND lane_id = ?2
               AND history_generation = ?3
               AND epoch = ?4
               AND author_device_id = ?5
               AND logical_document_id = ?6
               AND group_digest = ?7
               AND awaiting_file_ids IS NOT NULL
             LIMIT 1",
            params![
                request.scope_id.as_str(),
                &request.lane_id,
                &request.history_generation,
                to_i64(request.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlLoadDocumentPartGroupAwaitingFilesInTransactionWriteReceiptEpoch)?,
                &request.author_device_id,
                &request.logical_document_id,
                request.group_digest.as_slice(),
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .map(|file_ids| file_ids.split(' ').map(str::to_string).collect()))
}

pub(crate) fn validate_complete_document_part_group(
    request: &DocumentRouteMultipartSettlement,
    parts: &[DocumentPendingPartRow],
    chunks: &DocumentRoutePartChunks,
) -> Result<Vec<u8>, StoreError> {
    let count = parts[0].1;
    if count == 0
        || count > DOCUMENT_UPDATE_PART_MAX_COUNT
        || usize::try_from(count).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentLanePendingPartsSqlValidateCompleteDocumentPartGroupCheckCount, prior_cause: None })? != parts.len()
        || chunks.0.len() != parts.len()
    {
        return Err(StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct });
    }
    let mut whole = Vec::new();
    for (expected_index, ((part_index, part_count, refusal), chunk)) in
        (1_u64..).zip(parts.iter().zip(chunks.0.iter()))
    {
        if *part_index != expected_index
            || *part_count != count
            || refusal.is_some()
            || chunk.is_empty()
            || chunk.len() > facets_sync::RELAY_MAX_ENVELOPE_BYTES
        {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        whole.extend_from_slice(chunk);
    }
    let digest = facets_crypto::document_lane_update_sha256(&whole);
    if digest != request.group_digest {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    validate_ydoc_update(&whole)?;
    Ok(whole)
}

pub(crate) fn multipart_refusal_is_durable(
    request: &DocumentRouteMultipartSettlement,
    parts: &[DocumentPendingPartRow],
) -> Result<bool, StoreError> {
    if parts.iter().all(|part| part.2.is_none()) {
        return Ok(false);
    }
    if !parts
        .iter()
        .all(|part| part.2.as_deref() == request.refusal_reason.as_deref())
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(true)
}

pub(crate) fn multipart_is_covered_by_cursor(
    parts: &[DocumentPendingPartRow],
) -> Result<bool, StoreError> {
    let covered = parts
        .iter()
        .any(|part| part.2.as_deref() == Some(DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER));
    if !covered {
        return Ok(false);
    }
    if parts.len() != 1
        || parts[0].2.as_deref() != Some(DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(true)
}

pub(crate) struct DocumentPartGroupCoordinates<'a> {
    pub(crate) scope_id: &'a facets_sync::ScopeId,
    pub(crate) lane_id: &'a str,
    pub(crate) history_generation: &'a str,
    pub(crate) epoch: u64,
    pub(crate) author_device_id: &'a str,
    pub(crate) logical_document_id: &'a str,
    pub(crate) group_digest: [u8; 32],
}

pub(crate) fn mark_document_part_group_refused_by_coordinates_in_transaction(
    transaction: &Transaction<'_>,
    group: &DocumentPartGroupCoordinates<'_>,
    refusal_reason: Option<&str>,
) -> Result<(), StoreError> {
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
            refusal_reason,
            group.scope_id.as_str(),
            group.lane_id,
            group.history_generation,
            to_i64(group.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlMarkDocumentPartGroupRefusedByCoordinatesInTransactionWriteReceiptEpoch)?,
            group.author_device_id,
            group.logical_document_id,
            group.group_digest.as_slice(),
        ],
    )?;
    Ok(())
}

pub(crate) fn delete_document_part_group_in_transaction(
    transaction: &Transaction<'_>,
    request: &DocumentRouteMultipartSettlement,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_document_pending_parts
         WHERE scope_id = ?1
           AND lane_id = ?2
           AND history_generation = ?3
           AND epoch = ?4
           AND author_device_id = ?5
           AND logical_document_id = ?6
           AND group_digest = ?7",
        params![
            request.scope_id.as_str(),
            &request.lane_id,
            &request.history_generation,
            to_i64(request.epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlDeleteDocumentPartGroupInTransactionWriteReceiptEpoch)?,
            &request.author_device_id,
            &request.logical_document_id,
            request.group_digest.as_slice(),
        ],
    )?;
    Ok(())
}

pub(crate) fn document_lane_holds_whole_group_before_epoch_from_connection(
    connection: &rusqlite::Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    epoch: u64,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS (
           SELECT 1
           FROM sync_document_pending_parts
           WHERE scope_id = ?1
             AND lane_id = ?2
             AND epoch < ?3
             AND refusal_reason IS NULL
           GROUP BY history_generation, epoch, author_device_id, logical_document_id,
                    group_digest, part_count
           HAVING COUNT(DISTINCT part_index) = part_count
         )",
        params![scope_id.as_str(), lane_id, to_i64(epoch, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlDocumentLaneHoldsWholeGroupBeforeEpochFromConnectionWriteReceiptEpoch)?],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn mark_document_multipart_groups_covered_through_cursor(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    history_generation: &str,
    cursor: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE sync_document_pending_parts AS pending
         SET refusal_reason = ?5,
             awaiting_file_ids = NULL
         WHERE pending.scope_id = ?1
           AND pending.lane_id = ?2
           AND pending.history_generation = ?3
           AND EXISTS (
             SELECT 1
             FROM sync_document_route_receipts AS receipt
             WHERE receipt.scope_id = pending.scope_id
               AND receipt.lane_id = pending.lane_id
               AND receipt.history_generation = pending.history_generation
               AND receipt.epoch = pending.epoch
               AND receipt.author_device_id = pending.author_device_id
               AND receipt.pending_logical_document_id = pending.logical_document_id
               AND receipt.part_group_digest = pending.group_digest
               AND receipt.part_index = pending.part_index
               AND receipt.settlement_kind = 'pending-multipart'
               AND receipt.relay_sequence <= ?4
           )
           AND NOT EXISTS (
             SELECT 1
             FROM sync_document_route_receipts AS future
             WHERE future.scope_id = pending.scope_id
               AND future.lane_id = pending.lane_id
               AND future.history_generation = pending.history_generation
               AND future.epoch = pending.epoch
               AND future.author_device_id = pending.author_device_id
               AND future.pending_logical_document_id = pending.logical_document_id
               AND future.part_group_digest = pending.group_digest
               AND future.settlement_kind = 'pending-multipart'
               AND future.relay_sequence > ?4
           )",
        params![
            scope_id.as_str(),
            lane_id,
            history_generation,
            to_i64(cursor, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlMarkDocumentMultipartGroupsCoveredThroughCursorWriteCursor)?,
            DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER,
        ],
    )?;
    Ok(())
}

pub(crate) fn prune_document_pending_parts_through_cursor_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    history_generation: &str,
    cursor: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_document_pending_parts AS pending
         WHERE pending.scope_id = ?1
           AND pending.lane_id = ?2
           AND pending.history_generation = ?3
           AND (
             NOT EXISTS (
               SELECT 1
               FROM sync_document_route_receipts AS awaiting
               WHERE awaiting.scope_id = pending.scope_id
                 AND awaiting.lane_id = pending.lane_id
                 AND awaiting.history_generation = pending.history_generation
                 AND awaiting.epoch = pending.epoch
                 AND awaiting.author_device_id = pending.author_device_id
                 AND awaiting.pending_logical_document_id = pending.logical_document_id
                 AND awaiting.part_group_digest = pending.group_digest
                 AND awaiting.settlement_kind = 'pending-multipart'
             )
             OR pending.refusal_reason = ?5
           )
           AND (
             pending.refusal_reason IS NULL
             OR pending.part_index != (
               SELECT MIN(marker.part_index)
               FROM sync_document_pending_parts AS marker
               WHERE marker.scope_id = pending.scope_id
                 AND marker.lane_id = pending.lane_id
                 AND marker.history_generation = pending.history_generation
                 AND marker.epoch = pending.epoch
                 AND marker.author_device_id = pending.author_device_id
                 AND marker.logical_document_id = pending.logical_document_id
                 AND marker.group_digest = pending.group_digest
                 AND marker.refusal_reason IS NOT NULL
             )
           )
           AND EXISTS (
             SELECT 1
             FROM sync_document_route_receipts AS receipt
             WHERE receipt.scope_id = pending.scope_id
               AND receipt.lane_id = pending.lane_id
               AND receipt.history_generation = pending.history_generation
               AND receipt.epoch = pending.epoch
               AND receipt.author_device_id = pending.author_device_id
               AND receipt.pending_logical_document_id = pending.logical_document_id
               AND receipt.part_group_digest = pending.group_digest
               AND receipt.part_index = pending.part_index
               AND receipt.relay_sequence <= ?4
           )",
        params![
            scope_id.as_str(),
            lane_id,
            history_generation,
            to_i64(cursor, crate::StoreNumericField::SyncDocumentLanePendingPartsSqlPruneDocumentPendingPartsThroughCursorInTransactionWriteCursor)?,
            DOCUMENT_MULTIPART_COVERED_BY_CURSOR_MARKER,
        ],
    )?;
    Ok(())
}
