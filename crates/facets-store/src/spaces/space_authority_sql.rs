use crate::validation::required_text_is_invalid;
use facets_crypto::MAX_HEAD_ATTESTATION_ENTRIES;
use rusqlite::{
    params, Connection, Error as SqliteError, ErrorCode, OptionalExtension, Transaction,
    TransactionBehavior,
};

use crate::{
    from_i64, load_sync_authority_state_from_transaction, select_single_space_scoped_match, to_i64,
    validate_locator, validate_new_space_authority_record,
    validate_new_space_device_authority_record, validate_new_space_member_authority_record,
    validate_space_id, validate_space_scoped_snapshot_link, NewSpaceAuthorityRecord,
    NewSpaceDeviceAuthorityRecord, NewSpaceMemberAuthorityRecord, SpaceAuthorityState,
    SpaceDeviceState, SpaceMembershipState, SpaceRole, StoreError, StoredSpaceAuthorityRecord,
    StoredSpaceCapabilitySnapshot, StoredSpaceDeviceAuthorityRecord,
    StoredSpaceMemberAuthorityRecord,
};

fn map_space_device_authority_write_error(error: SqliteError) -> StoreError {
    match error {
        SqliteError::SqliteFailure(sqlite_error, _)
            if sqlite_error.code == ErrorCode::ConstraintViolation =>
        {
            StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            }
        }
        other => other.into(),
    }
}

pub(crate) fn apply_local_self_removal_authority_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    participant_id: &str,
    admitted_at_epoch: u64,
    removed_at_epoch: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    crate::validate_scope_id(scope_id)?;
    crate::validate_participant_id(participant_id)?;
    if admitted_at_epoch == 0 || removed_at_epoch <= admitted_at_epoch {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let authority_changed = transaction.execute(
        "UPDATE space_authority
         SET current_epoch = ?1,
             updated_at_unix_ms = ?2
         WHERE space_id = ?3
           AND sync_scope_id = ?4
           AND current_epoch = ?5
           AND authority_state != 'closed'",
        params![
            to_i64(removed_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteRemovedAtEpoch)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteNowUnixMs)?,
            space_id.as_str(),
            scope_id.as_str(),
            to_i64(removed_at_epoch - 1, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteRemovedAtEpoch2)?,
        ],
    )?;
    if authority_changed != 1 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let member_changed = transaction.execute(
        "UPDATE space_member_authority
         SET membership_state = 'revoked',
             revoked_at_epoch = ?1,
             updated_at_unix_ms = ?2
         WHERE space_id = ?3
           AND participant_id = ?4
           AND membership_state = 'active'
           AND granted_at_epoch <= ?5",
        params![
            to_i64(removed_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteRemovedAtEpochStep2)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteNowUnixMsStep2)?,
            space_id.as_str(),
            participant_id,
            to_i64(admitted_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteAdmittedAtEpoch)?,
        ],
    )?;
    if member_changed != 1 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let devices_changed = transaction.execute(
        "UPDATE space_device_authority
         SET device_state = 'revoked',
             revoked_at_epoch = ?1,
             updated_at_unix_ms = ?2
         WHERE space_id = ?3
           AND participant_id = ?4
           AND device_state = 'active'",
        params![
            to_i64(removed_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteRemovedAtEpochStep3)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalSelfRemovalAuthorityInTransactionWriteNowUnixMsStep3)?,
            space_id.as_str(),
            participant_id,
        ],
    )?;
    if devices_changed == 0 {
        return Err(StoreError::InvalidSpaceDeviceState);
    }
    crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
        transaction,
        facets_crypto::AccountSealedRecordKind::SpaceDirectory,
    )
}

pub(crate) fn apply_local_device_retirement_authority_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    participant_id: &str,
    device_id: &str,
    removed_at_epoch: u64,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    crate::validate_scope_id(scope_id)?;
    crate::validate_participant_id(participant_id)?;
    crate::validate_device_id(device_id)?;
    if removed_at_epoch < 2 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let authority_changed = transaction.execute(
        "UPDATE space_authority
         SET current_epoch = ?1,
             updated_at_unix_ms = ?2
         WHERE space_id = ?3
           AND sync_scope_id = ?4
           AND current_epoch = ?5
           AND authority_state != 'closed'",
        params![
            to_i64(removed_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalDeviceRetirementAuthorityInTransactionWriteRemovedAtEpoch)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalDeviceRetirementAuthorityInTransactionWriteNowUnixMs)?,
            space_id.as_str(),
            scope_id.as_str(),
            to_i64(removed_at_epoch - 1, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalDeviceRetirementAuthorityInTransactionWriteRemovedAtEpochStep2)?,
        ],
    )?;
    if authority_changed != 1 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let devices_changed = transaction.execute(
        "UPDATE space_device_authority
         SET device_state = 'revoked',
             revoked_at_epoch = ?1,
             updated_at_unix_ms = ?2
         WHERE space_id = ?3
           AND participant_id = ?4
           AND device_id = ?5
           AND device_state = 'active'",
        params![
            to_i64(removed_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalDeviceRetirementAuthorityInTransactionWriteRemovedAtEpochStep3)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlApplyLocalDeviceRetirementAuthorityInTransactionWriteNowUnixMsStep2)?,
            space_id.as_str(),
            participant_id,
            device_id,
        ],
    )?;
    if devices_changed != 1 {
        return Err(StoreError::InvalidSpaceDeviceState);
    }
    Ok(())
}

pub(crate) fn save_space_authority_record_to_connection(
    connection: &mut Connection,
    record: NewSpaceAuthorityRecord,
) -> Result<StoredSpaceAuthorityRecord, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_space_authority_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn save_space_authority_record_in_connection(
    connection: &Connection,
    record: NewSpaceAuthorityRecord,
) -> Result<StoredSpaceAuthorityRecord, StoreError> {
    validate_new_space_authority_record(&record)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceAuthorityRecordInConnectionCheckClock, prior_cause: None })?;
    let key_space_id = record.space_id.clone();
    let existing = load_space_authority_record_from_connection(connection, &key_space_id)?;
    if let Some(existing) = existing.as_ref() {
        if existing.sync_scope_id != record.sync_scope_id
            || existing.sync_stream_id != record.sync_stream_id
            || existing.accepted_epoch > record.accepted_epoch
            || existing.current_epoch > record.current_epoch
            || (matches!(
                existing.authority_state,
                SpaceAuthorityState::Revoked | SpaceAuthorityState::Closed
            ) && record.authority_state != existing.authority_state)
            || existing.last_authority_event_id.as_ref().is_some_and(|_| {
                existing.last_authority_event_id == record.last_authority_event_id
                    && (existing.accepted_epoch != record.accepted_epoch
                        || existing.current_epoch != record.current_epoch
                        || existing.authority_state != record.authority_state)
            })
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
    } else {
        let conflicting_space = connection
            .query_row(
                "SELECT space_id
                 FROM space_authority
                 WHERE sync_scope_id = ?1 AND sync_stream_id = ?2
                 LIMIT 1",
                params![record.sync_scope_id.as_str(), &record.sync_stream_id],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        if conflicting_space
            .as_deref()
            .is_some_and(|space_id| space_id != key_space_id)
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
    }
    connection.execute(
        "INSERT INTO space_authority (
            space_id,
            authority_state,
            current_epoch,
            accepted_epoch,
            sync_scope_id,
            sync_stream_id,
            last_authority_event_id,
            created_at_unix_ms,
            updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
        ON CONFLICT(space_id) DO UPDATE SET
            authority_state = excluded.authority_state,
            current_epoch = excluded.current_epoch,
            accepted_epoch = excluded.accepted_epoch,
            sync_scope_id = excluded.sync_scope_id,
            sync_stream_id = excluded.sync_stream_id,
            last_authority_event_id = excluded.last_authority_event_id,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            record.space_id.as_str(),
            record.authority_state.as_str(),
            to_i64(record.current_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceAuthorityRecordInConnectionWriteRecordCurrentEpoch)?,
            to_i64(record.accepted_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceAuthorityRecordInConnectionWriteRecordAcceptedEpoch)?,
            record.sync_scope_id.as_str(),
            record.sync_stream_id,
            record.last_authority_event_id,
            to_i64(
                existing
                    .as_ref()
                    .map_or(now_unix_ms, |stored| stored.created_at_unix_ms),
             crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceAuthorityRecordInConnectionWriteValue)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceAuthorityRecordInConnectionWriteNowUnixMs)?,
        ],
    )?;
    load_space_authority_record_from_connection(connection, &key_space_id)?.ok_or(
        StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        },
    )
}

pub(crate) fn load_space_authority_record_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    let raw = connection
        .query_row(
            "SELECT
                space_id,
                authority_state,
                current_epoch,
                accepted_epoch,
                sync_scope_id,
                sync_stream_id,
                last_authority_event_id,
                created_at_unix_ms,
                updated_at_unix_ms
            FROM space_authority
            WHERE space_id = ?1",
            params![space_id.as_str()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, Option<String>>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                ))
            },
        )
        .optional()?;
    raw.map(stored_space_authority_from_raw).transpose()
}

pub(crate) fn load_space_authority_record_by_sync_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSpaceAuthorityRecord>, StoreError> {
    validate_locator(scope_id, stream_id)?;
    let matches =
        load_space_authority_records_by_sync_from_connection(connection, scope_id, stream_id)?;
    select_single_space_scoped_match(
        matches,
        None,
        StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        },
        |record| &record.space_id,
    )
}

pub(crate) fn list_space_authority_records_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredSpaceAuthorityRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT
            space_id,
            authority_state,
            current_epoch,
            accepted_epoch,
            sync_scope_id,
            sync_stream_id,
            last_authority_event_id,
            created_at_unix_ms,
            updated_at_unix_ms
        FROM space_authority
        ORDER BY space_id ASC",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, i64>(7)?,
            row.get::<_, i64>(8)?,
        ))
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_authority_from_raw)
        .collect()
}

fn load_space_authority_records_by_sync_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Vec<StoredSpaceAuthorityRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT
            space_id,
            authority_state,
            current_epoch,
            accepted_epoch,
            sync_scope_id,
            sync_stream_id,
            last_authority_event_id,
            created_at_unix_ms,
            updated_at_unix_ms
        FROM space_authority
        WHERE sync_scope_id = ?1 AND sync_stream_id = ?2",
    )?;
    let rows = statement.query_map(params![scope_id.as_str(), stream_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, i64>(7)?,
            row.get::<_, i64>(8)?,
        ))
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_authority_from_raw)
        .collect()
}

pub(crate) fn save_space_member_authority_record_to_connection(
    connection: &mut Connection,
    record: NewSpaceMemberAuthorityRecord,
) -> Result<StoredSpaceMemberAuthorityRecord, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_space_member_authority_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn save_space_member_authority_record_in_connection(
    connection: &Connection,
    record: NewSpaceMemberAuthorityRecord,
) -> Result<StoredSpaceMemberAuthorityRecord, StoreError> {
    validate_new_space_member_authority_record(&record)?;
    if record.membership_state == SpaceMembershipState::Active {
        crate::reject_admission_to_closed_space(connection, Some(&record.space_id), None)?;
    }
    let authority = load_space_authority_record_from_connection(connection, &record.space_id)?
        .ok_or(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        })?;
    if record.granted_at_epoch > authority.current_epoch
        || record
            .publish_denied_at_epoch
            .is_some_and(|denied_at_epoch| denied_at_epoch > authority.current_epoch)
        || record
            .revoked_at_epoch
            .is_some_and(|revoked_at_epoch| revoked_at_epoch > authority.current_epoch)
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    if record.role == SpaceRole::Owner && record.membership_state == SpaceMembershipState::Active {
        let another_owner = connection.query_row(
            "SELECT EXISTS(SELECT 1 FROM space_member_authority
             WHERE space_id = ?1 AND participant_id != ?2
             AND role_label = 'owner' AND membership_state = 'active')",
            params![record.space_id.as_str(), record.participant_id],
            |row| row.get::<_, bool>(0),
        )?;
        if another_owner {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
    }
    let key_space_id = record.space_id.clone();
    let key_participant_id = record.participant_id.clone();
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionCheckClock, prior_cause: None })?;
    let existing = load_space_member_authority_record_from_connection(
        connection,
        &key_space_id,
        &key_participant_id,
    )?;
    let seat_freed = record.membership_state == SpaceMembershipState::Revoked
        && existing
            .as_ref()
            .is_some_and(|stored| stored.membership_state == SpaceMembershipState::Active);
    if let Some(existing) = existing.as_ref() {
        if existing.account_subject != record.account_subject
            || existing.granted_at_epoch > record.granted_at_epoch
            || (existing.membership_state == SpaceMembershipState::Revoked
                && existing.granted_at_epoch != record.granted_at_epoch)
            || (existing.membership_state == SpaceMembershipState::Revoked
                && existing.publish_denied_at_epoch != record.publish_denied_at_epoch)
            || (existing.membership_state == SpaceMembershipState::Revoked
                && existing.revoked_at_epoch != record.revoked_at_epoch)
            || (existing.membership_state == SpaceMembershipState::Revoked
                && record.membership_state != SpaceMembershipState::Revoked)
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
    }
    connection.execute(
        "INSERT INTO space_member_authority (
            space_id,
            participant_id,
            account_subject,
            role_label,
            membership_state,
            granted_at_epoch,
            publish_denied_at_epoch,
            revoked_at_epoch,
            pre_admitted_until_unix_ms,
            accepted_at_unix_ms,
            created_at_unix_ms,
            updated_at_unix_ms,
            pre_admitted_invited_email
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
        ON CONFLICT(space_id, participant_id) DO UPDATE SET
            account_subject = excluded.account_subject,
            role_label = excluded.role_label,
            membership_state = excluded.membership_state,
            granted_at_epoch = excluded.granted_at_epoch,
            publish_denied_at_epoch = excluded.publish_denied_at_epoch,
            revoked_at_epoch = excluded.revoked_at_epoch,
            pre_admitted_until_unix_ms = excluded.pre_admitted_until_unix_ms,
            accepted_at_unix_ms = excluded.accepted_at_unix_ms,
            updated_at_unix_ms = excluded.updated_at_unix_ms,
            pre_admitted_invited_email = excluded.pre_admitted_invited_email",
        params![
            record.space_id.as_str(),
            record.participant_id,
            record.account_subject,
            record.role.as_str(),
            record.membership_state.as_str(),
            to_i64(record.granted_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionWriteRecordGrantedAtEpoch)?,
            record.publish_denied_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionWriteValue2)).transpose()?,
            record.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionWriteValue3)).transpose()?,
            (record.membership_state == SpaceMembershipState::Active
                && record.revoked_at_epoch.is_none())
            .then(|| {
                existing
                    .as_ref()
                    .and_then(|stored| stored.pre_admitted_until_unix_ms)
            })
            .flatten()
            .map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionWriteValue4))
            .transpose()?,
            existing
                .as_ref()
                .and_then(|stored| stored.accepted_at_unix_ms)
                .map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionWriteValue4Step2))
                .transpose()?,
            to_i64(
                existing
                    .as_ref()
                    .map_or(now_unix_ms, |stored| stored.created_at_unix_ms),
             crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionWriteValue)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceMemberAuthorityRecordInConnectionWriteNowUnixMs)?,
            (record.membership_state == SpaceMembershipState::Active
                && record.revoked_at_epoch.is_none())
            .then(|| {
                existing
                    .as_ref()
                    .and_then(|stored| stored.pre_admitted_invited_email.clone())
            })
            .flatten(),
        ],
    )?;
    if seat_freed {
        crate::invites::release_seat_waiting_admissions_in_connection(
            connection,
            Some(&key_space_id),
            now_unix_ms,
        )?;
    }
    load_space_member_authority_record_from_connection(
        connection,
        &key_space_id,
        &key_participant_id,
    )?
    .ok_or(StoreError::InvalidSpaceAuthorityState {
        cause: crate::StoreSpaceAuthorityCause::Direct,
    })
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) fn forget_space_member_projection_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    crate::validate_participant_id(participant_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "DELETE FROM space_device_authority WHERE space_id = ?1 AND participant_id = ?2",
        params![space_id.as_str(), participant_id],
    )?;
    transaction.execute(
        "DELETE FROM space_member_authority WHERE space_id = ?1 AND participant_id = ?2",
        params![space_id.as_str(), participant_id],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn record_pre_admitted_space_member_deadline_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    pre_admitted_until_unix_ms: u64,
    invited_email: Option<&str>,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    crate::validate_participant_id(participant_id)?;
    let settled_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SpacesSpaceAuthoritySqlRecordPreAdmittedSpaceMemberDeadlineInConnectionCheckClock, prior_cause: None })?;
    if pre_admitted_until_unix_ms == 0
        || pre_admitted_until_unix_ms.saturating_sub(settled_at_unix_ms)
            > crate::PENDING_EMAIL_INVITE_EXPIRY_MS
        || invited_email.is_some_and(|email| !valid_pre_admitted_invited_email(email))
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let updated = connection.execute(
        "UPDATE space_member_authority
            SET pre_admitted_until_unix_ms = ?1, updated_at_unix_ms = ?2,
                pre_admitted_invited_email = ?5
          WHERE space_id = ?3
            AND participant_id = ?4
            AND membership_state = 'active'
            AND revoked_at_epoch IS NULL
            AND accepted_at_unix_ms IS NULL",
        params![
            to_i64(pre_admitted_until_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlRecordPreAdmittedSpaceMemberDeadlineInConnectionWritePreAdmittedUntilUnixMs)?,
            to_i64(settled_at_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlRecordPreAdmittedSpaceMemberDeadlineInConnectionWriteSettledAtUnixMs)?,
            space_id.as_str(),
            participant_id,
            invited_email,
        ],
    )?;
    Ok(updated > 0)
}

pub(crate) fn settle_pre_admitted_space_member_acceptance_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    crate::validate_participant_id(participant_id)?;
    if now_unix_ms == 0 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let accepted = transaction.execute(
        "UPDATE space_member_authority
            SET accepted_at_unix_ms = COALESCE(accepted_at_unix_ms, ?1),
                pre_admitted_until_unix_ms = NULL,
                updated_at_unix_ms = ?1
          WHERE space_id = ?2
            AND participant_id = ?3
            AND membership_state = 'active'
            AND revoked_at_epoch IS NULL",
        params![to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlSettlePreAdmittedSpaceMemberAcceptanceToConnectionWriteNowUnixMs)?, space_id.as_str(), participant_id],
    )?;
    if accepted == 0 {
        transaction.commit()?;
        return Ok(false);
    }
    crate::invites::settle_pre_admitted_invite_as_claimed_for_participant_in_transaction(
        &transaction,
        space_id,
        participant_id,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(true)
}

pub(crate) fn unaccepted_pre_admitted_seat_sql(member: &str) -> String {
    format!(
        "{member}.membership_state = 'active'
         AND {member}.revoked_at_epoch IS NULL
         AND {member}.accepted_at_unix_ms IS NULL
         AND {member}.pre_admitted_until_unix_ms IS NOT NULL"
    )
}

pub(crate) fn invite_holds_unaccepted_pre_admitted_seat_sql(invite: &str) -> String {
    format!(
        "EXISTS (
           SELECT 1 FROM space_member_authority AS seat
            WHERE seat.space_id = {invite}.space_id
              AND seat.participant_id = {invite}.claimed_by_participant_id
              AND {unaccepted})",
        unaccepted = unaccepted_pre_admitted_seat_sql("seat")
    )
}

pub(crate) fn load_space_member_authority_record_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
) -> Result<Option<StoredSpaceMemberAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    crate::validate_participant_id(participant_id)?;
    let raw = connection
        .query_row(
            "SELECT
                space_id,
                participant_id,
                account_subject,
                role_label,
                membership_state,
                granted_at_epoch,
                publish_denied_at_epoch,
                revoked_at_epoch,
                pre_admitted_until_unix_ms,
                accepted_at_unix_ms,
                created_at_unix_ms,
                updated_at_unix_ms,
                pre_admitted_invited_email
            FROM space_member_authority
            WHERE space_id = ?1 AND participant_id = ?2",
            params![space_id.as_str(), participant_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, i64>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<i64>>(7)?,
                    row.get::<_, Option<i64>>(8)?,
                    row.get::<_, Option<i64>>(9)?,
                    row.get::<_, i64>(10)?,
                    row.get::<_, i64>(11)?,
                    row.get::<_, Option<String>>(12)?,
                ))
            },
        )
        .optional()?;
    raw.map(stored_space_member_from_raw).transpose()
}

pub(crate) fn load_space_member_authority_records_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredSpaceMemberAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        "SELECT
            space_id,
            participant_id,
            account_subject,
            role_label,
            membership_state,
            granted_at_epoch,
            publish_denied_at_epoch,
            revoked_at_epoch,
            pre_admitted_until_unix_ms,
            accepted_at_unix_ms,
            created_at_unix_ms,
            updated_at_unix_ms,
            pre_admitted_invited_email
        FROM space_member_authority
        WHERE space_id = ?1
        ORDER BY participant_id ASC",
    )?;
    let rows = statement.query_map(params![space_id.as_str()], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, i64>(5)?,
            row.get::<_, Option<i64>>(6)?,
            row.get::<_, Option<i64>>(7)?,
            row.get::<_, Option<i64>>(8)?,
            row.get::<_, Option<i64>>(9)?,
            row.get::<_, i64>(10)?,
            row.get::<_, i64>(11)?,
            row.get::<_, Option<String>>(12)?,
        ))
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_member_from_raw)
        .collect()
}

pub(crate) fn save_space_device_authority_record_to_connection(
    connection: &mut Connection,
    record: NewSpaceDeviceAuthorityRecord,
) -> Result<StoredSpaceDeviceAuthorityRecord, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_space_device_authority_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

fn reject_space_device_authority_beyond_attestation_cap(
    connection: &Transaction<'_>,
    record: &NewSpaceDeviceAuthorityRecord,
) -> Result<(), StoreError> {
    if record.device_state != SpaceDeviceState::Active {
        return Ok(());
    }
    let other_active_devices = connection.query_row(
        "SELECT COUNT(DISTINCT device_id)
         FROM space_device_authority
         WHERE space_id = ?1
           AND device_state = ?2
           AND device_id <> ?3",
        params![
            record.space_id.as_str(),
            SpaceDeviceState::Active.as_str(),
            &record.device_id
        ],
        |row| row.get::<_, i64>(0),
    )?;
    let active_devices = from_i64(other_active_devices, crate::StoreNumericField::SpacesSpaceAuthoritySqlRejectSpaceDeviceAuthorityBeyondAttestationCapReadOtherActiveDevices)?.saturating_add(1);
    if usize::try_from(active_devices).is_ok_and(|count| count <= MAX_HEAD_ATTESTATION_ENTRIES) {
        return Ok(());
    }
    Err(StoreError::HeadAttestationCoverageExceeded)
}

pub(crate) fn save_space_device_authority_record_in_connection(
    connection: &Transaction<'_>,
    record: NewSpaceDeviceAuthorityRecord,
) -> Result<StoredSpaceDeviceAuthorityRecord, StoreError> {
    validate_new_space_device_authority_record(&record)?;
    if record.device_state == SpaceDeviceState::Active {
        crate::reject_admission_to_closed_space(connection, Some(&record.space_id), None)?;
    }
    let authority = load_space_authority_record_from_connection(connection, &record.space_id)?
        .ok_or(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        })?;
    if record.admitted_at_epoch > authority.current_epoch
        || record
            .revoked_at_epoch
            .is_some_and(|revoked_at_epoch| revoked_at_epoch > authority.current_epoch)
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let member = load_space_member_authority_record_from_connection(
        connection,
        &record.space_id,
        &record.participant_id,
    )?
    .ok_or(StoreError::InvalidSpaceAuthorityState {
        cause: crate::StoreSpaceAuthorityCause::Direct,
    })?;
    if member.account_subject != record.account_subject
        || member.granted_at_epoch > record.admitted_at_epoch
        || member
            .revoked_at_epoch
            .is_some_and(|revoked_at_epoch| revoked_at_epoch <= record.admitted_at_epoch)
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let key_space_id = record.space_id.clone();
    let key_participant_id = record.participant_id.clone();
    let key_device_id = record.device_id.clone();
    let key_admitted_at_epoch = record.admitted_at_epoch;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceDeviceAuthorityRecordInConnectionCheckClock, prior_cause: None })?;
    let existing = load_space_device_authority_grant_from_connection(
        connection,
        &key_space_id,
        &key_participant_id,
        &key_device_id,
        key_admitted_at_epoch,
    )?;
    let historical_identity = connection
        .query_row(
            "SELECT account_subject, device_binding_id
             FROM space_device_authority
             WHERE space_id = ?1
               AND device_id = ?2
             LIMIT 1",
            params![record.space_id.as_str(), &record.device_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?)),
        )
        .optional()?;
    if let Some((account_subject, device_binding_id)) = historical_identity {
        if account_subject != record.account_subject
            || device_binding_id != record.device_binding_id
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
    }
    let key_package_bytes = match existing.as_ref() {
        Some(existing) if existing.key_package_bytes.is_empty() => record.key_package_bytes.clone(),
        Some(existing)
            if record.key_package_bytes.is_empty()
                || existing.key_package_bytes == record.key_package_bytes =>
        {
            existing.key_package_bytes.clone()
        }
        Some(_) => {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            })
        }
        None => record.key_package_bytes.clone(),
    };
    if let Some(existing) = existing.as_ref() {
        if existing.account_subject != record.account_subject
            || existing.device_binding_id != record.device_binding_id
            || existing.signing_public_key != record.signing_public_key
            || (existing.device_state == SpaceDeviceState::Revoked
                && existing.revoked_at_epoch != record.revoked_at_epoch)
            || (existing.device_state == SpaceDeviceState::Revoked
                && record.device_state != SpaceDeviceState::Revoked)
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
    }
    reject_space_device_authority_beyond_attestation_cap(connection, &record)?;
    connection
        .execute(
            "INSERT INTO space_device_authority (
            space_id,
            participant_id,
            device_id,
            account_subject,
            device_binding_id,
            signing_public_key,
            key_package_bytes,
            device_state,
            admitted_at_epoch,
            revoked_at_epoch,
            created_at_unix_ms,
            updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(space_id, participant_id, device_id, admitted_at_epoch) DO UPDATE SET
            account_subject = excluded.account_subject,
            device_binding_id = excluded.device_binding_id,
            key_package_bytes = excluded.key_package_bytes,
            device_state = excluded.device_state,
            revoked_at_epoch = excluded.revoked_at_epoch,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
            params![
                record.space_id.as_str(),
                record.participant_id,
                record.device_id,
                record.account_subject,
                record.device_binding_id,
                record.signing_public_key,
                key_package_bytes,
                record.device_state.as_str(),
                to_i64(record.admitted_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceDeviceAuthorityRecordInConnectionWriteAdmittedAtEpoch)?,
                record.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceDeviceAuthorityRecordInConnectionWriteValue2)).transpose()?,
                to_i64(
                    existing
                        .as_ref()
                        .map_or(now_unix_ms, |stored| stored.created_at_unix_ms),
                 crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceDeviceAuthorityRecordInConnectionWriteValue)?,
                to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceAuthoritySqlSaveSpaceDeviceAuthorityRecordInConnectionWriteNowUnixMs)?,
            ],
        )
        .map_err(map_space_device_authority_write_error)?;
    load_space_device_authority_grant_from_connection(
        connection,
        &key_space_id,
        &key_participant_id,
        &key_device_id,
        key_admitted_at_epoch,
    )?
    .ok_or(StoreError::InvalidSpaceAuthorityState {
        cause: crate::StoreSpaceAuthorityCause::Direct,
    })
}

pub(crate) fn load_space_device_authority_record_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    device_id: &str,
) -> Result<Option<StoredSpaceDeviceAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    crate::validate_device_id(device_id)?;
    let raw = connection
        .query_row(
            "SELECT
                space_id,
                participant_id,
                device_id,
                account_subject,
                device_binding_id,
                signing_public_key,
                key_package_bytes,
                device_state,
                admitted_at_epoch,
                revoked_at_epoch,
                created_at_unix_ms,
                updated_at_unix_ms
            FROM space_device_authority
            WHERE space_id = ?1 AND device_id = ?2
            ORDER BY admitted_at_epoch DESC, participant_id DESC
            LIMIT 1",
            params![space_id.as_str(), device_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Vec<u8>>(5)?,
                    row.get::<_, Vec<u8>>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, Option<i64>>(9)?,
                    row.get::<_, i64>(10)?,
                    row.get::<_, i64>(11)?,
                ))
            },
        )
        .optional()?;
    raw.map(stored_space_device_from_raw).transpose()
}

pub(crate) fn load_space_device_authority_grant_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    device_id: &str,
    admitted_at_epoch: u64,
) -> Result<Option<StoredSpaceDeviceAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    if required_text_is_invalid(participant_id)
        || required_text_is_invalid(device_id)
        || admitted_at_epoch == 0
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let raw = connection
        .query_row(
            "SELECT
                space_id,
                participant_id,
                device_id,
                account_subject,
                device_binding_id,
                signing_public_key,
                key_package_bytes,
                device_state,
                admitted_at_epoch,
                revoked_at_epoch,
                created_at_unix_ms,
                updated_at_unix_ms
            FROM space_device_authority
            WHERE space_id = ?1
              AND participant_id = ?2
              AND device_id = ?3
              AND admitted_at_epoch = ?4",
            params![
                space_id.as_str(),
                participant_id,
                device_id,
                to_i64(admitted_at_epoch, crate::StoreNumericField::SpacesSpaceAuthoritySqlLoadSpaceDeviceAuthorityGrantFromConnectionWriteAdmittedAtEpoch)?,
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, Vec<u8>>(5)?,
                    row.get::<_, Vec<u8>>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, Option<i64>>(9)?,
                    row.get::<_, i64>(10)?,
                    row.get::<_, i64>(11)?,
                ))
            },
        )
        .optional()?;
    raw.map(stored_space_device_from_raw).transpose()
}

pub(crate) fn load_space_device_authority_records_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredSpaceDeviceAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        "SELECT
            space_id,
            participant_id,
            device_id,
            account_subject,
            device_binding_id,
            signing_public_key,
            key_package_bytes,
            device_state,
            admitted_at_epoch,
            revoked_at_epoch,
            created_at_unix_ms,
            updated_at_unix_ms
        FROM space_device_authority
        WHERE space_id = ?1
        ORDER BY device_id ASC, admitted_at_epoch ASC, participant_id ASC",
    )?;
    let rows = statement.query_map(params![space_id.as_str()], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, Vec<u8>>(5)?,
            row.get::<_, Vec<u8>>(6)?,
            row.get::<_, String>(7)?,
            row.get::<_, i64>(8)?,
            row.get::<_, Option<i64>>(9)?,
            row.get::<_, i64>(10)?,
            row.get::<_, i64>(11)?,
        ))
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_device_from_raw)
        .collect()
}

pub(crate) fn load_space_capability_snapshot_from_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceCapabilitySnapshot>, StoreError> {
    let transaction = connection.transaction()?;
    let Some(authority) = load_space_authority_record_from_connection(&transaction, space_id)?
    else {
        transaction.commit()?;
        return Ok(None);
    };
    let members = load_space_member_authority_records_from_connection(&transaction, space_id)?;
    let devices = load_space_device_authority_records_from_connection(&transaction, space_id)?;
    let snapshot = StoredSpaceCapabilitySnapshot {
        authority,
        members,
        devices,
    };
    snapshot.validate_invariants()?;
    transaction.commit()?;
    Ok(Some(snapshot))
}

pub(crate) fn load_space_capability_snapshot_by_sync_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSpaceCapabilitySnapshot>, StoreError> {
    let transaction = connection.transaction()?;
    let Some(authority) =
        load_space_authority_record_by_sync_from_connection(&transaction, scope_id, stream_id)?
    else {
        transaction.commit()?;
        return Ok(None);
    };
    let members =
        load_space_member_authority_records_from_connection(&transaction, &authority.space_id)?;
    let devices =
        load_space_device_authority_records_from_connection(&transaction, &authority.space_id)?;
    let snapshot = StoredSpaceCapabilitySnapshot {
        authority,
        members,
        devices,
    };
    let linked_sync_authority =
        load_sync_authority_state_from_transaction(&transaction, scope_id, stream_id)?;
    validate_space_scoped_snapshot_link(&snapshot, linked_sync_authority.as_ref())?;
    transaction.commit()?;
    Ok(Some(snapshot))
}

fn stored_space_authority_from_raw(
    raw: (
        String,
        String,
        i64,
        i64,
        String,
        String,
        Option<String>,
        i64,
        i64,
    ),
) -> Result<StoredSpaceAuthorityRecord, StoreError> {
    let current_epoch = from_i64(
        raw.2,
        crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceAuthorityFromRawReadRaw2,
    )?;
    let accepted_epoch = from_i64(
        raw.3,
        crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceAuthorityFromRawReadRaw3,
    )?;
    if current_epoch == 0 || accepted_epoch == 0 || current_epoch < accepted_epoch {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(StoredSpaceAuthorityRecord {
        space_id: raw.0.into(),
        authority_state: SpaceAuthorityState::from_str(raw.1.as_str())?,
        current_epoch,
        accepted_epoch,
        sync_scope_id: raw.4.into(),
        sync_stream_id: raw.5,
        last_authority_event_id: raw.6,
        created_at_unix_ms: from_i64(
            raw.7,
            crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceAuthorityFromRawReadRaw7,
        )?,
        updated_at_unix_ms: from_i64(
            raw.8,
            crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceAuthorityFromRawReadRaw8,
        )?,
    })
}

type RawSpaceMemberRow = (
    String,
    String,
    String,
    String,
    String,
    i64,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    i64,
    i64,
    Option<String>,
);

fn stored_space_member_from_raw(
    raw: RawSpaceMemberRow,
) -> Result<StoredSpaceMemberAuthorityRecord, StoreError> {
    let role = crate::space_role_from_str(raw.3.as_str())?;
    let membership_state = SpaceMembershipState::from_str(raw.4.as_str())?;
    let granted_at_epoch = from_i64(
        raw.5,
        crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceMemberFromRawReadRaw5,
    )?;
    let publish_denied_at_epoch = raw
        .6
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceMemberFromRawReadValue,
            )
        })
        .transpose()?;
    let revoked_at_epoch = raw
        .7
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceMemberFromRawReadValue2,
            )
        })
        .transpose()?;
    let pre_admitted_until_unix_ms = raw
        .8
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceMemberFromRawReadValue3,
            )
        })
        .transpose()?;
    let accepted_at_unix_ms = raw
        .9
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceMemberFromRawReadValue4,
            )
        })
        .transpose()?;
    if granted_at_epoch == 0
        || accepted_at_unix_ms.is_some_and(|accepted| accepted == 0)
        || pre_admitted_until_unix_ms
            .is_some_and(|deadline| deadline == 0 || revoked_at_epoch.is_some())
        || raw
            .12
            .as_deref()
            .is_some_and(|email| !valid_pre_admitted_invited_email(email))
        || matches!(membership_state, SpaceMembershipState::Active) && revoked_at_epoch.is_some()
        || matches!(membership_state, SpaceMembershipState::Revoked)
            && revoked_at_epoch.is_none_or(|epoch| epoch < granted_at_epoch)
        || !crate::space_member_publish_denial_is_valid(
            role,
            granted_at_epoch,
            publish_denied_at_epoch,
            revoked_at_epoch,
        )
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(StoredSpaceMemberAuthorityRecord {
        space_id: raw.0.into(),
        participant_id: raw.1,
        account_subject: raw.2,
        role,
        membership_state,
        granted_at_epoch,
        publish_denied_at_epoch,
        revoked_at_epoch,
        pre_admitted_until_unix_ms,
        accepted_at_unix_ms,
        created_at_unix_ms: from_i64(
            raw.10,
            crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceMemberFromRawReadRaw10,
        )?,
        updated_at_unix_ms: from_i64(
            raw.11,
            crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceMemberFromRawReadRaw11,
        )?,
        pre_admitted_invited_email: raw.12,
    })
}

fn valid_pre_admitted_invited_email(email: &str) -> bool {
    email.len() <= crate::MAX_MEMBER_VERIFIED_EMAIL_UTF8_BYTES
        && email.trim() == email
        && email.contains('@')
        && !email.chars().any(char::is_control)
}

fn stored_space_device_from_raw(
    raw: (
        String,
        String,
        String,
        String,
        String,
        Vec<u8>,
        Vec<u8>,
        String,
        i64,
        Option<i64>,
        i64,
        i64,
    ),
) -> Result<StoredSpaceDeviceAuthorityRecord, StoreError> {
    let device_state = SpaceDeviceState::from_str(raw.7.as_str())?;
    let admitted_at_epoch = from_i64(
        raw.8,
        crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceDeviceFromRawReadRaw8,
    )?;
    let revoked_at_epoch = raw
        .9
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceDeviceFromRawReadValue,
            )
        })
        .transpose()?;
    if admitted_at_epoch == 0
        || raw.5.is_empty()
        || matches!(device_state, SpaceDeviceState::Active) && revoked_at_epoch.is_some()
        || matches!(device_state, SpaceDeviceState::Revoked)
            && revoked_at_epoch.is_none_or(|epoch| epoch < admitted_at_epoch)
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(StoredSpaceDeviceAuthorityRecord {
        space_id: raw.0.into(),
        participant_id: raw.1,
        device_id: raw.2,
        account_subject: raw.3,
        device_binding_id: raw.4,
        signing_public_key: raw.5,
        key_package_bytes: raw.6,
        device_state,
        admitted_at_epoch,
        revoked_at_epoch,
        created_at_unix_ms: from_i64(
            raw.10,
            crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceDeviceFromRawReadRaw10,
        )?,
        updated_at_unix_ms: from_i64(
            raw.11,
            crate::StoreNumericField::SpacesSpaceAuthoritySqlStoredSpaceDeviceFromRawReadRaw11,
        )?,
    })
}

pub(crate) fn purge_space_commit_evidence_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_mls_processed_commit_evidence WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn purge_space_authority_rows_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_participant_authority WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_device_authority WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    crate::delete_sync_stream_authority_for_scope_in_connection(
        transaction,
        &facets_sync::ScopeId::for_space(space_id),
    )?;
    transaction.execute(
        "DELETE FROM sync_mls_group_epochs WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_keying_epochs WHERE scope_id = ?1",
        params![space_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn purge_fresh_rejoin_authority_rows_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_participant_authority WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_device_authority WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_mls_group_epochs WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    transaction.execute(
        "DELETE FROM sync_keying_epochs WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    crate::delete_sync_stream_authority_for_scope_in_connection(transaction, scope_id)?;
    Ok(())
}

pub(crate) fn purge_surface_stream_authority_rows_in_transaction(
    transaction: &Transaction<'_>,
    binding: &crate::NewSurfaceBinding,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM sync_keying_epochs WHERE scope_id = ?1 AND stream_id = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    crate::delete_sync_stream_authority_in_connection(
        transaction,
        &binding.scope_id,
        &binding.stream_id,
    )?;
    transaction.execute(
        "DELETE FROM sync_participant_authority WHERE scope_id = ?1 AND stream_id = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    transaction.execute(
        "DELETE FROM sync_device_authority WHERE scope_id = ?1 AND stream_id = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    transaction.execute(
        "DELETE FROM vault_workspace_grants WHERE scope_id = ?1 AND stream_id = ?2",
        params![binding.scope_id.as_str(), &binding.stream_id],
    )?;
    Ok(())
}
