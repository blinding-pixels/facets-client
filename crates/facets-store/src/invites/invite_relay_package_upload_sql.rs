use super::invite_admission_sql::{exactly_one_row_changed, validate_required_id};
use crate::{
    from_i64, to_i64, validate_invite_relay_package_upload_failure,
    validate_loaded_invite_relay_package_upload, validate_new_invite_relay_package_upload,
    validate_space_id, InviteRelayPackageUploadFailure, InviteRelayPackageUploadKind,
    InviteRelayPackageUploadStatus, NewInviteRelayPackageUpload, StoreError,
    StoredInviteRelayPackageUpload,
};
use rusqlite::{
    named_params, params, Connection, OptionalExtension, Transaction, TransactionBehavior,
};

pub(crate) fn append_invite_relay_package_upload_to_connection(
    connection: &mut Connection,
    upload: NewInviteRelayPackageUpload,
    now_unix_ms: u64,
) -> Result<StoredInviteRelayPackageUpload, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = enqueue_invite_relay_package_upload_in_transaction(
        &transaction,
        upload,
        InviteRelayPackageUploadStatus::Pending,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(super) fn enqueue_invite_relay_package_upload_in_transaction(
    connection: &Transaction<'_>,
    upload: NewInviteRelayPackageUpload,
    status: InviteRelayPackageUploadStatus,
    now_unix_ms: u64,
) -> Result<StoredInviteRelayPackageUpload, StoreError> {
    validate_new_invite_relay_package_upload(&upload)?;
    let envelope = upload.package_kind == InviteRelayPackageUploadKind::Envelope;
    let accepted = envelope && status == InviteRelayPackageUploadStatus::Accepted;
    let awaiting_recipient =
        envelope && status == InviteRelayPackageUploadStatus::AwaitingRecipient;
    if !accepted
        && !awaiting_recipient
        && !matches!(
            status,
            InviteRelayPackageUploadStatus::Pending | InviteRelayPackageUploadStatus::Publishing
        )
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if let Some(existing) =
        load_invite_relay_package_upload_by_id_from_connection(connection, &upload.upload_id)?
    {
        if invite_relay_package_upload_matches_existing(&upload, &existing) {
            return Ok(existing);
        }
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if upload.package_kind == InviteRelayPackageUploadKind::Envelope {
        let active_space_grant = connection.query_row(
            "SELECT EXISTS(
                SELECT 1
                FROM vault_workspace_grants AS active_grant
                WHERE active_grant.space_id = (
                    SELECT invite.space_id
                    FROM invite_authority AS invite
                    WHERE invite.invite_id = ?1
                      AND invite.invite_state = 'pending'
                )
                  AND active_grant.grant_state = 'active'
            )",
            params![&upload.invite_id],
            |row| row.get::<_, bool>(0),
        )?;
        if !active_space_grant {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
    }
    let now = now_unix_ms;
    let now_sql = to_i64(now, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlEnqueueInviteRelayPackageUploadInTransactionWriteNow)?;
    let package_sha256 = facets_crypto::invite_package_sha256_hex(&upload.package_bytes);
    connection.execute(
        r#"
        INSERT INTO invite_relay_package_upload_outbox
          (upload_id, package_kind, invite_id, recipient_claim_handle, inviter_display_name,
           package_sha256, package_bytes, status, attempt_count, next_retry_unix_ms,
           last_error_class, relay_claim_package_id, accepted_at_unix_ms,
           created_at_unix_ms, updated_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?11, NULL, NULL, ?10, ?9, ?9)
        "#,
        params![
            &upload.upload_id,
            upload.package_kind.as_str(),
            &upload.invite_id,
            upload.recipient_claim_handle.as_deref(),
            upload.inviter_display_name.as_deref(),
            &package_sha256,
            &upload.package_bytes,
            status.as_str(),
            now_sql,
            accepted.then_some(now_sql),
            awaiting_recipient.then_some(now_sql),
        ],
    )?;
    Ok(StoredInviteRelayPackageUpload {
        upload_id: upload.upload_id,
        package_kind: upload.package_kind,
        invite_id: upload.invite_id,
        recipient_claim_handle: upload.recipient_claim_handle,
        inviter_display_name: upload.inviter_display_name,
        package_sha256,
        package_bytes: upload.package_bytes,
        status,
        attempt_count: 0,
        next_retry_unix_ms: awaiting_recipient.then_some(now),
        last_error_class: None,
        relay_claim_package_id: None,
        accepted_at_unix_ms: accepted.then_some(now),
        created_at_unix_ms: now,
        updated_at_unix_ms: now,
    })
}

pub(crate) const INVITE_RELAY_PACKAGE_UPLOAD_TARGET_JOINS_SQL: &str = r#"
LEFT JOIN invite_authority AS invite
  ON upload.package_kind IN (
    'envelope', 'claim', 'admission-rejection', 'open-invite-seat-release'
  )
 AND invite.invite_id = upload.invite_id
LEFT JOIN device_admission_request AS admission
  ON upload.package_kind = 'device-admission-request'
 AND admission.request_id = upload.invite_id
"#;

pub(crate) fn invite_relay_package_upload_target_predicate_sql() -> String {
    let grantless_kinds = crate::InviteRelayPackageUploadKind::ALL
        .into_iter()
        .filter(|kind| kind.sent_without_active_space_grant())
        .map(|kind| format!("'{}'", kind.as_str()))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        r#"
(:target_space_id IS NULL
 OR COALESCE(invite.space_id, admission.space_id) = :target_space_id)
AND (
  upload.package_kind != 'claim'
  OR invite.invite_state IS NULL
  OR invite.invite_state NOT IN ('superseded', 'denied', 'revoked')
)
AND (
  upload.status != 'awaiting-recipient'
  OR invite.expires_at_unix_ms > :now_unix_ms
)
AND (:active_space_grant_required = 0 OR EXISTS (
    SELECT 1
    FROM vault_workspace_grants AS active_grant
    WHERE active_grant.space_id = COALESCE(invite.space_id, admission.space_id)
      AND active_grant.grant_state = 'active'
))
AND (:without_active_space_grant_only = 0 OR (
    upload.package_kind IN ({grantless_kinds})
    AND NOT EXISTS (
        SELECT 1
        FROM vault_workspace_grants AS active_grant
        WHERE active_grant.space_id = COALESCE(invite.space_id, admission.space_id)
          AND active_grant.grant_state = 'active'
    )
))
"#
    )
}

#[derive(Clone, Copy)]
pub(crate) enum InviteRelayPackageUploadQueryTarget<'a> {
    Any,
    Space(&'a str),
    WithoutActiveSpaceGrant,
}

impl<'a> InviteRelayPackageUploadQueryTarget<'a> {
    pub(crate) fn sql_parameters(self) -> (Option<&'a str>, bool, bool) {
        match self {
            Self::Any => (None, false, false),
            Self::Space(space_id) => (Some(space_id), true, false),
            Self::WithoutActiveSpaceGrant => (None, false, true),
        }
    }
}

pub(crate) fn claim_next_invite_relay_package_upload_from_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
    claim_next_invite_relay_package_upload_for_target_from_connection(
        connection,
        InviteRelayPackageUploadQueryTarget::Any,
        now_unix_ms,
    )
}

pub(crate) fn claim_next_invite_relay_package_upload_for_space_from_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
    validate_space_id(space_id)?;
    claim_next_invite_relay_package_upload_for_target_from_connection(
        connection,
        InviteRelayPackageUploadQueryTarget::Space(space_id),
        now_unix_ms,
    )
}

pub(crate) fn claim_next_invite_relay_package_upload_without_active_space_grant_from_connection(
    connection: &mut Connection,
    now_unix_ms: u64,
) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
    claim_next_invite_relay_package_upload_for_target_from_connection(
        connection,
        InviteRelayPackageUploadQueryTarget::WithoutActiveSpaceGrant,
        now_unix_ms,
    )
}

struct InviteUploadClaimClock {
    now: i64,
    publishing_lease_cutoff: i64,
}

fn invite_upload_claim_clock(now_unix_ms: u64) -> Result<InviteUploadClaimClock, StoreError> {
    Ok(InviteUploadClaimClock {
        now: to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlClaimNextInviteRelayPackageUploadForTargetFromConnectionWriteNowUnixMs)?,
        publishing_lease_cutoff: to_i64(
            now_unix_ms.saturating_sub(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS),
            crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlClaimNextInviteRelayPackageUploadForTargetFromConnectionWritePublishingLeaseCutoff,
        )?,
    })
}

pub(crate) fn claim_unsent_invite_envelope_upload_for_space_from_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
    validate_space_id(space_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let clock = invite_upload_claim_clock(now_unix_ms)?;
    let now = clock.now;
    let upload = transaction
        .query_row(
            r#"
            SELECT upload.upload_id, upload.package_kind, upload.invite_id,
                   upload.recipient_claim_handle, upload.inviter_display_name,
                   upload.package_sha256, upload.package_bytes, upload.status,
                   upload.attempt_count, upload.next_retry_unix_ms,
                   upload.last_error_class, upload.relay_claim_package_id,
                   upload.accepted_at_unix_ms, upload.created_at_unix_ms,
                   upload.updated_at_unix_ms
            FROM invite_relay_package_upload_outbox AS upload
            JOIN invite_authority AS invite ON invite.invite_id = upload.invite_id
            WHERE upload.package_kind = 'envelope'
              AND upload.attempt_count = 0
              AND (upload.status = 'pending'
                   OR (upload.status = 'publishing'
                       AND upload.updated_at_unix_ms <= :publishing_lease_cutoff))
              AND invite.space_id = :space_id
              AND invite.invite_state = 'pending'
              AND invite.claimed_at_unix_ms IS NULL
              AND invite.expires_at_unix_ms > :now_unix_ms
              AND EXISTS (
                SELECT 1
                FROM vault_workspace_grants AS active_grant
                WHERE active_grant.space_id = invite.space_id
                  AND active_grant.grant_state = 'active'
              )
            ORDER BY upload.created_at_unix_ms ASC, upload.upload_id ASC
            LIMIT 1
            "#,
            named_params! {
                ":publishing_lease_cutoff": clock.publishing_lease_cutoff,
                ":now_unix_ms": now,
                ":space_id": space_id.as_str(),
            },
            row_to_invite_relay_package_upload,
        )
        .optional()?;
    let Some(mut upload) = upload else {
        transaction.commit()?;
        return Ok(None);
    };
    let changed = transaction.execute(
        r#"
        UPDATE invite_relay_package_upload_outbox
        SET status = ?1,
            updated_at_unix_ms = ?2
        WHERE upload_id = ?3
          AND attempt_count = 0
          AND status IN ('pending', 'publishing')
        "#,
        params![
            InviteRelayPackageUploadStatus::Publishing.as_str(),
            now,
            &upload.upload_id,
        ],
    )?;
    transaction.commit()?;
    if changed == 0 {
        return Ok(None);
    }
    upload.status = InviteRelayPackageUploadStatus::Publishing;
    upload.updated_at_unix_ms = now_unix_ms;
    Ok(Some(upload))
}

pub(crate) const INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL: &str = r#"
invite.invite_state = 'pending'
AND invite.claimed_at_unix_ms IS NULL
AND invite.intended_recipient_claim_handle IS NOT NULL
AND EXISTS (
    SELECT 1
    FROM vault_workspace_grants AS active_grant
    WHERE active_grant.space_id = invite.space_id
      AND active_grant.grant_state = 'active'
      AND active_grant.participant_id = invite.inviter_participant_id
)
AND NOT EXISTS (
    SELECT 1
    FROM invite_relay_package_upload_outbox AS envelope
    WHERE envelope.invite_id = invite.invite_id
      AND envelope.package_kind = 'envelope'
)
"#;

pub(crate) const INVITE_PARKED_FOR_SEAT_SQL: &str =
    "(invite.admission_wait_kind = 'data' AND invite.admission_wait_reason IS NOT NULL AND invite.admission_attention_unix_ms IS NULL)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InviteFirstContactWait {
    Deferred,
    Seat(String),
}

pub(crate) fn load_invite_ids_awaiting_first_contact_for_space_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Vec<String>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(&format!(
        "SELECT invite.invite_id
         FROM invite_authority AS invite
         WHERE invite.space_id = :space_id
           AND COALESCE(invite.admission_attention_unix_ms, 0) <= :now_unix_ms
           AND NOT {INVITE_PARKED_FOR_SEAT_SQL}
           AND {INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL}
         ORDER BY invite.expires_at_unix_ms ASC, invite.invite_id ASC"
    ))?;
    let invite_ids = statement
        .query_map(
            named_params! {
                ":space_id": space_id.as_str(),
                ":now_unix_ms": invite_upload_claim_clock(now_unix_ms)?.now,
            },
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(invite_ids)
}

pub(crate) fn start_invite_delivery_in_connection(
    connection: &mut Connection,
    upload: NewInviteRelayPackageUpload,
    expires_at_unix_ms: u64,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_required_id(&upload.invite_id)?;
    if upload.package_kind != InviteRelayPackageUploadKind::Envelope {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let changed = transaction.execute(
        &format!(
            "UPDATE invite_authority AS invite
             SET expires_at_unix_ms = :expires_at_unix_ms,
                 admission_attention_unix_ms = NULL,
                 admission_wait_kind = NULL,
                 admission_wait_reason = NULL
             WHERE invite.invite_id = :invite_id
               AND {INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL}"
        ),
        named_params! {
            ":invite_id": &upload.invite_id,
            ":expires_at_unix_ms": to_i64(expires_at_unix_ms, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlStartInviteDeliveryInConnectionWriteExpiresAtUnixMs)?,
        },
    )?;
    if changed != 1 {
        transaction.commit()?;
        return Ok(false);
    }
    enqueue_invite_relay_package_upload_in_transaction(
        &transaction,
        upload,
        InviteRelayPackageUploadStatus::Pending,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(true)
}

pub(crate) fn space_has_unsent_open_invite_seat_release_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    Ok(connection.query_row(
        "SELECT EXISTS(
            SELECT 1
            FROM invite_relay_package_upload_outbox AS upload
            JOIN invite_authority AS invite ON invite.invite_id = upload.invite_id
            WHERE upload.package_kind = 'open-invite-seat-release'
              AND upload.status IN ('pending', 'publishing', 'failed-retryable')
              AND invite.space_id = ?1
        )",
        params![space_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn load_superseded_invite_id_last_sent_to_claim_handle_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    inviter_account_subject: &str,
    claim_handle: &str,
) -> Result<Option<String>, StoreError> {
    validate_space_id(space_id)?;
    crate::validate_account_subject(inviter_account_subject)?;
    Ok(connection
        .query_row(
            "SELECT invite.invite_id
             FROM invite_authority AS invite
             WHERE invite.space_id = ?1
               AND invite.inviter_account_subject = ?2
               AND lower(trim(invite.intended_recipient_claim_handle)) = lower(trim(?3))
               AND invite.invite_state = 'superseded'
               AND EXISTS (
                 SELECT 1 FROM invite_relay_package_upload_outbox AS envelope
                 WHERE envelope.invite_id = invite.invite_id
                   AND envelope.package_kind = 'envelope'
               )
             ORDER BY invite.expires_at_unix_ms DESC, invite.invite_id DESC
             LIMIT 1",
            params![space_id.as_str(), inviter_account_subject, claim_handle],
            |row| row.get::<_, String>(0),
        )
        .optional()?)
}

pub(crate) fn defer_invite_first_contact_in_connection(
    connection: &Connection,
    invite_id: &str,
    attention_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_required_id(invite_id)?;
    let first_deferral = !matches!(
        invite_first_contact_wait_from_connection(connection, invite_id)?,
        Some(InviteFirstContactWait::Deferred)
    );
    connection.execute(
        &format!(
            "UPDATE invite_authority AS invite
             SET admission_attention_unix_ms = :attention_unix_ms,
                 admission_wait_kind = NULL,
                 admission_wait_reason = NULL
             WHERE invite.invite_id = :invite_id
               AND {INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL}"
        ),
        named_params! {
            ":invite_id": invite_id,
            ":attention_unix_ms": to_i64(attention_unix_ms, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlDeferInviteFirstContactInConnectionWriteAttention)?,
        },
    )?;
    Ok(first_deferral)
}

pub(crate) fn invite_first_contact_wait_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Option<InviteFirstContactWait>, StoreError> {
    validate_required_id(invite_id)?;
    Ok(connection
        .query_row(
            &format!(
                "SELECT invite.admission_wait_reason,
                        invite.admission_attention_unix_ms IS NOT NULL
                 FROM invite_authority AS invite
                 WHERE invite.invite_id = :invite_id
                   AND {INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL}"
            ),
            named_params! { ":invite_id": invite_id },
            |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, bool>(1)?)),
        )
        .optional()?
        .and_then(|(seat_wait, deferred)| match seat_wait {
            Some(seat_wait) => Some(InviteFirstContactWait::Seat(seat_wait)),
            None => deferred.then_some(InviteFirstContactWait::Deferred),
        }))
}

fn claim_next_invite_relay_package_upload_for_target_from_connection(
    connection: &mut Connection,
    target: InviteRelayPackageUploadQueryTarget<'_>,
    now_unix_ms: u64,
) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
    let (space_id, active_space_grant_required, without_active_space_grant_only) =
        target.sql_parameters();
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let upload = {
        let query = format!(
            r#"
            SELECT upload.upload_id, upload.package_kind, upload.invite_id,
                   upload.recipient_claim_handle, upload.inviter_display_name,
                   upload.package_sha256, upload.package_bytes, upload.status,
                   upload.attempt_count, upload.next_retry_unix_ms,
                   upload.last_error_class, upload.relay_claim_package_id,
                   upload.accepted_at_unix_ms, upload.created_at_unix_ms,
                   upload.updated_at_unix_ms
            FROM invite_relay_package_upload_outbox AS upload
            {joins}
            WHERE ({due} <= :now_unix_ms OR {checked})
              AND {target_predicate}
            ORDER BY upload.created_at_unix_ms ASC, upload.upload_id ASC
            LIMIT 1
            "#,
            joins = INVITE_RELAY_PACKAGE_UPLOAD_TARGET_JOINS_SQL,
            target_predicate = invite_relay_package_upload_target_predicate_sql(),
            due = crate::sync::invite_relay_package_upload_due_at(
                "upload",
                ":now_unix_ms",
                "(:now_unix_ms - :publishing_lease_cutoff)",
            ),
            checked = crate::sync::invite_relay_package_upload_checked_each_pass("upload"),
        );
        let mut statement = transaction.prepare(&query)?;
        let clock = invite_upload_claim_clock(now_unix_ms)?;
        let mut rows = statement.query(named_params! {
            ":publishing_lease_cutoff": clock.publishing_lease_cutoff,
            ":now_unix_ms": clock.now,
            ":target_space_id": space_id,
            ":active_space_grant_required": i64::from(active_space_grant_required),
            ":without_active_space_grant_only": i64::from(without_active_space_grant_only),
        })?;
        rows.next()?
            .map(row_to_invite_relay_package_upload)
            .transpose()?
    };
    let Some(mut upload) = upload else {
        transaction.commit()?;
        return Ok(None);
    };
    let updated = now_unix_ms;
    let changed = transaction.execute(
        r#"
        UPDATE invite_relay_package_upload_outbox
        SET status = CASE status WHEN 'awaiting-recipient' THEN status ELSE ?1 END,
            next_retry_unix_ms = CASE status WHEN 'awaiting-recipient' THEN ?4 ELSE NULL END,
            last_error_class = NULL,
            relay_claim_package_id = NULL,
            accepted_at_unix_ms = NULL,
            updated_at_unix_ms = ?2
        WHERE upload_id = ?3
          AND status IN ('pending', 'publishing', 'failed-retryable', 'awaiting-recipient')
        "#,
        params![
            InviteRelayPackageUploadStatus::Publishing.as_str(),
            to_i64(updated, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlClaimNextInviteRelayPackageUploadForTargetFromConnectionWriteUpdated)?,
            &upload.upload_id,
            i64::try_from(now_unix_ms.saturating_add(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS))
                .unwrap_or(i64::MAX),
        ],
    )?;
    if changed == 0 {
        transaction.commit()?;
        return Ok(None);
    }
    transaction.commit()?;
    if upload.status != InviteRelayPackageUploadStatus::AwaitingRecipient {
        upload.status = InviteRelayPackageUploadStatus::Publishing;
    }
    upload.updated_at_unix_ms = updated;
    Ok(Some(upload))
}

pub(crate) fn mark_invite_relay_package_upload_accepted_in_connection(
    connection: &mut Connection,
    upload_id: &str,
    relay_claim_package_id: Option<u64>,
    now: u64,
) -> Result<(), StoreError> {
    validate_required_id(upload_id)?;
    exactly_one_row_changed(connection.execute(
        r#"
        UPDATE invite_relay_package_upload_outbox
        SET status = ?1,
            next_retry_unix_ms = NULL,
            last_error_class = NULL,
            relay_claim_package_id = COALESCE(relay_claim_package_id, ?2),
            accepted_at_unix_ms = COALESCE(accepted_at_unix_ms, ?3),
            updated_at_unix_ms = ?3
        WHERE upload_id = ?4
          AND status IN ('pending', 'publishing', 'failed-retryable', 'awaiting-recipient')
        "#,
        params![
            InviteRelayPackageUploadStatus::Accepted.as_str(),
            relay_claim_package_id.map(|value| to_i64(value, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlMarkInviteRelayPackageUploadAcceptedInConnectionWriteValue)).transpose()?,
            to_i64(now, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlMarkInviteRelayPackageUploadAcceptedInConnectionWriteNow)?,
            upload_id,
        ],
    )?)?;
    invites_record_owed_once_envelope_sent(connection, upload_id)
}

fn invites_record_owed_once_envelope_sent(
    connection: &Connection,
    upload_id: &str,
) -> Result<(), StoreError> {
    let envelope: bool = connection.query_row(
        "SELECT package_kind = 'envelope' FROM invite_relay_package_upload_outbox
          WHERE upload_id = ?1",
        params![upload_id],
        |row| row.get(0),
    )?;
    if envelope {
        crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
            connection,
            facets_crypto::AccountSealedRecordKind::Invites,
        )?;
    }
    Ok(())
}

pub(crate) fn mark_invite_relay_package_upload_failure_in_connection(
    connection: &mut Connection,
    upload_id: &str,
    failure: InviteRelayPackageUploadFailure,
    status: InviteRelayPackageUploadStatus,
    now: u64,
) -> Result<(), StoreError> {
    validate_required_id(upload_id)?;
    validate_invite_relay_package_upload_failure(&failure, status)?;
    exactly_one_row_changed(connection.execute(
        r#"
        UPDATE invite_relay_package_upload_outbox
        SET status = ?1,
            attempt_count = attempt_count + 1,
            next_retry_unix_ms = ?2,
            last_error_class = ?3,
            updated_at_unix_ms = ?4
        WHERE upload_id = ?5
          AND status IN ('pending', 'publishing', 'failed-retryable', 'awaiting-recipient')
        "#,
        params![
            status.as_str(),
            failure.next_retry_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlMarkInviteRelayPackageUploadFailureInConnectionWriteValue)).transpose()?,
            &failure.error_class,
            to_i64(now, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlMarkInviteRelayPackageUploadFailureInConnectionWriteNow)?,
            upload_id,
        ],
    )?)?;
    Ok(())
}

pub(crate) fn mark_invite_relay_package_upload_awaiting_recipient_in_connection(
    connection: &mut Connection,
    upload_id: &str,
    next_retry_unix_ms: u64,
    now: u64,
) -> Result<(), StoreError> {
    validate_required_id(upload_id)?;
    let already_awaiting: bool = connection.query_row(
        "SELECT status = 'awaiting-recipient' FROM invite_relay_package_upload_outbox
          WHERE upload_id = ?1",
        params![upload_id],
        |row| row.get(0),
    )?;
    exactly_one_row_changed(connection.execute(
        r#"
        UPDATE invite_relay_package_upload_outbox
        SET status = ?1,
            attempt_count = attempt_count + 1,
            next_retry_unix_ms = ?2,
            last_error_class = NULL,
            updated_at_unix_ms = ?3
        WHERE upload_id = ?4
          AND package_kind = 'envelope'
          AND status IN ('publishing', 'awaiting-recipient')
        "#,
        params![
            InviteRelayPackageUploadStatus::AwaitingRecipient.as_str(),
            to_i64(next_retry_unix_ms, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlMarkInviteRelayPackageUploadAwaitingRecipientInConnectionWriteNextRetryUnixMs)?,
            to_i64(now, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlMarkInviteRelayPackageUploadAwaitingRecipientInConnectionWriteNow)?,
            upload_id,
        ],
    )?)?;
    if already_awaiting {
        return Ok(());
    }
    invites_record_owed_once_envelope_sent(connection, upload_id)
}

pub(crate) fn owe_invite_relay_package_uploads_awaiting_recipient_in_connection(
    connection: &mut Connection,
    now: u64,
) -> Result<(), StoreError> {
    connection.execute(
        "UPDATE invite_relay_package_upload_outbox
            SET next_retry_unix_ms = ?1
          WHERE status = 'awaiting-recipient' AND next_retry_unix_ms > ?1",
        params![to_i64(
            now,
            crate::StoreNumericField::InviteUploadsAwaitingRecipientWriteNow
        )?],
    )?;
    Ok(())
}

pub(crate) fn list_invite_relay_package_uploads_for_invite_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Vec<StoredInviteRelayPackageUpload>, StoreError> {
    validate_required_id(invite_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT upload_id, package_kind, invite_id, recipient_claim_handle,
               inviter_display_name, package_sha256, package_bytes, status, attempt_count, next_retry_unix_ms,
               last_error_class, relay_claim_package_id, accepted_at_unix_ms,
               created_at_unix_ms, updated_at_unix_ms
        FROM invite_relay_package_upload_outbox
        WHERE invite_id = ?1
        ORDER BY created_at_unix_ms ASC, upload_id ASC
        "#,
    )?;
    let rows = statement.query_map(params![invite_id], row_to_invite_relay_package_upload)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

pub(super) fn load_invite_relay_package_upload_by_id_from_connection(
    connection: &Connection,
    upload_id: &str,
) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
    validate_required_id(upload_id)?;
    connection
        .query_row(
            r#"
            SELECT upload_id, package_kind, invite_id, recipient_claim_handle,
                   inviter_display_name, package_sha256, package_bytes, status, attempt_count, next_retry_unix_ms,
                   last_error_class, relay_claim_package_id, accepted_at_unix_ms,
                   created_at_unix_ms, updated_at_unix_ms
            FROM invite_relay_package_upload_outbox
            WHERE upload_id = ?1
            "#,
            params![upload_id],
            row_to_invite_relay_package_upload,
        )
        .optional()
        .map_err(StoreError::from)
}

pub(super) fn load_invite_relay_package_upload_by_invite_and_kind_from_connection(
    connection: &Connection,
    invite_id: &str,
    package_kind: InviteRelayPackageUploadKind,
) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError> {
    validate_required_id(invite_id)?;
    let mut statement = connection.prepare(
        r#"
            SELECT upload_id, package_kind, invite_id, recipient_claim_handle,
                   inviter_display_name, package_sha256, package_bytes, status, attempt_count,
                   next_retry_unix_ms, last_error_class, relay_claim_package_id,
                   accepted_at_unix_ms, created_at_unix_ms, updated_at_unix_ms
            FROM invite_relay_package_upload_outbox
            WHERE invite_id = ?1 AND package_kind = ?2
            ORDER BY created_at_unix_ms ASC, upload_id ASC
            LIMIT 2
            "#,
    )?;
    let mut rows = statement.query_map(
        params![invite_id, package_kind.as_str()],
        row_to_invite_relay_package_upload,
    )?;
    let first = rows.next().transpose()?;
    if rows.next().transpose()?.is_some() {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(first)
}

fn row_to_invite_relay_package_upload(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<StoredInviteRelayPackageUpload> {
    let relay_claim_package_id = row
        .get::<_, Option<i64>>("relay_claim_package_id")?
        .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlRowToInviteRelayPackageUploadReadValue))
        .transpose()
        .map_err(rusqlite::Error::from)?;
    let upload = StoredInviteRelayPackageUpload {
        upload_id: row.get("upload_id")?,
        package_kind: InviteRelayPackageUploadKind::from_label(
            row.get::<_, String>("package_kind")?.as_str(),
        )
        .map_err(rusqlite::Error::from)?,
        invite_id: row.get("invite_id")?,
        recipient_claim_handle: row.get("recipient_claim_handle")?,
        inviter_display_name: row.get("inviter_display_name")?,
        package_sha256: row.get("package_sha256")?,
        package_bytes: row.get("package_bytes")?,
        status: InviteRelayPackageUploadStatus::from_label(
            row.get::<_, String>("status")?.as_str(),
        )
        .map_err(rusqlite::Error::from)?,
        attempt_count: from_i64(row.get("attempt_count")?, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlRowToInviteRelayPackageUploadReadAttemptCount).map_err(rusqlite::Error::from)?,
        next_retry_unix_ms: row
            .get::<_, Option<i64>>("next_retry_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlRowToInviteRelayPackageUploadReadValueStep2))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        last_error_class: row.get("last_error_class")?,
        relay_claim_package_id,
        accepted_at_unix_ms: row
            .get::<_, Option<i64>>("accepted_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlRowToInviteRelayPackageUploadReadValueStep3))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        created_at_unix_ms: from_i64(row.get("created_at_unix_ms")?, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlRowToInviteRelayPackageUploadReadCreatedAtUnixMs)
            .map_err(rusqlite::Error::from)?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::InvitesInviteRelayPackageUploadSqlRowToInviteRelayPackageUploadReadUpdatedAtUnixMs)
            .map_err(rusqlite::Error::from)?,
    };
    validate_loaded_invite_relay_package_upload(upload).map_err(rusqlite::Error::from)
}

pub(super) fn invite_relay_package_upload_matches_existing(
    upload: &NewInviteRelayPackageUpload,
    existing: &StoredInviteRelayPackageUpload,
) -> bool {
    upload.package_kind == existing.package_kind
        && upload.invite_id == existing.invite_id
        && upload.recipient_claim_handle == existing.recipient_claim_handle
        && upload.inviter_display_name == existing.inviter_display_name
        && upload.package_bytes == existing.package_bytes
        && existing.package_sha256
            == facets_crypto::invite_package_sha256_hex(&upload.package_bytes)
}

pub(super) fn terminalize_invite_envelope_uploads_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    inviter_participant_id: Option<&str>,
    now: i64,
    error_class: &str,
) -> Result<(), StoreError> {
    enqueue_open_invite_seat_releases_for_ended_invites_in_connection(transaction, space_id, now)?;
    transaction.execute(
        "UPDATE invite_relay_package_upload_outbox
         SET status = 'failed-terminal',
             attempt_count = attempt_count + 1,
             next_retry_unix_ms = NULL,
             last_error_class = ?4,
             relay_claim_package_id = NULL,
             accepted_at_unix_ms = NULL,
             updated_at_unix_ms = ?1
         WHERE package_kind = 'envelope'
           AND status IN ('pending', 'publishing', 'failed-retryable', 'awaiting-recipient')
           AND EXISTS (
             SELECT 1
             FROM invite_authority AS invite
             WHERE invite.invite_id = invite_relay_package_upload_outbox.invite_id
               AND invite.space_id = ?2
               AND (?3 IS NULL OR invite.inviter_participant_id = ?3)
           )",
        params![now, space_id.as_str(), inviter_participant_id, error_class],
    )?;
    Ok(())
}

pub(super) fn enqueue_open_invite_seat_releases_for_ended_invites_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now: i64,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO invite_relay_package_upload_outbox
           (upload_id, package_kind, invite_id, recipient_claim_handle, inviter_display_name,
            package_sha256, package_bytes, status, attempt_count, next_retry_unix_ms,
            last_error_class, relay_claim_package_id, accepted_at_unix_ms,
            created_at_unix_ms, updated_at_unix_ms)
         SELECT 'open-invite-seat-release:' || envelope.invite_id, 'open-invite-seat-release',
                envelope.invite_id, NULL, NULL, envelope.package_sha256, envelope.package_bytes,
                'pending', 0, NULL, NULL, NULL, NULL, ?1, ?1
         FROM invite_relay_package_upload_outbox AS envelope
         JOIN invite_authority AS invite ON invite.invite_id = envelope.invite_id
         WHERE envelope.package_kind = 'envelope'
           AND invite.space_id = ?2
           AND invite.invite_state IN ('revoked', 'superseded', 'denied')
         ON CONFLICT(upload_id) DO NOTHING",
        params![now, space_id.as_str()],
    )?;
    Ok(())
}

pub(super) fn terminalize_cancelled_invite_envelope_upload_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    invite_id: &str,
    now: i64,
) -> Result<(), StoreError> {
    enqueue_open_invite_seat_releases_for_ended_invites_in_connection(transaction, space_id, now)?;
    transaction.execute(
        "UPDATE invite_relay_package_upload_outbox
            SET status = 'failed-terminal',
                next_retry_unix_ms = NULL,
                last_error_class = 'invite-cancelled',
                updated_at_unix_ms = ?2
          WHERE invite_id = ?1
            AND package_kind = 'envelope'
            AND status IN ('pending', 'publishing', 'failed-retryable', 'awaiting-recipient')",
        params![invite_id, now],
    )?;
    Ok(())
}

pub(crate) fn load_revoked_invite_ids_awaiting_withdrawal_from_connection(
    connection: &Connection,
    inviter_account_subject: &str,
) -> Result<Vec<String>, StoreError> {
    crate::validate_account_subject(inviter_account_subject)?;
    let mut statement = connection.prepare(
        "SELECT invite.invite_id
         FROM invite_authority AS invite
         JOIN invite_relay_package_upload_outbox AS envelope
           ON envelope.invite_id = invite.invite_id
          AND envelope.package_kind = 'envelope'
         WHERE invite.inviter_account_subject = ?1
           AND invite.invite_state = 'revoked'
           AND invite.admission_rejection_bytes IS NULL
         ORDER BY invite.updated_at_unix_ms ASC, invite.invite_id ASC",
    )?;
    let rows = statement.query_map(params![inviter_account_subject], |row| {
        row.get::<_, String>(0)
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}
