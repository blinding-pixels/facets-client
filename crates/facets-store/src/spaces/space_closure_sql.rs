use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::{to_i64, LocalSpaceClosureTransition, SpaceClosureOutcome, StoreError};

pub(crate) fn apply_local_space_closure_in_transaction(
    transaction: &Transaction<'_>,
    transition: &LocalSpaceClosureTransition,
    now_unix_ms: u64,
) -> Result<SpaceClosureOutcome, StoreError> {
    if crate::close_space_authority_in_transaction(transaction, transition, now_unix_ms)?
        == SpaceClosureOutcome::AlreadyClosed
    {
        return Ok(SpaceClosureOutcome::AlreadyClosed);
    }
    crate::discard_unpublishable_space_work_in_transaction(
        transaction,
        &transition.space_id,
        &transition.scope_id,
        &crate::unpublished_logical_update_groups_in_transaction(
            transaction,
            &transition.scope_id,
            false,
        )?,
    )?;
    crate::delete_unacknowledged_sync_outbox_for_scope_in_transaction(
        transaction,
        &transition.scope_id,
    )?;
    crate::revoke_pending_invites_and_terminalize_envelope_uploads_in_transaction(
        transaction,
        &transition.space_id,
        None,
        now_unix_ms,
        "space-closed",
    )?;
    crate::delete_closed_space_mls_epochs_in_transaction(transaction, &transition.scope_id)?;
    Ok(SpaceClosureOutcome::Applied)
}

pub(crate) fn reject_space_mutation_for_closure(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    let state = connection.query_row(
        "SELECT authority_state, EXISTS(SELECT 1 FROM space_membership_reconciliation_outbox job
         WHERE job.space_id = authority.space_id AND job.operation = 'close-space')
         FROM space_authority authority WHERE space_id = ?1",
        params![space_id.as_str()], |row| Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?)),
    ).optional()?;
    match state {
        Some((state, _)) if state == "closed" => Err(StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::SpaceClosed,
            cause: crate::StoreSyncGateCause::Direct,
        }),
        Some((_, true)) => Err(StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::SpaceClosing,
            cause: crate::StoreSyncGateCause::Direct,
        }),
        _ => Ok(()),
    }
}

pub(crate) fn reject_scope_mutation_for_space_closure(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    let space_id = connection
        .query_row(
            "SELECT space_id FROM space_authority WHERE sync_scope_id = ?1",
            params![scope_id.as_str()],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    if let Some(space_id) = space_id {
        reject_space_mutation_for_closure(
            connection,
            &facets_sync::SpaceId::from(space_id.as_str()),
        )?;
    }
    Ok(())
}

pub(crate) fn reject_admission_to_closed_space(
    connection: &Connection,
    space_id: Option<&facets_sync::SpaceId>,
    scope_id: Option<&facets_sync::ScopeId>,
) -> Result<(), StoreError> {
    if space_id.is_none() && scope_id.is_none() {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    if let Some(space_id) = space_id {
        crate::validate_space_id(space_id)?;
    }
    if let Some(scope_id) = scope_id {
        crate::validate_scope_id(scope_id)?;
    }
    let closed = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM space_authority
         WHERE (space_id = ?1 OR sync_scope_id = ?2) AND authority_state = 'closed')",
        params![
            space_id.map(facets_sync::SpaceId::as_str),
            scope_id.map(facets_sync::ScopeId::as_str)
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if closed {
        return Err(StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::SpaceClosed,
            cause: crate::StoreSyncGateCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn next_scope_closed_notice_from_connection(
    connection: &Connection,
    owner_account_id: &str,
) -> Result<Option<crate::StoredScopeClosedNotice>, StoreError> {
    Ok(connection
        .query_row(
            "SELECT space_id, sync_scope_id, current_epoch, closure_commit_identity,
         closure_notice_bytes, closure_notice_retry_unix_ms, closure_notice_attempt_count
         FROM space_authority WHERE authority_state = 'closed'
         AND closure_owner_account_id = ?1 AND closure_commit_identity IS NOT NULL
         AND closure_evidence IS NOT NULL AND closure_notice_acknowledged = 0
         AND closure_notice_retry_unix_ms IS NOT NULL
         ORDER BY closure_notice_retry_unix_ms, space_id LIMIT 1",
            params![owner_account_id],
            |row| {
                let identity: String = row.get(3)?;
                Ok(crate::StoredScopeClosedNotice {
                    space_id: row.get::<_, String>(0).map(Into::into)?,
                    envelope: facets_crypto::ScopeClosedNotice {
                        version: 1,
                        scope_id: row.get(1)?,
                        closure_epoch: row.get(2)?,
                        client_mutation_id: format!("scope-closed:{identity}"),
                        commit_identity: identity,
                    },
                    signed_bytes: row.get(4)?,
                    next_retry_unix_ms: row.get(5)?,
                    attempt_count: row.get(6)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn next_due_scope_closed_notice_from_connection(
    connection: &Connection,
    owner_account_id: &str,
    now_unix_ms: u64,
) -> Result<Option<crate::StoredScopeClosedNotice>, StoreError> {
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SpacesSpaceClosureSqlNextDueNoticeWriteNow,
    )?;
    Ok(connection
        .query_row(
            &format!(
                "SELECT space_id, sync_scope_id, current_epoch, closure_commit_identity,
         closure_notice_bytes, closure_notice_retry_unix_ms, closure_notice_attempt_count
         FROM space_authority WHERE authority_state = 'closed'
         AND closure_owner_account_id = ?1 AND closure_commit_identity IS NOT NULL
         AND closure_evidence IS NOT NULL AND closure_notice_acknowledged = 0
         AND closure_notice_retry_unix_ms IS NOT NULL
         AND {due} <= ?2
         ORDER BY closure_notice_retry_unix_ms, space_id LIMIT 1",
                due = crate::sync::space_closure_notice_due_at("space_authority", "?2", "0")
            ),
            params![owner_account_id, now],
            |row| {
                let identity: String = row.get(3)?;
                Ok(crate::StoredScopeClosedNotice {
                    space_id: row.get::<_, String>(0).map(Into::into)?,
                    envelope: facets_crypto::ScopeClosedNotice {
                        version: 1,
                        scope_id: row.get(1)?,
                        closure_epoch: row.get(2)?,
                        client_mutation_id: format!("scope-closed:{identity}"),
                        commit_identity: identity,
                    },
                    signed_bytes: row.get(4)?,
                    next_retry_unix_ms: row.get(5)?,
                    attempt_count: row.get(6)?,
                })
            },
        )
        .optional()?)
}

pub(crate) fn store_scope_closed_notice_to_connection(
    connection: &Connection,
    owner_account_id: &str,
    space_id: &facets_sync::SpaceId,
    bytes: &[u8],
) -> Result<(), StoreError> {
    let signed: facets_crypto::SignedScopeClosedNotice =
        serde_json::from_slice(bytes).map_err(|error| StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::ClosureNoticeDecode(error.classify()),
        })?;
    facets_crypto::verify_scope_closed_notice(&signed)
        .map_err(StoreError::InvalidSpaceAuthorityStateScopeClosedNotice)?;
    let changed = connection.execute(
        "UPDATE space_authority SET closure_notice_bytes = ?1
         WHERE space_id = ?2 AND closure_owner_account_id = ?3 AND authority_state = 'closed'
         AND sync_scope_id = ?4 AND current_epoch = ?5 AND closure_commit_identity = ?6
         AND closure_evidence IS NOT NULL AND (closure_notice_bytes IS NULL OR closure_notice_bytes = ?1)",
        params![bytes, space_id.as_str(), owner_account_id, signed.envelope.scope_id.as_str(),
            to_i64(signed.envelope.closure_epoch, crate::StoreNumericField::SpacesSpaceClosureSqlStoreScopeClosedNoticeToConnectionWriteSignedEnvelopeClosureEpoch)?, signed.envelope.commit_identity],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn settle_scope_closed_notice_to_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    bytes: &[u8],
    settlement: crate::ScopeClosedNoticeSettlement,
) -> Result<(), StoreError> {
    let (acknowledged, retry_unix_ms) = match settlement {
        crate::ScopeClosedNoticeSettlement::Delivered => (true, None),
        crate::ScopeClosedNoticeSettlement::RetryAt(at) => (
            false,
            Some(to_i64(
                at,
                crate::StoreNumericField::SpacesSpaceClosureSqlSettleScopeClosedNoticeToConnectionWriteAt,
            )?),
        ),
    };
    let changed = connection.execute(
        "UPDATE space_authority SET closure_notice_acknowledged = MAX(closure_notice_acknowledged, ?1),
         closure_notice_attempt_count = closure_notice_attempt_count + CASE
             WHEN closure_notice_acknowledged = 0 AND closure_notice_retry_unix_ms IS NOT NULL AND ?2 IS NOT NULL THEN 1
             ELSE 0 END,
         closure_notice_retry_unix_ms = CASE
             WHEN closure_notice_acknowledged = 0 AND closure_notice_retry_unix_ms IS NOT NULL THEN ?2
             ELSE NULL END
         WHERE space_id = ?3 AND authority_state = 'closed' AND closure_notice_bytes = ?4",
        params![acknowledged, retry_unix_ms, space_id.as_str(), bytes],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn close_space_authority_in_transaction(
    transaction: &Transaction<'_>,
    transition: &LocalSpaceClosureTransition,
    now_unix_ms: u64,
) -> Result<SpaceClosureOutcome, StoreError> {
    crate::validate_space_id(&transition.space_id)?;
    crate::validate_scope_id(&transition.scope_id)?;
    crate::validate_vault_id(&transition.vault_id)?;
    let epoch = i64::try_from(transition.closed_at_epoch).map_err(
        |std::num::TryFromIntError { .. }| StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        },
    )?;
    let state = transaction
        .query_row(
            "SELECT authority_state FROM space_authority
         WHERE space_id = ?1 AND sync_scope_id = ?2 AND current_epoch = ?3",
            params![
                transition.space_id.as_str(),
                transition.scope_id.as_str(),
                epoch
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        })?;
    if state == "closed" {
        return Ok(SpaceClosureOutcome::AlreadyClosed);
    }
    let admission_at_or_after_closure = transaction.query_row(
        "SELECT EXISTS(
            SELECT 1 FROM space_member_authority
            WHERE space_id = ?1 AND membership_state = 'active' AND granted_at_epoch >= ?2
         ) OR EXISTS(
            SELECT 1 FROM space_device_authority
            WHERE space_id = ?1 AND device_state = 'active' AND admitted_at_epoch >= ?2
         )",
        params![transition.space_id.as_str(), epoch],
        |row| row.get::<_, bool>(0),
    )?;
    if admission_at_or_after_closure {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let active_owner_count = transaction.query_row(
        "SELECT COUNT(*) FROM space_member_authority
         WHERE space_id = ?1 AND role_label = 'owner'
         AND granted_at_epoch < ?2 AND (revoked_at_epoch IS NULL OR revoked_at_epoch >= ?2)",
        params![transition.space_id.as_str(), epoch],
        |row| row.get::<_, i64>(0),
    )?;
    if active_owner_count != 1 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::SpacesSpaceClosureSqlCloseSpaceAuthorityInTransactionWriteNowUnixMs,
    )?;
    transaction.execute(
        "UPDATE space_authority SET authority_state = 'closed', updated_at_unix_ms = ?1
         WHERE space_id = ?2",
        params![now, transition.space_id.as_str()],
    )?;
    transaction.execute(
        "UPDATE space_authority SET
         closure_owner_account_id = (SELECT account_subject FROM space_member_authority WHERE space_id = ?1 AND role_label = 'owner' AND granted_at_epoch < ?3 AND (revoked_at_epoch IS NULL OR revoked_at_epoch >= ?3)),
         closure_commit_identity = (SELECT commit_sha256 FROM sync_mls_processed_commit_evidence WHERE scope_id = ?2 AND stream_id = space_authority.sync_stream_id AND epoch = ?3 AND authenticated_closure_marker IS NOT NULL),
         closure_evidence = (SELECT authenticated_closure_marker FROM sync_mls_processed_commit_evidence WHERE scope_id = ?2 AND stream_id = space_authority.sync_stream_id AND epoch = ?3),
         closure_notice_retry_unix_ms = ?4
         WHERE space_id = ?1",
        params![transition.space_id.as_str(), transition.scope_id.as_str(), epoch, now],
    )?;
    transaction.execute(
        "UPDATE space_member_authority
         SET membership_state = 'revoked', revoked_at_epoch = ?1,
             pre_admitted_until_unix_ms = NULL, updated_at_unix_ms = ?2
         WHERE space_id = ?3 AND membership_state = 'active'",
        params![epoch, now, transition.space_id.as_str()],
    )?;
    transaction.execute(
        "UPDATE space_device_authority
         SET device_state = 'revoked', revoked_at_epoch = ?1, updated_at_unix_ms = ?2
         WHERE space_id = ?3 AND device_state = 'active'",
        params![epoch, now, transition.space_id.as_str()],
    )?;
    crate::revoke_space_grants_for_scope_in_transaction(
        transaction,
        &transition.vault_id,
        &transition.scope_id,
        now_unix_ms,
    )?;
    Ok(SpaceClosureOutcome::Applied)
}

pub(crate) fn delete_closed_space_mls_epochs_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_mls_group_epochs WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    Ok(())
}
