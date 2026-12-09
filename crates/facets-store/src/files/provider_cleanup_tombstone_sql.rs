use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::{
    from_i64, to_i64, validate_file_id, validate_file_manifest_tombstone,
    validate_stored_file_manifest_tombstone, NewFileManifestTombstone, StoreError,
    StoredFileManifestTombstone,
};

pub(crate) fn upsert_file_manifest_tombstone_to_connection(
    connection: &mut Connection,
    tombstone: NewFileManifestTombstone,
) -> Result<StoredFileManifestTombstone, StoreError> {
    let transaction = connection.transaction()?;
    let stored = upsert_file_manifest_tombstone_in_connection(
        &transaction,
        &tombstone,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::FilesProviderCleanupTombstoneSqlUpsertFileManifestTombstoneToConnectionCheckClock, prior_cause: None })?,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_file_manifest_tombstone_in_connection(
    connection: &Connection,
    tombstone: &NewFileManifestTombstone,
    now_unix_ms: u64,
) -> Result<StoredFileManifestTombstone, StoreError> {
    use crate::FileManifestTombstoneTarget;
    validate_file_manifest_tombstone(tombstone)?;
    if let Some(existing) =
        load_provider_cleanup_tombstone_from_connection(connection, &tombstone.tombstone_id)?
    {
        if existing.target != tombstone.target || existing.reason != tombstone.reason {
            return Err(StoreError::ClientMutationConflict);
        }
        if existing.state == crate::FileManifestTombstoneState::DeleteCompleted {
            return Ok(existing);
        }
    }
    let (revision, backup) = match &tombstone.target {
        FileManifestTombstoneTarget::Revision(revision) => (Some(revision), None),
        FileManifestTombstoneTarget::Backup {
            backup_id,
            account_id,
            provider_object_key,
            provider_file_id,
        } => (
            None,
            Some((backup_id, account_id, provider_object_key, provider_file_id)),
        ),
    };
    connection.execute(
        "INSERT INTO file_manifest_tombstones (
          tombstone_id, target_kind, file_id, revision_id, scope_id, encrypted_size_bytes,
          plaintext_size_bytes, manifest_generation, backup_id, backup_account_id,
          provider_object_key, provider_file_id, revision_object_id, reason, retry_count,
          next_retry_after_unix_ms, last_failure, state, created_at_unix_ms, updated_at_unix_ms,
          client_mutation_id
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?19, ?20)
        ON CONFLICT(tombstone_id) DO UPDATE SET retry_count = excluded.retry_count,
          next_retry_after_unix_ms = excluded.next_retry_after_unix_ms,
          last_failure = excluded.last_failure, state = excluded.state, updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            tombstone.tombstone_id, if revision.is_some() { "revision" } else { "backup" },
            revision.map(|r| &r.file_id), revision.map(|r| &r.revision_id), revision.map(|r| r.scope_id.as_str()),
            revision.map(|r| to_i64(r.encrypted_size_bytes, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlUpsertFileManifestTombstoneInConnectionWriteREncryptedSizeBytes)).transpose()?,
            revision.map(|r| to_i64(r.plaintext_size_bytes, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlUpsertFileManifestTombstoneInConnectionWriteRPlaintextSizeBytes)).transpose()?,
            revision.map(|r| to_i64(r.manifest_generation, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlUpsertFileManifestTombstoneInConnectionWriteRManifestGeneration)).transpose()?,
            backup.map(|b| b.0), backup.map(|b| b.1), backup.map(|b| b.2), backup.map(|b| b.3),
            revision.and_then(|r| r.revision_object_id.as_deref()), tombstone.reason,
            i64::from(tombstone.retry_count), tombstone.next_retry_after_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlUpsertFileManifestTombstoneInConnectionWriteValue)).transpose()?,
            tombstone.last_failure, file_manifest_tombstone_state_to_sql(tombstone.state), to_i64(now_unix_ms, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlUpsertFileManifestTombstoneInConnectionWriteNowUnixMs)?,
            revision.map(|r| r.client_mutation_id.as_str()),
        ],
    )?;
    if let Some(revision) =
        revision.filter(|_| tombstone.state == crate::FileManifestTombstoneState::DeleteCompleted)
    {
        crate::spaces::space_storage_usage_sql::mark_space_storage_usage_due_after_file_change_in_connection(
            connection,
            revision.scope_id.as_str(),
        )?;
    }
    for object in revision
        .iter()
        .flat_map(|revision| &revision.cleanup_objects)
    {
        connection.execute(
            "INSERT INTO file_tombstone_cleanup_objects
               (tombstone_id, rendition, object_id, relay_file_id, relay_revision_id,
                client_mutation_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT(tombstone_id, rendition) DO NOTHING",
            params![
                tombstone.tombstone_id,
                object.rendition.as_str(),
                object.object_id,
                object.relay_file_id,
                object.relay_revision_id,
                object.client_mutation_id
            ],
        )?;
    }
    load_provider_cleanup_tombstone_from_connection(connection, &tombstone.tombstone_id)?.ok_or(
        StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        },
    )
}

pub(crate) fn load_file_manifest_tombstone_from_connection(
    connection: &Connection,
    file_id: &str,
) -> Result<Option<StoredFileManifestTombstone>, StoreError> {
    validate_file_id(file_id)?;
    let id: Option<String> = connection.query_row(
        "SELECT tombstone_id FROM file_manifest_tombstones WHERE target_kind = 'revision' AND file_id = ?1",
        params![file_id], |row| row.get(0),
    ).optional()?;
    id.map(|id| load_provider_cleanup_tombstone_from_connection(connection, &id))
        .transpose()
        .map(Option::flatten)
}

pub(crate) fn load_provider_cleanup_tombstone_from_connection(
    connection: &Connection,
    tombstone_id: &str,
) -> Result<Option<StoredFileManifestTombstone>, StoreError> {
    let mut statement =
        connection.prepare("SELECT * FROM file_manifest_tombstones WHERE tombstone_id = ?1")?;
    let mut rows = statement.query(params![tombstone_id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    map_provider_cleanup_tombstone_row(connection, row).map(Some)
}

fn load_tombstone_cleanup_objects(
    connection: &Connection,
    tombstone_id: &str,
) -> Result<Vec<crate::StoredTombstoneCleanupObject>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT rendition, object_id, relay_file_id, relay_revision_id,
                signed_cleanup_request, cleanup_completed, client_mutation_id
         FROM file_tombstone_cleanup_objects WHERE tombstone_id = ?1 ORDER BY rendition",
    )?;
    let rows = statement.query_map(params![tombstone_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<Vec<u8>>>(4)?,
            row.get::<_, i64>(5)?,
            row.get::<_, String>(6)?,
        ))
    })?;
    rows.map(|row| {
        let (
            rendition,
            object_id,
            relay_file_id,
            relay_revision_id,
            request,
            completed,
            client_mutation_id,
        ) = row?;
        Ok(crate::StoredTombstoneCleanupObject {
            object: crate::FileTombstoneCleanupObject {
                rendition: crate::FileRevisionRendition::parse(&rendition).ok_or(
                    StoreError::InvalidFileMaterializationState {
                        cause: crate::StoreFileMaterializationCause::Direct,
                    },
                )?,
                object_id,
                relay_file_id,
                relay_revision_id,
                client_mutation_id,
            },
            signed_cleanup_request: request
                .map(crate::SignedProviderCleanupRequest::new)
                .transpose()?,
            cleanup_completed: completed == 1,
        })
    })
    .collect()
}

fn map_provider_cleanup_tombstone_row(
    connection: &Connection,
    row: &rusqlite::Row<'_>,
) -> Result<StoredFileManifestTombstone, StoreError> {
    let tombstone_id: String = row.get("tombstone_id")?;
    let cleanup_objects = load_tombstone_cleanup_objects(connection, &tombstone_id)?;
    let target = match row.get::<_, String>("target_kind")?.as_str() {
        "revision" => {
            crate::FileManifestTombstoneTarget::Revision(crate::FileRevisionTombstoneTarget {
                file_id: row.get("file_id")?,
                revision_id: row.get("revision_id")?,
                scope_id: row.get::<_, String>("scope_id").map(Into::into)?,
                encrypted_size_bytes: from_i64(row.get("encrypted_size_bytes")?, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowReadEncryptedSizeBytes)?,
                plaintext_size_bytes: from_i64(row.get("plaintext_size_bytes")?, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowReadPlaintextSizeBytes)?,
                manifest_generation: from_i64(row.get("manifest_generation")?, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowReadManifestGeneration)?,
                revision_object_id: row.get("revision_object_id")?,
                client_mutation_id: row.get("client_mutation_id")?,
                cleanup_objects: cleanup_objects
                    .iter()
                    .map(|object| object.object.clone())
                    .collect(),
            })
        }
        "backup" => crate::FileManifestTombstoneTarget::Backup {
            backup_id: row.get("backup_id")?,
            account_id: row.get("backup_account_id")?,
            provider_object_key: row.get("provider_object_key")?,
            provider_file_id: row.get("provider_file_id")?,
        },
        _ => return Err(StoreError::InvalidFileMaterializationState { cause: crate::StoreFileMaterializationCause::Direct }),
    };
    let stored = StoredFileManifestTombstone {
        tombstone_id,
        target,
        signed_cleanup_request: row
            .get::<_, Option<Vec<u8>>>("signed_cleanup_request")?
            .map(crate::SignedProviderCleanupRequest::new)
            .transpose()?,
        cleanup_objects,
        reason: row.get("reason")?,
        retry_count: u32::try_from(from_i64(row.get("retry_count")?, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowReadRetryCount)?)
            .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowCheckReason, prior_cause: None })?,
        next_retry_after_unix_ms: row
            .get::<_, Option<i64>>("next_retry_after_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowReadValue))
            .transpose()?,
        last_failure: row.get("last_failure")?,
        state: file_manifest_tombstone_state_from_sql(&row.get::<_, String>("state")?)?,
        created_at_unix_ms: from_i64(row.get("created_at_unix_ms")?, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowReadCreatedAtUnixMs)?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::FilesProviderCleanupTombstoneSqlMapProviderCleanupTombstoneRowReadUpdatedAtUnixMs)?,
    };
    validate_stored_file_manifest_tombstone(&stored)?;
    Ok(stored)
}

pub(crate) fn save_tombstone_cleanup_request_to_connection(
    connection: &mut Connection,
    tombstone_id: &str,
    request: crate::SignedProviderCleanupRequest,
) -> Result<StoredFileManifestTombstone, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = load_provider_cleanup_tombstone_from_connection(&transaction, tombstone_id)?
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
    if stored.signed_cleanup_request.is_some() {
        return Ok(stored);
    }
    let envelope = request.envelope()?;
    let expected_client_mutation_id = match &stored.target {
        crate::FileManifestTombstoneTarget::Revision(revision) => {
            revision.client_mutation_id.clone()
        }
        crate::FileManifestTombstoneTarget::Backup { .. } => format!("delete-{tombstone_id}"),
    };
    if envelope.operation != facets_crypto::B2CleanupOperation::ExactVersionDelete
        || envelope.client_mutation_id != expected_client_mutation_id
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let namespace = match &stored.target {
        crate::FileManifestTombstoneTarget::Revision(revision) => {
            let namespace = facets_crypto::b2_space_namespace(&envelope.signer_public_key);
            let object_id = revision.revision_object_id.as_deref().ok_or(
                StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                },
            )?;
            let expected_key = facets_crypto::b2_revision_object_key(&namespace, object_id)
                .map_err(StoreError::InvalidFileMaterializationStateB2SpaceNamespace)?;
            if envelope.file_name.as_ref() != Some(&expected_key) {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
            namespace
        }
        crate::FileManifestTombstoneTarget::Backup {
            provider_object_key,
            provider_file_id,
            ..
        } => {
            if envelope.file_name.as_ref() != Some(provider_object_key)
                || envelope.file_id.as_ref() != Some(provider_file_id)
            {
                return Err(StoreError::InvalidFileMaterializationState {
                    cause: crate::StoreFileMaterializationCause::Direct,
                });
            }
            facets_crypto::b2_backup_namespace(&envelope.signer_public_key)
        }
    };
    if envelope.namespace_path != namespace {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    transaction.execute("UPDATE file_manifest_tombstones SET signed_cleanup_request = ?1 WHERE tombstone_id = ?2 AND signed_cleanup_request IS NULL",
        params![request.as_bytes(), tombstone_id])?;
    let result = load_provider_cleanup_tombstone_from_connection(&transaction, tombstone_id)?
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
    transaction.commit()?;
    Ok(result)
}

pub(crate) fn save_tombstone_object_cleanup_request_to_connection(
    connection: &mut Connection,
    tombstone_id: &str,
    rendition: crate::FileRevisionRendition,
    request: crate::SignedProviderCleanupRequest,
) -> Result<StoredFileManifestTombstone, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = load_provider_cleanup_tombstone_from_connection(&transaction, tombstone_id)?
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
    let object = stored
        .cleanup_objects
        .iter()
        .find(|object| object.object.rendition == rendition)
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
    if object.signed_cleanup_request.is_some() {
        return Ok(stored);
    }
    let envelope = request.envelope()?;
    let crate::FileManifestTombstoneTarget::Revision(_) = &stored.target else {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    };
    if envelope.operation != facets_crypto::B2CleanupOperation::ExactVersionDelete
        || envelope.client_mutation_id != object.object.client_mutation_id
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    let namespace = facets_crypto::b2_space_namespace(&envelope.signer_public_key);
    let expected_key = facets_crypto::b2_revision_object_key(&namespace, &object.object.object_id)
        .map_err(StoreError::InvalidFileMaterializationStateB2SpaceNamespace)?;
    if envelope.file_name.as_ref() != Some(&expected_key) || envelope.namespace_path != namespace {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    transaction.execute(
        "UPDATE file_tombstone_cleanup_objects SET signed_cleanup_request = ?1
         WHERE tombstone_id = ?2 AND rendition = ?3 AND signed_cleanup_request IS NULL",
        params![request.as_bytes(), tombstone_id, rendition.as_str()],
    )?;
    let result = load_provider_cleanup_tombstone_from_connection(&transaction, tombstone_id)?
        .ok_or(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        })?;
    transaction.commit()?;
    Ok(result)
}

pub(crate) fn complete_tombstone_object_cleanup_to_connection(
    connection: &Connection,
    tombstone_id: &str,
    rendition: crate::FileRevisionRendition,
) -> Result<StoredFileManifestTombstone, StoreError> {
    connection.execute(
        "UPDATE file_tombstone_cleanup_objects SET cleanup_completed = 1
         WHERE tombstone_id = ?1 AND rendition = ?2",
        params![tombstone_id, rendition.as_str()],
    )?;
    load_provider_cleanup_tombstone_from_connection(connection, tombstone_id)?.ok_or(
        StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        },
    )
}

pub(crate) fn delete_pending_file_manifest_tombstone_in_transaction(
    transaction: &Transaction<'_>,
    tombstone_id: &str,
) -> Result<usize, StoreError> {
    Ok(transaction.execute(
        "DELETE FROM file_manifest_tombstones WHERE tombstone_id = ?1 AND state = 'delete_pending'",
        params![tombstone_id],
    )?)
}

pub(crate) fn file_manifest_tombstones_due_sql(now: &str) -> String {
    format!(
        "SELECT tombstone.tombstone_id AS tombstone_id, {due} AS attention_unix_ms
         FROM file_manifest_tombstones AS tombstone
         WHERE {due} IS NOT NULL",
        due = crate::sync::file_manifest_tombstone_due_at("tombstone", now, "0"),
    )
}

pub(crate) fn list_due_file_manifest_tombstone_ids_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Vec<String>, StoreError> {
    let due = file_manifest_tombstones_due_sql("?1");
    let now = crate::to_i64(
        now_unix_ms,
        crate::StoreNumericField::FilesProviderCleanupTombstoneSqlDueTombstonesWriteNow,
    )?;
    let mut statement = connection.prepare(&format!(
        "SELECT due.tombstone_id FROM ({due}) AS due WHERE due.attention_unix_ms <= ?1"
    ))?;
    let ids = statement
        .query_map(params![now], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(ids)
}

pub(crate) fn list_file_manifest_tombstones_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredFileManifestTombstone>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT * FROM file_manifest_tombstones ORDER BY updated_at_unix_ms, tombstone_id",
    )?;
    let mut rows = statement.query([])?;
    let mut tombstones = Vec::new();
    while let Some(row) = rows.next()? {
        tombstones.push(map_provider_cleanup_tombstone_row(connection, row)?);
    }
    Ok(tombstones)
}

pub(crate) fn file_manifest_tombstone_state_to_sql(
    state: crate::FileManifestTombstoneState,
) -> &'static str {
    match state {
        crate::FileManifestTombstoneState::DeletePending => "delete_pending",
        crate::FileManifestTombstoneState::GcReady => "gc_ready",
        crate::FileManifestTombstoneState::DeleteCompleted => "delete_completed",
        crate::FileManifestTombstoneState::DeleteFailed => "delete_failed",
    }
}

pub(crate) fn file_manifest_tombstone_state_from_sql(
    value: &str,
) -> Result<crate::FileManifestTombstoneState, StoreError> {
    match value {
        "delete_pending" => Ok(crate::FileManifestTombstoneState::DeletePending),
        "gc_ready" => Ok(crate::FileManifestTombstoneState::GcReady),
        "delete_completed" => Ok(crate::FileManifestTombstoneState::DeleteCompleted),
        "delete_failed" => Ok(crate::FileManifestTombstoneState::DeleteFailed),
        _ => Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        }),
    }
}

pub(crate) fn discard_pending_permanent_delete_tombstone_in_transaction(
    transaction: &Transaction<'_>,
    file_id: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM file_manifest_tombstones
         WHERE state = 'delete_pending' AND reason = ?1 AND file_id = ?2",
        params![crate::FILE_PERMANENT_DELETE_TOMBSTONE_REASON, file_id],
    )?;
    Ok(())
}
