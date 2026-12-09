use crate::{
    from_i64, insert_sync_outbox_item_for_update_in_transaction, insert_update_in_transaction,
    load_space_authority_record_from_connection, read_head_sequence, to_i64,
    validate_expected_after_sequence, validate_new_sync_outbox_item, validate_new_update,
    validate_update_outbox_locator, NewOpaqueUpdate, NewSurfaceBinding, NewSyncOutboxItem,
    StoreError, StoredOpaqueUpdate, StoredSurfaceBinding, StoredSyncOutboxItem,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

pub(crate) fn upsert_surface_binding_to_connection(
    connection: &mut Connection,
    binding: NewSurfaceBinding,
) -> Result<StoredSurfaceBinding, StoreError> {
    validate_surface_binding(&binding)?;
    let updated_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncSurfaceBindingSqlUpsertSurfaceBindingToConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction()?;
    upsert_surface_binding_in_transaction(
        &transaction,
        &binding,
        crate::SurfaceBindingProvenance::AuthoredHere,
        updated_at_unix_ms,
    )?;
    let stored = load_surface_binding_from_transaction(
        &transaction,
        &binding.scope_id,
        &binding.binding_key,
    )?
    .ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::SurfaceBindingMissingAfterWrite,
        )
    })?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn create_surface_binding_and_sync_outbox_item_to_connection(
    connection: &mut Connection,
    space_id: Option<&facets_sync::SpaceId>,
    binding: NewSurfaceBinding,
    update: NewOpaqueUpdate,
    outbox_item: NewSyncOutboxItem,
) -> Result<
    (
        StoredSurfaceBinding,
        StoredOpaqueUpdate,
        StoredSyncOutboxItem,
    ),
    StoreError,
> {
    validate_surface_binding(&binding)?;
    validate_new_update(&update)?;
    validate_new_sync_outbox_item(&outbox_item)?;
    validate_update_outbox_locator(&update, &outbox_item)?;
    validate_surface_binding_update_stream(&binding, &update)?;

    let updated_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncSurfaceBindingSqlCreateSurfaceBindingAndSyncOutboxItemToConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction()?;
    validate_surface_binding_update_scope(&transaction, space_id, &binding, &update)?;
    let stored_binding = upsert_surface_binding_idempotent_in_transaction(
        &transaction,
        &binding,
        crate::SurfaceBindingProvenance::AuthoredHere,
        updated_at_unix_ms,
    )?;
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    let local_update_sequence = actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncSurfaceBindingSqlCreateSurfaceBindingAndSyncOutboxItemToConnectionCheckRange, prior_cause: None })?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update,
        local_update_sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    let stored_outbox = insert_sync_outbox_item_for_update_in_transaction(
        &transaction,
        outbox_item,
        stored_update.sequence,
        &stored_update.stream_id,
    )?;
    transaction.commit()?;

    Ok((stored_binding, stored_update, stored_outbox))
}

pub(crate) fn upsert_surface_binding_and_append_update_to_connection(
    connection: &mut Connection,
    space_id: Option<&facets_sync::SpaceId>,
    binding: NewSurfaceBinding,
    update: NewOpaqueUpdate,
) -> Result<(StoredSurfaceBinding, StoredOpaqueUpdate), StoreError> {
    validate_surface_binding(&binding)?;
    validate_new_update(&update)?;
    validate_surface_binding_update_stream(&binding, &update)?;

    let updated_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncSurfaceBindingSqlUpsertSurfaceBindingAndAppendUpdateToConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction()?;
    validate_surface_binding_update_scope(&transaction, space_id, &binding, &update)?;
    let stored_binding = upsert_surface_binding_idempotent_in_transaction(
        &transaction,
        &binding,
        crate::SurfaceBindingProvenance::AuthoredHere,
        updated_at_unix_ms,
    )?;
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    let sequence = actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SyncSurfaceBindingSqlUpsertSurfaceBindingAndAppendUpdateToConnectionCheckRange, prior_cause: None })?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update,
        sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    transaction.commit()?;

    Ok((stored_binding, stored_update))
}

pub(crate) fn delete_surface_binding_stream_and_append_update_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    binding: NewSurfaceBinding,
    update: NewOpaqueUpdate,
    outbox_item: NewSyncOutboxItem,
    client_mutation_id: &facets_crypto::ClientMutationId,
) -> Result<StoredOpaqueUpdate, StoreError> {
    validate_surface_binding(&binding)?;
    validate_new_update(&update)?;
    validate_surface_binding_update_stream(&binding, &update)?;
    validate_new_sync_outbox_item(&outbox_item)?;
    validate_update_outbox_locator(&update, &outbox_item)?;

    let marked_at_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSurfaceBindingSqlDeleteSurfaceBindingStreamAndAppendUpdateToConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction()?;
    let space = load_space_authority_record_from_connection(&transaction, space_id)?.ok_or(
        StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        },
    )?;
    if binding.scope_id != facets_sync::ScopeId::for_space(space_id)
        || space.sync_scope_id != update.scope_id
        || space.sync_stream_id != update.stream_id
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if let Some(replayed) =
        crate::replay_idempotent_append(&transaction, &update, client_mutation_id)?
    {
        transaction.commit()?;
        return Ok(replayed.update);
    }
    ensure_live_surface_binding_matches_in_transaction(&transaction, &binding)?;
    let pending_removal = transaction.query_row(
        "SELECT pending_removal_structure_sequence FROM local_surface_bindings
         WHERE scope_id = ?1 AND binding_key = ?2 AND stream_id = ?3",
        params![
            binding.scope_id.as_str(),
            &binding.binding_key,
            &binding.stream_id
        ],
        |row| row.get::<_, Option<i64>>(0),
    )?;
    if let Some(pending_removal) = pending_removal {
        let pending_update = crate::load_update_by_sequence(
            &transaction,
            &update.scope_id,
            &update.stream_id,
            from_i64(pending_removal, crate::StoreNumericField::SyncSurfaceBindingSqlDeleteSurfaceBindingStreamAndAppendUpdateToConnectionReadPendingRemoval)?,
        )?
        .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?;
        if pending_update.update_bytes != update.update_bytes {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        crate::insert_opaque_update_mutation_ledger_entry(
            &transaction,
            &update,
            client_mutation_id,
            &pending_update,
        )?;
        transaction.commit()?;
        return Ok(pending_update);
    }
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    let local_update_sequence = actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSurfaceBindingSqlDeleteSurfaceBindingStreamAndAppendUpdateToConnectionCheckRange, prior_cause: None })?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update.clone(),
        local_update_sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    insert_sync_outbox_item_for_update_in_transaction(
        &transaction,
        outbox_item,
        stored_update.sequence,
        &stored_update.stream_id,
    )?;
    crate::insert_opaque_update_mutation_ledger_entry(
        &transaction,
        &update,
        client_mutation_id,
        &stored_update,
    )?;
    transaction.execute(
        "UPDATE local_surface_bindings
         SET pending_removal_structure_sequence = ?4,
             updated_at_unix_ms = ?5
         WHERE scope_id = ?1
           AND binding_key = ?2
           AND stream_id = ?3",
        params![
            binding.scope_id.as_str(),
            &binding.binding_key,
            &binding.stream_id,
            to_i64(stored_update.sequence, crate::StoreNumericField::SyncSurfaceBindingSqlDeleteSurfaceBindingStreamAndAppendUpdateToConnectionWriteStoredUpdateSequence)?,
            to_i64(marked_at_unix_ms, crate::StoreNumericField::SyncSurfaceBindingSqlDeleteSurfaceBindingStreamAndAppendUpdateToConnectionWriteMarkedAtUnixMs)?,
        ],
    )?;
    transaction.commit()?;

    Ok(stored_update)
}

pub(crate) fn finalize_receipted_surface_binding_removal_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
) -> Result<(), StoreError> {
    let removed = transaction
        .query_row(
            "SELECT binding.scope_id, binding.binding_key, binding.stream_id, binding.display_id
             FROM sync_outbox AS outbox
             JOIN space_authority AS authority
               ON authority.sync_scope_id = outbox.scope_id
              AND authority.sync_stream_id = outbox.native_logical_stream_id
             JOIN local_surface_bindings AS binding
               ON binding.scope_id = authority.space_id
              AND binding.pending_removal_structure_sequence = outbox.local_update_sequence
             WHERE outbox.id = ?1",
            params![to_i64(outbox_id, crate::StoreNumericField::SyncSurfaceBindingSqlFinalizeReceiptedSurfaceBindingRemovalInTransactionWriteOutboxId)?],
            |row| {
                Ok(NewSurfaceBinding {
                    scope_id: row.get::<_, String>(0).map(Into::into)?,
                    binding_key: row.get(1)?,
                    stream_id: row.get(2)?,
                    display_id: row.get(3)?,
                })
            },
        )
        .optional()?;
    let Some(binding) = removed else {
        return Ok(());
    };
    apply_surface_binding_deletion_in_transaction(
        transaction,
        &binding,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSurfaceBindingSqlFinalizeReceiptedSurfaceBindingRemovalInTransactionCheckClock, prior_cause: None })?,
    )
}

pub(crate) fn restore_discarded_surface_binding_removals_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    groups: &[crate::UnpublishedLogicalUpdateGroup],
) -> Result<(), StoreError> {
    for group in groups.iter().filter(|group| !group.is_document) {
        transaction.execute(
            "UPDATE local_surface_bindings
             SET pending_removal_structure_sequence = NULL
             WHERE scope_id = ?1
               AND pending_removal_structure_sequence BETWEEN ?4 AND ?5
               AND EXISTS (
                 SELECT 1 FROM space_authority
                 WHERE space_id = ?1 AND sync_scope_id = ?2 AND sync_stream_id = ?3
               )",
            params![
                space_id.as_str(),
                scope_id.as_str(),
                &group.logical_stream_id,
                to_i64(group.local_update_sequence, crate::StoreNumericField::SyncSurfaceBindingSqlRestoreDiscardedSurfaceBindingRemovalsInTransactionWriteGroupLocalUpdateSequence)?,
                to_i64(group.local_update_sequence_through, crate::StoreNumericField::SyncSurfaceBindingSqlRestoreDiscardedSurfaceBindingRemovalsInTransactionWriteGroupLocalUpdateSequenceThrough)?,
            ],
        )?;
    }
    Ok(())
}

pub(crate) fn apply_surface_binding_deletion_in_transaction(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
    deleted_at_unix_ms: u64,
) -> Result<(), StoreError> {
    if is_finally_deleted_surface_binding_in_transaction(transaction, binding)? {
        return Ok(());
    }
    ensure_live_surface_binding_matches_in_transaction(transaction, binding)?;
    insert_deleted_surface_stream_in_transaction(transaction, binding, deleted_at_unix_ms)?;
    delete_surface_stream_local_rows_in_transaction(transaction, binding)
}

pub(crate) fn is_finally_deleted_surface_binding_in_transaction(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
) -> Result<bool, StoreError> {
    let Some(existing) = load_deleted_surface_stream_from_transaction(
        transaction,
        &binding.scope_id,
        &binding.stream_id,
    )?
    else {
        return Ok(false);
    };
    if existing.binding_key != binding.binding_key || existing.display_id != binding.display_id {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(true)
}

pub(crate) fn is_deleted_surface_stream_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<bool, StoreError> {
    crate::validate_locator(scope_id, stream_id)?;
    let count = connection.query_row(
        "SELECT COUNT(*)
         FROM deleted_surface_streams
         WHERE scope_id = ?1 AND stream_id = ?2",
        params![scope_id.as_str(), stream_id],
        |row| row.get::<_, i64>(0),
    )?;
    Ok(count > 0)
}

pub(crate) fn load_surface_binding_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    binding_key: &str,
) -> Result<Option<StoredSurfaceBinding>, StoreError> {
    crate::validate_locator(scope_id, binding_key)?;
    load_surface_binding_query(
        connection,
        scope_id,
        binding_key,
        BindingVisibility::Visible,
    )
}

pub(crate) fn load_pending_removal_surface_binding_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    binding_key: &str,
) -> Result<Option<StoredSurfaceBinding>, StoreError> {
    crate::validate_locator(scope_id, binding_key)?;
    load_surface_binding_query(
        connection,
        scope_id,
        binding_key,
        BindingVisibility::PendingRemoval,
    )
}

fn insert_deleted_surface_stream_in_transaction(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
    deleted_at_unix_ms: u64,
) -> Result<(), StoreError> {
    transaction.execute(
        r#"
        INSERT INTO deleted_surface_streams
            (scope_id, stream_id, binding_key, display_id, deleted_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4, ?5)
        "#,
        params![
            binding.scope_id.as_str(),
            &binding.stream_id,
            &binding.binding_key,
            &binding.display_id,
            to_i64(deleted_at_unix_ms, crate::StoreNumericField::SyncSurfaceBindingSqlInsertDeletedSurfaceStreamInTransactionWriteDeletedAtUnixMs)?,
        ],
    )?;
    Ok(())
}

fn load_deleted_surface_stream_from_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<crate::StoredDeletedSurfaceStream>, StoreError> {
    transaction
        .query_row(
            "SELECT scope_id, stream_id, binding_key, display_id, deleted_at_unix_ms
             FROM deleted_surface_streams
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()
        .map_err(StoreError::from)?
        .map(
            |(scope_id, stream_id, binding_key, display_id, deleted_at_unix_ms)| {
                Ok(crate::StoredDeletedSurfaceStream {
                    scope_id: scope_id.into(),
                    stream_id,
                    binding_key,
                    display_id,
                    deleted_at_unix_ms: from_i64(deleted_at_unix_ms, crate::StoreNumericField::SyncSurfaceBindingSqlLoadDeletedSurfaceStreamFromTransactionReadDeletedAtUnixMs)?,
                })
            },
        )
        .transpose()
}

pub(crate) fn unpublished_surface_binding_announcements_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    groups: &[crate::UnpublishedLogicalUpdateGroup],
) -> Result<Vec<NewSurfaceBinding>, StoreError> {
    crate::validate_scope_id(scope_id)?;
    let mut announcements = Vec::new();
    for group in groups.iter().filter(|group| !group.is_document) {
        for sequence in group.local_update_sequence..=group.local_update_sequence_through {
            let announced = transaction
                .query_row(
                    "SELECT binding.binding_key, binding.stream_id, binding.display_id
                     FROM opaque_updates AS local_update
                     JOIN local_surface_bindings AS binding
                       ON binding.scope_id = local_update.scope_id
                      AND binding.binding_key = CASE
                        WHEN json_valid(CAST(local_update.update_bytes AS TEXT))
                          AND json_extract(CAST(local_update.update_bytes AS TEXT), '$.schema')
                            = 'facets.space-project-structure.v1'
                          AND json_extract(CAST(local_update.update_bytes AS TEXT), '$.kind')
                            = 'announce-surface-binding'
                        THEN json_extract(
                          CAST(local_update.update_bytes AS TEXT),
                          '$.binding.bindingKey'
                        )
                      END
                      AND binding.stream_id = CASE
                        WHEN json_valid(CAST(local_update.update_bytes AS TEXT))
                        THEN json_extract(
                          CAST(local_update.update_bytes AS TEXT),
                          '$.binding.streamId'
                        )
                      END
                     WHERE local_update.scope_id = ?1
                       AND local_update.stream_id = ?2
                       AND local_update.sequence = ?3
                       AND local_update.origin_id = 'host-project-structure'
                       AND binding.provenance = 'authored-here'",
                    params![
                        scope_id.as_str(),
                        &group.logical_stream_id,
                        to_i64(sequence, crate::StoreNumericField::SyncSurfaceBindingSqlUnpublishedSurfaceBindingAnnouncementsInTransactionWriteStoredUpdateSequence)?
                    ],
                    |row| {
                        Ok(NewSurfaceBinding {
                            scope_id: scope_id.clone(),
                            binding_key: row.get(0)?,
                            stream_id: row.get(1)?,
                            display_id: row.get(2)?,
                        })
                    },
                )
                .optional()?;
            announcements.extend(announced);
        }
    }
    Ok(announcements)
}

pub(crate) fn delete_surface_stream_local_rows_in_transaction(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
) -> Result<(), StoreError> {
    crate::invalidate_discarded_search_projections_in_transaction(
        transaction,
        &facets_sync::SpaceId::from(binding.scope_id.as_str()),
        &binding.scope_id,
        std::slice::from_ref(&binding.stream_id),
        false,
    )?;
    crate::sync::purge_surface_stream_delivery_rows_in_transaction(transaction, binding)?;
    crate::purge_surface_stream_authority_rows_in_transaction(transaction, binding)?;
    Ok(())
}

pub(crate) fn load_surface_binding_by_stream_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSurfaceBinding>, StoreError> {
    crate::validate_locator(scope_id, stream_id)?;
    load_surface_binding_by_stream_query(connection, scope_id, stream_id)
}

pub(crate) fn load_deleted_surface_stream_by_binding_key_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    binding_key: &str,
) -> Result<Option<crate::StoredDeletedSurfaceStream>, StoreError> {
    crate::validate_locator(scope_id, binding_key)?;
    connection
        .query_row(
            "SELECT scope_id, stream_id, binding_key, display_id, deleted_at_unix_ms
             FROM deleted_surface_streams
             WHERE scope_id = ?1 AND binding_key = ?2",
            params![scope_id.as_str(), binding_key],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()
        .map_err(StoreError::from)?
        .map(
            |(scope_id, stream_id, binding_key, display_id, deleted_at_unix_ms)| {
                Ok(crate::StoredDeletedSurfaceStream {
                    scope_id: scope_id.into(),
                    stream_id,
                    binding_key,
                    display_id,
                    deleted_at_unix_ms: from_i64(deleted_at_unix_ms, crate::StoreNumericField::SyncSurfaceBindingSqlLoadDeletedSurfaceStreamByBindingKeyFromConnectionReadDeletedAtUnixMs)?,
                })
            },
        )
        .transpose()
}

pub(crate) fn list_surface_bindings_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    binding_key_prefix: &str,
) -> Result<Vec<StoredSurfaceBinding>, StoreError> {
    crate::validate_locator(scope_id, binding_key_prefix)?;
    list_surface_bindings_query(
        connection,
        scope_id,
        binding_key_prefix,
        BindingVisibility::Visible,
    )
}

pub(crate) fn upsert_surface_binding_in_transaction(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
    provenance: crate::SurfaceBindingProvenance,
    updated_at_unix_ms: u64,
) -> Result<(), StoreError> {
    reject_deleted_surface_binding_stream(transaction, binding)?;
    reject_stream_binding_conflict(transaction, binding)?;
    transaction.execute(
        "INSERT INTO local_surface_bindings
            (scope_id, binding_key, stream_id, display_id, updated_at_unix_ms, provenance)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(scope_id, binding_key)
         DO UPDATE SET
            stream_id = excluded.stream_id,
            display_id = excluded.display_id,
            updated_at_unix_ms = excluded.updated_at_unix_ms,
            provenance = CASE
              WHEN local_surface_bindings.provenance = 'received' THEN 'received'
              ELSE excluded.provenance
            END
         WHERE local_surface_bindings.pending_removal_structure_sequence IS NULL
            OR (local_surface_bindings.stream_id = excluded.stream_id
                AND local_surface_bindings.display_id = excluded.display_id)",
        params![
            binding.scope_id.as_str(),
            binding.binding_key,
            binding.stream_id,
            binding.display_id,
            updated_at_unix_ms,
            provenance.as_str()
        ],
    )?;
    Ok(())
}

pub(crate) fn upsert_surface_binding_idempotent_in_transaction(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
    provenance: crate::SurfaceBindingProvenance,
    updated_at_unix_ms: u64,
) -> Result<StoredSurfaceBinding, StoreError> {
    reject_deleted_surface_binding_stream(transaction, binding)?;
    if let Some(existing) =
        load_surface_binding_from_transaction(transaction, &binding.scope_id, &binding.binding_key)?
    {
        if existing.stream_id != binding.stream_id || existing.display_id != binding.display_id {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        if provenance == crate::SurfaceBindingProvenance::Received {
            transaction.execute(
                "UPDATE local_surface_bindings SET provenance = 'received'
                 WHERE scope_id = ?1 AND binding_key = ?2",
                params![binding.scope_id.as_str(), binding.binding_key],
            )?;
        }
        return Ok(existing);
    }

    upsert_surface_binding_in_transaction(transaction, binding, provenance, updated_at_unix_ms)?;
    load_surface_binding_from_transaction(transaction, &binding.scope_id, &binding.binding_key)?
        .ok_or({
            StoreError::InvariantViolation(
                crate::StoreInvariantFailure::IdempotentSurfaceBindingMissingAfterWrite,
            )
        })
}

fn reject_deleted_surface_binding_stream(
    connection: &Connection,
    binding: &NewSurfaceBinding,
) -> Result<(), StoreError> {
    if is_deleted_surface_stream_in_connection(connection, &binding.scope_id, &binding.stream_id)? {
        return Err(StoreError::DeletedSurfaceStream);
    }
    Ok(())
}

fn reject_stream_binding_conflict(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
) -> Result<(), StoreError> {
    let existing =
        load_surface_binding_by_stream_query(transaction, &binding.scope_id, &binding.stream_id)?;
    if existing
        .as_ref()
        .is_some_and(|stored| stored.binding_key != binding.binding_key)
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

fn ensure_live_surface_binding_matches_in_transaction(
    transaction: &Transaction<'_>,
    binding: &NewSurfaceBinding,
) -> Result<(), StoreError> {
    let existing = load_surface_binding_from_transaction(
        transaction,
        &binding.scope_id,
        &binding.binding_key,
    )?;
    let Some(existing) = existing else {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    };
    if existing.stream_id != binding.stream_id || existing.display_id != binding.display_id {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

fn load_surface_binding_from_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    binding_key: &str,
) -> Result<Option<StoredSurfaceBinding>, StoreError> {
    load_surface_binding_query(transaction, scope_id, binding_key, BindingVisibility::Raw)
}

#[derive(Clone, Copy)]
pub(crate) enum BindingVisibility {
    Visible,
    Raw,
    PendingRemoval,
}

impl BindingVisibility {
    fn sql_mode(self) -> i64 {
        match self {
            Self::Visible => 0,
            Self::Raw => 1,
            Self::PendingRemoval => 2,
        }
    }
}

fn load_surface_binding_query(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    binding_key: &str,
    visibility: BindingVisibility,
) -> Result<Option<StoredSurfaceBinding>, StoreError> {
    connection
        .query_row(
            "SELECT scope_id, binding_key, stream_id, display_id, updated_at_unix_ms
             FROM local_surface_bindings
             WHERE scope_id = ?1 AND binding_key = ?2
               AND CASE ?3
                 WHEN 0 THEN pending_removal_structure_sequence IS NULL
                 WHEN 1 THEN 1
                 ELSE pending_removal_structure_sequence IS NOT NULL
               END",
            params![scope_id.as_str(), binding_key, visibility.sql_mode()],
            |row| {
                Ok(StoredSurfaceBinding {
                    scope_id: row.get::<_, String>(0).map(Into::into)?,
                    binding_key: row.get(1)?,
                    stream_id: row.get(2)?,
                    display_id: row.get(3)?,
                    updated_at_unix_ms: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
}

fn load_surface_binding_by_stream_query(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSurfaceBinding>, StoreError> {
    connection
        .query_row(
            "SELECT scope_id, binding_key, stream_id, display_id, updated_at_unix_ms
             FROM local_surface_bindings
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| {
                Ok(StoredSurfaceBinding {
                    scope_id: row.get::<_, String>(0).map(Into::into)?,
                    binding_key: row.get(1)?,
                    stream_id: row.get(2)?,
                    display_id: row.get(3)?,
                    updated_at_unix_ms: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(StoreError::from)
}

pub(crate) fn authored_surface_binding_keys_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    binding_key_prefix: &str,
) -> Result<std::collections::BTreeSet<String>, StoreError> {
    crate::validate_locator(scope_id, binding_key_prefix)?;
    let mut statement = connection.prepare(
        "SELECT binding_key FROM local_surface_bindings
         WHERE scope_id = ?1 AND binding_key LIKE ?2 AND provenance = 'authored-here'",
    )?;
    let keys = statement
        .query_map(
            params![scope_id.as_str(), format!("{binding_key_prefix}%")],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<_, _>>()?;
    Ok(keys)
}

pub(crate) fn list_surface_bindings_query(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    binding_key_prefix: &str,
    visibility: BindingVisibility,
) -> Result<Vec<StoredSurfaceBinding>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT scope_id, binding_key, stream_id, display_id, updated_at_unix_ms
         FROM local_surface_bindings
         WHERE scope_id = ?1 AND binding_key LIKE ?2
           AND CASE ?3
             WHEN 0 THEN pending_removal_structure_sequence IS NULL
             WHEN 1 THEN 1
             ELSE pending_removal_structure_sequence IS NOT NULL
           END
         ORDER BY binding_key ASC",
    )?;
    let rows = statement.query_map(
        params![
            scope_id.as_str(),
            format!("{binding_key_prefix}%"),
            visibility.sql_mode()
        ],
        |row| {
            Ok(StoredSurfaceBinding {
                scope_id: row.get::<_, String>(0).map(Into::into)?,
                binding_key: row.get(1)?,
                stream_id: row.get(2)?,
                display_id: row.get(3)?,
                updated_at_unix_ms: row.get(4)?,
            })
        },
    )?;

    let mut bindings = Vec::new();
    for row in rows {
        bindings.push(row?);
    }
    Ok(bindings)
}

pub(super) fn validate_surface_binding(binding: &NewSurfaceBinding) -> Result<(), StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::StreamId, &binding.stream_id)?;
    crate::validation::validate_text(crate::StoreValidationField::DisplayId, &binding.display_id)?;
    crate::validate_locator(&binding.scope_id, &binding.binding_key)?;
    if binding.stream_id.trim().is_empty() || binding.display_id.trim().is_empty() {
        return Err(StoreError::EmptyStreamId);
    }
    Ok(())
}

pub(super) fn validate_surface_binding_update_stream(
    binding: &NewSurfaceBinding,
    update: &NewOpaqueUpdate,
) -> Result<(), StoreError> {
    if binding.stream_id == update.stream_id {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

pub(super) fn validate_surface_binding_update_scope(
    connection: &Connection,
    space_id: Option<&facets_sync::SpaceId>,
    binding: &NewSurfaceBinding,
    update: &NewOpaqueUpdate,
) -> Result<(), StoreError> {
    if binding.scope_id == update.scope_id {
        return Ok(());
    }
    let space_id = space_id.ok_or(StoreError::InvalidEnvelope {
        cause: crate::StoreEnvelopeCause::Direct,
    })?;
    if binding.scope_id != facets_sync::ScopeId::for_space(space_id) {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let space = load_space_authority_record_from_connection(connection, space_id)?.ok_or(
        StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        },
    )?;
    if space.sync_scope_id != update.scope_id || space.sync_stream_id != update.stream_id {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SqlcipherLocalUpdateStore, SqlcipherStoreConfig, SurfaceBindingStore};
    use facets_crypto::SqlcipherDatabaseKey;
    use tempfile::tempdir;

    #[test]
    fn sqlcipher_surface_binding_survives_restart() {
        let tempdir = tempdir().expect("tempdir should open");
        let db_path = tempdir.path().join("surface-bindings.sqlcipher");

        {
            let mut store = SqlcipherLocalUpdateStore::open(SqlcipherStoreConfig::new(
                &db_path,
                SqlcipherDatabaseKey::from_passphrase("surface-binding-phase3"),
            ))
            .expect("sqlcipher store should open");
            store
                .upsert_surface_binding(NewSurfaceBinding {
                    scope_id: "scope-a".into(),
                    binding_key: "binding-a".to_string(),
                    stream_id: "stream-a".to_string(),
                    display_id: "display-a".to_string(),
                })
                .expect("surface binding should persist");
        }

        let mut reopened = SqlcipherLocalUpdateStore::open(SqlcipherStoreConfig::new(
            &db_path,
            SqlcipherDatabaseKey::from_passphrase("surface-binding-phase3"),
        ))
        .expect("sqlcipher store should reopen");
        let loaded = reopened
            .load_surface_binding(&facets_sync::ScopeId::from("scope-a"), "binding-a")
            .expect("surface binding should load")
            .expect("surface binding should exist");
        assert_eq!(loaded.stream_id, "stream-a");
        assert_eq!(loaded.display_id, "display-a");
    }

    #[test]
    fn list_surface_bindings_filters_by_scope_and_prefix() {
        let tempdir = tempdir().expect("tempdir should open");
        let db_path = tempdir.path().join("surface-bindings-list.sqlcipher");
        let mut store = SqlcipherLocalUpdateStore::open(SqlcipherStoreConfig::new(
            &db_path,
            SqlcipherDatabaseKey::from_passphrase("surface-binding-list"),
        ))
        .expect("SQLCipher store should open");
        store
            .upsert_surface_binding(NewSurfaceBinding {
                scope_id: "scope-a".into(),
                binding_key: "binding-a:1".to_string(),
                stream_id: "stream-a".to_string(),
                display_id: "display-a".to_string(),
            })
            .expect("first binding should persist");
        store
            .upsert_surface_binding(NewSurfaceBinding {
                scope_id: "scope-a".into(),
                binding_key: "binding-a:2".to_string(),
                stream_id: "stream-b".to_string(),
                display_id: "display-b".to_string(),
            })
            .expect("second binding should persist");
        store
            .upsert_surface_binding(NewSurfaceBinding {
                scope_id: "scope-a".into(),
                binding_key: "binding-b:1".to_string(),
                stream_id: "stream-c".to_string(),
                display_id: "display-c".to_string(),
            })
            .expect("third binding should persist");

        store
            .upsert_surface_binding(NewSurfaceBinding {
                scope_id: "scope-b".into(),
                binding_key: "binding-a:1".to_string(),
                stream_id: "stream-other-scope".to_string(),
                display_id: "display-other-scope".to_string(),
            })
            .expect("another scope binding should persist");

        let bindings = store
            .list_surface_bindings(&facets_sync::ScopeId::from("scope-a"), "binding-a:")
            .expect("bindings should list");
        assert_eq!(bindings.len(), 2);
        assert_eq!(
            bindings
                .iter()
                .map(|binding| binding.display_id.as_str())
                .collect::<std::collections::BTreeSet<_>>(),
            ["display-a", "display-b"]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
        );
    }

    #[test]
    fn sqlcipher_surface_binding_rejects_duplicate_stream_for_different_key() {
        let tempdir = tempdir().expect("tempdir should open");
        let db_path = tempdir.path().join("surface-bindings-duplicate.sqlcipher");
        let mut store = SqlcipherLocalUpdateStore::open(SqlcipherStoreConfig::new(
            &db_path,
            SqlcipherDatabaseKey::from_passphrase("surface-binding-duplicate"),
        ))
        .expect("sqlcipher store should open");

        store
            .upsert_surface_binding(NewSurfaceBinding {
                scope_id: "scope-a".into(),
                binding_key: "binding-a".to_string(),
                stream_id: "stream-a".to_string(),
                display_id: "display-a".to_string(),
            })
            .expect("first binding should persist");

        let error = store
            .upsert_surface_binding(NewSurfaceBinding {
                scope_id: "scope-a".into(),
                binding_key: "binding-b".to_string(),
                stream_id: "stream-a".to_string(),
                display_id: "display-b".to_string(),
            })
            .expect_err("duplicate stream binding should fail");

        assert_eq!(
            error,
            StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct
            }
        );
    }
}
