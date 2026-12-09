use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, Transaction};

use crate::{
    from_i64, to_i64, validate_file_id, validate_revision_id, validate_scope_id, validate_space_id,
    StoreError,
};
use crate::{
    FileAccessSessionKind, FileAccessSessionState, FileAuthorityState, FileRestoreState,
    NewFileAccessSession, NewFileAuthorityRecord, NewFileRestoreRecord, StoredFileAccessSession,
    StoredFileAuthorityRecord, StoredFileRestoreRecord,
};

pub(crate) fn upsert_file_authority_record_to_connection(
    connection: &mut Connection,
    record: NewFileAuthorityRecord,
) -> Result<StoredFileAuthorityRecord, StoreError> {
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesAuthoritySqlUpsertFileAuthorityRecordToConnectionCheckClock, prior_cause: None })?;
    let record =
        if load_file_authority_record_from_connection(&transaction, &record.file_id)?.is_some() {
            record
        } else {
            let space_grant = crate::load_space_grant_record_from_connection(
                &transaction,
                &record.vault_id,
                &record.scope_id,
                &record.stream_id,
            )?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })?;
            NewFileAuthorityRecord {
                accepted_epoch: space_grant.accepted_epoch,
                ..record
            }
        };
    let stored = upsert_file_authority_record_in_transaction(&transaction, record, now_unix_ms)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn update_file_authority_record_if_current_to_connection(
    connection: &mut Connection,
    record: NewFileAuthorityRecord,
    expected_state: FileAuthorityState,
    expected_updated_at_unix_ms: u64,
) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
    let transaction = connection.transaction()?;
    let updated = update_file_authority_record_if_current_in_transaction(
        &transaction,
        record,
        expected_state,
        expected_updated_at_unix_ms,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesAuthoritySqlUpdateFileAuthorityRecordIfCurrentToConnectionCheckClock, prior_cause: None })?,
    )?;
    transaction.commit()?;
    Ok(updated)
}

pub(crate) fn rotate_file_authority_records_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    previous_epoch: u64,
    next_epoch: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE file_authority_state SET accepted_epoch = ?1 \
         WHERE scope_id = ?2 AND accepted_epoch = ?3",
        params![
            to_i64(
                next_epoch,
                crate::StoreNumericField::FilesAuthoritySqlRotateFileAuthorityRecordsInTransactionWriteNextEpoch
            )?,
            scope_id.as_str(),
            to_i64(
                previous_epoch,
                crate::StoreNumericField::FilesAuthoritySqlRotateFileAuthorityRecordsInTransactionWritePreviousEpoch
            )?
        ],
    )?;
    Ok(())
}

pub(crate) fn rebind_file_authority_record_after_backup_recovery_to_connection(
    connection: &mut Connection,
    expected: &StoredFileAuthorityRecord,
    replacement_device_binding_id: &str,
    recovery_epoch: u64,
) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
    validate_non_empty(replacement_device_binding_id)?;
    if expected.device_binding_id == replacement_device_binding_id
        && expected.accepted_epoch == recovery_epoch
    {
        return load_file_authority_record_from_connection(connection, &expected.file_id)
            .map(|stored| stored.filter(|stored| stored == expected));
    }
    if !expected.allows_backup_recovery_rebind()
        || replacement_device_binding_id == expected.device_binding_id
        || recovery_epoch <= expected.accepted_epoch
    {
        return Err(StoreError::InvalidFileAuthorityState);
    }

    let transaction = connection.transaction()?;
    let updated = transaction.execute(
        r#"
        UPDATE file_authority_state
        SET device_binding_id = ?1,
            accepted_epoch = ?2,
            updated_at_unix_ms = ?3
        WHERE file_id = ?4
          AND revision_id = ?5
          AND vault_id = ?6
          AND account_subject = ?7
          AND device_binding_id = ?8
          AND space_id = ?9
          AND scope_id = ?10
          AND stream_id = ?11
          AND accepted_epoch = ?12
          AND authority_state = ?13
          AND cleanup_reason IS ?14
          AND updated_at_unix_ms = ?15
        "#,
        params![
            replacement_device_binding_id,
            to_i64(recovery_epoch, crate::StoreNumericField::FilesAuthoritySqlRebindFileAuthorityRecordAfterBackupRecoveryToConnectionWriteRecoveryEpoch)?,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesAuthoritySqlRebindFileAuthorityRecordAfterBackupRecoveryToConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::FilesAuthoritySqlRebindFileAuthorityRecordAfterBackupRecoveryToConnectionWriteValue)?,
            &expected.file_id,
            &expected.revision_id,
            &expected.vault_id,
            &expected.account_subject,
            &expected.device_binding_id,
            expected.space_id.as_str(),
            expected.scope_id.as_str(),
            &expected.stream_id,
            to_i64(expected.accepted_epoch, crate::StoreNumericField::FilesAuthoritySqlRebindFileAuthorityRecordAfterBackupRecoveryToConnectionWriteExpectedAcceptedEpoch)?,
            file_authority_state_to_sql(expected.authority_state),
            expected.cleanup_reason.as_deref(),
            to_i64(expected.updated_at_unix_ms, crate::StoreNumericField::FilesAuthoritySqlRebindFileAuthorityRecordAfterBackupRecoveryToConnectionWriteExpectedUpdatedAtUnixMs)?,
        ],
    )?;
    let rebound = if updated == 0 {
        None
    } else {
        load_file_authority_record_from_connection(&transaction, &expected.file_id)?
    };
    transaction.commit()?;
    Ok(rebound)
}

pub(crate) fn load_file_authority_record_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
    validate_file_id(file_id)?;

    let mut statement = connection.prepare(
        r#"
        SELECT
          file_id,
          revision_id,
          vault_id,
          account_subject,
          device_binding_id,
          space_id,
          scope_id,
          stream_id,
          accepted_epoch,
          authority_state,
          cleanup_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM file_authority_state
        WHERE file_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![file_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    Ok(Some(StoredFileAuthorityRecord {
        file_id: row.get("file_id")?,
        revision_id: row.get("revision_id")?,
        vault_id: row.get("vault_id")?,
        account_subject: row.get("account_subject")?,
        device_binding_id: row.get("device_binding_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
        stream_id: row.get("stream_id")?,
        accepted_epoch: from_i64(
            row.get("accepted_epoch")?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileAuthorityRecordFromConnectionReadAcceptedEpoch,
        )?,
        authority_state: file_authority_state_from_sql(&row.get::<_, String>("authority_state")?)?,
        cleanup_reason: row.get("cleanup_reason")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileAuthorityRecordFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileAuthorityRecordFromConnectionReadUpdatedAtUnixMs,
        )?,
    }))
}

pub(crate) fn list_file_records_from_connection<T>(
    connection: &Connection,
    sql: &'static str,
    load: impl Fn(&Connection, &str) -> Result<Option<T>, StoreError>,
    missing: crate::StoreInvariantFailure,
) -> Result<Vec<T>, StoreError> {
    let mut statement = connection.prepare(sql)?;
    let mut rows = statement.query([])?;
    let mut ids = Vec::new();
    while let Some(row) = rows.next()? {
        ids.push(row.get::<_, String>(0)?);
    }

    ids.into_iter()
        .map(|id| load(connection, &id)?.ok_or(StoreError::InvariantViolation(missing)))
        .collect()
}

pub(crate) fn list_file_authority_records_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileAuthorityRecord>, StoreError> {
    list_file_records_from_connection(
        connection,
        r#"
        SELECT file_id
        FROM file_authority_state
        ORDER BY file_id ASC
        "#,
        load_file_authority_record_from_connection,
        crate::StoreInvariantFailure::FileAuthorityMissingDuringList,
    )
}

pub(crate) fn upsert_file_access_session_to_connection(
    connection: &mut Connection,
    session: NewFileAccessSession,
) -> Result<StoredFileAccessSession, StoreError> {
    validate_file_access_session(&session)?;

    let transaction = connection.transaction()?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesAuthoritySqlUpsertFileAccessSessionToConnectionCheckClock, prior_cause: None })?;
    let created_at_unix_ms =
        load_file_access_session_from_connection(&transaction, &session.session_id)?
            .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);

    transaction.execute(
        r#"
        INSERT INTO file_access_sessions (
          session_id,
          file_id,
          revision_id,
          scope_id,
          session_kind,
          session_state,
          relative_artifact_path,
          closure_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(session_id) DO UPDATE SET
          file_id = excluded.file_id,
          revision_id = excluded.revision_id,
          scope_id = excluded.scope_id,
          session_kind = excluded.session_kind,
          session_state = excluded.session_state,
          relative_artifact_path = excluded.relative_artifact_path,
          closure_reason = excluded.closure_reason,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &session.session_id,
            &session.file_id,
            &session.revision_id,
            session.scope_id.as_str(),
            file_access_session_kind_to_sql(session.session_kind),
            file_access_session_state_to_sql(session.session_state),
            &session.relative_artifact_path,
            &session.closure_reason,
            to_i64(
                created_at_unix_ms,
                crate::StoreNumericField::FilesAuthoritySqlUpsertFileAccessSessionToConnectionWriteCreatedAtUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesAuthoritySqlUpsertFileAccessSessionToConnectionWriteNowUnixMs
            )?,
        ],
    )?;
    let stored = load_file_access_session_from_connection(&transaction, &session.session_id)?
        .ok_or({
            StoreError::InvariantViolation(
                crate::StoreInvariantFailure::FileAccessSessionVanishedAfterUpsert,
            )
        })?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn load_file_access_session_from_connection(
    connection: &Connection,
    session_id: &str,
) -> Result<Option<StoredFileAccessSession>, StoreError> {
    validate_non_empty(session_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT
          session_id,
          file_id,
          revision_id,
          scope_id,
          session_kind,
          session_state,
          relative_artifact_path,
          closure_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM file_access_sessions
        WHERE session_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![session_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    Ok(Some(StoredFileAccessSession {
        session_id: row.get("session_id")?,
        file_id: row.get("file_id")?,
        revision_id: row.get("revision_id")?,
        scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
        session_kind: file_access_session_kind_from_sql(&row.get::<_, String>("session_kind")?)?,
        session_state: file_access_session_state_from_sql(&row.get::<_, String>("session_state")?)?,
        relative_artifact_path: row.get("relative_artifact_path")?,
        closure_reason: row.get("closure_reason")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileAccessSessionFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileAccessSessionFromConnectionReadUpdatedAtUnixMs,
        )?,
    }))
}

pub(crate) fn list_file_access_sessions_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileAccessSession>, StoreError> {
    list_file_records_from_connection(
        connection,
        r#"
        SELECT session_id
        FROM file_access_sessions
        ORDER BY session_id ASC
        "#,
        load_file_access_session_from_connection,
        crate::StoreInvariantFailure::FileAccessSessionMissingDuringList,
    )
}

pub(crate) fn delete_file_access_session_from_connection(
    connection: &mut Connection,
    session_id: &str,
) -> Result<(), StoreError> {
    validate_non_empty(session_id)?;
    connection.execute(
        "DELETE FROM file_access_sessions WHERE session_id = ?1",
        params![session_id],
    )?;
    Ok(())
}

pub(crate) fn upsert_file_restore_record_to_connection(
    connection: &mut Connection,
    record: NewFileRestoreRecord,
) -> Result<StoredFileRestoreRecord, StoreError> {
    let transaction = connection.transaction()?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesAuthoritySqlUpsertFileRestoreRecordToConnectionCheckClock, prior_cause: None })?;
    let stored = upsert_file_restore_record_in_transaction(&transaction, record, now_unix_ms)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn load_file_restore_record_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Option<StoredFileRestoreRecord>, StoreError> {
    validate_file_id(file_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT
          file_id,
          revision_id,
          restore_reference,
          vault_id,
          account_subject,
          device_binding_id,
          space_id,
          scope_id,
          stream_id,
          accepted_epoch,
          restore_state,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM file_restore_state
        WHERE file_id = ?1
        "#,
    )?;
    let mut rows = statement.query(params![file_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };

    Ok(Some(StoredFileRestoreRecord {
        file_id: row.get("file_id")?,
        revision_id: row.get("revision_id")?,
        restore_reference: row.get("restore_reference")?,
        vault_id: row
            .get::<_, Option<String>>("vault_id")?
            .ok_or(StoreError::InvalidFileAuthorityState)?,
        account_subject: row
            .get::<_, Option<String>>("account_subject")?
            .ok_or(StoreError::InvalidFileAuthorityState)?,
        device_binding_id: row
            .get::<_, Option<String>>("device_binding_id")?
            .ok_or(StoreError::InvalidFileAuthorityState)?,
        space_id: (row
            .get::<_, Option<String>>("space_id")?
            .ok_or(StoreError::InvalidFileAuthorityState)?)
        .into(),
        scope_id: (row
            .get::<_, Option<String>>("scope_id")?
            .ok_or(StoreError::InvalidFileAuthorityState)?)
        .into(),
        stream_id: row
            .get::<_, Option<String>>("stream_id")?
            .ok_or(StoreError::InvalidFileAuthorityState)?,
        accepted_epoch: from_i64(
            row.get::<_, Option<i64>>("accepted_epoch")?
                .ok_or(StoreError::InvalidFileAuthorityState)?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileRestoreRecordFromConnectionReadValue,
        )?,
        restore_state: file_restore_state_from_sql(&row.get::<_, String>("restore_state")?)?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileRestoreRecordFromConnectionReadCreatedAtUnixMs,
        )?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesAuthoritySqlLoadFileRestoreRecordFromConnectionReadUpdatedAtUnixMs,
        )?,
    }))
}

pub(crate) fn list_file_restore_records_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileRestoreRecord>, StoreError> {
    list_file_records_from_connection(
        connection,
        r#"
        SELECT file_id
        FROM file_restore_state
        ORDER BY file_id ASC
        "#,
        load_file_restore_record_from_connection,
        crate::StoreInvariantFailure::FileRestoreStateMissingDuringList,
    )
}

pub(crate) fn delete_file_restore_record_from_connection(
    connection: &mut Connection,
    file_id: &str,
) -> Result<(), StoreError> {
    validate_file_id(file_id)?;
    connection.execute(
        "DELETE FROM file_restore_state WHERE file_id = ?1",
        params![file_id],
    )?;
    Ok(())
}

fn validate_file_authority_record(record: &NewFileAuthorityRecord) -> Result<(), StoreError> {
    validate_file_id(&record.file_id)?;
    validate_revision_id(&record.revision_id)?;
    validate_non_empty(&record.vault_id)?;
    validate_non_empty(&record.account_subject)?;
    validate_non_empty(&record.device_binding_id)?;
    validate_space_id(&record.space_id)?;
    validate_scope_id(&record.scope_id)?;
    validate_non_empty(&record.stream_id)?;
    if record.accepted_epoch == 0 {
        return Err(StoreError::InvalidFileAuthorityState);
    }
    Ok(())
}

pub(crate) fn upsert_file_authority_record_in_transaction(
    transaction: &Transaction<'_>,
    record: NewFileAuthorityRecord,
    now_unix_ms: u64,
) -> Result<StoredFileAuthorityRecord, StoreError> {
    validate_file_authority_record(&record)?;

    let existing = load_file_authority_record_from_connection(transaction, &record.file_id)?;
    if existing.as_ref().is_some_and(|stored| {
        stored.revision_id != record.revision_id
            || stored.vault_id != record.vault_id
            || stored.account_subject != record.account_subject
            || stored.device_binding_id != record.device_binding_id
            || stored.space_id != record.space_id
            || stored.scope_id != record.scope_id
            || stored.stream_id != record.stream_id
            || stored.accepted_epoch != record.accepted_epoch
            || (record.authority_state == FileAuthorityState::Active
                && matches!(
                    stored.authority_state,
                    FileAuthorityState::WorkspaceGrantRevoked
                        | FileAuthorityState::MemberRevoked
                        | FileAuthorityState::DeviceRevoked
                        | FileAuthorityState::RestorePendingRevalidation
                ))
    }) {
        return Err(StoreError::InvalidFileAuthorityState);
    }
    let created_at_unix_ms = existing.map_or(now_unix_ms, |stored| stored.created_at_unix_ms);

    transaction.execute(
        r#"
        INSERT INTO file_authority_state (
          file_id,
          revision_id,
          vault_id,
          account_subject,
          device_binding_id,
          space_id,
          scope_id,
          stream_id,
          accepted_epoch,
          authority_state,
          cleanup_reason,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
        ON CONFLICT(file_id) DO UPDATE SET
          revision_id = excluded.revision_id,
          vault_id = excluded.vault_id,
          account_subject = excluded.account_subject,
          device_binding_id = excluded.device_binding_id,
          space_id = excluded.space_id,
          scope_id = excluded.scope_id,
          stream_id = excluded.stream_id,
          accepted_epoch = excluded.accepted_epoch,
          authority_state = excluded.authority_state,
          cleanup_reason = excluded.cleanup_reason,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &record.file_id,
            &record.revision_id,
            &record.vault_id,
            &record.account_subject,
            &record.device_binding_id,
            record.space_id.as_str(),
            record.scope_id.as_str(),
            &record.stream_id,
            to_i64(record.accepted_epoch, crate::StoreNumericField::FilesAuthoritySqlUpsertFileAuthorityRecordInTransactionWriteExpectedAcceptedEpoch)?,
            file_authority_state_to_sql(record.authority_state),
            &record.cleanup_reason,
            to_i64(created_at_unix_ms, crate::StoreNumericField::FilesAuthoritySqlUpsertFileAuthorityRecordInTransactionWriteCreatedAtUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesAuthoritySqlUpsertFileAuthorityRecordInTransactionWriteNowUnixMs)?,
        ],
    )?;
    load_file_authority_record_from_connection(transaction, &record.file_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileAuthorityVanishedAfterUpsert,
        )
    })
}

pub(crate) fn update_file_authority_record_if_current_in_transaction(
    transaction: &Transaction<'_>,
    record: NewFileAuthorityRecord,
    expected_state: FileAuthorityState,
    expected_updated_at_unix_ms: u64,
    now_unix_ms: u64,
) -> Result<Option<StoredFileAuthorityRecord>, StoreError> {
    validate_file_authority_record(&record)?;
    let updated = transaction.execute(
        r#"
        UPDATE file_authority_state
        SET authority_state = ?10,
            cleanup_reason = ?11,
            updated_at_unix_ms = ?12
        WHERE file_id = ?1
          AND revision_id = ?2
          AND vault_id = ?3
          AND account_subject = ?4
          AND device_binding_id = ?5
          AND space_id = ?6
          AND scope_id = ?7
          AND stream_id = ?8
          AND accepted_epoch = ?9
          AND authority_state = ?13
          AND updated_at_unix_ms = ?14
        "#,
        params![
            &record.file_id,
            &record.revision_id,
            &record.vault_id,
            &record.account_subject,
            &record.device_binding_id,
            record.space_id.as_str(),
            record.scope_id.as_str(),
            &record.stream_id,
            to_i64(record.accepted_epoch, crate::StoreNumericField::FilesAuthoritySqlUpdateFileAuthorityRecordIfCurrentInTransactionWriteExpectedAcceptedEpoch)?,
            file_authority_state_to_sql(record.authority_state),
            &record.cleanup_reason,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesAuthoritySqlUpdateFileAuthorityRecordIfCurrentInTransactionWriteNowUnixMs)?,
            file_authority_state_to_sql(expected_state),
            to_i64(expected_updated_at_unix_ms, crate::StoreNumericField::FilesAuthoritySqlUpdateFileAuthorityRecordIfCurrentInTransactionWriteExpectedUpdatedAtUnixMs)?,
        ],
    )?;
    if updated == 0 {
        return Ok(None);
    }
    load_file_authority_record_from_connection(transaction, &record.file_id)
}

fn validate_file_access_session(session: &NewFileAccessSession) -> Result<(), StoreError> {
    validate_non_empty(&session.session_id)?;
    validate_file_id(&session.file_id)?;
    validate_revision_id(&session.revision_id)?;
    validate_scope_id(&session.scope_id)?;
    validate_relative_artifact_path(&session.relative_artifact_path)?;
    Ok(())
}

fn validate_file_restore_record(record: &NewFileRestoreRecord) -> Result<(), StoreError> {
    validate_file_id(&record.file_id)?;
    validate_revision_id(&record.revision_id)?;
    validate_non_empty(&record.restore_reference)?;
    validate_non_empty(&record.vault_id)?;
    validate_non_empty(&record.account_subject)?;
    validate_non_empty(&record.device_binding_id)?;
    validate_space_id(&record.space_id)?;
    validate_scope_id(&record.scope_id)?;
    validate_non_empty(&record.stream_id)?;
    if record.accepted_epoch == 0 {
        return Err(StoreError::InvalidFileAuthorityState);
    }
    Ok(())
}

fn upsert_file_restore_record_in_transaction(
    transaction: &Transaction<'_>,
    record: NewFileRestoreRecord,
    now_unix_ms: u64,
) -> Result<StoredFileRestoreRecord, StoreError> {
    validate_file_restore_record(&record)?;

    let created_at_unix_ms =
        load_file_restore_record_from_connection(transaction, &record.file_id)?
            .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);
    transaction.execute(
        r#"
        INSERT INTO file_restore_state (
          file_id,
          revision_id,
          restore_reference,
          vault_id,
          account_subject,
          device_binding_id,
          space_id,
          scope_id,
          stream_id,
          accepted_epoch,
          restore_state,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)
        ON CONFLICT(file_id) DO UPDATE SET
          revision_id = excluded.revision_id,
          restore_reference = excluded.restore_reference,
          vault_id = excluded.vault_id,
          account_subject = excluded.account_subject,
          device_binding_id = excluded.device_binding_id,
          space_id = excluded.space_id,
          scope_id = excluded.scope_id,
          stream_id = excluded.stream_id,
          accepted_epoch = excluded.accepted_epoch,
          restore_state = excluded.restore_state,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &record.file_id,
            &record.revision_id,
            &record.restore_reference,
            &record.vault_id,
            &record.account_subject,
            &record.device_binding_id,
            record.space_id.as_str(),
            record.scope_id.as_str(),
            &record.stream_id,
            to_i64(record.accepted_epoch, crate::StoreNumericField::FilesAuthoritySqlUpsertFileRestoreRecordInTransactionWriteExpectedAcceptedEpoch)?,
            file_restore_state_to_sql(record.restore_state),
            to_i64(created_at_unix_ms, crate::StoreNumericField::FilesAuthoritySqlUpsertFileRestoreRecordInTransactionWriteCreatedAtUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesAuthoritySqlUpsertFileRestoreRecordInTransactionWriteNowUnixMs)?,
        ],
    )?;
    load_file_restore_record_from_connection(transaction, &record.file_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileRestoreStateVanishedAfterUpsert,
        )
    })
}

fn validate_non_empty(value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value) {
        return Err(StoreError::InvalidFileAuthorityState);
    }
    Ok(())
}

fn validate_relative_artifact_path(value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value)
        || value.starts_with('/')
        || value.starts_with('\\')
        || value.contains('\\')
        || value.contains("..")
        || value.split('/').any(|segment| {
            let trimmed = segment.trim();
            trimmed.is_empty() || trimmed == "."
        })
    {
        return Err(StoreError::InvalidFileAuthorityState);
    }
    Ok(())
}

pub(crate) fn file_authority_state_to_sql(state: FileAuthorityState) -> &'static str {
    match state {
        FileAuthorityState::Active => "active",
        FileAuthorityState::CleanupPending => "cleanup_pending",
        FileAuthorityState::UnlockRequired => "unlock_required",
        FileAuthorityState::WorkspaceGrantRevoked => "workspace_grant_revoked",
        FileAuthorityState::MemberRevoked => "member_revoked",
        FileAuthorityState::DeviceRevoked => "device_revoked",
        FileAuthorityState::ProviderUnavailable => "provider_unavailable",
        FileAuthorityState::RestorePendingRevalidation => "restore_pending_revalidation",
    }
}

fn file_authority_state_from_sql(value: &str) -> Result<FileAuthorityState, StoreError> {
    match value {
        "active" => Ok(FileAuthorityState::Active),
        "cleanup_pending" => Ok(FileAuthorityState::CleanupPending),
        "unlock_required" => Ok(FileAuthorityState::UnlockRequired),
        "workspace_grant_revoked" => Ok(FileAuthorityState::WorkspaceGrantRevoked),
        "member_revoked" => Ok(FileAuthorityState::MemberRevoked),
        "device_revoked" => Ok(FileAuthorityState::DeviceRevoked),
        "provider_unavailable" => Ok(FileAuthorityState::ProviderUnavailable),
        "restore_pending_revalidation" => Ok(FileAuthorityState::RestorePendingRevalidation),
        _ => Err(StoreError::InvalidFileAuthorityState),
    }
}

fn file_access_session_kind_to_sql(kind: FileAccessSessionKind) -> &'static str {
    match kind {
        FileAccessSessionKind::Materialization => "materialization",
        FileAccessSessionKind::FileProvider => "file_provider",
    }
}

fn file_access_session_kind_from_sql(value: &str) -> Result<FileAccessSessionKind, StoreError> {
    match value {
        "materialization" => Ok(FileAccessSessionKind::Materialization),
        "file_provider" => Ok(FileAccessSessionKind::FileProvider),
        _ => Err(StoreError::InvalidFileAuthorityState),
    }
}

fn file_access_session_state_to_sql(state: FileAccessSessionState) -> &'static str {
    match state {
        FileAccessSessionState::Active => "active",
        FileAccessSessionState::CleanupPending => "cleanup_pending",
        FileAccessSessionState::Closed => "closed",
    }
}

fn file_access_session_state_from_sql(value: &str) -> Result<FileAccessSessionState, StoreError> {
    match value {
        "active" => Ok(FileAccessSessionState::Active),
        "cleanup_pending" => Ok(FileAccessSessionState::CleanupPending),
        "closed" => Ok(FileAccessSessionState::Closed),
        _ => Err(StoreError::InvalidFileAuthorityState),
    }
}

fn file_restore_state_to_sql(state: FileRestoreState) -> &'static str {
    match state {
        FileRestoreState::RestoreHold => "restore_hold",
        FileRestoreState::PendingRevalidation => "pending_revalidation",
    }
}

fn file_restore_state_from_sql(value: &str) -> Result<FileRestoreState, StoreError> {
    match value {
        "restore_hold" => Ok(FileRestoreState::RestoreHold),
        "pending_revalidation" => Ok(FileRestoreState::PendingRevalidation),
        _ => Err(StoreError::InvalidFileAuthorityState),
    }
}
