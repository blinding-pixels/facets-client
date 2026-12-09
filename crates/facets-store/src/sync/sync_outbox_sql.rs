use facets_crypto::EnvelopeKind;
use facets_sync::{SyncEnvelope, SyncProtectionProfile};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use super::sync_authority_sql::update_sync_accepted_cursor_sequence_in_transaction;
use super::sync_lane_state_sql::commit_native_receive_frontier_in_transaction;
use crate::{
    from_i64, to_i64, validate_new_sync_outbox_item, validate_scope_id, validate_stream_id,
    validate_sync_outbox_claim_owner_id, NativeReceiveCommitOutcome, NativeReceiveCoordinates,
    NewDocumentSyncOutboxItem, NewSyncOutboxItem, PublishedEnvelopeReplayReceiptOutcome,
    ReplayedDocumentLanePublicationOutcome, StoreError, StoredSyncOutboxItem, SyncOutboxAuthorship,
    SyncOutboxDocumentAuthoringOutcome, SyncOutboxDocumentMetadata,
    SyncOutboxNativeAuthoringOutcome, SyncOutboxPruneReport, SyncOutboxRowState,
    SyncOutboxSpaceWait, SyncOutboxStatus, SyncOutboxStreamState, SyncOutboxWaitCause,
    SyncOutboxWorkObservation, SyncWorkItemObservation, SYNC_OUTBOX_ACKNOWLEDGED_RETENTION_MS,
    SYNC_OUTBOX_REFUSED_CONTROL_RETENTION_MS,
};

fn outbox_row_author_removed(alias: &str) -> String {
    format!(
        "({} OR {})",
        crate::sqlite_stores::device_retirement_store::DEVICE_RETIRED_SQL,
        crate::local_grant_removal_pending_sql(&format!("{alias}.scope_id"))
    )
}

pub(crate) fn outbox_row_publish_refused(alias: &str) -> String {
    format!(
        "({removed} OR ({alias}.envelope_kind <> 'control' AND {denied}))",
        removed = outbox_row_author_removed(alias),
        denied = crate::local_publish_denied_sql(&format!("{alias}.scope_id")),
    )
}

const SPACE_MEMBERSHIP_SEND_HOLD_SQL: &str = "(job.operation = 'close-space'
       OR (job.operation = 'remove-member'
           AND job.status IN ('pending', 'publishing', 'failed-retryable')))";

fn space_membership_change_holds_sends_sql(scope_id: &str) -> String {
    format!(
        "EXISTS (
                SELECT 1 FROM space_authority hold_authority
                JOIN space_membership_reconciliation_outbox job
                  ON job.space_id = hold_authority.space_id
                WHERE hold_authority.sync_scope_id = {scope_id}
                  AND {SPACE_MEMBERSHIP_SEND_HOLD_SQL}
              )"
    )
}

fn outbox_row_held_behind_membership_change(alias: &str) -> String {
    let space_hold = space_membership_change_holds_sends_sql(&format!("{alias}.scope_id"));
    format!(
        "({space_hold}
              OR (EXISTS (
                SELECT 1 FROM space_membership_reconciliation_candidates reservation
                JOIN space_membership_reconciliation_outbox reserving_job
                  ON reserving_job.job_id = reservation.job_id
                WHERE reserving_job.status IN ('pending', 'publishing', 'failed-retryable')
                  AND reservation.keying_scope_id = {alias}.scope_id
                  AND reservation.keying_stream_id = {alias}.stream_id
                  AND COALESCE({alias}.author_device_id, reservation.control_author_device_id)
                      = reservation.control_author_device_id
              ) AND {alias}.pending_payload IS NOT NULL))"
    )
}

fn outbox_row_deliverable_under_current_authority(alias: &str) -> String {
    format!(
        "(NOT {removed} AND ({alias}.status = 'sent' OR NOT {refused}))",
        removed = outbox_row_author_removed(alias),
        refused = outbox_row_publish_refused(alias),
    )
}

pub(crate) fn outbox_row_awaits_delivery(alias: &str) -> String {
    format!(
        "{alias}.status <> 'acknowledged'
         AND {deliverable}",
        deliverable = outbox_row_deliverable_under_current_authority(alias),
    )
}

fn outbox_row_claimable(lease_cutoff_param: &str, now_param: &str) -> String {
    format!(
        "{deliverable}
          AND candidate.status IN ('waiting', 'in-flight', 'sent')
          AND ({attempt_at} <= {now_param} OR {checked_each_pass})
          AND NOT (
               candidate.protection_profile = 'space-document-epoch'
               AND EXISTS (
                 SELECT 1 FROM sync_outbox AS publishing INDEXED BY sync_outbox_claim_owner_idx
                 WHERE publishing.claim_owner_id > ''
                   AND publishing.scope_id = candidate.scope_id
                   AND publishing.stream_id = candidate.stream_id
                   AND publishing.protection_profile = 'space-document-epoch'
                   AND publishing.author_device_id = candidate.author_device_id
                   AND publishing.id <> candidate.id
                   AND publishing.status IN ('in-flight', 'sent')
                   AND publishing.updated_at_unix_ms > {lease_cutoff_param}
               )
          )",
        deliverable = outbox_row_deliverable_under_current_authority("candidate"),
        attempt_at = crate::sync::sync_outbox_row_attempt_at(
            "candidate",
            now_param,
            &format!("({now_param} - {lease_cutoff_param})"),
        ),
        checked_each_pass = crate::sync::sync_outbox_row_checked_each_pass("candidate"),
    )
}

fn control_predecessor_unresolved() -> String {
    format!(
        "EXISTS (
                SELECT 1
                FROM sync_outbox AS predecessor
                WHERE predecessor.id < candidate.id
                  AND {predecessor_awaits_delivery}
                  AND predecessor.scope_id = candidate.scope_id
                  AND predecessor.envelope_kind = 'control'
              )",
        predecessor_awaits_delivery = outbox_row_awaits_delivery("predecessor"),
    )
}

const SYNC_OUTBOX_ITEM_COLUMNS_SQL: &str =
    "id, scope_id, stream_id, epoch, lane_sequence, envelope_kind,
                   protection_profile, protected_body, document_nonce, relay_signed_header_json,
                   author_device_id, native_logical_stream_id, native_logical_kind,
                   logical_document_id, local_update_sequence,
                   status, attempt_count, next_retry_unix_ms,
                   created_at_unix_ms, updated_at_unix_ms, published_at_unix_ms,
                   published_relay_sequence, claim_owner_id, pending_payload,
                   document_part_group_digest, document_part_index, document_part_count";

fn unsent_project_structure(scope_sql: Option<&str>) -> String {
    let in_scope = |alias: &str| {
        scope_sql
            .map(|scope_sql| format!("AND {alias}.scope_id = {scope_sql}"))
            .unwrap_or_default()
    };
    let announcement_in_scope = in_scope("announcement");
    let project_row_in_scope = in_scope("project_row");
    let announcement_awaits_delivery = outbox_row_awaits_delivery("announcement");
    let project_row_awaits_delivery = outbox_row_awaits_delivery("project_row");
    format!(
        "unsent_announced_document AS MATERIALIZED (
                SELECT DISTINCT announcement.scope_id AS scope_id,
                       json_extract(CAST(announced.update_bytes AS TEXT), '$.binding.streamId')
                         AS document_id
                FROM sync_outbox AS announcement
                JOIN opaque_updates AS announced INDEXED BY opaque_updates_project_structure_idx
                  ON announced.scope_id = announcement.scope_id
                 AND announced.stream_id = announcement.native_logical_stream_id
                 AND announced.sequence = announcement.local_update_sequence
                WHERE announcement.protection_profile = 'openmls-private-message'
                  {announcement_in_scope}
                  AND {announcement_awaits_delivery}
                  AND announced.origin_id = 'host-project-structure'
                  AND CASE
                    WHEN json_valid(CAST(announced.update_bytes AS TEXT))
                    THEN json_extract(CAST(announced.update_bytes AS TEXT), '$.schema')
                         = 'facets.space-project-structure.v1'
                     AND json_extract(CAST(announced.update_bytes AS TEXT), '$.kind')
                         = 'announce-surface-binding'
                    ELSE 0
                  END
              ),
              unsent_project AS MATERIALIZED (
                SELECT DISTINCT project_row.scope_id AS scope_id,
                       json_extract(CAST(project_update.update_bytes AS TEXT), '$.project.projectId')
                         AS project_id
                FROM sync_outbox AS project_row
                JOIN opaque_updates AS project_update INDEXED BY opaque_updates_project_structure_idx
                  ON project_update.scope_id = project_row.scope_id
                 AND project_update.stream_id = project_row.native_logical_stream_id
                 AND project_update.sequence = project_row.local_update_sequence
                WHERE project_row.protection_profile = 'openmls-private-message'
                  {project_row_in_scope}
                  AND {project_row_awaits_delivery}
                  AND project_update.origin_id = 'host-project-structure'
                  AND CASE
                    WHEN json_valid(CAST(project_update.update_bytes AS TEXT))
                    THEN json_extract(CAST(project_update.update_bytes AS TEXT), '$.schema')
                         = 'facets.space-project-structure.v1'
                     AND json_extract(CAST(project_update.update_bytes AS TEXT), '$.kind')
                         = 'upsert-project'
                    ELSE 0
                  END
              )"
    )
}

const CANDIDATE_DOCUMENT_ANNOUNCEMENT_UNSENT: &str = "EXISTS (
                SELECT 1
                FROM unsent_announced_document AS unsent
                WHERE unsent.scope_id = candidate.scope_id
                  AND unsent.document_id = candidate.logical_document_id
              )";

const CANDIDATE_ANNOUNCED_PROJECT_UNSENT: &str = "EXISTS (
                SELECT 1
                FROM opaque_updates AS announcing INDEXED BY opaque_updates_project_structure_idx
                JOIN unsent_project AS unsent
                  ON unsent.scope_id = announcing.scope_id
                WHERE announcing.scope_id = candidate.scope_id
                  AND announcing.stream_id = candidate.native_logical_stream_id
                  AND announcing.sequence = candidate.local_update_sequence
                  AND announcing.origin_id = 'host-project-structure'
                  AND CASE
                    WHEN json_valid(CAST(announcing.update_bytes AS TEXT))
                    THEN json_extract(CAST(announcing.update_bytes AS TEXT), '$.schema')
                         = 'facets.space-project-structure.v1'
                     AND json_extract(CAST(announcing.update_bytes AS TEXT), '$.kind')
                         = 'announce-surface-binding'
                     AND json_extract(
                           CAST(announcing.update_bytes AS TEXT),
                           '$.binding.sourceProjectId'
                         ) = unsent.project_id
                    ELSE 0
                  END
              )";

fn candidate_files_tree_predecessor_unacknowledged() -> String {
    let files_tree_prefix = facets_sync::FILES_TREE_STREAM_PREFIX;
    format!(
        "EXISTS (
                SELECT 1
                FROM sync_outbox AS files_predecessor
                WHERE files_predecessor.id < candidate.id
                  AND files_predecessor.scope_id = candidate.scope_id
                  AND {files_predecessor_awaits_delivery}
                  AND substr(files_predecessor.native_logical_stream_id, 1, {prefix_len})
                      = '{files_tree_prefix}'
                  AND substr(candidate.native_logical_stream_id, 1, {prefix_len})
                      = '{files_tree_prefix}'
              )",
        prefix_len = files_tree_prefix.len(),
        files_predecessor_awaits_delivery = outbox_row_awaits_delivery("files_predecessor"),
    )
}

pub(crate) fn delete_sync_outbox_for_scope_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    transaction.execute(
        "DELETE FROM sync_outbox WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn delete_unacknowledged_sync_outbox_for_scope_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<u64, StoreError> {
    validate_scope_id(scope_id)?;
    let changed = transaction.execute(
        "DELETE FROM sync_outbox WHERE scope_id = ?1 AND status <> 'acknowledged'",
        params![scope_id.as_str()],
    )?;
    u64::try_from(changed).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncOutboxSqlDeleteUnacknowledgedSyncOutboxForScopeInTransactionCheckChanged, prior_cause: None })
}

pub(crate) fn end_never_sent_sync_outbox_rows_in_transaction(
    transaction: &Transaction<'_>,
    never_sent_rows: Option<facets_sync::RowSettlement>,
) -> Result<(), StoreError> {
    if let Some(facets_sync::RowSettlement {
        verdict: facets_sync::RowVerdict::ReasonGone(_),
        ..
    }) = never_sent_rows
    {
        transaction.execute(
            "DELETE FROM sync_outbox WHERE status IN ('waiting', 'in-flight')",
            [],
        )?;
    }
    Ok(())
}

pub(crate) fn delete_sync_outbox_item_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
) -> Result<bool, StoreError> {
    if outbox_id == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(transaction.execute(
        "DELETE FROM sync_outbox WHERE id = ?1",
        params![to_i64(
            outbox_id,
            crate::StoreNumericField::SyncSyncOutboxSqlDeleteSyncOutboxItemInTransactionWriteOutboxId
        )?],
    )? == 1)
}

pub(crate) const SYNC_OUTBOX_ROW_UNRECEIPTED: &str = "status <> 'acknowledged'";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct UnpublishedLogicalUpdateGroup {
    pub(crate) logical_stream_id: String,
    pub(crate) local_update_sequence: u64,
    pub(crate) local_update_sequence_through: u64,
    pub(crate) is_document: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct UnpublishedLogicalUpdateDiscardReport {
    pub(crate) document_stream_ids: Vec<String>,
    pub(crate) discarded_native_updates: u64,
}

pub(crate) fn unpublished_logical_update_groups_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    retain_sent: bool,
) -> Result<Vec<UnpublishedLogicalUpdateGroup>, StoreError> {
    validate_scope_id(scope_id)?;
    let mut statement = transaction.prepare(&format!(
        "SELECT
           COALESCE(logical_document_id, native_logical_stream_id) AS logical_stream_id,
           local_update_sequence,
           MAX(COALESCE(local_update_sequence_through, local_update_sequence))
             AS local_update_sequence_through,
           MAX(CASE WHEN logical_document_id IS NOT NULL THEN 1 ELSE 0 END) AS is_document,
           SUM(CASE WHEN {SYNC_OUTBOX_ROW_UNRECEIPTED} THEN 1 ELSE 0 END) AS unreceipted_parts
         FROM sync_outbox
         WHERE scope_id = ?1
           AND local_update_sequence IS NOT NULL
           AND (logical_document_id IS NOT NULL OR native_logical_stream_id IS NOT NULL)
         GROUP BY logical_stream_id, local_update_sequence
         HAVING unreceipted_parts > 0
           AND (?2 = 0 OR SUM(CASE WHEN status = 'sent' THEN 1 ELSE 0 END) = 0)
         ORDER BY logical_stream_id, local_update_sequence"
    ))?;
    let groups = statement
        .query_map(params![scope_id.as_str(), retain_sent], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, bool>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    groups
        .into_iter()
        .map(
            |(
                logical_stream_id,
                local_update_sequence,
                local_update_sequence_through,
                is_document,
            )| {
                Ok(UnpublishedLogicalUpdateGroup {
                    logical_stream_id,
                    local_update_sequence: from_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlUnpublishedLogicalUpdateGroupsInTransactionReadLocalUpdateSequence)?,
                    local_update_sequence_through: from_i64(local_update_sequence_through, crate::StoreNumericField::SyncSyncOutboxSqlUnpublishedLogicalUpdateGroupsInTransactionReadLocalUpdateSequenceThrough)?,
                    is_document,
                })
            },
        )
        .collect()
}

pub(crate) fn discard_unpublished_logical_updates_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    groups: &[UnpublishedLogicalUpdateGroup],
) -> Result<UnpublishedLogicalUpdateDiscardReport, StoreError> {
    validate_scope_id(scope_id)?;
    let mut report = UnpublishedLogicalUpdateDiscardReport::default();
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlDiscardUnpublishedLogicalUpdatesInTransactionCheckClock, prior_cause: None })?;
    let mut superseded_lanes = std::collections::BTreeSet::new();
    for group in groups {
        let mut lanes = transaction.prepare(&format!(
            "SELECT DISTINCT stream_id, protection_profile, epoch, author_device_id
             FROM sync_outbox
             WHERE scope_id = ?1
               AND local_update_sequence = ?2
               AND COALESCE(logical_document_id, native_logical_stream_id) = ?3
               AND protected_body IS NOT NULL
               AND {SYNC_OUTBOX_ROW_UNRECEIPTED}"
        ))?;
        for lane in lanes.query_map(
            params![
                scope_id.as_str(),
                to_i64(group.local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlDiscardUnpublishedLogicalUpdatesInTransactionWriteGroupLocalUpdateSequence)?,
                &group.logical_stream_id,
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                ))
            },
        )? {
            superseded_lanes.insert(lane?);
        }
        let deleted_outbox = transaction.execute(
            "DELETE FROM sync_outbox
             WHERE scope_id = ?1
               AND local_update_sequence = ?2
               AND COALESCE(logical_document_id, native_logical_stream_id) = ?3",
            params![
                scope_id.as_str(),
                to_i64(group.local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlDiscardUnpublishedLogicalUpdatesInTransactionWriteGroupLocalUpdateSequenceStep2)?,
                &group.logical_stream_id
            ],
        )?;
        if deleted_outbox == 0 {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        for sequence in group.local_update_sequence..=group.local_update_sequence_through {
            let deleted_update =
                super::opaque_updates::discard_opaque_update_keeping_mutation_tombstone_in_transaction(
                    transaction,
                    scope_id,
                    &group.logical_stream_id,
                    sequence,
                )?;
            if deleted_update != 1 {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            if !group.is_document {
                report.discarded_native_updates = report
                    .discarded_native_updates
                    .checked_add(1)
                    .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncOutboxSqlDiscardUnpublishedLogicalUpdatesInTransactionCheckDiscardedNativeUpdates, prior_cause: None })?;
            }
        }
        if group.is_document
            && !report
                .document_stream_ids
                .contains(&group.logical_stream_id)
        {
            report
                .document_stream_ids
                .push(group.logical_stream_id.clone());
        }
    }
    for (lane_id, protection_profile, epoch, author_device_id) in superseded_lanes {
        let (protection_profile, generation_epoch) = match protection_profile.as_str() {
            "openmls-private-message" => (
                SyncProtectionProfile::OpenMlsPrivateMessage,
                from_i64(
                    epoch,
                    crate::StoreNumericField::SyncSyncOutboxSqlDiscardUnpublishedLogicalUpdatesInTransactionReadEpoch,
                )?,
            ),
            "space-document-epoch" => (SyncProtectionProfile::SpaceDocumentEpoch, 0),
            _ => return Err(StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct }),
        };
        if let Some(mut sender) = crate::load_sync_lane_sender_state_from_connection(
            transaction,
            scope_id,
            &lane_id,
            protection_profile,
            generation_epoch,
            &author_device_id,
        )? {
            crate::advance_sync_lane_sender_settlement_frontier_in_transaction(
                transaction,
                &mut sender,
                now_unix_ms,
            )?;
        }
    }
    Ok(report)
}

pub(crate) fn append_sync_outbox_item_to_connection(
    connection: &mut Connection,
    item: NewSyncOutboxItem,
) -> Result<StoredSyncOutboxItem, StoreError> {
    validate_new_sync_outbox_item(&item)?;

    let transaction = connection.transaction()?;
    let stored = insert_sync_outbox_item_in_transaction(&transaction, item, None)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn load_sync_outbox_stream_state_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<SyncOutboxStreamState, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    let head_sequence = connection
        .query_row(
            r#"
            SELECT MAX(lane_sequence)
            FROM sync_outbox
            WHERE scope_id = ?1
              AND stream_id = ?2
            "#,
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, Option<i64>>(0),
        )?
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncSyncOutboxSqlLoadSyncOutboxStreamStateFromConnectionReadValue,
            )
        })
        .transpose()?;
    let first_control_status = connection
        .query_row(
            r#"
            SELECT status
            FROM sync_outbox
            WHERE scope_id = ?1
              AND stream_id = ?2
              AND envelope_kind = 'control'
            ORDER BY id ASC
            LIMIT 1
            "#,
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .map(|status| SyncOutboxStatus::from_str(&status))
        .transpose()?;
    let first_unresolved_control = connection
        .query_row(
            &format!(
                "SELECT status, {refused}
                 FROM sync_outbox AS control
                 WHERE control.scope_id = ?1
                   AND control.stream_id = ?2
                   AND control.envelope_kind = 'control'
                   AND control.status <> 'acknowledged'
                 ORDER BY control.id ASC
                 LIMIT 1",
                refused = outbox_row_publish_refused("control"),
            ),
            params![scope_id.as_str(), stream_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()?
        .map(|(status, refused_by_current_authority)| {
            Ok::<_, StoreError>(SyncOutboxRowState {
                status: SyncOutboxStatus::from_str(&status)?,
                refused_by_current_authority,
            })
        })
        .transpose()?;
    Ok(SyncOutboxStreamState {
        head_sequence,
        first_control_status,
        first_unresolved_control,
    })
}

pub(crate) fn observe_sync_outbox_work_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    document_stream_id: &str,
    now_unix_ms: u64,
) -> Result<SyncOutboxWorkObservation, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    validate_stream_id(document_stream_id)?;
    let heads = sync_outbox_lane_heads_sql(
        Some("?1"),
        Some("AND (lane_row.envelope_kind = 'control' OR lane_row.stream_id IN (?2, ?5))"),
        "?3",
        "?4",
    );
    let sql = format!(
        "SELECT lane.lane_kind, lane.stream_id, lane.attention_unix_ms, lane.checked_each_pass
         FROM ({heads}) AS lane
         WHERE lane.attention_unix_ms IS NOT NULL OR lane.checked_each_pass"
    );
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SyncSyncOutboxSqlLaneHeadWriteNow,
    )?;
    let lease = to_i64(
        crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS,
        crate::StoreNumericField::SyncSyncOutboxSqlLaneHeadWriteLease,
    )?;
    let mut statement = connection.prepare_cached(&sql)?;
    let mut rows = statement.query(params![
        scope_id.as_str(),
        stream_id,
        now,
        lease,
        document_stream_id
    ])?;
    let mut observation = SyncOutboxWorkObservation::default();
    while let Some(row) = rows.next()? {
        let lane_kind = row.get::<_, String>(0)?;
        let lane_stream_id = row.get::<_, String>(1)?;
        let head = match row.get::<_, Option<i64>>(2)? {
            Some(attention_unix_ms) => SyncWorkItemObservation::due_at(from_i64(
                attention_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlLaneHeadReadAttention,
            )?),
            None => SyncWorkItemObservation::checked_each_pass(),
        };
        match (lane_kind.as_str(), lane_stream_id.as_str()) {
            ("control", _) => observation.control = Some(head),
            ("ordinary", lane) if lane == stream_id => observation.ordinary = Some(head),
            ("ordinary", lane) if lane == document_stream_id => {
                observation.document_ordinary = Some(head)
            }
            _ => {}
        }
    }
    Ok(observation)
}

pub(crate) fn sync_outbox_lane_heads_sql(
    scope_filter: Option<&str>,
    lane_filter: Option<&str>,
    now: &str,
    lease: &str,
) -> String {
    let file_link_holds = crate::sync::document_file_references::candidate_held_by_file_links();
    let unsent_structure = unsent_project_structure(scope_filter);
    let candidate_awaits_delivery = outbox_row_awaits_delivery("candidate");
    let membership_hold = outbox_row_held_behind_membership_change("candidate");
    let lane_in_scope = scope_filter
        .map(|scope| format!("AND lane_row.scope_id = {scope}"))
        .unwrap_or_default();
    let lane_filter = lane_filter.unwrap_or_default();
    let own_due = crate::sync::sync_outbox_row_due_at("candidate", now, lease);
    let checked_each_pass = crate::sync::sync_outbox_row_checked_each_pass("candidate");
    format!(
        "WITH {unsent_structure},
              outbox_lane AS (
                SELECT DISTINCT lane_row.scope_id AS scope_id,
                       lane_row.envelope_kind = 'control' AS is_control,
                       CASE WHEN lane_row.envelope_kind = 'control'
                            THEN '' ELSE lane_row.stream_id END AS lane_stream_id
                FROM sync_outbox AS lane_row INDEXED BY sync_outbox_lane_head_idx
                WHERE lane_row.status <> 'acknowledged'
                  {lane_in_scope}
                  {lane_filter}
              ),
              outbox_lane_head AS (
                SELECT lane.scope_id AS scope_id,
                       (SELECT candidate.id
                        FROM sync_outbox AS candidate INDEXED BY sync_outbox_lane_head_idx
                        WHERE candidate.scope_id = lane.scope_id
                          AND (candidate.envelope_kind = 'control') = lane.is_control
                          AND (lane.is_control OR candidate.stream_id = lane.lane_stream_id)
                          AND {candidate_awaits_delivery}
                          AND NOT {membership_hold}
                          AND NOT {CANDIDATE_DOCUMENT_ANNOUNCEMENT_UNSENT}
                          AND NOT {file_link_holds}
                          AND NOT {CANDIDATE_ANNOUNCED_PROJECT_UNSENT}
                        ORDER BY candidate.id ASC
                        LIMIT 1) AS head_id
                FROM outbox_lane AS lane
              )
         SELECT lane_head.scope_id AS scope_id,
                lane_head.stream_id AS stream_id,
                lane_head.lane_kind AS lane_kind,
                CASE WHEN lane_head.own_due_unix_ms IS NULL THEN NULL
                     ELSE MAX(lane_head.own_due_unix_ms, COALESCE(lane_head.next_attempt_unix_ms, 0))
                END AS attention_unix_ms,
                lane_head.checked_each_pass AS checked_each_pass
         FROM (
           SELECT candidate.scope_id AS scope_id,
                  candidate.stream_id AS stream_id,
                  CASE WHEN candidate.envelope_kind = 'control'
                       THEN 'control' ELSE 'ordinary' END AS lane_kind,
                  {own_due} AS own_due_unix_ms,
                  attempt.next_attempt_unix_ms AS next_attempt_unix_ms,
                  {checked_each_pass} AS checked_each_pass
           FROM outbox_lane_head AS head
           JOIN sync_outbox AS candidate INDEXED BY sync_outbox_lane_head_idx
             ON candidate.scope_id = head.scope_id
            AND candidate.id = head.head_id
            AND candidate.status <> 'acknowledged'
           LEFT JOIN sync_lane_exchange_attempts AS attempt
             ON attempt.scope_id = candidate.scope_id
            AND attempt.stream_id = candidate.stream_id
         ) AS lane_head"
    )
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) fn list_published_sync_outbox_items_for_epoch_for_test_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    epoch: u64,
) -> Result<Vec<StoredSyncOutboxItem>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let mut statement = connection.prepare(&format!(
        "SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL}
         FROM sync_outbox
         WHERE scope_id = ?1
           AND stream_id = ?2
           AND epoch = ?3
           AND status = 'acknowledged'
         ORDER BY lane_sequence ASC"
    ))?;
    let items = statement
        .query_map(
            params![scope_id.as_str(), stream_id, to_i64(epoch, crate::StoreNumericField::SyncDocumentLaneReceiveSqlRefuseAuthorPendingPartGroupsInTransactionWriteEpoch)?],
            |row| row_to_sync_outbox_item(row).map_err(rusqlite::Error::from),
        )?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)?;
    Ok(items)
}

pub(crate) fn claim_next_sync_outbox_item_for_owner_from_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
    claim_owner_id: &str,
) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
    let file_link_holds = crate::sync::document_file_references::candidate_held_by_file_links();
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    let files_tree_predecessor = candidate_files_tree_predecessor_unacknowledged();
    let unsent_structure = unsent_project_structure(None);
    let claimable_12 = outbox_row_claimable("?1", "?2");
    let membership_hold = outbox_row_held_behind_membership_change("candidate");
    let control_predecessor = control_predecessor_unresolved();
    let transaction = connection.transaction()?;
    let item = {
        let mut statement = transaction.prepare(&format!(
            r#"
            WITH {unsent_structure}
            SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL}
            FROM sync_outbox AS candidate
            WHERE {claimable_12}
              AND NOT EXISTS (
                SELECT 1 FROM space_authority authority
                WHERE authority.sync_scope_id = candidate.scope_id
                  AND authority.authority_state = 'closed'
              )
              AND NOT {membership_hold}
              AND NOT {control_predecessor}
              AND NOT {files_tree_predecessor}
              AND NOT {CANDIDATE_DOCUMENT_ANNOUNCEMENT_UNSENT}
              AND NOT {file_link_holds}
              AND NOT {CANDIDATE_ANNOUNCED_PROJECT_UNSENT}
            ORDER BY
              CASE WHEN candidate.envelope_kind = 'control' THEN 0 ELSE 1 END,
              candidate.id ASC
            LIMIT 1
            "#
        ))?;
        let publishing_lease_cutoff_unix_ms =
            now_unix_ms.saturating_sub(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS);
        let mut rows = statement.query(params![
            to_i64(publishing_lease_cutoff_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimNextSyncOutboxItemForOwnerFromConnectionWritePublishingLeaseCutoffUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimNextSyncOutboxItemForOwnerFromConnectionWriteNowUnixMs)?,
        ])?;
        rows.next()?.map(row_to_sync_outbox_item).transpose()?
    };

    let Some(mut item) = item else {
        transaction.commit()?;
        return Ok(None);
    };

    mark_sync_outbox_item_claimed_in_transaction(
        &transaction,
        &mut item,
        claim_owner_id,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(Some(item))
}

pub(crate) fn claim_next_sync_outbox_item_for_owner_and_stream_from_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
    claim_owner_id: &str,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
    let file_link_holds = crate::sync::document_file_references::candidate_held_by_file_links();
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    let files_tree_predecessor = candidate_files_tree_predecessor_unacknowledged();
    let unsent_structure = unsent_project_structure(Some("?1"));
    let claimable_34 = outbox_row_claimable("?3", "?4");
    let membership_hold = outbox_row_held_behind_membership_change("candidate");
    let control_predecessor = control_predecessor_unresolved();
    let transaction = connection.transaction()?;
    let item = {
        let mut statement = transaction.prepare(&format!(
            r#"
            WITH {unsent_structure}
            SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL}
            FROM sync_outbox AS candidate
            WHERE candidate.scope_id = ?1
              AND candidate.stream_id = ?2
              AND NOT EXISTS (
                SELECT 1 FROM space_authority authority
                WHERE authority.sync_scope_id = candidate.scope_id
                  AND authority.authority_state = 'closed'
              )
              AND NOT {membership_hold}
              AND {claimable_34}
              AND NOT {control_predecessor}
              AND NOT {files_tree_predecessor}
              AND NOT {CANDIDATE_DOCUMENT_ANNOUNCEMENT_UNSENT}
              AND NOT {file_link_holds}
              AND NOT {CANDIDATE_ANNOUNCED_PROJECT_UNSENT}
            ORDER BY
              CASE WHEN candidate.envelope_kind = 'control' THEN 0 ELSE 1 END,
              candidate.id ASC
            LIMIT 1
            "#
        ))?;
        let publishing_lease_cutoff_unix_ms =
            now_unix_ms.saturating_sub(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS);
        let mut rows = statement.query(params![
            scope_id.as_str(),
            stream_id,
            to_i64(publishing_lease_cutoff_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimNextSyncOutboxItemForOwnerAndStreamFromConnectionWritePublishingLeaseCutoffUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimNextSyncOutboxItemForOwnerAndStreamFromConnectionWriteNowUnixMs)?,
        ])?;
        rows.next()?.map(row_to_sync_outbox_item).transpose()?
    };

    let Some(mut item) = item else {
        transaction.commit()?;
        return Ok(None);
    };

    mark_sync_outbox_item_claimed_in_transaction(
        &transaction,
        &mut item,
        claim_owner_id,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(Some(item))
}

pub(crate) fn claim_membership_control_prerequisite_from_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
    claim_owner_id: &str,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    let claimable_34 = outbox_row_claimable("?3", "?4");
    let transaction = connection.transaction()?;
    let item = {
        let mut statement = transaction.prepare(&format!(
            r#"
            SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL}
            FROM sync_outbox AS candidate
            WHERE candidate.scope_id = ?1
              AND candidate.stream_id = ?2
              AND candidate.envelope_kind = 'control'
              AND candidate.protection_profile = 'openmls-private-message'
              AND candidate.published_relay_sequence IS NULL
              AND EXISTS (
                SELECT 1
                FROM space_authority authority
                JOIN space_membership_reconciliation_outbox job
                  ON job.space_id = authority.space_id
                WHERE authority.sync_scope_id = candidate.scope_id
                  AND authority.sync_stream_id = candidate.stream_id
                  AND authority.authority_state = 'active'
                  AND authority.accepted_epoch = candidate.epoch
                  AND job.base_epoch = candidate.epoch
                  AND job.operation IN ('remove-member', 'close-space')
                  AND job.status IN ('pending', 'publishing', 'failed-retryable')
              )
              AND {claimable_34}
            ORDER BY candidate.lane_sequence ASC, candidate.id ASC
            LIMIT 1
            "#
        ))?;
        let publishing_lease_cutoff_unix_ms =
            now_unix_ms.saturating_sub(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS);
        let mut rows = statement.query(params![
            scope_id.as_str(),
            stream_id,
            to_i64(publishing_lease_cutoff_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimMembershipControlPrerequisiteFromConnectionWritePublishingLeaseCutoffUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimMembershipControlPrerequisiteFromConnectionWriteNowUnixMs)?,
        ])?;
        rows.next()?.map(row_to_sync_outbox_item).transpose()?
    };
    let Some(mut item) = item else {
        transaction.commit()?;
        return Ok(None);
    };
    mark_sync_outbox_item_claimed_in_transaction(
        &transaction,
        &mut item,
        claim_owner_id,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(Some(item))
}

pub(crate) fn claim_document_sync_outbox_item_for_owner_from_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
    claim_owner_id: &str,
    outbox_id: u64,
) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
    let file_link_holds = crate::sync::document_file_references::candidate_held_by_file_links();
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    if outbox_id == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let unsent_structure =
        unsent_project_structure(Some("(SELECT scope_id FROM sync_outbox WHERE id = ?1)"));
    let claimable_23 = outbox_row_claimable("?2", "?3");
    let membership_hold = outbox_row_held_behind_membership_change("candidate");
    let control_predecessor = control_predecessor_unresolved();
    let transaction = connection.transaction()?;
    let item = {
        let mut statement = transaction.prepare(&format!(
            r#"
            WITH {unsent_structure}
            SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL}
            FROM sync_outbox AS candidate
            WHERE candidate.id = ?1
              AND candidate.protection_profile = ?4
              AND EXISTS (
                SELECT 1 FROM space_authority authority
                WHERE authority.sync_scope_id = candidate.scope_id
                  AND authority.authority_state = 'active'
                  AND authority.accepted_epoch = candidate.epoch
              )
              AND NOT EXISTS (
                SELECT 1 FROM space_authority authority
                WHERE authority.sync_scope_id = candidate.scope_id
                  AND authority.authority_state = 'closed'
              )
              AND NOT {membership_hold}
              AND {claimable_23}
              AND NOT {control_predecessor}
              AND NOT {CANDIDATE_DOCUMENT_ANNOUNCEMENT_UNSENT}
              AND NOT {file_link_holds}
            LIMIT 1
            "#
        ))?;
        let publishing_lease_cutoff_unix_ms =
            now_unix_ms.saturating_sub(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS);
        let mut rows = statement.query(params![
            to_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlClaimDocumentSyncOutboxItemForOwnerFromConnectionWriteOutboxId)?,
            to_i64(publishing_lease_cutoff_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimDocumentSyncOutboxItemForOwnerFromConnectionWritePublishingLeaseCutoffUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlClaimDocumentSyncOutboxItemForOwnerFromConnectionWriteNowUnixMs)?,
            SyncProtectionProfile::SpaceDocumentEpoch.as_str(),
        ])?;
        rows.next()?.map(row_to_sync_outbox_item).transpose()?
    };

    let Some(mut item) = item else {
        transaction.commit()?;
        return Ok(None);
    };

    mark_sync_outbox_item_claimed_in_transaction(
        &transaction,
        &mut item,
        claim_owner_id,
        now_unix_ms,
    )?;
    transaction.commit()?;

    Ok(Some(item))
}

fn mark_sync_outbox_item_claimed_in_transaction(
    transaction: &Transaction<'_>,
    item: &mut StoredSyncOutboxItem,
    claim_owner_id: &str,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE sync_outbox
         SET status = CASE status WHEN 'sent' THEN 'sent' ELSE 'in-flight' END,
             wait_kind = NULL,
             updated_at_unix_ms = ?1,
             claim_owner_id = ?2
         WHERE id = ?3",
        params![
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxItemClaimedInTransactionWriteNowUnixMs
            )?,
            claim_owner_id,
            to_i64(
                item.outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxItemClaimedInTransactionWriteOutboxId
            )?,
        ],
    )?;
    if item.status != SyncOutboxStatus::Sent {
        item.status = SyncOutboxStatus::InFlight;
    }
    item.claim_owner_id = Some(claim_owner_id.to_string());
    item.updated_at_unix_ms = now_unix_ms;
    Ok(())
}

pub(crate) fn reset_sync_outbox_claims_for_owner_in_connection(
    connection: &mut Connection,
    claim_owner_id: &str,
    now_unix_ms: u64,
) -> Result<u64, StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    let changed = connection.execute(
        r#"
        UPDATE sync_outbox
        SET status = CASE WHEN status = 'sent' THEN 'sent' ELSE 'waiting' END,
            claim_owner_id = NULL,
            updated_at_unix_ms = ?1
        WHERE status IN ('in-flight', 'sent')
          AND claim_owner_id = ?2
        "#,
        params![
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlResetSyncOutboxClaimsForOwnerInConnectionWriteNowUnixMs
            )?,
            claim_owner_id
        ],
    )?;
    u64::try_from(changed).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlResetSyncOutboxClaimsForOwnerInConnectionCheckChanged, prior_cause: None })
}

pub(crate) fn release_sync_outbox_claim_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    wait_kind: Option<&str>,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    let changed = connection.execute(
        r#"
        UPDATE sync_outbox
        SET status = CASE WHEN status = 'sent' THEN 'sent' ELSE 'waiting' END,
            claim_owner_id = NULL,
            next_retry_unix_ms = NULL,
            wait_kind = ?4,
            updated_at_unix_ms = ?1
        WHERE id = ?2
          AND status IN ('in-flight', 'sent')
          AND claim_owner_id = ?3
        "#,
        params![
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlReleaseSyncOutboxClaimInConnectionWriteValue
            )?,
            to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlReleaseSyncOutboxClaimInConnectionWriteOutboxId
            )?,
            claim_owner_id,
            wait_kind,
        ],
    )?;
    Ok(changed == 1)
}

fn load_outbox_local_update_range_payload_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    first_sequence: u64,
    through_sequence: u64,
) -> Result<Vec<u8>, StoreError> {
    let mut statement = transaction.prepare(
        "SELECT update_bytes FROM opaque_updates
         WHERE scope_id = ?1 AND stream_id = ?2 AND sequence BETWEEN ?3 AND ?4
         ORDER BY sequence ASC",
    )?;
    let mut rows = statement
        .query_map(
            params![
                scope_id.as_str(),
                stream_id,
                to_i64(first_sequence, crate::StoreNumericField::SyncSyncOutboxSqlLoadOutboxLocalUpdateRangePayloadInTransactionWriteFirstSequence)?,
                to_i64(through_sequence, crate::StoreNumericField::SyncSyncOutboxSqlLoadOutboxLocalUpdateRangePayloadInTransactionWriteThroughSequence)?
            ],
            |row| row.get::<_, Vec<u8>>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let expected_rows = through_sequence
        .checked_sub(first_sequence)
        .and_then(|span| span.checked_add(1))
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    if u64::try_from(rows.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlLoadOutboxLocalUpdateRangePayloadInTransactionCheckRowsLen, prior_cause: None })? != expected_rows
    {
        return Err(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct });
    }
    if rows.len() == 1 {
        return rows.pop().ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    yrs::merge_updates_v1(&rows).map_err(|error| StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::OutboxYdocRangeMerge(
            crate::StoreYdocReadFailure::from_read_error(&error),
        ),
    })
}

struct ClaimedRowForReseal {
    scope_id: facets_sync::ScopeId,
    stream_id: String,
    reserved_epoch: u64,
    reserved_lane_sequence: u64,
    native_logical_stream_id: Option<String>,
    logical_document_id: Option<String>,
    local_update_sequence: u64,
    local_update_sequence_through: u64,
    protection_profile: SyncProtectionProfile,
    author_device_id: Option<String>,
    document_part_group_digest: Option<Vec<u8>>,
    document_part_count: Option<u64>,
}

fn load_claimed_row_for_reseal_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
    claim_owner_id: &str,
) -> Result<Option<ClaimedRowForReseal>, StoreError> {
    let claimed = transaction
        .query_row(
            r#"
            SELECT scope_id, stream_id, epoch, lane_sequence, native_logical_stream_id,
                   logical_document_id, local_update_sequence,
                   COALESCE(local_update_sequence_through, local_update_sequence)
                       AS local_update_sequence_through,
                   envelope_kind, protection_profile, author_device_id,
                   document_part_group_digest, document_part_count
            FROM sync_outbox
            WHERE id = ?1
              AND status IN ('in-flight', 'sent')
              AND claim_owner_id = ?2
            "#,
            params![
                to_i64(
                    outbox_id,
                    crate::StoreNumericField::SyncSyncOutboxSqlLoadClaimedRowForResealInTransactionWriteOutboxId
                )?,
                claim_owner_id
            ],
            |row| {
                Ok((
                    row.get::<_, String>("scope_id")?,
                    row.get::<_, String>("stream_id")?,
                    row.get::<_, i64>("epoch")?,
                    row.get::<_, i64>("lane_sequence")?,
                    row.get::<_, Option<String>>("native_logical_stream_id")?,
                    row.get::<_, Option<String>>("logical_document_id")?,
                    row.get::<_, Option<i64>>("local_update_sequence")?,
                    row.get::<_, Option<i64>>("local_update_sequence_through")?,
                    row.get::<_, String>("envelope_kind")?,
                    row.get::<_, String>("protection_profile")?,
                    row.get::<_, Option<String>>("author_device_id")?,
                    row.get::<_, Option<Vec<u8>>>("document_part_group_digest")?,
                    row.get::<_, Option<i64>>("document_part_count")?,
                ))
            },
        )
        .optional()?;
    let Some((
        scope_id,
        stream_id,
        reserved_epoch,
        reserved_lane_sequence,
        native_logical_stream_id,
        logical_document_id,
        local_update_sequence,
        local_update_sequence_through,
        envelope_kind,
        protection_profile,
        author_device_id,
        document_part_group_digest,
        document_part_count,
    )) = claimed
    else {
        return Ok(None);
    };
    if envelope_kind != EnvelopeKind::Update.as_str() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let protection_profile = match protection_profile.as_str() {
        profile if profile == SyncProtectionProfile::OpenMlsPrivateMessage.as_str() => {
            if logical_document_id.is_some() || native_logical_stream_id.is_none() {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            SyncProtectionProfile::OpenMlsPrivateMessage
        }
        profile if profile == SyncProtectionProfile::SpaceDocumentEpoch.as_str() => {
            if native_logical_stream_id.is_some() || logical_document_id.is_none() {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            SyncProtectionProfile::SpaceDocumentEpoch
        }
        _ => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })
        }
    };
    Ok(Some(ClaimedRowForReseal {
        scope_id: facets_sync::ScopeId::from(scope_id.as_str()),
        stream_id,
        reserved_epoch: from_i64(
            reserved_epoch,
            crate::StoreNumericField::SyncSyncOutboxSqlLoadClaimedRowForResealInTransactionReadReservedEpoch,
        )?,
        reserved_lane_sequence: from_i64(
            reserved_lane_sequence,
            crate::StoreNumericField::SyncSyncOutboxSqlLoadClaimedRowForResealInTransactionReadReservedLaneSequence,
        )?,
        native_logical_stream_id,
        logical_document_id,
        local_update_sequence: local_update_sequence
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SyncSyncOutboxSqlLoadClaimedRowForResealInTransactionReadValue,
                )
            })
            .transpose()?
            .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
        local_update_sequence_through: local_update_sequence_through
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SyncSyncOutboxSqlLoadClaimedRowForResealInTransactionReadValueStep2,
                )
            })
            .transpose()?
            .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
        protection_profile,
        author_device_id,
        document_part_group_digest,
        document_part_count: document_part_count
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SyncSyncOutboxSqlLoadClaimedRowForResealInTransactionReadValue2,
                )
            })
            .transpose()?,
    }))
}

pub(crate) fn requeue_claimed_sync_outbox_update_for_reauthor_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    rebound_epoch: u64,
    reseal: crate::SyncOutboxReseal,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Some(claimed) =
        load_claimed_row_for_reseal_in_transaction(&transaction, outbox_id, claim_owner_id)?
    else {
        transaction.rollback()?;
        return Ok(false);
    };
    if rebound_epoch <= claimed.reserved_epoch
        || (claimed.author_device_id.is_none()
            && !matches!(reseal, crate::SyncOutboxReseal::FileTreeOperation(_)))
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let payload = match reseal {
        crate::SyncOutboxReseal::DocumentParts(parts) => {
            let requeued = requeue_claimed_document_part_group_in_transaction(
                &transaction,
                &claimed,
                claim_owner_id,
                rebound_epoch,
                &parts,
                now_unix_ms,
            )?;
            if requeued {
                transaction.commit()?;
            } else {
                transaction.rollback()?;
            }
            return Ok(requeued);
        }
        crate::SyncOutboxReseal::FileTreeOperation(operation) => {
            let stream_id = claimed.native_logical_stream_id.as_deref().ok_or(
                StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                },
            )?;
            crate::reseal_file_tree_operation_in_transaction(
                &transaction,
                &claimed.scope_id,
                stream_id,
                claimed.local_update_sequence,
                claimed.reserved_epoch,
                rebound_epoch,
                &operation,
            )?;
            operation.rebound_update_bytes
        }
        crate::SyncOutboxReseal::PendingPayload(payload) => payload,
        crate::SyncOutboxReseal::RetainedOriginal => {
            load_outbox_local_update_range_payload_in_transaction(
                &transaction,
                &claimed.scope_id,
                claimed
                    .logical_document_id
                    .as_deref()
                    .or(claimed.native_logical_stream_id.as_deref())
                    .ok_or(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    })?,
                claimed.local_update_sequence,
                claimed.local_update_sequence_through,
            )?
        }
    };
    if payload.is_empty() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if !requeue_claimed_sync_outbox_payload_in_transaction(
        &transaction,
        outbox_id,
        Some(claim_owner_id),
        claimed.protection_profile,
        rebound_epoch,
        &payload,
        now_unix_ms,
    )? {
        transaction.rollback()?;
        return Ok(false);
    }
    if claimed.protection_profile == SyncProtectionProfile::OpenMlsPrivateMessage {
        if let Some(author_device_id) = claimed.author_device_id.as_deref() {
            roll_back_unpublished_native_reservations_in_transaction(
                &transaction,
                &claimed,
                author_device_id,
            )?;
        }
    }
    transaction.commit()?;
    Ok(true)
}

fn roll_back_unpublished_native_reservations_in_transaction(
    transaction: &Transaction<'_>,
    claimed: &ClaimedRowForReseal,
    author_device_id: &str,
) -> Result<(), StoreError> {
    let profile = SyncProtectionProfile::OpenMlsPrivateMessage;
    let Some(sender) = crate::load_sync_lane_sender_state_from_connection(
        transaction,
        &claimed.scope_id,
        &claimed.stream_id,
        profile,
        claimed.reserved_epoch,
        author_device_id,
    )?
    else {
        return Ok(());
    };
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlRollBackUnpublishedNativeReservationsInTransactionCheckClock, prior_cause: None })?;
    let first_retired = claimed.reserved_lane_sequence.max(
        sender
            .confirmed_sequence
            .checked_add(1)
            .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncOutboxSqlRollBackUnpublishedNativeReservationsInTransactionCheckConfirmedSequence, prior_cause: None })?,
    );
    for lane_sequence in (first_retired..=sender.highest_allocated_sequence).rev() {
        let published = transaction.query_row(
            "SELECT EXISTS(
               SELECT 1 FROM sync_lane_publication_receipts
               WHERE scope_id = ?1 AND lane_id = ?2 AND protection_profile = ?3
                 AND generation_epoch = ?4 AND author_device_id = ?5
                 AND lane_sequence = ?6
             )",
            params![
                claimed.scope_id.as_str(),
                &claimed.stream_id,
                profile.as_str(),
                to_i64(claimed.reserved_epoch, crate::StoreNumericField::SyncSyncOutboxSqlRollBackUnpublishedNativeReservationsInTransactionWriteClaimedReservedEpoch)?,
                author_device_id,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlRollBackUnpublishedNativeReservationsInTransactionWriteLaneSequence)?,
            ],
            |row| row.get::<_, bool>(0),
        )?;
        if published {
            break;
        }
        crate::rollback_unconfirmed_lane_reservation_in_transaction(
            transaction,
            &claimed.scope_id,
            &claimed.stream_id,
            profile,
            claimed.reserved_epoch,
            author_device_id,
            lane_sequence,
            now_unix_ms,
        )?;
    }
    Ok(())
}

fn requeue_claimed_document_part_group_in_transaction(
    transaction: &Transaction<'_>,
    claimed: &ClaimedRowForReseal,
    claim_owner_id: &str,
    rebound_epoch: u64,
    parts: &[Vec<u8>],
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    let (Some(logical_document_id), Some(group_digest), Some(part_count), Some(author_device_id)) = (
        claimed.logical_document_id.as_deref(),
        claimed.document_part_group_digest.as_deref(),
        claimed.document_part_count,
        claimed.author_device_id.as_deref(),
    ) else {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    };
    if u64::try_from(parts.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionCheckPartsLen, prior_cause: None })? != part_count
        || parts.iter().any(Vec::is_empty)
    {
        return Err(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct });
    }
    let group = {
        let mut statement = transaction.prepare(
            "SELECT id, document_part_index, document_part_count, status, claim_owner_id
             FROM sync_outbox
             WHERE scope_id = ?1 AND logical_document_id = ?2
               AND local_update_sequence = ?3 AND document_part_group_digest = ?4
             ORDER BY id ASC",
        )?;
        let rows = statement
            .query_map(
                params![
                    claimed.scope_id.as_str(),
                    logical_document_id,
                    to_i64(claimed.local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionWriteGroupLocalUpdateSequence)?,
                    group_digest,
                ],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, Option<String>>(4)?,
                    ))
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    let requeued_at = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionWriteValue,
    )?;
    for (offset, payload) in parts.iter().enumerate() {
        let part_index = to_i64(u64::try_from(offset).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionCheckOffset, prior_cause: None })? + 1, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionWriteValue2)?;
        let rows = group
            .iter()
            .filter(|row| row.1 == part_index)
            .collect::<Vec<_>>();
        if rows.iter().any(|row| {
            (match u64::try_from(row.2) {
                Ok(value) => Some(value),
                Err(std::num::TryFromIntError { .. }) => None,
            }) != Some(part_count)
        }) {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        let unsettled = rows
            .iter()
            .filter(|row| row.3 != SyncOutboxStatus::Acknowledged.as_str())
            .collect::<Vec<_>>();
        if unsettled.iter().any(|row| {
            row.4
                .as_deref()
                .is_some_and(|owner| owner != claim_owner_id)
        }) {
            return Ok(false);
        }
        for row in &unsettled {
            if !requeue_claimed_sync_outbox_payload_in_transaction(
                transaction,
                from_i64(
                    row.0,
                    crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionReadRow0,
                )?,
                row.4.as_deref(),
                SyncProtectionProfile::SpaceDocumentEpoch,
                rebound_epoch,
                payload,
                now_unix_ms,
            )? {
                return Ok(false);
            }
        }
        if !unsettled.is_empty() {
            continue;
        }
        let lane_sequence = crate::next_document_lane_sequence_from_connection(
            transaction,
            &claimed.scope_id,
            &claimed.stream_id,
            author_device_id,
        )?;
        crate::reserve_document_lane_sequence_in_transaction(
            transaction,
            &claimed.scope_id,
            &claimed.stream_id,
            author_device_id,
            lane_sequence,
        )?;
        let inserted = transaction.execute(
            "INSERT INTO sync_outbox
                (scope_id, stream_id, epoch, lane_sequence, envelope_kind, protection_profile,
                 author_device_id, logical_document_id, local_update_sequence, pending_payload,
                 status, attempt_count, created_at_unix_ms, updated_at_unix_ms,
                 document_part_group_digest, document_part_index, document_part_count)
             VALUES (?1, ?2, ?3, ?4, 'update', ?5, ?6, ?7, ?8, ?9, 'waiting', 0,
                     ?10, ?10, ?11, ?12, ?13)",
            params![
                claimed.scope_id.as_str(),
                &claimed.stream_id,
                to_i64(rebound_epoch, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionWriteReboundEpoch)?,
                to_i64(lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionWriteLaneSequence)?,
                SyncProtectionProfile::SpaceDocumentEpoch.as_str(),
                author_device_id,
                logical_document_id,
                to_i64(claimed.local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionWriteGroupLocalUpdateSequenceStep2)?,
                payload,
                requeued_at,
                group_digest,
                part_index,
                to_i64(part_count, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedDocumentPartGroupInTransactionWritePartCount)?,
            ],
        )?;
        if inserted != 1 {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    Ok(true)
}

fn requeue_claimed_sync_outbox_payload_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
    claim_owner_id: Option<&str>,
    protection_profile: SyncProtectionProfile,
    rebound_epoch: u64,
    payload: &[u8],
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    if outbox_id == 0 || payload.is_empty() || rebound_epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if protection_profile == SyncProtectionProfile::OpenMlsPrivateMessage {
        crate::validate_local_native_sync_payload(payload)?;
    }
    if let Some(claim_owner_id) = claim_owner_id {
        validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    }
    let changed = transaction.execute(
        r#"
        UPDATE sync_outbox
        SET epoch = ?1,
            author_device_id = CASE
              WHEN protection_profile = 'openmls-private-message' THEN NULL
              ELSE author_device_id
            END,
            protected_body = NULL,
            document_nonce = NULL,
            relay_signed_header_json = NULL,
            pending_payload = ?2,
            status = 'waiting',
            attempt_count = 0,
            claim_owner_id = NULL,
            next_retry_unix_ms = NULL,
            updated_at_unix_ms = ?3
        WHERE id = ?4
          AND status IN ('waiting', 'in-flight', 'sent')
          AND claim_owner_id IS ?5
          AND envelope_kind = 'update'
          AND protection_profile = ?6
          AND epoch < ?1
        "#,
        params![
            to_i64(rebound_epoch, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedSyncOutboxPayloadInTransactionWriteReboundEpoch)?,
            payload,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedSyncOutboxPayloadInTransactionWriteValue)?,
            to_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlRequeueClaimedSyncOutboxPayloadInTransactionWriteOutboxId)?,
            claim_owner_id,
            protection_profile.as_str(),
        ],
    )?;
    Ok(changed == 1)
}

pub(crate) fn prepare_sync_outbox_transmission_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    sent_retry: bool,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SyncSyncOutboxSqlPrepareSyncOutboxTransmissionInConnectionWriteValue,
    )?;
    let claimed_status = if sent_retry {
        SyncOutboxStatus::Sent
    } else {
        SyncOutboxStatus::InFlight
    };
    let changed = connection.execute(
        "UPDATE sync_outbox SET status = 'sent', updated_at_unix_ms = ?3
         WHERE id = ?1 AND claim_owner_id = ?2 AND status = ?4
           AND protected_body IS NOT NULL AND pending_payload IS NULL",
        params![
            to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlPrepareSyncOutboxTransmissionInConnectionWriteOutboxId
            )?,
            claim_owner_id,
            now,
            claimed_status.as_str()
        ],
    )?;
    Ok(changed == 1)
}

pub(crate) fn mark_sync_outbox_published_with_relay_receipt_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    expected_epoch: u64,
    relay_sequence: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    if expected_epoch == 0 || relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let acknowledged_outbox = transaction
        .query_row(
            &format!(
                r#"
            SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL},
                   protected_body IS NOT NULL AS has_authored_message,
                   pending_payload IS NULL AS has_no_pending_payload
            FROM sync_outbox
            WHERE id = ?1
            "#
            ),
            params![to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxPublishedWithRelayReceiptInConnectionWriteOutboxId
            )?],
            |row| {
                Ok((
                    row_to_sync_outbox_item(row).map_err(rusqlite::Error::from)?,
                    row.get::<_, bool>("has_authored_message")?,
                    row.get::<_, bool>("has_no_pending_payload")?,
                ))
            },
        )
        .optional()?;
    let Some((acknowledged_outbox, has_authored_message, has_no_pending_payload)) =
        acknowledged_outbox
    else {
        transaction.commit()?;
        return Ok(());
    };
    if acknowledged_outbox.authorship.envelope().scope_id != *scope_id
        || acknowledged_outbox.authorship.envelope().stream_id != stream_id
        || acknowledged_outbox.authorship.envelope().epoch != expected_epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if !has_authored_message || !has_no_pending_payload {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    match acknowledged_outbox.status {
        SyncOutboxStatus::InFlight | SyncOutboxStatus::Sent
            if acknowledged_outbox.published_relay_sequence.is_none()
                && acknowledged_outbox.claim_owner_id.as_deref() == Some(claim_owner_id) => {}
        SyncOutboxStatus::Acknowledged
            if acknowledged_outbox
                .published_relay_sequence
                .is_some_and(|existing| existing == relay_sequence) =>
        {
            transaction.commit()?;
            return Ok(());
        }
        _ => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })
        }
    }
    mark_sync_outbox_published_in_transaction(
        &transaction,
        outbox_id,
        now_unix_ms,
        relay_sequence,
    )?;
    confirm_outbox_lane_publication_in_transaction(&transaction, outbox_id, relay_sequence)?;
    transaction.commit()?;
    Ok(())
}

fn document_route_receipt_for_publication_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
    expected_history_generation: &str,
) -> Result<Option<crate::DocumentRouteReceipt>, StoreError> {
    if envelope.protection_profile() != SyncProtectionProfile::SpaceDocumentEpoch {
        return Ok(None);
    }
    let history_generation = transaction
        .query_row(
            "SELECT history_generation
             FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![envelope.scope_id.as_str(), &envelope.stream_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    if expected_history_generation != history_generation {
        return Err(StoreError::RelayHistoryReplaced);
    }
    let public_data =
        facets_authority_judge::parse_relay_signed_header(envelope).map_err(|error| {
            StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::RouteReceiptHeader(error),
            }
        })?;
    let protected_body_bytes = u64::try_from(
        envelope
            .protected_body
            .canonical_bytes()
            .map_err(|error| StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::RouteReceiptBodyCanonical(error) })?
            .len(),
    )
    .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlDocumentRouteReceiptForPublicationInTransactionCheckRange, prior_cause: None })?;
    Ok(Some(crate::DocumentRouteReceipt {
        scope_id: envelope.scope_id.clone(),
        lane_id: envelope.stream_id.clone(),
        history_generation,
        relay_sequence,
        author_participant_id: public_data.author_participant_id,
        author_device_id: public_data.author_device_id,
        epoch: envelope.epoch,
        lane_sequence: envelope.lane_sequence,
        body_identity: envelope.content_identity().map_err(|error| {
            StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::RouteReceiptContentIdentity(error),
            }
        })?,
        settlement: crate::ReceiptSettlement::ExactDuplicate,
        protected_body_bytes,
        pending_part: None,
    }))
}

enum LocalPublicationMatch {
    Outbox {
        outbox_id: i64,
        retained_status: String,
        retained_relay_sequence: Option<i64>,
        retained_claim_owner_id: Option<String>,
    },
    PublicationReceipt,
    NotAuthoredLocally,
}

fn publication_header_unreadable(_: facets_sync::SyncAuthorityError) -> StoreError {
    StoreError::InvalidEnvelope {
        cause: crate::StoreEnvelopeCause::Direct,
    }
}

fn publication_body_identity_unreadable(_: facets_crypto::EnvelopeCryptoError) -> StoreError {
    StoreError::InvalidEnvelope {
        cause: crate::StoreEnvelopeCause::Direct,
    }
}

fn local_publication_match(
    connection: &Connection,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
) -> Result<LocalPublicationMatch, StoreError> {
    let replayed_header = facets_authority_judge::parse_relay_signed_header(envelope)
        .map_err(publication_header_unreadable)?;
    let (protected_body, document_nonce) = protected_body_storage_parts(envelope);
    let retained_outbox = connection
        .query_row(
            r#"
            SELECT id, relay_signed_header_json, status, published_relay_sequence, claim_owner_id
            FROM sync_outbox
            WHERE scope_id = ?1
              AND stream_id = ?2
              AND epoch = ?3
              AND lane_sequence = ?4
              AND envelope_kind = ?5
              AND protected_body = ?6
              AND protection_profile = ?7
              AND author_device_id = ?8
              AND ((document_nonce IS NULL AND ?9 IS NULL) OR document_nonce = ?9)
            "#,
            params![
                envelope.scope_id.as_str(),
                &envelope.stream_id,
                to_i64(envelope.epoch, crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionWriteEpoch)?,
                to_i64(envelope.lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionWriteLaneSequence)?,
                envelope.kind.as_str(),
                protected_body,
                envelope.protection_profile().as_str(),
                &replayed_header.author_device_id,
                document_nonce,
            ],
            |row| {
                Ok((
                    row.get::<_, i64>("id")?,
                    row.get::<_, String>("relay_signed_header_json")?,
                    row.get::<_, String>("status")?,
                    row.get::<_, Option<i64>>("published_relay_sequence")?,
                    row.get::<_, Option<String>>("claim_owner_id")?,
                ))
            },
        )
        .optional()?;
    let Some((
        outbox_id,
        retained_public_data_json,
        retained_status,
        retained_relay_sequence,
        retained_claim_owner_id,
    )) = retained_outbox
    else {
        let body_identity = envelope
            .content_identity()
            .map_err(publication_body_identity_unreadable)?;
        let exact_publication_receipt = connection.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM sync_lane_publication_receipts
                 WHERE scope_id = ?1 AND lane_id = ?2
                   AND protection_profile = ?3 AND generation_epoch = ?4
                   AND author_device_id = ?5 AND lane_sequence = ?6
                   AND relay_sequence = ?7 AND body_identity = ?8
             )",
            params![
                envelope.scope_id.as_str(),
                &envelope.stream_id,
                envelope.protection_profile().as_str(),
                to_i64(match envelope.protection_profile() {
                    SyncProtectionProfile::OpenMlsPrivateMessage => envelope.epoch,
                    SyncProtectionProfile::SpaceDocumentEpoch => 0,
                }, crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionWriteValue)?,
                &replayed_header.author_device_id,
                to_i64(envelope.lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionWriteLaneSequenceStep2)?,
                to_i64(relay_sequence, crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionWriteRelaySequence)?,
                body_identity,
            ],
            |row| row.get::<_, bool>(0),
        )?;
        return Ok(if exact_publication_receipt {
            LocalPublicationMatch::PublicationReceipt
        } else {
            LocalPublicationMatch::NotAuthoredLocally
        });
    };
    let mut retained_envelope = envelope.clone();
    retained_envelope.relay_signed_header_json = retained_public_data_json;
    let retained_public_data =
        facets_authority_judge::parse_relay_signed_header(&retained_envelope)
            .map_err(publication_header_unreadable)?;
    if retained_public_data != replayed_header {
        return Err(StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::PublicAuthorityMismatch,
            cause: crate::StoreSyncGateCause::Direct,
        });
    }
    Ok(LocalPublicationMatch::Outbox {
        outbox_id,
        retained_status,
        retained_relay_sequence,
        retained_claim_owner_id,
    })
}

pub(crate) fn envelope_published_locally_in_connection(
    connection: &Connection,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
) -> Result<bool, StoreError> {
    Ok(!matches!(
        local_publication_match(connection, envelope, relay_sequence)?,
        LocalPublicationMatch::NotAuthoredLocally
    ))
}

fn settle_replayed_local_publication_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    let (outbox_id, retained_status, retained_relay_sequence, retained_claim_owner_id) =
        match local_publication_match(transaction, envelope, relay_sequence)? {
            LocalPublicationMatch::NotAuthoredLocally => return Ok(false),
            LocalPublicationMatch::PublicationReceipt => return Ok(true),
            LocalPublicationMatch::Outbox {
                outbox_id,
                retained_status,
                retained_relay_sequence,
                retained_claim_owner_id,
            } => (
                outbox_id,
                retained_status,
                retained_relay_sequence,
                retained_claim_owner_id,
            ),
        };

    match SyncOutboxStatus::from_str(&retained_status)? {
        SyncOutboxStatus::Waiting
            if retained_relay_sequence.is_none() && retained_claim_owner_id.is_none() =>
        {
            mark_sync_outbox_published_in_transaction(
                transaction,
                from_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionReadOutboxId)?,
                now_unix_ms,
                relay_sequence,
            )?;
        }
        SyncOutboxStatus::InFlight | SyncOutboxStatus::Sent
            if retained_relay_sequence.is_none() =>
        {
            mark_sync_outbox_published_in_transaction(
                transaction,
                from_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionReadOutboxIdStep2)?,
                now_unix_ms,
                relay_sequence,
            )?;
        }
        SyncOutboxStatus::Acknowledged
            if retained_relay_sequence
                .map(|value| {
                    from_i64(
                        value,
                        crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionReadValue,
                    )
                })
                .transpose()?
                .is_some_and(|existing| existing == relay_sequence) => {}
        _ => return Err(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct }),
    }
    confirm_outbox_lane_publication_in_transaction(
        transaction,
        from_i64(
            outbox_id,
            crate::StoreNumericField::SyncSyncOutboxSqlSettleReplayedLocalPublicationInTransactionReadOutboxIdStep3,
        )?,
        relay_sequence,
    )?;
    Ok(true)
}

pub(crate) fn commit_replayed_published_envelope_receipt_in_connection(
    connection: &mut Connection,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
    accepted_authority_epoch: u64,
    native_receive: Option<&NativeReceiveCoordinates>,
    now_unix_ms: u64,
) -> Result<PublishedEnvelopeReplayReceiptOutcome, StoreError> {
    envelope
        .validate_shape()
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ReplayedPublicationShape(error),
        })?;
    if relay_sequence == 0 || accepted_authority_epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !settle_replayed_local_publication_in_transaction(
        &transaction,
        envelope,
        relay_sequence,
        now_unix_ms,
    )? {
        transaction.commit()?;
        return Ok(PublishedEnvelopeReplayReceiptOutcome::NotAuthoredLocally);
    }

    let safe_cursor_sequence = if let Some(native_receive) = native_receive {
        match commit_native_receive_frontier_in_transaction(
            &transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            envelope.epoch,
            &native_receive.author_device_id,
            native_receive.lane_sequence,
            relay_sequence,
            &native_receive.body_identity,
        )? {
            NativeReceiveCommitOutcome::Applied | NativeReceiveCommitOutcome::ExactDuplicate => {}
            NativeReceiveCommitOutcome::GapLimitExceeded => {
                return Err(StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                });
            }
        }
        if let Some(local_update_sequence) = transaction
            .query_row(
                "SELECT local_update_sequence
                 FROM sync_outbox
                 WHERE scope_id = ?1
                   AND stream_id = ?2
                   AND COALESCE(native_logical_stream_id, stream_id) = ?2
                   AND published_relay_sequence = ?3
                   AND local_update_sequence IS NOT NULL",
                params![
                    envelope.scope_id.as_str(),
                    &envelope.stream_id,
                    to_i64(relay_sequence, crate::StoreNumericField::SyncSyncOutboxSqlCommitReplayedPublishedEnvelopeReceiptInConnectionWriteRelaySequence)?
                ],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
        {
            crate::sync::bind_replayed_own_native_receipt_in_transaction(
                &transaction,
                &envelope.scope_id,
                &envelope.stream_id,
                relay_sequence,
                from_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlCommitReplayedPublishedEnvelopeReceiptInConnectionReadLocalUpdateSequence)?,
            )?;
        }
        native_receive.safe_cursor_sequence
    } else {
        Some(relay_sequence)
    };

    if let Some(safe_cursor_sequence) = safe_cursor_sequence {
        update_sync_accepted_cursor_sequence_in_transaction(
            &transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            accepted_authority_epoch,
            safe_cursor_sequence,
        )?;
    }
    transaction.commit()?;
    Ok(PublishedEnvelopeReplayReceiptOutcome::CursorAdvanced)
}

pub(crate) fn commit_replayed_published_document_lane_receipt_in_connection(
    connection: &mut Connection,
    envelope: &SyncEnvelope,
    relay_sequence: u64,
    accepted_history_generation: &str,
    now_unix_ms: u64,
) -> Result<ReplayedDocumentLanePublicationOutcome, StoreError> {
    envelope
        .validate_shape()
        .map_err(|error| StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::DocumentLaneReceiptEnvelopeShapeInvalid,
            cause: crate::StoreSyncGateCause::DocumentReceiptShape(error),
        })?;
    if relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let receipt = document_route_receipt_for_publication_in_transaction(
        &transaction,
        envelope,
        relay_sequence,
        accepted_history_generation,
    )?
    .ok_or(StoreError::InvalidEnvelope {
        cause: crate::StoreEnvelopeCause::Direct,
    })?;
    if !settle_replayed_local_publication_in_transaction(
        &transaction,
        envelope,
        relay_sequence,
        now_unix_ms,
    )
    .map_err(|error| match error {
        StoreError::InvalidEnvelope { .. } => StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::DocumentLaneReceiptRetainedPublicationInvalid,
            cause: crate::StoreSyncGateCause::Direct,
        },
        error => error,
    })? {
        transaction.commit()?;
        return Ok(ReplayedDocumentLanePublicationOutcome::NotAuthoredLocally);
    }
    crate::commit_replayed_document_route_receipt_in_transaction(&transaction, &receipt)?;
    transaction.commit()?;
    Ok(ReplayedDocumentLanePublicationOutcome::SelfPublicationSettled)
}

pub(crate) fn mark_sync_outbox_published_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    outbox_id: u64,
    now_unix_ms: u64,
    published_relay_sequence: u64,
) -> Result<(), StoreError> {
    let lifecycle_key = transaction
        .query_row(
            "SELECT scope_id, epoch
             FROM sync_outbox
             WHERE id = ?1 AND envelope_kind = 'control'",
            params![to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxPublishedInTransactionWriteOutboxId
            )?],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let changed = transaction.execute(
        r#"
        UPDATE sync_outbox
        SET status = ?1,
            next_retry_unix_ms = NULL,
            claim_owner_id = NULL,
            pending_payload = NULL,
            updated_at_unix_ms = ?2,
            published_at_unix_ms = ?2,
            published_relay_sequence = ?3
        WHERE id = ?4
        "#,
        params![
            SyncOutboxStatus::Acknowledged.as_str(),
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxPublishedInTransactionWriteNowUnixMs)?,
            to_i64(published_relay_sequence, crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxPublishedInTransactionWritePublishedRelaySequence)?,
            to_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxPublishedInTransactionWriteOutboxIdStep2)?,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    crate::files::confirm_local_file_tree_operation_relay_sequence_in_transaction(
        transaction,
        outbox_id,
        published_relay_sequence,
    )?;
    owe_space_push_wake_in_transaction(transaction, outbox_id)?;
    crate::finalize_receipted_surface_binding_removal_in_transaction(transaction, outbox_id)?;
    if let Some((space_id, admitted_at_epoch)) = lifecycle_key {
        crate::advance_membership_lifecycle_for_space_epoch_in_connection(
            transaction,
            &facets_sync::SpaceId::from(space_id.as_str()),
            from_i64(
                admitted_at_epoch,
                crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxPublishedInTransactionReadAdmittedAtEpoch,
            )?,
            crate::MembershipLifecycleObserverRole::Inviter,
            crate::MembershipLifecycleMilestone::ControlPublished,
        )?;
    }
    Ok(())
}

pub(crate) fn confirm_outbox_lane_publication_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    outbox_id: u64,
    relay_sequence: u64,
) -> Result<(), StoreError> {
    let mut statement = transaction.prepare(&format!(
        "SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL}
         FROM sync_outbox
         WHERE id = ?1"
    ))?;
    let item = statement
        .query_row(
            params![to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlConfirmOutboxLanePublicationInTransactionWriteOutboxId
            )?],
            |row| row_to_sync_outbox_item(row).map_err(rusqlite::Error::from),
        )
        .optional()?
        .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?;
    let header = facets_authority_judge::parse_relay_signed_header(item.authorship.envelope())
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ConfirmLaneHeader(error),
        })?;
    let Some(sender) = crate::load_sync_lane_sender_state_from_connection(
        transaction,
        &item.authorship.envelope().scope_id,
        &item.authorship.envelope().stream_id,
        item.authorship.envelope().protection_profile(),
        match item.authorship.envelope().protection_profile() {
            SyncProtectionProfile::OpenMlsPrivateMessage => item.authorship.envelope().epoch,
            SyncProtectionProfile::SpaceDocumentEpoch => 0,
        },
        &header.author_device_id,
    )?
    else {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    };
    if item.authorship.envelope().lane_sequence > sender.highest_allocated_sequence {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let body_identity = item
        .authorship
        .envelope()
        .content_identity()
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ConfirmLaneContentIdentity(error),
        })?;
    crate::confirm_lane_publication_in_transaction(
        transaction,
        &item.authorship.envelope().scope_id,
        &item.authorship.envelope().stream_id,
        item.authorship.envelope().protection_profile(),
        match item.authorship.envelope().protection_profile() {
            SyncProtectionProfile::OpenMlsPrivateMessage => item.authorship.envelope().epoch,
            SyncProtectionProfile::SpaceDocumentEpoch => 0,
        },
        &header.author_device_id,
        item.authorship.envelope().lane_sequence,
        relay_sequence,
        &body_identity,
    )?;
    Ok(())
}

pub(crate) fn mark_sync_outbox_waiting_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    next_retry_unix_ms: Option<u64>,
    wait_kind: Option<&str>,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    if next_retry_unix_ms == Some(0) || next_retry_unix_ms.is_none() == wait_kind.is_none() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = transaction.execute(
        r#"
        UPDATE sync_outbox
        SET status = CASE status WHEN 'sent' THEN 'sent' ELSE 'waiting' END,
            attempt_count = attempt_count + 1,
            next_retry_unix_ms = ?1,
            wait_kind = ?5,
            claim_owner_id = NULL,
            updated_at_unix_ms = ?2
        WHERE id = ?3
          AND status IN ('in-flight', 'sent')
          AND claim_owner_id = ?4
        "#,
        params![
            next_retry_unix_ms
                .map(|value| to_i64(
                    value,
                    crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxWaitingInConnectionWriteNextRetryUnixMs
                ))
                .transpose()?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxWaitingInConnectionWriteNowUnixMs
            )?,
            to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlMarkSyncOutboxWaitingInConnectionWriteOutboxId
            )?,
            claim_owner_id,
            wait_kind,
        ],
    )?;
    if changed == 1 {
        transaction.commit()?;
        return Ok(());
    }
    let current_status = current_sync_outbox_status_in_transaction(&transaction, outbox_id)?;
    transaction.commit()?;
    match current_status {
        None | Some(SyncOutboxStatus::Acknowledged) => Ok(()),
        Some(_) => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

pub(crate) fn wake_sent_sync_outbox_rows_awaiting_lane_read_through_in_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    crate::validate_locator(scope_id, stream_id)?;
    connection.execute(
        "UPDATE sync_outbox
         SET next_retry_unix_ms = ?3
         WHERE scope_id = ?1
           AND stream_id = ?2
           AND status = 'sent'
           AND epoch < (
             SELECT authority.accepted_epoch FROM space_authority authority
             WHERE authority.sync_scope_id = sync_outbox.scope_id
           )
           AND claim_owner_id IS NULL
           AND next_retry_unix_ms > ?3",
        params![
            scope_id.as_str(),
            stream_id,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlWakeSentSyncOutboxRowsAwaitingLaneReadThroughInConnectionWriteNowUnixMs
            )?
        ],
    )?;
    Ok(())
}

fn current_sync_outbox_status_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
) -> Result<Option<SyncOutboxStatus>, StoreError> {
    transaction
        .query_row(
            "SELECT status FROM sync_outbox WHERE id = ?1",
            params![to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlCurrentSyncOutboxStatusInTransactionWriteOutboxId
            )?],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .map(|status| SyncOutboxStatus::from_str(&status))
        .transpose()
}

pub(crate) fn space_membership_change_holds_sends_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<bool, StoreError> {
    validate_scope_id(scope_id)?;
    Ok(connection.query_row(
        &format!("SELECT {}", space_membership_change_holds_sends_sql("?1")),
        params![scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn list_sync_outbox_space_waits_from_connection(
    connection: &Connection,
) -> Result<Vec<SyncOutboxSpaceWait>, StoreError> {
    let removal_pending = crate::local_grant_removal_pending_sql("outbox.scope_id");
    let device_retired = crate::sqlite_stores::device_retirement_store::DEVICE_RETIRED_SQL;
    let membership_hold = outbox_row_held_behind_membership_change("outbox");
    let mut statement = connection.prepare(&format!(
        "SELECT space_id, cause, MIN(updated_at_unix_ms), MAX(epoch)
         FROM (
           SELECT authority.space_id AS space_id,
                  CASE
                    WHEN {removal_pending} THEN '{own_membership_catch_up}'
                    WHEN {membership_hold} THEN '{frozen}'
                    WHEN outbox.epoch > authority.accepted_epoch THEN '{awaiting_install}'
                    WHEN outbox.epoch < authority.accepted_epoch THEN '{sealed_old}'
                    WHEN outbox.next_retry_unix_ms IS NOT NULL THEN '{retrying}'
                  END AS cause,
                  outbox.updated_at_unix_ms AS updated_at_unix_ms,
                  outbox.epoch AS epoch
           FROM sync_outbox AS outbox
           JOIN space_authority AS authority
             ON authority.sync_scope_id = outbox.scope_id
           WHERE outbox.status IN ('waiting', 'sent')
             AND NOT {device_retired}
         )
         WHERE cause IS NOT NULL
         GROUP BY space_id, cause
         ORDER BY space_id, cause",
        own_membership_catch_up = SyncOutboxWaitCause::OwnMembershipCatchUp.as_str(),
        frozen = SyncOutboxWaitCause::SpaceFrozenForMembership.as_str(),
        awaiting_install = SyncOutboxWaitCause::AwaitingEpochInstall.as_str(),
        sealed_old = SyncOutboxWaitCause::SealedForOldEpoch.as_str(),
        retrying = SyncOutboxWaitCause::Retrying.as_str(),
    ))?;
    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(space_id, cause, since_unix_ms, epoch)| {
            Ok(SyncOutboxSpaceWait {
                space_id: facets_sync::SpaceId::from(space_id.as_str()),
                cause: SyncOutboxWaitCause::from_str(&cause)?,
                since_unix_ms: from_i64(
                    since_unix_ms,
                    crate::StoreNumericField::SyncSyncOutboxSqlListSyncOutboxSpaceWaitsFromConnectionReadSinceUnixMs,
                )?,
                epoch: from_i64(
                    epoch,
                    crate::StoreNumericField::SyncSyncOutboxSqlListSyncOutboxSpaceWaitsFromConnectionReadEpoch,
                )?,
            })
        })
        .collect()
}

pub(crate) fn refuse_claimed_sync_outbox_for_lost_publish_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    sent_row_never_landed: bool,
    next_retry_unix_ms: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    if next_retry_unix_ms == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let claimed = transaction
        .query_row(
            "SELECT status, local_update_sequence IS NOT NULL
             FROM sync_outbox
             WHERE id = ?1 AND status IN ('in-flight', 'sent') AND claim_owner_id = ?2",
            params![
                to_i64(
                    outbox_id,
                    crate::StoreNumericField::SyncSyncOutboxSqlRefuseClaimedSyncOutboxForLostPublishInConnectionWriteOutboxId
                )?,
                claim_owner_id
            ],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()?;
    let Some((status, local_update)) = claimed else {
        let current_status = current_sync_outbox_status_in_transaction(&transaction, outbox_id)?;
        transaction.commit()?;
        return match current_status {
            None | Some(SyncOutboxStatus::Acknowledged) => Ok(()),
            Some(_) => Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            }),
        };
    };
    let sent = SyncOutboxStatus::from_str(&status)? == SyncOutboxStatus::Sent;
    if (!sent || sent_row_never_landed)
        && local_update
        && discard_refused_logical_update_in_transaction(&transaction, outbox_id, sent)?
    {
        transaction.commit()?;
        return Ok(());
    }
    let changed = transaction.execute(
        "UPDATE sync_outbox
         SET status = CASE status WHEN 'sent' THEN 'sent' ELSE 'waiting' END,
             attempt_count = attempt_count + 1,
             next_retry_unix_ms = ?1,
             claim_owner_id = NULL,
             updated_at_unix_ms = ?2
         WHERE id = ?3 AND claim_owner_id = ?4",
        params![
            to_i64(
                next_retry_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlRefuseClaimedSyncOutboxForLostPublishInConnectionWriteNextRetryUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::SyncSyncOutboxSqlRefuseClaimedSyncOutboxForLostPublishInConnectionWriteNowUnixMs
            )?,
            to_i64(
                outbox_id,
                crate::StoreNumericField::SyncSyncOutboxSqlRefuseClaimedSyncOutboxForLostPublishInConnectionWriteOutboxIdStep2
            )?,
            claim_owner_id
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    transaction.commit()?;
    Ok(())
}

fn discard_refused_logical_update_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
    refused_row_was_sent: bool,
) -> Result<bool, StoreError> {
    let refused = transaction.query_row(
        "SELECT outbox.scope_id,
                COALESCE(outbox.logical_document_id, outbox.native_logical_stream_id),
                outbox.local_update_sequence,
                authority.space_id
         FROM sync_outbox AS outbox
         LEFT JOIN space_authority AS authority
           ON authority.sync_scope_id = outbox.scope_id OR authority.space_id = outbox.scope_id
         WHERE outbox.id = ?1
         LIMIT 1",
        params![to_i64(
            outbox_id,
            crate::StoreNumericField::SyncSyncOutboxSqlDiscardRefusedLogicalUpdateInTransactionWriteOutboxId
        )?],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, Option<String>>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        },
    )?;
    let (scope_id, Some(logical_stream_id), Some(local_update_sequence), Some(space_id)) = refused
    else {
        return Ok(false);
    };
    let scope_id = facets_sync::ScopeId::from(scope_id.as_str());
    let local_update_sequence = from_i64(
        local_update_sequence,
        crate::StoreNumericField::SyncSyncOutboxSqlDiscardRefusedLogicalUpdateInTransactionReadLocalUpdateSequence,
    )?;
    let dependent_bindings = transaction
        .prepare(
            "SELECT announcement.native_logical_stream_id,
                    announcement.local_update_sequence,
                    json_extract(CAST(announced.update_bytes AS TEXT), '$.binding.streamId')
             FROM sync_outbox AS refused
             JOIN opaque_updates AS refused_update
               ON refused_update.scope_id = refused.scope_id
              AND refused_update.stream_id = refused.native_logical_stream_id
              AND refused_update.sequence = refused.local_update_sequence
             JOIN sync_outbox AS announcement
               ON announcement.scope_id = refused.scope_id
             JOIN opaque_updates AS announced
               ON announced.scope_id = announcement.scope_id
              AND announced.stream_id = announcement.native_logical_stream_id
              AND announced.sequence = announcement.local_update_sequence
             WHERE refused.id = ?1
               AND refused_update.origin_id = 'host-project-structure'
               AND announced.origin_id = 'host-project-structure'
               AND CASE
                 WHEN json_valid(CAST(refused_update.update_bytes AS TEXT))
                  AND json_valid(CAST(announced.update_bytes AS TEXT))
                 THEN json_extract(CAST(refused_update.update_bytes AS TEXT), '$.schema')
                      = 'facets.space-project-structure.v1'
                  AND json_extract(CAST(refused_update.update_bytes AS TEXT), '$.kind')
                      = 'upsert-project'
                  AND json_extract(CAST(announced.update_bytes AS TEXT), '$.schema')
                      = 'facets.space-project-structure.v1'
                  AND json_extract(CAST(announced.update_bytes AS TEXT), '$.kind')
                      = 'announce-surface-binding'
                  AND json_extract(CAST(announced.update_bytes AS TEXT), '$.binding.sourceProjectId')
                      = json_extract(
                          CAST(refused_update.update_bytes AS TEXT),
                          '$.project.projectId'
                        )
                 ELSE 0
               END",
        )?
        .query_map(params![to_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlDiscardRefusedLogicalUpdateInTransactionWriteOutboxIdStep2)?], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(|(stream_id, sequence, document_stream_id)| {
            Ok((stream_id, from_i64(sequence, crate::StoreNumericField::SyncSyncOutboxSqlDiscardRefusedLogicalUpdateInTransactionReadSequence)?, document_stream_id))
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    let is_refused_group = |group: &UnpublishedLogicalUpdateGroup| {
        group.logical_stream_id == logical_stream_id
            && group.local_update_sequence == local_update_sequence
    };
    let mut groups = unpublished_logical_update_groups_in_transaction(
        transaction,
        &scope_id,
        !refused_row_was_sent,
    )?
    .into_iter()
    .filter(is_refused_group)
    .collect::<Vec<_>>();
    groups.extend(
        unpublished_logical_update_groups_in_transaction(transaction, &scope_id, true)?
            .into_iter()
            .filter(|group| {
                !is_refused_group(group)
                    && dependent_bindings
                        .iter()
                        .any(|(stream_id, sequence, document_stream_id)| {
                            (group.logical_stream_id == *stream_id
                                && group.local_update_sequence == *sequence)
                                || (group.is_document
                                    && document_stream_id.as_deref()
                                        == Some(group.logical_stream_id.as_str()))
                        })
            }),
    );
    crate::discard_unpublishable_space_work_in_transaction(
        transaction,
        &facets_sync::SpaceId::from(space_id.as_str()),
        &scope_id,
        &groups,
    )?;
    Ok(!sync_outbox_item_present_in_transaction(
        transaction,
        outbox_id,
    )?)
}

fn sync_outbox_item_present_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_outbox WHERE id = ?1)",
        params![to_i64(
            outbox_id,
            crate::StoreNumericField::SyncSyncOutboxSqlSyncOutboxItemPresentInTransactionWriteOutboxId
        )?],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn commit_claimed_sync_outbox_native_message_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    now_unix_ms: u64,
    expected_epoch: facets_crypto::OpenMlsPersistedEpoch,
    updated_epoch: facets_crypto::OpenMlsPersistedEpoch,
    envelope: SyncEnvelope,
) -> Result<SyncOutboxNativeAuthoringOutcome, StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    envelope
        .validate_shape()
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ClaimedNativeShape(error),
        })?;
    if expected_epoch.scope_id != updated_epoch.scope_id
        || expected_epoch.stream_id != updated_epoch.stream_id
        || expected_epoch.epoch != updated_epoch.epoch
        || !expected_epoch
            .exporter_secret
            .constant_time_eq(&updated_epoch.exporter_secret)
        || *expected_epoch.serialized_group_state == *updated_epoch.serialized_group_state
        || envelope.scope_id != updated_epoch.scope_id
        || envelope.stream_id != updated_epoch.stream_id
        || envelope.epoch != updated_epoch.epoch
    {
        return Err(StoreError::InvalidKeyingState);
    }
    if envelope.protection_profile() != facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let header = facets_authority_judge::parse_relay_signed_header(&envelope).map_err(|error| {
        StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ClaimedNativeHeader(error),
        }
    })?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let claimed = transaction
        .query_row(
            r#"
            SELECT author_device_id
            FROM sync_outbox
            WHERE id = ?1
              AND scope_id = ?2
              AND stream_id = ?3
              AND envelope_kind = ?4
              AND pending_payload IS NOT NULL
              AND status = 'in-flight'
              AND claim_owner_id = ?5
            "#,
            params![
                to_i64(
                    outbox_id,
                    crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxNativeMessageInConnectionWriteOutboxId
                )?,
                envelope.scope_id.as_str(),
                &envelope.stream_id,
                envelope.kind.as_str(),
                claim_owner_id,
            ],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?;
    let Some(reserved_author_device_id) = claimed else {
        transaction.rollback()?;
        return Ok(SyncOutboxNativeAuthoringOutcome::ClaimLost);
    };
    if reserved_author_device_id.is_some() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    match crate::reserve_lane_ordinal_in_transaction(
        &transaction,
        &envelope.scope_id,
        &envelope.stream_id,
        envelope.protection_profile(),
        envelope.epoch,
        &header.author_device_id,
        envelope.lane_sequence,
        now_unix_ms,
    ) {
        Ok(()) => {}
        Err(StoreError::SyncLaneWindowExhausted) => {
            transaction.rollback()?;
            return Ok(SyncOutboxNativeAuthoringOutcome::RunAheadWindowExhausted);
        }
        Err(error) => return Err(error),
    }

    let state_changed =
        super::sync_keying_sql::compare_and_swap_sync_mls_group_state_in_transaction(
            &transaction,
            &expected_epoch,
            &updated_epoch,
        )?;
    if state_changed != 1 {
        transaction.rollback()?;
        return Ok(SyncOutboxNativeAuthoringOutcome::GroupStateAdvanced);
    }

    let mls_message_bytes = envelope
        .protected_body
        .openmls_private_message_bytes()
        .ok_or(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        })?;
    let envelope_changed = transaction.execute(
        r#"
        UPDATE sync_outbox
        SET lane_sequence = ?1,
            epoch = ?2,
            protected_body = ?3,
            document_nonce = NULL,
            relay_signed_header_json = ?4,
            author_device_id = ?5,
            pending_payload = NULL,
            updated_at_unix_ms = ?6
        WHERE id = ?7
          AND status = 'in-flight'
          AND claim_owner_id = ?8
          AND pending_payload IS NOT NULL
        "#,
        params![
            to_i64(envelope.lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxNativeMessageInConnectionWriteLaneSequence)?,
            to_i64(envelope.epoch, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxNativeMessageInConnectionWriteEpoch)?,
            mls_message_bytes,
            &envelope.relay_signed_header_json,
            &header.author_device_id,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxNativeMessageInConnectionWriteNowUnixMs)?,
            to_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxNativeMessageInConnectionWriteOutboxIdStep2)?,
            claim_owner_id,
        ],
    )?;
    if envelope_changed != 1 {
        transaction.rollback()?;
        return Ok(SyncOutboxNativeAuthoringOutcome::ClaimLost);
    }
    let accepted_epoch = transaction
        .query_row(
            "SELECT accepted_epoch FROM sync_stream_authority WHERE scope_id = ?1 AND stream_id = ?2",
            params![envelope.scope_id.as_str(), &envelope.stream_id],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })
        .and_then(|value| from_i64(value, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxNativeMessageInConnectionReadValue))?;
    if accepted_epoch != envelope.epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    transaction.commit()?;
    Ok(SyncOutboxNativeAuthoringOutcome::Committed)
}

pub(crate) fn commit_claimed_sync_outbox_document_message_in_connection(
    connection: &mut Connection,
    outbox_id: u64,
    claim_owner_id: &str,
    now_unix_ms: u64,
    envelope: SyncEnvelope,
) -> Result<SyncOutboxDocumentAuthoringOutcome, StoreError> {
    validate_sync_outbox_claim_owner_id(claim_owner_id)?;
    envelope
        .validate_shape()
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ClaimedDocumentShape(error),
        })?;
    let facets_sync::ProtectedSyncBody::SpaceDocumentEpoch { nonce, ciphertext } =
        &envelope.protected_body
    else {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    };
    let header = facets_authority_judge::parse_relay_signed_header(&envelope).map_err(|error| {
        StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ClaimedDocumentHeader(error),
        }
    })?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let claimed = transaction
        .query_row(
            r#"
            SELECT lane_sequence, author_device_id
            FROM sync_outbox
            WHERE id = ?1
              AND scope_id = ?2
              AND stream_id = ?3
              AND envelope_kind = ?4
              AND protection_profile = ?5
              AND pending_payload IS NOT NULL
              AND status = 'in-flight'
              AND claim_owner_id = ?6
            "#,
            params![
                to_i64(
                    outbox_id,
                    crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxDocumentMessageInConnectionWriteOutboxId
                )?,
                envelope.scope_id.as_str(),
                &envelope.stream_id,
                envelope.kind.as_str(),
                SyncProtectionProfile::SpaceDocumentEpoch.as_str(),
                claim_owner_id,
            ],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?)),
        )
        .optional()?;
    let Some((reserved_lane_sequence, reserved_author_device_id)) = claimed else {
        transaction.rollback()?;
        return Ok(SyncOutboxDocumentAuthoringOutcome::ClaimLost);
    };
    if let Some(reserved_author_device_id) = reserved_author_device_id {
        if reserved_author_device_id != header.author_device_id {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        let reserved_lane_sequence = from_i64(
            reserved_lane_sequence,
            crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxDocumentMessageInConnectionReadReservedLaneSequence,
        )?;
        let sender = crate::load_sync_lane_sender_state_from_connection(
            &transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            SyncProtectionProfile::SpaceDocumentEpoch,
            0,
            &header.author_device_id,
        )?;
        let existing_reservation = sender.as_ref().is_some_and(|sender| {
            reserved_lane_sequence > sender.confirmed_sequence
                && reserved_lane_sequence <= sender.highest_allocated_sequence
        });
        if existing_reservation {
            if reserved_lane_sequence != envelope.lane_sequence {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            crate::validate_reserved_lane_ordinal_for_reauthor_in_transaction(
                &transaction,
                &envelope.scope_id,
                &envelope.stream_id,
                SyncProtectionProfile::SpaceDocumentEpoch,
                0,
                &header.author_device_id,
                envelope.lane_sequence,
            )?;
        } else {
            crate::reserve_document_lane_sequence_in_transaction(
                &transaction,
                &envelope.scope_id,
                &envelope.stream_id,
                &header.author_device_id,
                envelope.lane_sequence,
            )?;
        }
    } else {
        crate::reserve_document_lane_sequence_in_transaction(
            &transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            &header.author_device_id,
            envelope.lane_sequence,
        )?;
    }

    let envelope_changed = transaction.execute(
        r#"
        UPDATE sync_outbox
        SET lane_sequence = ?1,
            epoch = ?2,
            protected_body = ?3,
            document_nonce = ?4,
            relay_signed_header_json = ?5,
            author_device_id = ?6,
            pending_payload = NULL,
            updated_at_unix_ms = ?7
        WHERE id = ?8
          AND status = 'in-flight'
          AND claim_owner_id = ?9
          AND pending_payload IS NOT NULL
          AND protection_profile = ?10
        "#,
        params![
            to_i64(envelope.lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxDocumentMessageInConnectionWriteLaneSequence)?,
            to_i64(envelope.epoch, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxDocumentMessageInConnectionWriteEpoch)?,
            ciphertext,
            nonce.as_slice(),
            &envelope.relay_signed_header_json,
            &header.author_device_id,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxDocumentMessageInConnectionWriteNowUnixMs)?,
            to_i64(outbox_id, crate::StoreNumericField::SyncSyncOutboxSqlCommitClaimedSyncOutboxDocumentMessageInConnectionWriteOutboxIdStep2)?,
            claim_owner_id,
            SyncProtectionProfile::SpaceDocumentEpoch.as_str(),
        ],
    )?;
    if envelope_changed != 1 {
        transaction.rollback()?;
        return Ok(SyncOutboxDocumentAuthoringOutcome::ClaimLost);
    }
    transaction.commit()?;
    Ok(SyncOutboxDocumentAuthoringOutcome::Committed)
}

pub(crate) fn prune_settled_sync_outbox_rows_from_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
    batch_size: u64,
) -> Result<SyncOutboxPruneReport, StoreError> {
    if batch_size == 0 {
        return Ok(SyncOutboxPruneReport::default());
    }
    let acknowledged_cutoff = now_unix_ms.saturating_sub(SYNC_OUTBOX_ACKNOWLEDGED_RETENTION_MS);
    let refused_control_cutoff =
        now_unix_ms.saturating_sub(SYNC_OUTBOX_REFUSED_CONTROL_RETENTION_MS);
    let batch_size = to_i64(
        batch_size,
        crate::StoreNumericField::SyncSyncOutboxSqlPruneSettledSyncOutboxRowsFromConnectionWriteBatchSize,
    )?;
    let transaction = connection.transaction()?;

    let acknowledged_pruned = transaction.execute(
        r#"
        DELETE FROM sync_outbox
        WHERE id IN (
            SELECT id
            FROM sync_outbox
            WHERE status = ?1
              AND published_at_unix_ms IS NOT NULL
              AND published_at_unix_ms <= ?2
              AND (
                (
                  protection_profile = 'space-document-epoch'
                  AND EXISTS (
                    SELECT 1
                    FROM sync_relay_history AS history
                    WHERE history.scope_id = sync_outbox.scope_id
                      AND history.stream_id = sync_outbox.stream_id
                      AND history.accepted_cursor_sequence >= sync_outbox.published_relay_sequence
                  )
                )
                OR (
                  protection_profile != 'space-document-epoch'
                  AND EXISTS (
                  SELECT 1
                  FROM sync_stream_authority AS authority
                  WHERE authority.scope_id = sync_outbox.scope_id
                    AND authority.stream_id = sync_outbox.stream_id
                    AND authority.accepted_cursor_sequence >= sync_outbox.published_relay_sequence
                  )
                )
              )
            ORDER BY id ASC
            LIMIT ?3
        )
        "#,
        params![
            SyncOutboxStatus::Acknowledged.as_str(),
            to_i64(acknowledged_cutoff, crate::StoreNumericField::SyncSyncOutboxSqlPruneSettledSyncOutboxRowsFromConnectionWriteAcknowledgedCutoff)?,
            batch_size,
        ],
    )?;
    let refused_controls_pruned = transaction.execute(
        &format!(
            "DELETE FROM sync_outbox
             WHERE id IN (
                 SELECT control.id
                 FROM sync_outbox AS control
                 WHERE control.status = 'waiting'
                   AND control.envelope_kind = 'control'
                   AND control.updated_at_unix_ms <= ?1
                   AND {refused}
                 ORDER BY control.id ASC
                 LIMIT ?2
             )",
            refused = outbox_row_publish_refused("control"),
        ),
        params![to_i64(refused_control_cutoff, crate::StoreNumericField::SyncSyncOutboxSqlPruneSettledSyncOutboxRowsFromConnectionWriteRefusedControlCutoff)?, batch_size],
    )?;
    transaction.commit()?;

    Ok(SyncOutboxPruneReport {
        acknowledged_pruned: u64::try_from(acknowledged_pruned)
            .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncOutboxSqlPruneSettledSyncOutboxRowsFromConnectionCheckAcknowledgedPruned, prior_cause: None })?,
        refused_controls_pruned: u64::try_from(refused_controls_pruned)
            .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncOutboxSqlPruneSettledSyncOutboxRowsFromConnectionCheckRefusedControlsPruned, prior_cause: None })?,
    })
}

pub(crate) fn insert_sync_outbox_item_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    item: NewSyncOutboxItem,
    local_update_sequence: Option<u64>,
) -> Result<StoredSyncOutboxItem, StoreError> {
    insert_sync_outbox_item_with_lane_reservation(
        transaction,
        item,
        local_update_sequence,
        None,
        true,
    )
}

pub(crate) fn insert_lane_reserved_sync_outbox_item_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    item: NewSyncOutboxItem,
) -> Result<StoredSyncOutboxItem, StoreError> {
    let header = facets_authority_judge::parse_relay_signed_header(item.authorship.envelope())
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::ReservedOutboxHeader(error),
        })?;
    crate::validate_reserved_lane_ordinal_for_reauthor_in_transaction(
        transaction,
        &item.authorship.envelope().scope_id,
        &item.authorship.envelope().stream_id,
        item.authorship.envelope().protection_profile(),
        match item.authorship.envelope().protection_profile() {
            SyncProtectionProfile::OpenMlsPrivateMessage => item.authorship.envelope().epoch,
            SyncProtectionProfile::SpaceDocumentEpoch => 0,
        },
        &header.author_device_id,
        item.authorship.envelope().lane_sequence,
    )?;
    insert_sync_outbox_item_with_lane_reservation(transaction, item, None, None, false)
}

pub(crate) fn insert_sync_outbox_item_for_update_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    item: NewSyncOutboxItem,
    local_update_sequence: u64,
    logical_stream_id: &str,
) -> Result<StoredSyncOutboxItem, StoreError> {
    if item.authorship.envelope().kind != EnvelopeKind::Control {
        crate::reject_local_update_without_publish_authority_in_connection(
            transaction,
            &item.authorship.envelope().scope_id,
        )?;
    }
    insert_sync_outbox_item_with_lane_reservation(
        transaction,
        item,
        Some(local_update_sequence),
        Some(logical_stream_id),
        true,
    )
}

fn insert_sync_outbox_item_with_lane_reservation(
    transaction: &rusqlite::Transaction<'_>,
    item: NewSyncOutboxItem,
    local_update_sequence: Option<u64>,
    logical_stream_id: Option<&str>,
    reserve_authored_lane: bool,
) -> Result<StoredSyncOutboxItem, StoreError> {
    let mut authorship = item.authorship;
    let closure_control = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM space_membership_reconciliation_candidates candidate
         JOIN space_membership_reconciliation_outbox job ON job.job_id = candidate.job_id
         WHERE job.operation = 'close-space' AND job.status IN ('pending', 'publishing')
           AND candidate.control_envelope_json = ?1 AND candidate.keying_scope_id = ?2)",
        params![
            serde_json::to_vec(authorship.envelope()).map_err(|error| {
                StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::OutboxEnvelopeEncode(error.classify()),
                }
            })?,
            authorship.envelope().scope_id.as_str()
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if !closure_control {
        crate::reject_scope_mutation_for_space_closure(
            transaction,
            &authorship.envelope().scope_id,
        )?;
    }
    let logical_stream_id = logical_stream_id
        .unwrap_or(&authorship.envelope().stream_id)
        .to_string();
    let native_outer_route = transaction.query_row(
        "SELECT EXISTS (
               SELECT 1
               FROM space_authority
               WHERE sync_scope_id = ?1
                 AND sync_stream_id = ?2
             )",
        params![
            authorship.envelope().scope_id.as_str(),
            &authorship.envelope().stream_id
        ],
        |row| row.get::<_, bool>(0),
    )?;
    let is_native = authorship.envelope().protection_profile()
        == facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage
        && native_outer_route;
    let native_logical_stream_id = is_native.then(|| logical_stream_id.clone());
    let native_logical_kind = is_native.then(|| authorship.envelope().kind);
    if let (true, SyncOutboxAuthorship::PendingAuthorship(pending)) = (is_native, &mut authorship) {
        pending.carry_snapshot_as_update();
    }
    let envelope = authorship.envelope();
    crate::reject_removal_pending_space_grant_for_scope_stream(
        transaction,
        &envelope.scope_id,
        native_logical_stream_id
            .as_deref()
            .unwrap_or(&envelope.stream_id),
    )?;
    let author_device_id = match &authorship {
        SyncOutboxAuthorship::Authored { envelope } => Some(
            facets_authority_judge::parse_relay_signed_header(envelope)
                .map_err(|error| StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::InsertOutboxHeader(error),
                })?
                .author_device_id,
        ),
        SyncOutboxAuthorship::PendingAuthorship(_) => None,
    };
    let columns = sync_outbox_authorship_columns(&authorship);
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncSyncOutboxSqlInsertSyncOutboxItemWithLaneReservationCheckClock, prior_cause: None })?;
    let local_update_sequence =
        local_update_sequence.or_else(|| authorship.is_pending().then_some(envelope.lane_sequence));
    if let (true, Some(EnvelopeKind::Update), Some(sequence), Some(pending_payload)) = (
        reserve_authored_lane && crate::stream_holds_reconstructable_history(&logical_stream_id),
        native_logical_kind,
        local_update_sequence,
        authorship.pending_payload(),
    ) {
        if let Some(absorbed) = absorb_into_pending_operational_outbox_head_in_transaction(
            transaction,
            envelope,
            &logical_stream_id,
            sequence,
            pending_payload,
        )? {
            return Ok(absorbed);
        }
    }
    if let (true, Some(author_device_id)) = (reserve_authored_lane, author_device_id.as_deref()) {
        crate::reserve_lane_ordinal_in_transaction(
            transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            envelope.protection_profile(),
            match envelope.protection_profile() {
                SyncProtectionProfile::OpenMlsPrivateMessage => envelope.epoch,
                SyncProtectionProfile::SpaceDocumentEpoch => 0,
            },
            author_device_id,
            envelope.lane_sequence,
            now_unix_ms,
        )?;
    }
    let insert = transaction.execute(
        r#"
        INSERT INTO sync_outbox
          (scope_id, stream_id, epoch, lane_sequence, envelope_kind, protection_profile,
           protected_body, document_nonce, relay_signed_header_json, author_device_id,
           native_logical_stream_id, native_logical_kind, logical_document_id,
           local_update_sequence,
           pending_payload, status, attempt_count,
           created_at_unix_ms, updated_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, ?9, ?10, ?11, NULL, ?12,
           ?13, ?14, 0, ?15, ?15)
        "#,
        params![
            envelope.scope_id.as_str(),
            &envelope.stream_id,
            to_i64(envelope.epoch, crate::StoreNumericField::SyncSyncOutboxSqlInsertSyncOutboxItemWithLaneReservationWriteEpoch)?,
            to_i64(envelope.lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlInsertSyncOutboxItemWithLaneReservationWriteLaneSequence)?,
            envelope.kind.as_str(),
            envelope.protection_profile().as_str(),
            columns.protected_body,
            columns.relay_signed_header_json,
            &author_device_id,
            &native_logical_stream_id,
            native_logical_kind.map(EnvelopeKind::as_str),
            local_update_sequence.map(|value| to_i64(value, crate::StoreNumericField::SyncSyncOutboxSqlInsertSyncOutboxItemWithLaneReservationWriteValue)).transpose()?,
            columns.pending_payload,
            SyncOutboxStatus::Waiting.as_str(),
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlInsertSyncOutboxItemWithLaneReservationWriteNowUnixMs)?,
        ],
    );
    if let Err(write_error) = insert {
        let (reason, inspection) = match sync_outbox_item_exists_in_transaction(
            transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            local_update_sequence.unwrap_or(envelope.lane_sequence),
        ) {
            Ok(true) => (crate::SyncGateReason::DuplicateLocator, None),
            Ok(false) => (crate::SyncGateReason::StorageWriteFailed, None),
            Err(error) => (
                crate::SyncGateReason::StorageInspectionFailed,
                Some(Box::new(error)),
            ),
        };
        return Err(StoreError::SyncGateFailed {
            reason,
            cause: crate::StoreSyncGateCause::OutboxInsert {
                write: Box::new(StoreError::from(write_error)),
                inspection,
            },
        });
    }
    let outbox_id = from_i64(
        transaction.last_insert_rowid(),
        crate::StoreNumericField::SyncSyncOutboxSqlInsertSyncOutboxItemWithLaneReservationReadValue,
    )?;

    Ok(StoredSyncOutboxItem {
        outbox_id,
        authorship,
        author_device_id,
        native_logical_stream_id,
        native_logical_kind,
        local_update_sequence,
        document: None,
        status: SyncOutboxStatus::Waiting,
        claim_owner_id: None,
        attempt_count: 0,
        next_retry_unix_ms: None,
        created_at_unix_ms: now_unix_ms,
        updated_at_unix_ms: now_unix_ms,
        published_at_unix_ms: None,
        published_relay_sequence: None,
    })
}

fn absorb_into_pending_operational_outbox_head_in_transaction(
    transaction: &Transaction<'_>,
    envelope: &SyncEnvelope,
    logical_stream_id: &str,
    local_update_sequence: u64,
    pending_payload: &[u8],
) -> Result<Option<StoredSyncOutboxItem>, StoreError> {
    let Some(previous_sequence) = local_update_sequence.checked_sub(1) else {
        return Ok(None);
    };
    let head = transaction
        .query_row(
            "SELECT id, pending_payload FROM sync_outbox
             WHERE id = (SELECT MAX(id) FROM sync_outbox
                         WHERE scope_id = ?1 AND native_logical_stream_id = ?2)
               AND stream_id = ?3 AND epoch = ?4
               AND protection_profile = 'openmls-private-message'
               AND native_logical_kind = 'update'
               AND status = 'waiting' AND next_retry_unix_ms IS NULL AND claim_owner_id IS NULL
               AND author_device_id IS NULL AND protected_body IS NULL
               AND pending_payload IS NOT NULL
               AND COALESCE(local_update_sequence_through, local_update_sequence) = ?5",
            params![
                envelope.scope_id.as_str(),
                logical_stream_id,
                &envelope.stream_id,
                to_i64(envelope.epoch, crate::StoreNumericField::SyncSyncOutboxSqlAbsorbIntoPendingOperationalOutboxHeadInTransactionWriteEpoch)?,
                to_i64(previous_sequence, crate::StoreNumericField::SyncSyncOutboxSqlAbsorbIntoPendingOperationalOutboxHeadInTransactionWritePreviousSequence)?,
            ],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?)),
        )
        .optional()?;
    let Some((outbox_id, head_payload)) = head else {
        return Ok(None);
    };
    let Ok(merged) = yrs::merge_updates_v1([head_payload.as_slice(), pending_payload]) else {
        return Ok(None);
    };
    if crate::validate_local_native_sync_payload(&merged).is_err()
        || crate::validate_ydoc_update(&merged).is_err()
    {
        return Ok(None);
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlAbsorbIntoPendingOperationalOutboxHeadInTransactionCheckClock, prior_cause: None })?;
    let changed = transaction.execute(
        "UPDATE sync_outbox
         SET pending_payload = ?1, local_update_sequence_through = ?2, updated_at_unix_ms = ?3
         WHERE id = ?4 AND status = 'waiting' AND next_retry_unix_ms IS NULL
           AND claim_owner_id IS NULL AND pending_payload IS NOT NULL",
        params![
            merged,
            to_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlAbsorbIntoPendingOperationalOutboxHeadInTransactionWriteGroupLocalUpdateSequence)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlAbsorbIntoPendingOperationalOutboxHeadInTransactionWriteNowUnixMs)?,
            outbox_id
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let absorbed = transaction.query_row(
        "SELECT id, scope_id, stream_id, epoch, lane_sequence, envelope_kind,
                protection_profile, protected_body, document_nonce,
                relay_signed_header_json, author_device_id, native_logical_stream_id,
                native_logical_kind, logical_document_id, local_update_sequence,
                status, attempt_count, next_retry_unix_ms,
                created_at_unix_ms, updated_at_unix_ms, published_at_unix_ms,
                published_relay_sequence, claim_owner_id, pending_payload,
                document_part_group_digest, document_part_index, document_part_count
         FROM sync_outbox WHERE id = ?1",
        params![outbox_id],
        |row| row_to_sync_outbox_item(row).map_err(rusqlite::Error::from),
    )?;
    Ok(Some(absorbed))
}

fn refuse_document_outbox_write_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    item: &NewDocumentSyncOutboxItem,
    author_device_id: &str,
) -> Result<(), StoreError> {
    crate::reject_scope_mutation_for_space_closure(transaction, &item.envelope.scope_id)?;
    let header = crate::validate_new_document_sync_outbox_item(item)?;
    if header.author_device_id != author_device_id {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    crate::reject_removal_pending_space_grant_for_scope_stream(
        transaction,
        &item.envelope.scope_id,
        &item.envelope.stream_id,
    )?;
    crate::reject_local_update_without_publish_authority_in_connection(
        transaction,
        &item.envelope.scope_id,
    )?;
    if !matches!(
        item.envelope.protected_body,
        facets_sync::ProtectedSyncBody::SpaceDocumentEpoch { .. }
    ) {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

struct WaitingDocumentOutboxHead {
    id: i64,
    stream_id: String,
    epoch: i64,
    lane_sequence: i64,
    local_update_sequence: i64,
    local_update_sequence_through: i64,
}

fn waiting_document_outbox_head_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    logical_document_id: &str,
    author_device_id: &str,
) -> Result<Option<WaitingDocumentOutboxHead>, StoreError> {
    let head = transaction
        .query_row(
            "SELECT head.id, head.stream_id, head.epoch, head.lane_sequence,
                    head.local_update_sequence,
                    COALESCE(head.local_update_sequence_through, head.local_update_sequence)
             FROM sync_outbox AS head
             WHERE head.id = (SELECT MAX(id) FROM sync_outbox
                              WHERE scope_id = ?1 AND logical_document_id = ?2)
               AND head.author_device_id = ?3
               AND head.protection_profile = 'space-document-epoch'
               AND head.envelope_kind = 'update'
               AND head.status = 'waiting' AND head.claim_owner_id IS NULL
               AND head.attempt_count = 0 AND head.next_retry_unix_ms IS NULL
               AND head.published_at_unix_ms IS NULL
               AND head.protected_body IS NOT NULL AND head.pending_payload IS NULL
               AND head.document_part_count IS NULL
               AND EXISTS (
                 SELECT 1 FROM space_authority authority
                 WHERE authority.sync_scope_id = head.scope_id
                   AND authority.authority_state = 'active'
                   AND authority.accepted_epoch = head.epoch
               )
               AND COALESCE(head.local_update_sequence_through, head.local_update_sequence)
                   = (SELECT MAX(sequence) FROM opaque_updates
                      WHERE scope_id = ?1 AND stream_id = ?2)",
            params![scope_id.as_str(), logical_document_id, author_device_id],
            |row| {
                Ok(WaitingDocumentOutboxHead {
                    id: row.get(0)?,
                    stream_id: row.get(1)?,
                    epoch: row.get(2)?,
                    lane_sequence: row.get(3)?,
                    local_update_sequence: row.get(4)?,
                    local_update_sequence_through: row.get(5)?,
                })
            },
        )
        .optional()?;
    let Some(head) = head else {
        return Ok(None);
    };
    if crate::membership_candidate_owns_lane_in_transaction(
        transaction,
        scope_id,
        &head.stream_id,
        author_device_id,
    )? {
        return Ok(None);
    }
    Ok(Some(head))
}

pub(crate) fn document_save_placement_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    logical_document_id: &str,
    lane_id: &str,
    author_device_id: &str,
    update_bytes: &[u8],
    merge_within_bytes: Option<usize>,
) -> Result<crate::DocumentSavePlacement, StoreError> {
    let merge = match merge_within_bytes {
        Some(limit) => waiting_document_outbox_head_merge_from_connection(
            connection,
            scope_id,
            logical_document_id,
            author_device_id,
            update_bytes,
        )?
        .filter(|merge| merge.merged_payload.len() <= limit),
        None => None,
    };
    match merge {
        Some(merge) => Ok(crate::DocumentSavePlacement::WaitingHead(merge)),
        None => Ok(crate::DocumentSavePlacement::NewRows {
            first_lane_sequence: crate::next_document_lane_sequence_from_connection(
                connection,
                scope_id,
                lane_id,
                author_device_id,
            )?,
        }),
    }
}

fn waiting_document_outbox_head_merge_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    logical_document_id: &str,
    author_device_id: &str,
    update_bytes: &[u8],
) -> Result<Option<crate::WaitingDocumentOutboxMerge>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(logical_document_id)?;
    let transaction = connection.transaction()?;
    let Some(head) = waiting_document_outbox_head_in_transaction(
        &transaction,
        scope_id,
        logical_document_id,
        author_device_id,
    )?
    else {
        transaction.commit()?;
        return Ok(None);
    };
    let mut updates = transaction
        .prepare(
            "SELECT update_bytes FROM opaque_updates
             WHERE scope_id = ?1 AND stream_id = ?2 AND sequence BETWEEN ?3 AND ?4
             ORDER BY sequence ASC",
        )?
        .query_map(
            params![
                scope_id.as_str(),
                logical_document_id,
                head.local_update_sequence,
                head.local_update_sequence_through
            ],
            |row| row.get::<_, Vec<u8>>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    transaction.commit()?;
    let covered_rows = head
        .local_update_sequence_through
        .checked_sub(head.local_update_sequence)
        .and_then(|span| span.checked_add(1));
    if !matches!(i64::try_from(updates.len()), Ok(rows) if Some(rows) == covered_rows) {
        return Ok(None);
    }
    updates.push(update_bytes.to_vec());
    let Ok(merged_payload) = yrs::merge_updates_v1(&updates) else {
        return Ok(None);
    };
    if crate::validate_ydoc_update(&merged_payload).is_err() {
        return Ok(None);
    }
    Ok(Some(crate::WaitingDocumentOutboxMerge {
        lane_sequence: from_i64(
            head.lane_sequence,
            crate::StoreNumericField::SyncSyncOutboxSqlWaitingDocumentOutboxHeadMergeFromConnectionReadLaneSequence,
        )?,
        merged_payload,
    }))
}

pub(crate) fn merge_document_sync_outbox_item_into_waiting_head_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    item: NewDocumentSyncOutboxItem,
    author_device_id: &str,
    local_update_sequence: u64,
) -> Result<StoredSyncOutboxItem, StoreError> {
    refuse_document_outbox_write_in_transaction(transaction, &item, author_device_id)?;
    let head = waiting_document_outbox_head_in_transaction(
        transaction,
        &item.envelope.scope_id,
        &item.logical_document_id,
        author_device_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    let coordinates_match = matches!(
        (
            i64::try_from(item.envelope.epoch),
            i64::try_from(item.envelope.lane_sequence),
        ),
        (Ok(epoch), Ok(lane_sequence))
            if epoch == head.epoch && lane_sequence == head.lane_sequence
    );
    if head.stream_id != item.envelope.stream_id
        || !coordinates_match
        || item.update_part.is_some()
        || item.body_kind != facets_crypto::ProjectDocumentBodyKind::Update
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let authorship = SyncOutboxAuthorship::Authored {
        envelope: item.envelope,
    };
    let columns = sync_outbox_authorship_columns(&authorship);
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlMergeDocumentSyncOutboxItemIntoWaitingHeadInTransactionCheckClock,
        prior_cause: None,
    })?;
    let changed = transaction.execute(
        "UPDATE sync_outbox
         SET protected_body = ?1, document_nonce = ?2, relay_signed_header_json = ?3,
             local_update_sequence_through = ?4, updated_at_unix_ms = ?5
         WHERE id = ?6 AND status = 'waiting' AND claim_owner_id IS NULL
           AND attempt_count = 0 AND pending_payload IS NULL",
        params![
            columns.protected_body,
            columns.document_nonce,
            columns.relay_signed_header_json,
            to_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlMergeDocumentSyncOutboxItemIntoWaitingHeadInTransactionWriteLocalUpdateSequence)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlMergeDocumentSyncOutboxItemIntoWaitingHeadInTransactionWriteNowUnixMs)?,
            head.id,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(transaction.query_row(
        &format!("SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL} FROM sync_outbox WHERE id = ?1"),
        params![head.id],
        |row| row_to_sync_outbox_item(row).map_err(rusqlite::Error::from),
    )?)
}

pub(crate) fn insert_document_sync_outbox_item_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    item: NewDocumentSyncOutboxItem,
    author_device_id: &str,
    local_update_sequence: u64,
) -> Result<StoredSyncOutboxItem, StoreError> {
    refuse_document_outbox_write_in_transaction(transaction, &item, author_device_id)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionCheckClock, prior_cause: None })?;
    let defer_authorship = crate::membership_candidate_owns_lane_in_transaction(
        transaction,
        &item.envelope.scope_id,
        &item.envelope.stream_id,
        author_device_id,
    )?;
    if !defer_authorship {
        crate::reserve_document_lane_sequence_in_transaction(
            transaction,
            &item.envelope.scope_id,
            &item.envelope.stream_id,
            author_device_id,
            item.envelope.lane_sequence,
        )?;
    }
    let authorship = match (defer_authorship, item.pending_payload_bytes) {
        (false, _) => SyncOutboxAuthorship::Authored {
            envelope: item.envelope,
        },
        (true, Some(pending_payload)) => SyncOutboxAuthorship::pending(
            item.envelope.scope_id,
            item.envelope.stream_id,
            item.envelope.epoch,
            item.envelope.lane_sequence,
            item.envelope.kind,
            SyncProtectionProfile::SpaceDocumentEpoch,
            pending_payload,
        ),
        (true, None) => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })
        }
    };
    let columns = sync_outbox_authorship_columns(&authorship);
    let envelope = authorship.envelope();
    let stored_author_device_id = Some(author_device_id);
    transaction.execute(
        "INSERT INTO sync_outbox
            (scope_id, stream_id, epoch, lane_sequence, envelope_kind,
             protection_profile, protected_body, document_nonce,
             relay_signed_header_json, author_device_id, native_logical_stream_id,
             native_logical_kind, logical_document_id, local_update_sequence,
             pending_payload, status, attempt_count,
             created_at_unix_ms, updated_at_unix_ms, document_part_group_digest, document_part_index, document_part_count)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, NULL, ?11, ?12,
                 ?13, 'waiting', 0, ?14, ?14, ?15, ?16, ?17)",
        params![
            envelope.scope_id.as_str(),
            &envelope.stream_id,
            to_i64(envelope.epoch, crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionWriteEpoch)?,
            to_i64(envelope.lane_sequence, crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionWriteLaneSequence)?,
            envelope.kind.as_str(),
            envelope.protection_profile().as_str(),
            columns.protected_body,
            columns.document_nonce,
            columns.relay_signed_header_json,
            stored_author_device_id,
            &item.logical_document_id,
            to_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionWriteGroupLocalUpdateSequence)?,
            columns.pending_payload,
            to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionWriteNowUnixMs)?,
            item.update_part.as_ref().map(|part| part.group_digest.as_slice()),
            item.update_part.as_ref().map(|part| to_i64(part.part_index, crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionWritePartPartIndex)).transpose()?,
            item.update_part.as_ref().map(|part| to_i64(part.part_count, crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionWritePartCount)).transpose()?,
        ],
    )?;
    let outbox_id = from_i64(
        transaction.last_insert_rowid(),
        crate::StoreNumericField::SyncSyncOutboxSqlInsertDocumentSyncOutboxItemInTransactionReadValue,
    )?;
    Ok(StoredSyncOutboxItem {
        outbox_id,
        authorship,
        author_device_id: stored_author_device_id.map(str::to_string),
        native_logical_stream_id: None,
        native_logical_kind: None,
        local_update_sequence: Some(local_update_sequence),
        document: Some(SyncOutboxDocumentMetadata {
            logical_document_id: item.logical_document_id,
            update_part: item.update_part,
        }),
        status: SyncOutboxStatus::Waiting,
        claim_owner_id: None,
        attempt_count: 0,
        next_retry_unix_ms: None,
        created_at_unix_ms: now_unix_ms,
        updated_at_unix_ms: now_unix_ms,
        published_at_unix_ms: None,
        published_relay_sequence: None,
    })
}

pub(crate) fn load_document_sync_outbox_item_for_local_update_from_connection(
    connection: &rusqlite::Connection,
    scope_id: &facets_sync::ScopeId,
    logical_document_id: &str,
    local_update_sequence: u64,
) -> Result<Vec<StoredSyncOutboxItem>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT id, scope_id, stream_id, epoch, lane_sequence, envelope_kind,
                protection_profile, protected_body, document_nonce,
                relay_signed_header_json, author_device_id, native_logical_stream_id,
                native_logical_kind, logical_document_id, local_update_sequence,
                status, attempt_count, next_retry_unix_ms,
                created_at_unix_ms, updated_at_unix_ms, published_at_unix_ms,
                published_relay_sequence, claim_owner_id, pending_payload,
                document_part_group_digest, document_part_index, document_part_count
         FROM sync_outbox
         WHERE scope_id = ?1
           AND logical_document_id = ?2
           AND local_update_sequence <= ?3
           AND COALESCE(local_update_sequence_through, local_update_sequence) >= ?3
         ORDER BY lane_sequence",
    )?;
    let rows = statement
        .query_map(
            params![
                scope_id.as_str(),
                logical_document_id,
                to_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlLoadDocumentSyncOutboxItemForLocalUpdateFromConnectionWriteGroupLocalUpdateSequence)?
            ],
            |row| row_to_sync_outbox_item(row).map_err(rusqlite::Error::from),
        )?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from);
    rows
}

pub(crate) fn load_native_local_update_publication_from_connection(
    connection: &rusqlite::Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    local_update_sequence: u64,
) -> Result<Option<crate::SyncOutboxLocalUpdatePublication>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    if local_update_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let mut statement = connection.prepare(&format!(
        "SELECT outbox.status = 'acknowledged' OR outbox.published_relay_sequence IS NOT NULL,
                {refused}
         FROM sync_outbox AS outbox
         WHERE outbox.scope_id = ?1
           AND COALESCE(outbox.native_logical_stream_id, outbox.stream_id) = ?2
           AND outbox.local_update_sequence = ?3
           AND outbox.protection_profile = 'openmls-private-message'
         LIMIT 2",
        refused = outbox_row_publish_refused("outbox"),
    ))?;
    let matches = statement
        .query_map(
            params![scope_id.as_str(), stream_id, to_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlLoadNativeLocalUpdatePublicationFromConnectionWriteGroupLocalUpdateSequence)?],
            |row| Ok((row.get::<_, bool>(0)?, row.get::<_, bool>(1)?)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    match matches.as_slice() {
        [] => Ok(None),
        [(true, _)] => Ok(Some(crate::SyncOutboxLocalUpdatePublication::Published)),
        [(false, true)] => Ok(Some(
            crate::SyncOutboxLocalUpdatePublication::RefusedByCurrentAuthority,
        )),
        [(false, false)] => Ok(Some(crate::SyncOutboxLocalUpdatePublication::Awaiting)),
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

fn sync_outbox_item_exists_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    local_update_sequence: u64,
) -> Result<bool, StoreError> {
    let count = transaction.query_row(
        r#"
        SELECT COUNT(*)
        FROM sync_outbox
        WHERE scope_id = ?1
          AND COALESCE(native_logical_stream_id, stream_id) = ?2
          AND (
            local_update_sequence = ?3
            OR (local_update_sequence IS NULL AND lane_sequence = ?3)
          )
        "#,
        params![scope_id.as_str(), stream_id, to_i64(local_update_sequence, crate::StoreNumericField::SyncSyncOutboxSqlSyncOutboxItemExistsInTransactionWriteGroupLocalUpdateSequence)?],
        |row| row.get::<_, i64>(0),
    )?;
    Ok(count > 0)
}

fn document_update_part_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<Option<crate::DocumentUpdatePart>, StoreError> {
    let group_digest = row.get::<_, Option<Vec<u8>>>("document_part_group_digest")?;
    let part_index = row.get::<_, Option<i64>>("document_part_index")?;
    let part_count = row.get::<_, Option<i64>>("document_part_count")?;
    match (group_digest, part_index, part_count) {
        (None, None, None) => Ok(None),
        (Some(group_digest), Some(part_index), Some(part_count)) => {
            Ok(Some(crate::DocumentUpdatePart {
                group_digest: group_digest
                    .try_into()
                    .map_err(|std::vec::Vec { .. }| StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct })?,
                part_index: from_i64(
                    part_index,
                    crate::StoreNumericField::SyncSyncOutboxSqlDocumentUpdatePartFromRowReadPartIndex,
                )?,
                part_count: from_i64(
                    part_count,
                    crate::StoreNumericField::SyncSyncOutboxSqlDocumentUpdatePartFromRowReadPartCount,
                )?,
            }))
        }
        _ => Err(StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::Direct }),
    }
}

pub(crate) fn row_to_sync_outbox_item(
    row: &rusqlite::Row<'_>,
) -> Result<StoredSyncOutboxItem, StoreError> {
    let envelope_kind = match row.get::<_, String>("envelope_kind")?.as_str() {
        "snapshot" => EnvelopeKind::Snapshot,
        "update" => EnvelopeKind::Update,
        "control" => EnvelopeKind::Control,
        _ => {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })
        }
    };

    let protection_profile = match row.get::<_, String>("protection_profile")?.as_str() {
        "openmls-private-message" => facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage,
        "space-document-epoch" => facets_sync::SyncProtectionProfile::SpaceDocumentEpoch,
        _ => {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })
        }
    };
    let native_logical_stream_id = row.get::<_, Option<String>>("native_logical_stream_id")?;
    let native_logical_kind = row
        .get::<_, Option<String>>("native_logical_kind")?
        .map(|kind| match kind.as_str() {
            "snapshot" => Ok(EnvelopeKind::Snapshot),
            "update" => Ok(EnvelopeKind::Update),
            "control" => Ok(EnvelopeKind::Control),
            _ => Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            }),
        })
        .transpose()?;
    if native_logical_stream_id.is_some() != native_logical_kind.is_some()
        || (protection_profile != facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage
            && native_logical_stream_id.is_some())
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let logical_document_id = row.get::<_, Option<String>>("logical_document_id")?;
    let update_part = document_update_part_from_row(row)?;
    let document = match logical_document_id {
        Some(logical_document_id) => Some(SyncOutboxDocumentMetadata {
            logical_document_id,
            update_part,
        }),
        None if update_part.is_none() => None,
        None => {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })
        }
    };
    let local_update_sequence = row
        .get::<_, Option<i64>>("local_update_sequence")?
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadValue,
            )
        })
        .transpose()?;
    let author_device_id = row.get::<_, Option<String>>("author_device_id")?;
    let scope_id = row.get::<_, String>("scope_id")?;
    let stream_id = row.get::<_, String>("stream_id")?;
    let epoch = from_i64(
        row.get("epoch")?,
        crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadEpoch,
    )?;
    let lane_sequence = from_i64(
        row.get("lane_sequence")?,
        crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadLaneSequence,
    )?;
    let authorship = match (
        row.get::<_, Option<Vec<u8>>>("protected_body")?,
        row.get::<_, Option<Vec<u8>>>("document_nonce")?,
        row.get::<_, Option<String>>("relay_signed_header_json")?,
        row.get::<_, Option<Vec<u8>>>("pending_payload")?,
    ) {
        (Some(body), nonce, Some(relay_signed_header_json), None) => {
            let protected_body = match (protection_profile, nonce) {
                (facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage, None) => {
                    facets_sync::ProtectedSyncBody::OpenMlsPrivateMessage { bytes: body }
                }
                (facets_sync::SyncProtectionProfile::SpaceDocumentEpoch, Some(nonce)) => {
                    facets_sync::ProtectedSyncBody::SpaceDocumentEpoch {
                        nonce: nonce.try_into().map_err(|std::vec::Vec { .. }| {
                            StoreError::InvalidEnvelope {
                                cause: crate::StoreEnvelopeCause::Direct,
                            }
                        })?,
                        ciphertext: body,
                    }
                }
                _ => {
                    return Err(StoreError::InvalidEnvelope {
                        cause: crate::StoreEnvelopeCause::Direct,
                    })
                }
            };
            SyncOutboxAuthorship::Authored {
                envelope: SyncEnvelope {
                    scope_id: scope_id.into(),
                    stream_id,
                    epoch,
                    lane_sequence,
                    kind: envelope_kind,
                    protected_body,
                    relay_signed_header_json,
                },
            }
        }
        (None, None, None, Some(pending_payload)) => SyncOutboxAuthorship::pending(
            scope_id.into(),
            stream_id,
            epoch,
            lane_sequence,
            envelope_kind,
            protection_profile,
            pending_payload,
        ),
        _ => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })
        }
    };

    Ok(StoredSyncOutboxItem {
        outbox_id: from_i64(
            row.get("id")?,
            crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadId,
        )?,
        authorship,
        author_device_id,
        native_logical_stream_id,
        native_logical_kind,
        local_update_sequence,
        document,
        status: SyncOutboxStatus::from_str(&row.get::<_, String>("status")?)?,
        claim_owner_id: row.get("claim_owner_id")?,
        attempt_count: from_i64(
            row.get("attempt_count")?,
            crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadAttemptCount,
        )?,
        next_retry_unix_ms: row
            .get::<_, Option<i64>>("next_retry_unix_ms")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadValueStep2,
                )
            })
            .transpose()?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadUpdatedAtUnixMs,
        )?,
        published_at_unix_ms: row
            .get::<_, Option<i64>>("published_at_unix_ms")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadValueStep3,
                )
            })
            .transpose()?,
        published_relay_sequence: row
            .get::<_, Option<i64>>("published_relay_sequence")?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SyncSyncOutboxSqlRowToSyncOutboxItemReadValueStep4,
                )
            })
            .transpose()?,
    })
}

pub(crate) struct SyncOutboxAuthorshipColumns<'a> {
    pub(crate) protected_body: Option<&'a [u8]>,
    pub(crate) document_nonce: Option<&'a [u8]>,
    pub(crate) relay_signed_header_json: Option<&'a str>,
    pub(crate) pending_payload: Option<&'a [u8]>,
}

pub(crate) fn sync_outbox_authorship_columns(
    authorship: &SyncOutboxAuthorship,
) -> SyncOutboxAuthorshipColumns<'_> {
    match authorship {
        SyncOutboxAuthorship::Authored { envelope } => {
            let (protected_body, document_nonce) = protected_body_storage_parts(envelope);
            SyncOutboxAuthorshipColumns {
                protected_body: Some(protected_body),
                document_nonce,
                relay_signed_header_json: Some(&envelope.relay_signed_header_json),
                pending_payload: None,
            }
        }
        SyncOutboxAuthorship::PendingAuthorship(pending) => SyncOutboxAuthorshipColumns {
            protected_body: None,
            document_nonce: None,
            relay_signed_header_json: None,
            pending_payload: Some(pending.pending_payload()),
        },
    }
}

fn protected_body_storage_parts(envelope: &SyncEnvelope) -> (&[u8], Option<&[u8]>) {
    match &envelope.protected_body {
        facets_sync::ProtectedSyncBody::OpenMlsPrivateMessage { bytes } => (bytes, None),
        facets_sync::ProtectedSyncBody::SpaceDocumentEpoch { nonce, ciphertext } => {
            (ciphertext, Some(nonce.as_slice()))
        }
    }
}

pub(crate) fn load_acknowledged_membership_control_envelope_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    epoch: u64,
    author_device_id: &str,
) -> Result<Option<SyncEnvelope>, StoreError> {
    connection
        .query_row(
            &format!(
                "SELECT {SYNC_OUTBOX_ITEM_COLUMNS_SQL}
                 FROM sync_outbox
                 WHERE scope_id = ?1 AND stream_id = ?2 AND epoch = ?3
                   AND author_device_id = ?4 AND envelope_kind = 'control'
                   AND status = 'acknowledged'
                 ORDER BY id DESC
                 LIMIT 1"
            ),
            params![
                scope_id.as_str(),
                stream_id,
                to_i64(epoch, crate::StoreNumericField::SyncSyncOutboxSqlLoadAcknowledgedMembershipControlWriteEpoch)?,
                author_device_id
            ],
            |row| row_to_sync_outbox_item(row).map_err(rusqlite::Error::from),
        )
        .optional()?
        .map(|item| Ok(item.authorship.envelope().clone()))
        .transpose()
}

pub(crate) fn highest_published_relay_sequence_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<i64, StoreError> {
    connection
        .query_row(
            "SELECT COALESCE(MAX(published_relay_sequence), 0) FROM sync_outbox
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, i64>(0),
        )
        .map_err(StoreError::from)
}

pub(crate) fn any_sync_outbox_awaits_delivery_in_connection(
    connection: &Connection,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        &format!(
            "SELECT EXISTS(SELECT 1 FROM sync_outbox row WHERE {})",
            outbox_row_awaits_delivery("row")
        ),
        [],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn space_membership_job_send_started_from_connection(
    connection: &Connection,
    job_id: &str,
) -> Result<bool, StoreError> {
    crate::spaces::validate_space_membership_job_id(job_id)?;
    Ok(connection
        .query_row(
            "SELECT send_started_at_unix_ms IS NOT NULL
             FROM space_membership_reconciliation_outbox WHERE job_id = ?1",
            params![job_id],
            |row| row.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(false))
}

pub(crate) fn start_space_membership_job_send_to_connection(
    connection: &mut Connection,
    job_id: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    crate::spaces::validate_space_membership_job_id(job_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let started = space_membership_job_send_started_from_connection(&transaction, job_id)?;
    transaction.execute(
        "UPDATE space_membership_reconciliation_outbox
         SET send_started_at_unix_ms = COALESCE(send_started_at_unix_ms, ?1)
         WHERE job_id = ?2",
        params![
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlStartSpaceMembershipJobSendToConnectionWriteNow)?,
            job_id
        ],
    )?;
    transaction.commit()?;
    Ok(started)
}

fn owe_space_push_wake_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    outbox_id: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        "WITH alerting AS (
           SELECT ledger.alert_account_subjects
           FROM sync_outbox AS outbox
           JOIN opaque_update_mutation_ledger AS ledger
             ON ledger.scope_id = outbox.scope_id
            AND ledger.stream_id = COALESCE(outbox.native_logical_stream_id, outbox.stream_id)
            AND ledger.alerts_members = 1
            AND ledger.sequence BETWEEN outbox.local_update_sequence
              AND COALESCE(outbox.local_update_sequence_through, outbox.local_update_sequence)
           WHERE outbox.id = ?1)
         INSERT INTO push_wakes_owed (scope_id, alerts_members, alert_account_subjects)
         SELECT outbox.scope_id,
                EXISTS (SELECT 1 FROM alerting WHERE alert_account_subjects IS NULL), NULL
         FROM sync_outbox AS outbox
         WHERE outbox.id = ?1
         UNION ALL
         SELECT outbox.scope_id, 1, alerting.alert_account_subjects
         FROM sync_outbox AS outbox, alerting
         WHERE outbox.id = ?1 AND alerting.alert_account_subjects IS NOT NULL",
        params![to_i64(
            outbox_id,
            crate::StoreNumericField::PushWakesOwedWriteOutboxId
        )?],
    )?;
    Ok(())
}

pub(crate) fn owe_own_push_wake_in_connection(connection: &Connection) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO push_wakes_owed (scope_id, alerts_members) VALUES (NULL, 0)",
        [],
    )?;
    Ok(())
}

pub(crate) fn owed_push_wakes_from_connection(
    connection: &Connection,
    own_account_subject: &str,
) -> Result<Option<crate::OwedPushWakes>, StoreError> {
    let Some(through) =
        connection.query_row("SELECT MAX(owed_id) FROM push_wakes_owed", [], |row| {
            row.get::<_, Option<i64>>(0)
        })?
    else {
        return Ok(None);
    };
    let mut owed = connection.prepare(
        "SELECT scope_id,
                MAX(CASE WHEN alert_account_subjects IS NULL THEN alerts_members ELSE 0 END)
         FROM push_wakes_owed
         WHERE owed_id <= ?1 AND scope_id IS NOT NULL
         GROUP BY scope_id
         ORDER BY scope_id",
    )?;
    let mut alerted_accounts = connection.prepare(
        "SELECT DISTINCT account.value
         FROM push_wakes_owed AS owed, json_each(owed.alert_account_subjects) AS account
         WHERE owed.owed_id <= ?1 AND owed.scope_id = ?2 AND owed.alerts_members = 1",
    )?;
    let scopes = owed
        .query_map(params![through], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut members = connection.prepare(
        "SELECT DISTINCT profile.wake_address, profile.account_subject
         FROM sync_participant_authority AS participant
         JOIN member_profiles AS profile ON profile.account_subject = participant.account_subject
         WHERE participant.scope_id = ?1
           AND participant.stream_id = ?2
           AND participant.member_state = 'active'
           AND participant.account_subject <> ?3
           AND profile.wake_address IS NOT NULL
         ORDER BY profile.wake_address",
    )?;
    let mut wakes = crate::OwedPushWakes {
        through_owed_id: from_i64(through, crate::StoreNumericField::PushWakesOwedReadThrough)?,
        spaces: Vec::with_capacity(scopes.len()),
    };
    for (scope_id, alerts_whole_space) in scopes {
        let alerted = alerted_accounts
            .query_map(params![through, scope_id], |row| row.get::<_, String>(0))?
            .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
        let members = members
            .query_map(
                params![
                    scope_id,
                    facets_sync::SPACE_AUTHORITY_STREAM_ID,
                    own_account_subject
                ],
                |row| {
                    let account: String = row.get(1)?;
                    Ok(crate::OwedMemberWake {
                        address: row.get(0)?,
                        named: alerted.contains(&account),
                    })
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        wakes.spaces.push(crate::OwedSpaceWakes {
            scope_id: scope_id.into(),
            alerts_whole_space,
            members,
        });
    }
    Ok(Some(wakes))
}

pub(crate) fn clear_owed_push_wakes_in_connection(
    connection: &Connection,
    through_owed_id: u64,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM push_wakes_owed WHERE owed_id <= ?1",
        params![to_i64(
            through_owed_id,
            crate::StoreNumericField::PushWakesOwedWriteThrough
        )?],
    )?;
    Ok(())
}
