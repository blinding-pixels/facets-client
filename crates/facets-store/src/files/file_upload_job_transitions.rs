use rusqlite::{params, Connection, Transaction};

use crate::{
    bind_file_manifest_preview_object_id_in_connection,
    bind_file_manifest_revision_object_id_in_connection, file_upload_job_state_to_sql,
    load_file_manifest_row_from_connection, load_file_upload_job_from_connection, to_i64,
    validate_file_id, validate_file_upload_job, validate_revision_id, FileRevisionRendition,
    FileUploadJobState, NewFileTreeObjectBinding, NewFileUploadJob, StoreError,
    StoredFileUploadJob,
};

const INGEST_ABANDON_PENDING_REASON: &str = "local-ingest-abandon-pending";

pub(crate) fn update_file_upload_job_if_current_to_connection(
    connection: &mut Connection,
    job: NewFileUploadJob,
    expected_state: FileUploadJobState,
    expected_updated_at_unix_ms: u64,
) -> Result<Option<StoredFileUploadJob>, StoreError> {
    let transaction = connection.transaction()?;
    let updated = update_file_upload_job_if_current_in_transaction(
        &transaction,
        &job,
        expected_state,
        expected_updated_at_unix_ms,
    )?;
    transaction.commit()?;
    Ok(updated)
}

pub(crate) fn complete_file_upload_with_object_binding_to_connection(
    connection: &mut Connection,
    job: NewFileUploadJob,
    revision_object_id: &str,
    expected_state: FileUploadJobState,
    expected_updated_at_unix_ms: u64,
    binding: Option<NewFileTreeObjectBinding>,
) -> Result<crate::FileTreeCommit<Option<StoredFileUploadJob>>, StoreError> {
    if job.state != FileUploadJobState::Completed {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if binding
        .as_ref()
        .is_some_and(|binding| binding.sync_publish.0.scope_id != job.scope_id)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction =
        connection.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let updated = update_file_upload_job_if_current_in_transaction(
        &transaction,
        &job,
        expected_state,
        expected_updated_at_unix_ms,
    )?;
    let stored = match updated {
        Some(stored) => stored,
        None => {
            let Some(stored) = load_file_upload_job_from_connection(&transaction, &job.job_id)?
            else {
                transaction.commit()?;
                return Ok(crate::FileTreeCommit::Committed(None));
            };
            if !completed_upload_job_matches(&stored, &job) {
                transaction.commit()?;
                return Ok(crate::FileTreeCommit::Committed(None));
            }
            stored
        }
    };
    match job.rendition {
        FileRevisionRendition::Original => bind_file_manifest_revision_object_id_in_connection(
            &transaction,
            &job.file_id,
            &job.revision_id,
            &job.scope_id,
            revision_object_id,
        )?,
        FileRevisionRendition::Preview => {
            if binding.is_some() {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
            bind_file_manifest_preview_object_id_in_connection(
                &transaction,
                &job.file_id,
                &job.revision_id,
                &job.scope_id,
                revision_object_id,
            )?
        }
    };
    if let Some(NewFileTreeObjectBinding {
        operation,
        sync_publish: (update, outbox_item, basis),
    }) = binding
    {
        let crate::FileTreeCommit::Committed((_, stored_outbox)) =
            crate::append_file_tree_operation_with_sync_publish_in_transaction(
                &transaction,
                operation,
                update,
                outbox_item,
                basis,
            )?
        else {
            return Ok(crate::FileTreeCommit::BasisMoved);
        };
        crate::sync::document_file_references::insert_sync_outbox_file_links_in_transaction(
            &transaction,
            stored_outbox.outbox_id,
            &[crate::SyncOutboxFileLink {
                file_id: job.file_id.clone(),
                kind: crate::SyncOutboxFileLinkKind::Creates,
            }],
        )?;
    }
    crate::spaces::space_storage_usage_sql::mark_space_storage_usage_due_after_file_change_in_connection(
        &transaction,
        job.scope_id.as_str(),
    )?;
    transaction.commit()?;
    Ok(crate::FileTreeCommit::Committed(Some(stored)))
}

pub(crate) fn reset_closed_file_upload_session_if_current_to_connection(
    connection: &mut Connection,
    job_id: &str,
    expected_state: FileUploadJobState,
    expected_updated_at_unix_ms: u64,
) -> Result<Option<StoredFileUploadJob>, StoreError> {
    let transaction = connection.transaction()?;
    let Some(job) = load_file_upload_job_from_connection(&transaction, job_id)? else {
        return Ok(None);
    };
    crate::reject_scope_mutation_for_space_closure(&transaction, &job.scope_id)?;
    if !matches!(
        expected_state,
        FileUploadJobState::FailedRetryable
            | FileUploadJobState::Uploading
            | FileUploadJobState::Finalizing
    ) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let updated_at_unix_ms = facets_sync::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesFileUploadJobTransitionsResetClosedFileUploadSessionIfCurrentToConnectionCheckClock, prior_cause: None })?
        .max(expected_updated_at_unix_ms.saturating_add(1));
    let updated = transaction.execute(
        r#"
        UPDATE file_upload_jobs
        SET relay_upload_session_id = NULL,
            relay_object_id = NULL,
            next_retry_after_unix_ms = NULL,
            state = ?2,
            updated_at_unix_ms = ?3
        WHERE job_id = ?1
          AND relay_upload_session_id IS NOT NULL
          AND state = ?4
          AND updated_at_unix_ms = ?5
        "#,
        params![
            job_id,
            file_upload_job_state_to_sql(FileUploadJobState::PendingQuotaReservation),
            to_i64(updated_at_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsResetClosedFileUploadSessionIfCurrentToConnectionWriteUpdatedAtUnixMs)?,
            file_upload_job_state_to_sql(expected_state),
            to_i64(expected_updated_at_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsResetClosedFileUploadSessionIfCurrentToConnectionWriteExpectedUpdatedAtUnixMs)?,
        ],
    )?;
    if updated == 0 {
        return Ok(None);
    }
    let reset = load_file_upload_job_from_connection(&transaction, job_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileUploadJobVanishedAfterReset,
        )
    })?;
    transaction.commit()?;
    Ok(Some(reset))
}

fn update_file_upload_job_if_current_in_transaction(
    transaction: &Transaction<'_>,
    job: &NewFileUploadJob,
    expected_state: FileUploadJobState,
    expected_updated_at_unix_ms: u64,
) -> Result<Option<StoredFileUploadJob>, StoreError> {
    validate_file_upload_job(job)?;
    crate::reject_scope_mutation_for_space_closure(transaction, &job.scope_id)?;
    let expected_is_uploadable = matches!(
        expected_state,
        FileUploadJobState::PendingQuotaReservation
            | FileUploadJobState::FailedRetryable
            | FileUploadJobState::Uploading
            | FileUploadJobState::Finalizing
    );
    let target_is_upload_progress = matches!(
        job.state,
        FileUploadJobState::Uploading
            | FileUploadJobState::Finalizing
            | FileUploadJobState::Completed
    );
    if !expected_is_uploadable || !target_is_upload_progress {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let updated_at_unix_ms = facets_sync::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesFileUploadJobTransitionsUpdateFileUploadJobIfCurrentInTransactionCheckClock, prior_cause: None })?
        .max(expected_updated_at_unix_ms.saturating_add(1));
    let updated = transaction.execute(
        r#"
        UPDATE file_upload_jobs
        SET file_id = ?2,
            revision_id = ?3,
            scope_id = ?4,
            relay_upload_session_id = ?5,
            retry_count = ?6,
            next_retry_after_unix_ms = ?7,
            last_failure = ?8,
            state = ?9,
            updated_at_unix_ms = ?10,
            relay_object_id = COALESCE(relay_object_id, ?13)
        WHERE job_id = ?1
          AND file_id = ?2
          AND revision_id = ?3
          AND state = ?11
          AND updated_at_unix_ms = ?12
          AND (relay_object_id IS NULL OR ?13 IS NULL OR relay_object_id = ?13)
        "#,
        params![
            &job.job_id,
            &job.file_id,
            &job.revision_id,
            job.scope_id.as_str(),
            &job.relay_upload_session_id,
            i64::from(job.retry_count),
            job.next_retry_after_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::FilesFileUploadJobTransitionsUpdateFileUploadJobIfCurrentInTransactionWriteValue)).transpose()?,
            &job.last_failure,
            file_upload_job_state_to_sql(job.state),
            to_i64(updated_at_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsUpdateFileUploadJobIfCurrentInTransactionWriteUpdatedAtUnixMs)?,
            file_upload_job_state_to_sql(expected_state),
            to_i64(expected_updated_at_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsUpdateFileUploadJobIfCurrentInTransactionWriteExpectedUpdatedAtUnixMs)?,
            &job.relay_object_id,
        ],
    )?;
    if updated == 0 {
        return Ok(None);
    }
    let stored = load_file_upload_job_from_connection(transaction, &job.job_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileUploadJobVanishedAfterUpdate,
        )
    })?;
    Ok(Some(stored))
}

fn completed_upload_job_matches(stored: &StoredFileUploadJob, job: &NewFileUploadJob) -> bool {
    stored.job_id == job.job_id
        && stored.file_id == job.file_id
        && stored.revision_id == job.revision_id
        && stored.scope_id == job.scope_id
        && stored.relay_upload_session_id == job.relay_upload_session_id
        && (job.relay_object_id.is_none() || stored.relay_object_id == job.relay_object_id)
        && stored.retry_count == job.retry_count
        && stored.next_retry_after_unix_ms == job.next_retry_after_unix_ms
        && stored.last_failure == job.last_failure
        && stored.state == FileUploadJobState::Completed
        && job.state == FileUploadJobState::Completed
}

pub(crate) fn gate_file_ingest_abandon_if_safe_to_connection(
    connection: &mut Connection,
    file_id: &str,
    revision_id: &str,
    released_relay_upload_session_ids: &[String],
) -> Result<bool, StoreError> {
    validate_file_id(file_id)?;
    validate_revision_id(revision_id)?;
    let transaction = connection.transaction()?;
    let Some(manifest) = load_file_manifest_row_from_connection(&transaction, file_id)? else {
        transaction.commit()?;
        return Ok(false);
    };
    crate::reject_space_mutation_for_closure(&transaction, &manifest.space_id)?;
    if manifest.revision_id != revision_id {
        transaction.commit()?;
        return Ok(false);
    }

    let mut statement = transaction
        .prepare("SELECT job_id FROM file_upload_jobs WHERE file_id = ?1 ORDER BY job_id ASC")?;
    let job_ids = statement
        .query_map(params![file_id], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    drop(statement);
    if job_ids.is_empty() {
        transaction.commit()?;
        return Ok(false);
    }

    let mut jobs = Vec::with_capacity(job_ids.len());
    for job_id in job_ids {
        let job = load_file_upload_job_from_connection(&transaction, &job_id)?.ok_or({
            StoreError::InvariantViolation(
                crate::StoreInvariantFailure::FileUploadJobVanishedDuringAbandonGate,
            )
        })?;
        let already_gated = job.state == FileUploadJobState::FailedClosed
            && job.last_failure.as_deref() == Some(INGEST_ABANDON_PENDING_REASON);
        let released = job
            .relay_upload_session_id
            .as_ref()
            .is_some_and(|session_id| released_relay_upload_session_ids.contains(session_id));
        let safe_to_gate = matches!(
            job.state,
            FileUploadJobState::PendingQuotaReservation
                | FileUploadJobState::FailedRetryable
                | FileUploadJobState::FailedClosed
        ) || (released && job.state == FileUploadJobState::Completed);
        if job.revision_id != revision_id
            || (job.relay_upload_session_id.is_some() && !released)
            || (!already_gated && !safe_to_gate)
        {
            transaction.commit()?;
            return Ok(false);
        }
        jobs.push((job, already_gated));
    }

    let next_updated_at_unix_ms = jobs
        .iter()
        .map(|(job, _)| job.updated_at_unix_ms)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
        .max(facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesFileUploadJobTransitionsGateFileIngestAbandonIfSafeToConnectionCheckClock, prior_cause: None })?);
    for (job, already_gated) in jobs {
        if already_gated {
            continue;
        }
        let updated = transaction.execute(
            r#"
            UPDATE file_upload_jobs
            SET state = ?2,
                next_retry_after_unix_ms = NULL,
                last_failure = ?3,
                updated_at_unix_ms = ?4
            WHERE job_id = ?1
              AND revision_id = ?5
              AND state = ?6
              AND updated_at_unix_ms = ?7
            "#,
            params![
                &job.job_id,
                file_upload_job_state_to_sql(FileUploadJobState::FailedClosed),
                INGEST_ABANDON_PENDING_REASON,
                to_i64(next_updated_at_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsGateFileIngestAbandonIfSafeToConnectionWriteNextUpdatedAtUnixMs)?,
                revision_id,
                file_upload_job_state_to_sql(job.state),
                to_i64(job.updated_at_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsGateFileIngestAbandonIfSafeToConnectionWriteUpdatedAtUnixMs)?,
            ],
        )?;
        if updated != 1 {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    transaction.commit()?;
    Ok(true)
}

pub(crate) fn release_file_upload_jobs_parked_for_failure_to_connection(
    connection: &Connection,
    parked_failure: &str,
) -> Result<u64, StoreError> {
    let now_unix_ms = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesFileUploadJobTransitionsReleaseFileUploadJobsParkedForFailureToConnectionCheckClock, prior_cause: None })?;
    let released = connection.execute(
        "UPDATE file_upload_jobs
         SET next_retry_after_unix_ms = NULL,
             updated_at_unix_ms = MAX(updated_at_unix_ms + 1, ?1)
         WHERE state = ?2
           AND last_failure = ?3
           AND next_retry_after_unix_ms IS NOT NULL",
        params![
            to_i64(now_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsReleaseFileUploadJobsParkedForFailureToConnectionWriteNowUnixMs)?,
            file_upload_job_state_to_sql(FileUploadJobState::FailedRetryable),
            parked_failure,
        ],
    )?;
    u64::try_from(released).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::FilesFileUploadJobTransitionsReleaseFileUploadJobsParkedForFailureToConnectionCheckReleased, prior_cause: None })
}

pub(crate) fn fail_closed_upload_jobs_for_discarded_file_tree_create_in_transaction(
    transaction: &Transaction<'_>,
    file_id: &str,
) -> Result<(), StoreError> {
    let now_unix_ms = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesFileUploadJobTransitionsFailClosedUploadJobsForDiscardedFileTreeCreateInTransactionCheckClock, prior_cause: None })?;
    transaction.execute(
        "UPDATE file_upload_jobs
         SET state = ?1,
             next_retry_after_unix_ms = NULL,
             last_failure = 'files-tree-create-discarded',
             updated_at_unix_ms = MAX(updated_at_unix_ms + 1, ?2)
         WHERE state NOT IN (?3, ?1) AND file_id = ?4",
        params![
            file_upload_job_state_to_sql(FileUploadJobState::FailedClosed),
            to_i64(now_unix_ms, crate::StoreNumericField::FilesFileUploadJobTransitionsFailClosedUploadJobsForDiscardedFileTreeCreateInTransactionWriteNowUnixMs)?,
            file_upload_job_state_to_sql(FileUploadJobState::Completed),
            file_id,
        ],
    )?;
    Ok(())
}
