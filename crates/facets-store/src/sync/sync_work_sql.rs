use crate::invites::invite_relay_package_upload_sql::{
    invite_relay_package_upload_target_predicate_sql, InviteRelayPackageUploadQueryTarget,
    INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL, INVITE_PARKED_FOR_SEAT_SQL,
    INVITE_RELAY_PACKAGE_UPLOAD_TARGET_JOINS_SQL,
};
use rusqlite::{named_params, params, Connection};

use crate::{
    from_i64, list_space_membership_reconciliation_jobs_from_connection,
    observe_sync_outbox_work_from_connection, to_i64, validate_space_id,
    InviteRelayPackageUploadStatus, ScopedSyncWorkObservation,
    SpaceMembershipReconciliationOperation, SpaceMembershipReconciliationStatus, StoreError,
    SyncWorkItemObservation, UnsentSyncWorkSummary, REMOVAL_FROZEN_HEAD_CATCH_UP_PENDING,
    SYNC_OUTBOX_PUBLISHING_LEASE_MS,
};

#[derive(Clone, Copy)]
pub(crate) enum WorkSignal {
    Lane(&'static str, &'static str),
    AllScopes,
    FileUploads,
    FileDeletes,
    JoinBundleSends,
}

pub(crate) struct WorkDueRule {
    pub(crate) name: &'static str,
    pub(crate) table: &'static str,
    pub(crate) signal: WorkSignal,
    pub(crate) due_at: fn(&str, &str, &str) -> String,
    pub(crate) wakes_on_write: bool,
    pub(crate) due_rows: Option<fn(&str, &str) -> String>,
}

pub(crate) fn sync_outbox_row_checked_each_pass(row: &str) -> String {
    format!(
        "({row}.status = 'waiting' AND {row}.wait_kind IS 'process'
          AND {row}.next_retry_unix_ms IS NULL)"
    )
}

fn sync_outbox_row_attempt_branches(row: &str, now: &str, lease: &str) -> String {
    format!(
        "WHEN {row}.status = 'in-flight' THEN {row}.updated_at_unix_ms + {lease}
         WHEN {row}.status = 'sent' AND {row}.claim_owner_id IS NOT NULL
          AND {row}.next_retry_unix_ms > {row}.updated_at_unix_ms + {lease}
           THEN {row}.next_retry_unix_ms
         WHEN {row}.status = 'sent' AND {row}.claim_owner_id IS NOT NULL
           THEN {row}.updated_at_unix_ms + {lease}
         WHEN {row}.wait_kind IS NOT NULL AND {row}.next_retry_unix_ms IS NULL THEN NULL
         ELSE COALESCE({row}.next_retry_unix_ms, {now})"
    )
}

pub(crate) fn sync_outbox_row_attempt_at(row: &str, now: &str, lease: &str) -> String {
    format!(
        "(CASE {branches} END)",
        branches = sync_outbox_row_attempt_branches(row, now, lease),
    )
}

pub(crate) fn sync_outbox_row_due_at(row: &str, now: &str, lease: &str) -> String {
    format!(
        "(CASE WHEN NOT ({awaits}) THEN NULL {branches} END)",
        awaits = crate::sync::outbox_row_awaits_delivery(row),
        branches = sync_outbox_row_attempt_branches(row, now, lease),
    )
}

pub(crate) fn invite_relay_package_upload_checked_each_pass(row: &str) -> String {
    format!("({row}.status = 'failed-retryable' AND {row}.next_retry_unix_ms IS NULL)")
}

pub(crate) fn invite_relay_package_upload_due_at(row: &str, now: &str, lease: &str) -> String {
    format!(
        "(CASE {row}.status
               WHEN 'pending' THEN {now}
               WHEN 'publishing' THEN {row}.updated_at_unix_ms + {lease}
               WHEN 'failed-retryable' THEN {row}.next_retry_unix_ms
               WHEN 'awaiting-recipient' THEN {row}.next_retry_unix_ms END)"
    )
}

pub(crate) fn space_membership_job_checked_each_pass_sql(row: &str) -> String {
    format!("({row}.status = 'pending' AND {row}.wait_kind IS 'process')")
}

pub(crate) fn space_membership_reconciliation_due_at(row: &str, now: &str, lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.job_id = {head} AND {row}.sealed_invite_welcome IS NULL
               THEN CASE {row}.status
                      WHEN 'pending' THEN CASE WHEN {row}.wait_kind IS NULL THEN {now} END
                      WHEN 'publishing' THEN {row}.updated_at_unix_ms + {lease}
                      WHEN 'failed-retryable' THEN {row}.next_retry_unix_ms END END)",
        head = crate::space_membership_queue_head_job_id_sql(&format!("{row}.space_id")),
    )
}

pub(crate) fn invite_admission_checked_each_pass(row: &str) -> String {
    format!(
        "({row}.invite_state IN ('claimed', 'pre-admitted') AND {row}.admission_wait_kind IS 'process')"
    )
}

pub(crate) fn invite_admission_due_at(row: &str, _now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.invite_state IN ('claimed', 'pre-admitted')
               THEN {row}.admission_attention_unix_ms END)"
    )
}

fn invite_first_contact_due_at(row: &str, now: &str, _lease: &str) -> String {
    let on_row = |predicate: &str| predicate.replace("invite.", &format!("{row}."));
    format!(
        "(CASE WHEN NOT {parked} AND {awaiting}
               THEN COALESCE({row}.admission_attention_unix_ms, {now}) END)",
        parked = on_row(INVITE_PARKED_FOR_SEAT_SQL),
        awaiting = on_row(INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL),
    )
}

fn permanent_delete_tombstone_awaiting_tree_publication_sql(row: &str) -> String {
    let reason = crate::FILE_PERMANENT_DELETE_TOMBSTONE_REASON;
    let prefix = facets_sync::FILES_TREE_STREAM_PREFIX;
    let refused = crate::sync::outbox_row_publish_refused("outbox");
    format!(
        "({row}.state = 'delete_pending'
          AND {row}.reason = '{reason}'
          AND ({row}.revision_object_id IS NOT NULL
               OR EXISTS (
                 SELECT 1 FROM file_tombstone_cleanup_objects AS cleanup
                 WHERE cleanup.tombstone_id = {row}.tombstone_id
               ))
          AND EXISTS (
            SELECT 1 FROM sync_outbox AS outbox
            WHERE outbox.scope_id = {row}.scope_id
              AND COALESCE(outbox.native_logical_stream_id, outbox.stream_id) LIKE '{prefix}%'
              AND outbox.protection_profile = 'openmls-private-message'
              AND outbox.status <> 'acknowledged'
              AND outbox.published_relay_sequence IS NULL
              AND NOT {refused}
          ))"
    )
}

fn file_delete_publication_wake_at(row: &str, now: &str, _lease: &str) -> String {
    let reason = crate::FILE_PERMANENT_DELETE_TOMBSTONE_REASON;
    let prefix = facets_sync::FILES_TREE_STREAM_PREFIX;
    let refused = crate::sync::outbox_row_publish_refused(row);
    format!(
        "(CASE WHEN COALESCE({row}.native_logical_stream_id, {row}.stream_id) LIKE '{prefix}%'
                AND {row}.protection_profile = 'openmls-private-message'
                AND ({row}.status = 'acknowledged'
                     OR {row}.published_relay_sequence IS NOT NULL
                     OR {refused})
                AND EXISTS (
                  SELECT 1 FROM file_manifest_tombstones AS tombstone
                  WHERE tombstone.scope_id = {row}.scope_id
                    AND tombstone.state = 'delete_pending'
                    AND tombstone.reason = '{reason}'
                )
               THEN {now} END)"
    )
}

pub(crate) fn file_manifest_tombstone_due_at(row: &str, now: &str, _lease: &str) -> String {
    let awaiting = permanent_delete_tombstone_awaiting_tree_publication_sql(row);
    format!(
        "(CASE WHEN {row}.state IN ('delete_pending', 'gc_ready')
                AND NOT {awaiting}
               THEN COALESCE({row}.next_retry_after_unix_ms, {now}) END)"
    )
}

pub(crate) fn space_cleanup_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.authority_state = 'closed' AND {row}.signed_cleanup_request IS NULL
               THEN {now}
               WHEN {row}.authority_state = 'closed'
                AND {row}.signed_cleanup_request IS NOT NULL
                AND {row}.cleanup_status IN ('pending', 'in-progress')
               THEN COALESCE({row}.cleanup_next_retry_unix_ms, {now}) END)"
    )
}

pub(crate) fn space_closure_notice_due_at(row: &str, _now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.closure_notice_acknowledged = 0
               THEN {row}.closure_notice_retry_unix_ms END)"
    )
}

fn document_join_install_due_at(row: &str, _now: &str, _lease: &str) -> String {
    format!("{row}.next_attempt_unix_ms")
}

const ACCOUNT_DELETION_CLEANUP_ACTIVE_SQL: &str =
    "(deletion.deletion_state = 'deletion-started' OR deletion.backup_cleanup_owed = 1)";

pub(crate) fn owned_space_cleanup_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.closure_state = 'closed'
                AND {row}.cleanup_state = 'pending'
                AND EXISTS (
                  SELECT 1 FROM account_deletion_request AS deletion
                  WHERE deletion.facets_account_id = {row}.facets_account_id
                    AND {ACCOUNT_DELETION_CLEANUP_ACTIVE_SQL})
               THEN COALESCE({row}.next_retry_unix_ms, {now}) END)"
    )
}

fn owned_space_cleanup_due_rows(now: &str, lease: &str) -> String {
    format!(
        "SELECT {due} AS attention_unix_ms FROM owned_space_closure AS closure",
        due = owned_space_cleanup_due_at("closure", now, lease),
    )
}

pub(crate) fn account_backup_cleanup_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN ({row}.deletion_state = 'deletion-started' OR {row}.backup_cleanup_owed = 1)
                AND NOT EXISTS (
                  SELECT 1 FROM owned_space_closure AS closure
                  WHERE closure.facets_account_id = {row}.facets_account_id
                    AND closure.closure_state = 'closed'
                    AND closure.cleanup_state = 'pending')
               THEN COALESCE({row}.next_retry_unix_ms, {now}) END)"
    )
}

fn account_backup_cleanup_due_rows(now: &str, lease: &str) -> String {
    format!(
        "SELECT {due} AS attention_unix_ms FROM account_deletion_request AS deletion",
        due = account_backup_cleanup_due_at("deletion", now, lease),
    )
}

fn device_key_refresh_due_at(row: &str, _now: &str, _lease: &str) -> String {
    format!(
        "({row}.created_at_unix_ms + {interval})",
        interval = crate::SPACE_EPOCH_REFRESH_INTERVAL_MS
    )
}

fn device_key_refresh_due_rows(now: &str, lease: &str) -> String {
    format!(
        "SELECT {due} AS attention_unix_ms FROM sync_mls_group_epochs AS epoch
         WHERE epoch.epoch = (SELECT MAX(latest.epoch) FROM sync_mls_group_epochs AS latest
                              WHERE latest.scope_id = epoch.scope_id)",
        due = device_key_refresh_due_at("epoch", now, lease),
    )
}

fn sync_lane_exchange_retry_due_at(row: &str, _now: &str, _lease: &str) -> String {
    format!("({row}.next_attempt_unix_ms)")
}

pub(crate) fn account_deletion_relay_step_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.deletion_state IN ('requested', 'deletion-started', 'backups-deleted', 'relay-deleted')
               THEN COALESCE({row}.next_retry_unix_ms, {now}) END)"
    )
}

fn identity_assertion_publication_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE {row}.status
               WHEN 'pending' THEN COALESCE({row}.next_attempt_unix_ms, {now})
               WHEN 'failed' THEN {row}.next_attempt_unix_ms END)"
    )
}

fn space_storage_usage_refresh_wake_at(row: &str, now: &str, _lease: &str) -> String {
    format!("(CASE WHEN {row}.refresh_due = 1 THEN {now} END)")
}

pub(crate) fn sync_step_retry_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!("COALESCE({row}.next_attempt_unix_ms, {now})")
}

fn recipient_join_poll_due_at(row: &str, _now: &str, _lease: &str) -> String {
    format!("({row}.next_attempt_unix_ms)")
}

fn account_deletion_cleanup_wake_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.deletion_state = 'deletion-started' OR {row}.backup_cleanup_owed = 1
               THEN {now} END)"
    )
}

fn active_grant_wake_at(row: &str, now: &str, _lease: &str) -> String {
    format!("(CASE WHEN {row}.grant_state = 'active' THEN {now} END)")
}

pub(crate) fn account_recovery_relay_work_due_at(row: &str, now: &str, _lease: &str) -> String {
    format!(
        "(CASE WHEN {row}.work_state = 'owed' THEN COALESCE({row}.next_retry_unix_ms, {now}) END)"
    )
}

fn account_recovery_relay_work_due_rows(now: &str, lease: &str) -> String {
    format!(
        "SELECT {due} AS attention_unix_ms FROM account_recovery_relay_work AS recovery_work",
        due = account_recovery_relay_work_due_at("recovery_work", now, lease),
    )
}

fn no_attention_rows(_now: &str, _lease: &str) -> String {
    "SELECT NULL AS attention_unix_ms".to_string()
}

fn sync_outbox_due_rows(now: &str, lease: &str) -> String {
    crate::sync::sync_outbox_lane_heads_sql(None, None, now, lease)
}

fn file_upload_job_due_rows(now: &str, lease: &str) -> String {
    format!(
        "SELECT due.attention_unix_ms AS attention_unix_ms FROM ({jobs}) AS due",
        jobs = crate::file_upload_jobs_due_sql(now, lease),
    )
}

fn join_bundle_send_due_rows(now: &str, lease: &str) -> String {
    format!(
        "SELECT due.attention_unix_ms AS attention_unix_ms FROM ({sends}) AS due",
        sends = crate::sync::join_bundle_sends_due_sql(now, lease),
    )
}

fn file_manifest_tombstone_due_rows(now: &str, _lease: &str) -> String {
    format!(
        "SELECT due.attention_unix_ms AS attention_unix_ms FROM ({tombstones}) AS due",
        tombstones = crate::file_manifest_tombstones_due_sql(now),
    )
}

fn space_cleanup_due_rows(now: &str, lease: &str) -> String {
    format!(
        "SELECT {due} AS attention_unix_ms FROM space_authority AS cleanup",
        due = space_cleanup_due_at("cleanup", now, lease),
    )
}

pub(crate) const WORK_DUE_RULES: &[WorkDueRule] = &[
    WorkDueRule {
        name: "sync_outbox",
        table: "sync_outbox",
        signal: WorkSignal::Lane("scope_id", "stream_id"),
        due_at: sync_outbox_row_due_at,
        wakes_on_write: true,
        due_rows: Some(sync_outbox_due_rows),
    },
    WorkDueRule {
        name: "invite_relay_package_upload",
        table: "invite_relay_package_upload_outbox",
        signal: WorkSignal::AllScopes,
        due_at: invite_relay_package_upload_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "space_membership_reconciliation",
        table: "space_membership_reconciliation_outbox",
        signal: WorkSignal::AllScopes,
        due_at: space_membership_reconciliation_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "invite_admission_attention",
        table: "invite_authority",
        signal: WorkSignal::AllScopes,
        due_at: invite_admission_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "invite_first_contact",
        table: "invite_authority",
        signal: WorkSignal::AllScopes,
        due_at: invite_first_contact_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "first_contact_grant_wake",
        table: "vault_workspace_grants",
        signal: WorkSignal::AllScopes,
        due_at: active_grant_wake_at,
        wakes_on_write: true,
        due_rows: Some(no_attention_rows),
    },
    WorkDueRule {
        name: "file_upload_job",
        table: "file_upload_jobs",
        signal: WorkSignal::FileUploads,
        due_at: crate::file_upload_job_due_at,
        wakes_on_write: true,
        due_rows: Some(file_upload_job_due_rows),
    },
    WorkDueRule {
        name: "join_bundle_send",
        table: "join_bundle_sends",
        signal: WorkSignal::JoinBundleSends,
        due_at: crate::sync::join_bundle_send_due_at,
        wakes_on_write: true,
        due_rows: Some(join_bundle_send_due_rows),
    },
    WorkDueRule {
        name: "file_manifest_tombstone",
        table: "file_manifest_tombstones",
        signal: WorkSignal::FileDeletes,
        due_at: file_manifest_tombstone_due_at,
        wakes_on_write: true,
        due_rows: Some(file_manifest_tombstone_due_rows),
    },
    WorkDueRule {
        name: "file_delete_publication_wake",
        table: "sync_outbox",
        signal: WorkSignal::FileDeletes,
        due_at: file_delete_publication_wake_at,
        wakes_on_write: true,
        due_rows: Some(no_attention_rows),
    },
    WorkDueRule {
        name: "file_share_link_create",
        table: "made_share_links",
        signal: WorkSignal::FileDeletes,
        due_at: crate::file_share_links_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "file_share_revocation",
        table: "share_link_revocations",
        signal: WorkSignal::FileDeletes,
        due_at: crate::file_share_work_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "space_cleanup",
        table: "space_authority",
        signal: WorkSignal::FileDeletes,
        due_at: space_cleanup_due_at,
        wakes_on_write: true,
        due_rows: Some(space_cleanup_due_rows),
    },
    WorkDueRule {
        name: "owned_space_cleanup",
        table: "owned_space_closure",
        signal: WorkSignal::FileDeletes,
        due_at: owned_space_cleanup_due_at,
        wakes_on_write: true,
        due_rows: Some(owned_space_cleanup_due_rows),
    },
    WorkDueRule {
        name: "account_recovery_relay_work",
        table: "account_recovery_relay_work",
        signal: WorkSignal::AllScopes,
        due_at: account_recovery_relay_work_due_at,
        wakes_on_write: true,
        due_rows: Some(account_recovery_relay_work_due_rows),
    },
    WorkDueRule {
        name: "sync_lane_exchange_retry",
        table: "sync_lane_exchange_attempts",
        signal: WorkSignal::Lane("scope_id", "stream_id"),
        due_at: sync_lane_exchange_retry_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "account_deletion_relay_step",
        table: "account_deletion_request",
        signal: WorkSignal::AllScopes,
        due_at: account_deletion_relay_step_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "identity_assertion_publication",
        table: "identity_assertion_publication_state",
        signal: WorkSignal::AllScopes,
        due_at: identity_assertion_publication_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "sync_step_retry",
        table: "sync_step_retries",
        signal: WorkSignal::AllScopes,
        due_at: sync_step_retry_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "space_storage_usage_refresh",
        table: "space_storage_usage",
        signal: WorkSignal::AllScopes,
        due_at: space_storage_usage_refresh_wake_at,
        wakes_on_write: true,
        due_rows: Some(no_attention_rows),
    },
    WorkDueRule {
        name: "device_key_refresh",
        table: "sync_mls_group_epochs",
        signal: WorkSignal::AllScopes,
        due_at: device_key_refresh_due_at,
        wakes_on_write: false,
        due_rows: Some(device_key_refresh_due_rows),
    },
    WorkDueRule {
        name: "recipient_join_poll",
        table: "recipient_join_poll",
        signal: WorkSignal::AllScopes,
        due_at: recipient_join_poll_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "account_deletion_owned_cleanup_wake",
        table: "account_deletion_request",
        signal: WorkSignal::FileDeletes,
        due_at: account_deletion_cleanup_wake_at,
        wakes_on_write: true,
        due_rows: Some(no_attention_rows),
    },
    WorkDueRule {
        name: "account_backup_cleanup",
        table: "account_deletion_request",
        signal: WorkSignal::FileDeletes,
        due_at: account_backup_cleanup_due_at,
        wakes_on_write: true,
        due_rows: Some(account_backup_cleanup_due_rows),
    },
    WorkDueRule {
        name: "space_closure_notice",
        table: "space_authority",
        signal: WorkSignal::AllScopes,
        due_at: space_closure_notice_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
    WorkDueRule {
        name: "document_join_install",
        table: "space_document_join_installs",
        signal: WorkSignal::AllScopes,
        due_at: document_join_install_due_at,
        wakes_on_write: true,
        due_rows: None,
    },
];

pub(crate) fn work_due_rule_rows_sql(rule: &WorkDueRule) -> String {
    match rule.due_rows {
        Some(due_rows) => due_rows("?1", "?2"),
        None => format!(
            "SELECT {} AS attention_unix_ms FROM {} AS work_row",
            (rule.due_at)("work_row", "?1", "?2"),
            rule.table
        ),
    }
}

pub(crate) fn next_sync_work_attention_unix_ms_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
    after_unix_ms: Option<u64>,
) -> Result<Option<u64>, StoreError> {
    let after = after_unix_ms
        .map(|value| {
            to_i64(
                value,
                crate::StoreNumericField::SyncSyncWorkSqlNextSyncWorkAttentionUnixMsFromConnectionWriteAfterUnixMs,
            )
        })
        .transpose()?;
    let lease_ms = to_i64(SYNC_OUTBOX_PUBLISHING_LEASE_MS, crate::StoreNumericField::SyncSyncWorkSqlNextSyncWorkAttentionUnixMsFromConnectionWriteSyncOutboxPublishingLeaseMs)?;
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SyncSyncWorkSqlNextSyncWorkAttentionUnixMsFromConnectionWriteNowUnixMs,
    )?;
    let mut next = None;
    for rule in WORK_DUE_RULES {
        let rows = work_due_rule_rows_sql(rule);
        let earliest = connection
            .prepare_cached(&format!(
                "SELECT MIN(attention_unix_ms) FROM ({rows})
                 WHERE attention_unix_ms IS NOT NULL
                   AND (?3 IS NULL OR attention_unix_ms > ?3)
                   AND ?1 IS NOT NULL AND ?2 IS NOT NULL"
            ))?
            .query_row(params![now, lease_ms, after], |row| row.get::<_, Option<i64>>(0))?
            .map(|value| {
                from_i64(
                    value,
                    crate::StoreNumericField::SyncSyncWorkSqlNextSyncWorkAttentionUnixMsFromConnectionReadValue,
                )
            })
            .transpose()?;
        next = match (next, earliest) {
            (Some(next), Some(earliest)) => Some(std::cmp::min(next, earliest)),
            (next, earliest) => next.or(earliest),
        };
    }
    Ok(next)
}

pub(crate) fn summarize_unsent_sync_work_from_connection(
    connection: &Connection,
) -> Result<UnsentSyncWorkSummary, StoreError> {
    let count = |sql: &str| -> Result<u64, StoreError> {
        from_i64(
            connection.query_row(sql, [], |row| row.get::<_, i64>(0))?,
            crate::StoreNumericField::SyncSyncWorkSqlSummarizeUnsentSyncWorkFromConnectionReadColumn0,
        )
    };
    let changes = count(&format!(
        "SELECT COUNT(*) FROM sync_outbox AS candidate WHERE {}",
        crate::sync::outbox_row_awaits_delivery("candidate")
    ))?;
    let membership_steps = count(
        "SELECT COUNT(*) FROM space_membership_reconciliation_outbox
         WHERE status IN ('pending', 'publishing', 'failed-retryable')",
    )?;
    let mut invites = connection.prepare(&format!(
        "SELECT upload.status,
                CASE WHEN upload.package_kind = 'envelope'
                     THEN invite.intended_recipient_claim_handle END
         FROM invite_relay_package_upload_outbox AS upload
         {INVITE_RELAY_PACKAGE_UPLOAD_TARGET_JOINS_SQL}
         WHERE upload.status IN ('pending', 'publishing', 'failed-retryable', 'awaiting-recipient')
         ORDER BY upload.created_at_unix_ms ASC, upload.upload_id ASC"
    ))?;
    let mut invite_recipient_claim_handles = Vec::new();
    let mut invites_awaiting_recipient_claim_handles = Vec::new();
    for invite in invites.query_map([], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))
    })? {
        let (status, claim_handle) = invite?;
        match (
            InviteRelayPackageUploadStatus::from_label(&status)?,
            claim_handle,
        ) {
            (InviteRelayPackageUploadStatus::AwaitingRecipient, Some(claim_handle)) => {
                invites_awaiting_recipient_claim_handles.push(claim_handle)
            }
            (_, claim_handle) => invite_recipient_claim_handles.push(claim_handle),
        }
    }
    let mut invites_awaiting_first_contact = connection.prepare(&format!(
        "SELECT invite.intended_recipient_claim_handle
         FROM invite_authority AS invite
         WHERE {INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL}
         ORDER BY invite.invite_id ASC"
    ))?;
    for claim_handle in
        invites_awaiting_first_contact.query_map([], |row| row.get::<_, Option<String>>(0))?
    {
        invite_recipient_claim_handles.push(claim_handle?);
    }
    Ok(UnsentSyncWorkSummary {
        changes,
        membership_steps,
        invite_recipient_claim_handles,
        invites_awaiting_recipient_claim_handles,
    })
}

pub(crate) fn observe_scoped_sync_work_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    document_stream_id: &str,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<ScopedSyncWorkObservation, StoreError> {
    let outbox = observe_sync_outbox_work_from_connection(
        connection,
        scope_id,
        stream_id,
        document_stream_id,
        now_unix_ms,
    )?;
    let (membership_reconciliation, removal_frozen_head_catch_up_pending) =
        observe_membership_reconciliation_work(connection, space_id, now_unix_ms)?;
    Ok(ScopedSyncWorkObservation {
        membership_reconciliation,
        removal_frozen_head_catch_up_pending,
        invite_upload: observe_invite_upload_work_for_target(
            connection,
            InviteRelayPackageUploadQueryTarget::Space(space_id),
            now_unix_ms,
        )?,
        invite_admission: observe_invite_admission_work(connection, space_id)?,
        control: outbox.control,
        ordinary: outbox.ordinary,
        document_ordinary: outbox.document_ordinary,
    })
}

pub(crate) fn observe_invite_relay_package_upload_work_without_active_space_grant_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Option<SyncWorkItemObservation>, StoreError> {
    observe_invite_upload_work_for_target(
        connection,
        InviteRelayPackageUploadQueryTarget::WithoutActiveSpaceGrant,
        now_unix_ms,
    )
}

fn observe_invite_admission_work(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<SyncWorkItemObservation>, StoreError> {
    validate_space_id(space_id)?;
    let (attention_unix_ms, checked_each_pass) = connection.query_row(
        "SELECT MIN(admission_attention_unix_ms),
                COALESCE(MAX(admission_wait_kind = 'process'), 0)
         FROM invite_authority
         WHERE space_id = ?1
           AND invite_state IN ('claimed', 'pre-admitted')",
        params![space_id.as_str()],
        |row| Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, bool>(1)?)),
    )?;
    let mut observation = SyncWorkAttention::default();
    if let Some(attention_unix_ms) = attention_unix_ms {
        observation.push(from_i64(
            attention_unix_ms,
            crate::StoreNumericField::SyncSyncWorkSqlObserveInviteAdmissionWorkReadAttention,
        )?);
    }
    if checked_each_pass {
        observation.push_observation(SyncWorkItemObservation::checked_each_pass());
    }
    Ok(observation.earliest)
}

fn observe_membership_reconciliation_work(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<(Option<SyncWorkItemObservation>, bool), StoreError> {
    let jobs = list_space_membership_reconciliation_jobs_from_connection(connection, space_id)?;
    let mut observation = SyncWorkAttention::default();
    let removal_frozen_head_catch_up_pending = jobs.iter().any(|job| {
        job.operation == SpaceMembershipReconciliationOperation::RemoveMember
            && matches!(
                job.status,
                SpaceMembershipReconciliationStatus::Pending
                    | SpaceMembershipReconciliationStatus::FailedRetryable
            )
            && job.last_error_class.as_deref() == Some(REMOVAL_FROZEN_HEAD_CATCH_UP_PENDING)
    });
    if let Some(head) =
        crate::space_membership_head_due_from_connection(connection, space_id, now_unix_ms)?
    {
        if let Some(attention_unix_ms) = head.attention_unix_ms {
            observation.push(attention_unix_ms);
        }
        if head.checked_each_pass {
            observation.push_observation(SyncWorkItemObservation::checked_each_pass());
        }
    }
    Ok((observation.earliest, removal_frozen_head_catch_up_pending))
}

fn observe_invite_upload_work_for_target(
    connection: &Connection,
    target: InviteRelayPackageUploadQueryTarget<'_>,
    now_unix_ms: u64,
) -> Result<Option<SyncWorkItemObservation>, StoreError> {
    let (space_id, active_space_grant_required, without_active_space_grant_only) =
        target.sql_parameters();
    if let Some(space_id) = space_id {
        validate_space_id(&facets_sync::SpaceId::from(space_id))?;
    }
    let query = format!(
        "SELECT {due} AS attention_unix_ms, {checked} AS checked_each_pass
         FROM invite_relay_package_upload_outbox AS upload
         {joins}
         WHERE {target_predicate}
         ORDER BY upload.created_at_unix_ms ASC, upload.upload_id ASC",
        due = invite_relay_package_upload_due_at("upload", ":now_unix_ms", ":lease_ms"),
        checked = invite_relay_package_upload_checked_each_pass("upload"),
        joins = INVITE_RELAY_PACKAGE_UPLOAD_TARGET_JOINS_SQL,
        target_predicate = invite_relay_package_upload_target_predicate_sql(),
    );
    let mut statement = connection.prepare(&query)?;
    let rows = statement.query_map(
        named_params! {
            ":now_unix_ms": to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncWorkSqlObserveInviteUploadWorkForTargetWriteNowUnixMs)?,
            ":lease_ms": to_i64(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS, crate::StoreNumericField::SyncSyncWorkSqlObserveInviteUploadWorkForTargetWriteLease)?,
            ":target_space_id": space_id,
            ":active_space_grant_required": i64::from(active_space_grant_required),
            ":without_active_space_grant_only": i64::from(without_active_space_grant_only),
        },
        |row| Ok((row.get::<_, Option<i64>>(0)?, row.get::<_, bool>(1)?)),
    )?;
    let mut observation = SyncWorkAttention::default();
    for row in rows {
        let (attention_unix_ms, checked_each_pass) = row?;
        if let Some(attention_unix_ms) = attention_unix_ms {
            observation.push(from_i64(
                attention_unix_ms,
                crate::StoreNumericField::SyncSyncWorkSqlObserveInviteUploadWorkForTargetReadValue,
            )?);
        } else if checked_each_pass {
            observation.push_observation(SyncWorkItemObservation::checked_each_pass());
        }
    }
    if !without_active_space_grant_only {
        let mut statement = connection.prepare(&format!(
            "SELECT due.attention_unix_ms FROM (
               SELECT {due} AS attention_unix_ms
               FROM invite_authority AS invite
               WHERE (:target_space_id IS NULL OR invite.space_id = :target_space_id)
             ) AS due
             WHERE due.attention_unix_ms IS NOT NULL",
            due = invite_first_contact_due_at("invite", ":now_unix_ms", "0"),
        ))?;
        for attention_unix_ms in statement.query_map(
            named_params! {
                ":target_space_id": space_id,
                ":now_unix_ms": to_i64(now_unix_ms, crate::StoreNumericField::SyncSyncWorkSqlObserveInviteUploadWorkForTargetWriteFirstContactNow)?,
            },
            |row| row.get::<_, i64>(0),
        )? {
            observation.push(from_i64(
                attention_unix_ms?,
                crate::StoreNumericField::SyncSyncWorkSqlObserveInviteUploadWorkForTargetReadFirstContactAttention,
            )?);
        }
    }
    Ok(observation.earliest)
}

#[derive(Default)]
struct SyncWorkAttention {
    earliest: Option<SyncWorkItemObservation>,
}

impl SyncWorkAttention {
    fn push(&mut self, attention_unix_ms: u64) {
        self.push_observation(SyncWorkItemObservation::due_at(attention_unix_ms));
    }

    fn push_observation(&mut self, candidate: SyncWorkItemObservation) {
        self.earliest = Some(
            self.earliest
                .map_or(candidate, |current| current.combined(candidate)),
        );
    }
}
