use crate::validation::required_text_is_invalid;
use std::collections::BTreeSet;

use crate::{
    from_i64, insert_sync_outbox_item_for_update_in_transaction, insert_update_in_transaction,
    read_head_sequence, to_i64, validate_file_id, validate_new_file_tree_file_node_mapping,
    validate_new_file_tree_node, validate_new_sync_outbox_item, validate_scope_id,
    validate_space_id, validate_stream_id, validate_sync_outbox_claim_owner_id,
    validate_update_outbox_locator, FileTreeAdmissionStatus, FileTreeNodeKind,
    FileTreeOperationSyncPublishCancellation, NewFileTreeBaselineAdoption,
    NewFileTreeFileNodeMapping, NewFileTreeNode, NewFileTreeOperation, NewFileTreeSnapshot,
    NewOpaqueUpdate, NewSyncOutboxItem, StoreError, StoredFileTreeFileNodeMapping,
    StoredFileTreeNode, StoredFileTreeOperation, StoredFileTreeSnapshot, StoredSyncOutboxItem,
    UnpublishedPermanentFileDeleteDiscard,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

const SENSITIVE_SNAPSHOT_TOKENS: &[&[u8]] = &[
    b"plaintext",
    b"content-bytes",
    b"wrapped_key",
    b"wrappedKey",
    b"nonce",
    b"/Users/",
    b"file://",
    b"http://",
    b"https://",
    b"b2://",
    b"object_key",
    b"objectKey",
    b"provider_url",
    b"providerUrl",
];

pub(crate) fn commit_received_mls_file_tree_operation_to_connection(
    connection: &mut Connection,
    state: crate::ReceivedMlsApplicationState,
    operation: NewFileTreeOperation,
    content_key: Option<crate::NewFileContentKey>,
) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
    validate_file_tree_operation(&operation)?;
    if operation.stream_id != state.logical_stream_id
        || state.logical_kind != facets_crypto::EnvelopeKind::Update
    {
        return Err(StoreError::InvalidKeyingState);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    reject_deleted_file_tree_stream(&transaction, &operation.space_id, &operation.stream_id)?;
    validate_received_file_tree_space_authority(&transaction, &state, &operation.space_id)?;
    if let Some(outcome) =
        crate::prepare_received_mls_application_in_transaction(&transaction, &state)?
    {
        transaction.commit()?;
        return Ok(outcome);
    }
    let existing = load_file_tree_operation_from_transaction(
        &transaction,
        &operation.space_id,
        &operation.stream_id,
        &operation.operation_id,
    )?;
    let domain_effect_already_present = if let Some(existing) = existing {
        if !stored_file_tree_operation_matches_new(&existing, &operation) {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        true
    } else {
        insert_file_tree_operation_in_transaction(&transaction, operation)?;
        false
    };
    if let Some(content_key) = &content_key {
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesTreeSqlCommitReceivedMlsFileTreeOperationToConnectionCheckClock, prior_cause: None })?;
        crate::files::upsert_file_content_key_in_connection(
            &transaction,
            content_key,
            now_unix_ms,
        )?;
    }
    crate::finish_received_mls_application_in_transaction(&transaction, &state)?;
    transaction.commit()?;
    Ok(if domain_effect_already_present {
        crate::ReceivedMlsApplicationOutcome::CursorAdvanced
    } else {
        crate::ReceivedMlsApplicationOutcome::Applied
    })
}

fn stored_file_tree_operation_matches_new(
    stored: &StoredFileTreeOperation,
    new: &NewFileTreeOperation,
) -> bool {
    stored.space_id == new.space_id
        && stored.stream_id == new.stream_id
        && stored.operation_id == new.operation_id
        && stored.actor_id == new.actor_id
        && stored.local_order == new.local_order
        && stored.relay_sequence == new.relay_sequence
        && stored.authority_generation == new.authority_generation
        && stored.admission_status == new.admission_status
        && stored.parent_node_id == new.parent_node_id
        && stored.child_node_id == new.child_node_id
        && stored.metadata_kind == new.metadata_kind
        && stored.metadata_display_name == new.metadata_display_name
        && stored.metadata_sibling_order_key == new.metadata_sibling_order_key
        && stored.metadata_bytes == new.metadata_bytes
        && stored.envelope_sequence == new.envelope_sequence
}

pub(crate) fn load_file_tree_write_basis_from_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
) -> Result<crate::FileTreeWriteBasis, StoreError> {
    validate_space_id(space_id)?;
    validate_stream_id(stream_id)?;
    let transaction = connection.transaction()?;
    let basis = file_tree_write_basis_in_transaction(
        &transaction,
        &facets_sync::ScopeId::for_space(space_id),
        stream_id,
    )?;
    transaction.commit()?;
    Ok(basis)
}

fn file_tree_write_basis_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<crate::FileTreeWriteBasis, StoreError> {
    Ok(crate::FileTreeWriteBasis {
        head: read_head_sequence(transaction, scope_id, stream_id)?.unwrap_or(0),
        accepted_epoch: crate::load_sync_authority_state_from_transaction(
            transaction,
            scope_id,
            stream_id,
        )?
        .map(|stored| stored.authority.accepted_epoch),
    })
}

pub(crate) fn append_file_tree_operation_with_sync_publish_to_connection(
    connection: &mut Connection,
    operation: NewFileTreeOperation,
    update: NewOpaqueUpdate,
    outbox_item: NewSyncOutboxItem,
    basis: crate::FileTreeWriteBasis,
) -> Result<crate::FileTreeCommit<StoredFileTreeOperation>, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let appended = append_file_tree_operation_with_sync_publish_in_transaction(
        &transaction,
        operation,
        update,
        outbox_item,
        basis,
    )?;
    Ok(match appended {
        crate::FileTreeCommit::Committed((stored, _)) => {
            transaction.commit()?;
            crate::FileTreeCommit::Committed(stored)
        }
        crate::FileTreeCommit::BasisMoved => crate::FileTreeCommit::BasisMoved,
    })
}

pub(crate) fn append_file_tree_operation_with_sync_publish_in_transaction(
    transaction: &Transaction<'_>,
    operation: NewFileTreeOperation,
    update: NewOpaqueUpdate,
    outbox_item: NewSyncOutboxItem,
    basis: crate::FileTreeWriteBasis,
) -> Result<crate::FileTreeCommit<(StoredFileTreeOperation, StoredSyncOutboxItem)>, StoreError> {
    validate_file_tree_operation(&operation)?;
    validate_new_sync_outbox_item(&outbox_item)?;
    validate_update_outbox_locator(&update, &outbox_item)?;
    if operation.stream_id != update.stream_id
        || operation.envelope_sequence != Some(outbox_item.authorship.envelope().lane_sequence)
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if file_tree_write_basis_in_transaction(transaction, &update.scope_id, &update.stream_id)?
        != basis
    {
        return Ok(crate::FileTreeCommit::BasisMoved);
    }
    if basis.accepted_epoch != Some(operation.authority_generation)
        || outbox_item.authorship.envelope().epoch != operation.authority_generation
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let local_update_sequence =
        basis
            .head
            .checked_add(1)
            .ok_or(StoreError::NumericRange {
                field:
                    crate::StoreNumericField::FilesTreeSqlAppendFileTreeOperationWithSyncPublishInTransactionCheckRange, prior_cause: None })?;
    if operation.envelope_sequence != Some(local_update_sequence) {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let stored_operation = insert_file_tree_operation_in_transaction(transaction, operation)?;
    let stored_update = insert_update_in_transaction(
        transaction,
        update,
        local_update_sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    let stored_outbox = insert_sync_outbox_item_for_update_in_transaction(
        transaction,
        outbox_item,
        stored_update.sequence,
        &stored_update.stream_id,
    )?;
    Ok(crate::FileTreeCommit::Committed((
        stored_operation,
        stored_outbox,
    )))
}

pub(crate) fn reseal_file_tree_operation_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    local_update_sequence: u64,
    expected_authority_generation: u64,
    rebound_authority_generation: u64,
    reseal: &crate::FileTreeOperationReseal,
) -> Result<(), StoreError> {
    validate_space_id(&reseal.space_id)?;
    if required_text_is_invalid(&reseal.operation_id)
        || local_update_sequence == 0
        || expected_authority_generation == 0
        || rebound_authority_generation <= expected_authority_generation
        || reseal.expected_update_bytes.is_empty()
        || reseal.rebound_update_bytes.is_empty()
        || reseal.expected_update_bytes == reseal.rebound_update_bytes
        || reseal.rebound_author_signature.is_empty()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let operation = load_file_tree_operation_from_transaction(
        transaction,
        &reseal.space_id,
        stream_id,
        &reseal.operation_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if operation.admission_status != FileTreeAdmissionStatus::Local
        || operation.envelope_sequence != Some(local_update_sequence)
        || operation.authority_generation != expected_authority_generation
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let (origin_id, update_bytes) = transaction.query_row(
        "SELECT origin_id, update_bytes FROM opaque_updates
         WHERE scope_id = ?1 AND stream_id = ?2 AND sequence = ?3",
        params![
            scope_id.as_str(),
            stream_id,
            to_i64(
                local_update_sequence,
                crate::StoreNumericField::FilesTreeSqlResealFileTreeOperationInTransactionWriteLocalUpdateSequence
            )?
        ],
        |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, Vec<u8>>(1)?)),
    )?;
    if origin_id.as_deref() != Some(crate::FILE_TREE_OPERATION_ORIGIN)
        || update_bytes != reseal.expected_update_bytes
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let operation_changed = transaction.execute(
        r#"
        UPDATE file_tree_operations
        SET authority_generation = ?1, author_signature = ?7
        WHERE space_id = ?2
          AND stream_id = ?3
          AND operation_id = ?4
          AND authority_generation = ?5
          AND envelope_sequence = ?6
          AND admission_status = 'local'
        "#,
        params![
            to_i64(rebound_authority_generation, crate::StoreNumericField::FilesTreeSqlResealFileTreeOperationInTransactionWriteReboundAuthorityGeneration)?,
            reseal.space_id.as_str(),
            stream_id,
            &reseal.operation_id,
            to_i64(expected_authority_generation, crate::StoreNumericField::FilesTreeSqlResealFileTreeOperationInTransactionWriteExpectedAuthorityGeneration)?,
            to_i64(local_update_sequence, crate::StoreNumericField::FilesTreeSqlResealFileTreeOperationInTransactionWriteLocalUpdateSequenceStep2)?,
            &reseal.rebound_author_signature,
        ],
    )?;
    if operation_changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    crate::replace_opaque_update_bytes_in_transaction(
        transaction,
        scope_id,
        stream_id,
        local_update_sequence,
        crate::FILE_TREE_OPERATION_ORIGIN,
        &reseal.expected_update_bytes,
        &reseal.rebound_update_bytes,
    )
}

pub(crate) fn cancel_claimed_file_tree_operation_sync_publish_to_connection(
    connection: &mut Connection,
    cancellation: FileTreeOperationSyncPublishCancellation,
) -> Result<crate::FileTreeCommit<bool>, StoreError> {
    validate_space_id(&cancellation.space_id)?;
    validate_scope_id(&cancellation.scope_id)?;
    validate_stream_id(&cancellation.stream_id)?;
    validate_sync_outbox_claim_owner_id(&cancellation.claim_owner_id)?;
    if cancellation.outbox_id == 0
        || required_text_is_invalid(&cancellation.operation_id)
        || cancellation.local_update_sequence == 0
        || cancellation.expected_authority_generation == 0
        || cancellation.decided_at_epoch <= cancellation.expected_authority_generation
        || cancellation.expected_update_bytes.is_empty()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if file_tree_write_basis_in_transaction(
        &transaction,
        &cancellation.scope_id,
        &cancellation.stream_id,
    )?
    .accepted_epoch
        != Some(cancellation.decided_at_epoch)
    {
        return Ok(crate::FileTreeCommit::BasisMoved);
    }
    let operation = load_file_tree_operation_from_transaction(
        &transaction,
        &cancellation.space_id,
        &cancellation.stream_id,
        &cancellation.operation_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if operation.admission_status != FileTreeAdmissionStatus::Local
        || operation.envelope_sequence != Some(cancellation.local_update_sequence)
        || operation.authority_generation != cancellation.expected_authority_generation
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let linked = transaction
        .query_row(
            r#"
            SELECT updates.origin_id, updates.update_bytes,
                   outbox.published_relay_sequence
            FROM sync_outbox AS outbox
            INNER JOIN opaque_updates AS updates
              ON updates.scope_id = outbox.scope_id
             AND updates.stream_id = COALESCE(outbox.native_logical_stream_id, outbox.stream_id)
             AND updates.sequence = outbox.local_update_sequence
            WHERE outbox.id = ?1
              AND outbox.status = 'in-flight'
              AND outbox.claim_owner_id = ?2
              AND outbox.local_update_sequence = ?3
              AND outbox.scope_id = ?4
              AND outbox.native_logical_stream_id = ?5
              AND outbox.native_logical_kind = 'update'
              AND outbox.envelope_kind = 'update'
              AND outbox.protection_profile = ?6
            "#,
            params![
                to_i64(cancellation.outbox_id, crate::StoreNumericField::FilesTreeSqlCancelClaimedFileTreeOperationSyncPublishToConnectionWriteCancellationOutboxId)?,
                &cancellation.claim_owner_id,
                to_i64(cancellation.local_update_sequence, crate::StoreNumericField::FilesTreeSqlCancelClaimedFileTreeOperationSyncPublishToConnectionWriteLocalUpdateSequence)?,
                cancellation.scope_id.as_str(),
                &cancellation.stream_id,
                facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage.as_str(),
            ],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Vec<u8>>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((origin_id, update_bytes, published_relay_sequence)) = linked else {
        transaction.rollback()?;
        return Ok(crate::FileTreeCommit::Committed(false));
    };
    if origin_id.as_deref() != Some(crate::FILE_TREE_OPERATION_ORIGIN)
        || update_bytes != cancellation.expected_update_bytes
        || published_relay_sequence.is_some()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    if !crate::delete_sync_outbox_item_in_transaction(&transaction, cancellation.outbox_id)?
        || crate::delete_opaque_update_and_mutation_ledger_in_transaction(
            &transaction,
            &cancellation.scope_id,
            &cancellation.stream_id,
            cancellation.local_update_sequence,
        )? != 1
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    discard_unpublished_local_file_tree_operations_in_transaction(
        &transaction,
        &cancellation.space_id,
        &cancellation.stream_id,
        std::slice::from_ref(&cancellation.operation_id),
    )?;
    transaction.commit()?;
    Ok(crate::FileTreeCommit::Committed(true))
}

pub(crate) fn confirm_local_file_tree_operation_relay_sequence_in_transaction(
    transaction: &Transaction<'_>,
    outbox_id: u64,
    relay_sequence: u64,
) -> Result<(), StoreError> {
    let published = transaction
        .query_row(
            r#"
            SELECT outbox.native_logical_stream_id, outbox.local_update_sequence
            FROM sync_outbox AS outbox
            INNER JOIN opaque_updates AS updates
              ON updates.scope_id = outbox.scope_id
             AND updates.stream_id = outbox.native_logical_stream_id
             AND updates.sequence = outbox.local_update_sequence
            WHERE outbox.id = ?1
              AND outbox.native_logical_kind = 'update'
              AND updates.origin_id = ?2
            "#,
            params![to_i64(outbox_id, crate::StoreNumericField::FilesTreeSqlConfirmLocalFileTreeOperationRelaySequenceInTransactionWriteCancellationOutboxId)?, crate::FILE_TREE_OPERATION_ORIGIN],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let Some((stream_id, local_update_sequence)) = published else {
        return Ok(());
    };
    let confirmed = transaction.execute(
        r#"
        UPDATE file_tree_operations
        SET relay_sequence = ?3
        WHERE stream_id = ?1
          AND envelope_sequence = ?2
          AND admission_status = 'local'
          AND (relay_sequence IS NULL OR relay_sequence = ?3)
        "#,
        params![&stream_id, local_update_sequence, to_i64(relay_sequence, crate::StoreNumericField::FilesTreeSqlConfirmLocalFileTreeOperationRelaySequenceInTransactionWriteRelaySequence)?],
    )?;
    if confirmed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn discard_unpublished_local_file_tree_work_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    let stream_id = facets_sync::files_tree_stream_id(space_id);
    let operation_ids = {
        let mut statement = transaction.prepare(
            r#"
            SELECT operation.operation_id
            FROM file_tree_operations AS operation
            WHERE operation.space_id = ?1
              AND operation.stream_id = ?2
              AND operation.admission_status = 'local'
              AND operation.relay_sequence IS NULL
            ORDER BY operation.operation_id
            "#,
        )?;
        let operation_ids = statement
            .query_map(params![space_id.as_str(), &stream_id], |row| {
                row.get::<_, String>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        operation_ids
    };
    discard_unpublished_local_file_tree_operations_in_transaction(
        transaction,
        space_id,
        &stream_id,
        &operation_ids,
    )
}

fn discard_unpublished_local_file_tree_operations_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    operation_ids: &[String],
) -> Result<(), StoreError> {
    let mut discarded = Vec::with_capacity(operation_ids.len());
    for operation_id in operation_ids {
        let operation = load_file_tree_operation_from_transaction(
            transaction,
            space_id,
            stream_id,
            operation_id,
        )?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
        if operation.admission_status != FileTreeAdmissionStatus::Local
            || transaction.execute(
                r#"
                DELETE FROM file_tree_operations
                WHERE space_id = ?1 AND stream_id = ?2 AND operation_id = ?3
                  AND admission_status = 'local'
                "#,
                params![space_id.as_str(), stream_id, operation_id],
            )? != 1
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        if let Some(file_id) =
            file_tree_metadata_file_id(&operation.metadata_bytes, "permanentDelete")
        {
            super::discard_pending_permanent_delete_tombstone_in_transaction(
                transaction,
                &file_id,
            )?;
        }
        discarded.push(operation);
    }
    for operation in discarded
        .iter()
        .filter(|operation| operation.metadata_kind == FileTreeNodeKind::File)
    {
        let Some(file_id) = file_tree_metadata_file_id(&operation.metadata_bytes, "fileIndex")
        else {
            continue;
        };
        if load_file_tree_operations_for_node(
            transaction,
            space_id,
            stream_id,
            &operation.child_node_id,
        )? {
            continue;
        }
        super::fail_closed_upload_jobs_for_discarded_file_tree_create_in_transaction(
            transaction,
            &file_id,
        )?;
    }
    Ok(())
}

pub(crate) fn discard_unpublished_permanent_file_delete_to_connection(
    connection: &mut Connection,
    discard: UnpublishedPermanentFileDeleteDiscard,
) -> Result<bool, StoreError> {
    validate_space_id(&discard.space_id)?;
    validate_scope_id(&discard.scope_id)?;
    validate_stream_id(&discard.stream_id)?;
    validate_required("tombstone_id", &discard.tombstone_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(operation_id) = &discard.operation_id {
        let Some(operation) = load_file_tree_operation_from_transaction(
            &transaction,
            &discard.space_id,
            &discard.stream_id,
            operation_id,
        )?
        else {
            transaction.rollback()?;
            return Ok(false);
        };
        if operation.admission_status != FileTreeAdmissionStatus::Local {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        if let Some(local_update_sequence) = operation.envelope_sequence {
            let outbox = transaction
                .query_row(
                    &format!(
                        "SELECT outbox.id, {refused}, outbox.published_relay_sequence
                         FROM sync_outbox AS outbox
                         WHERE outbox.scope_id = ?1
                           AND COALESCE(outbox.native_logical_stream_id, outbox.stream_id) = ?2
                           AND outbox.local_update_sequence = ?3",
                        refused = crate::sync::outbox_row_publish_refused("outbox"),
                    ),
                    params![
                        discard.scope_id.as_str(),
                        &discard.stream_id,
                        to_i64(local_update_sequence, crate::StoreNumericField::FilesTreeSqlDiscardUnpublishedPermanentFileDeleteToConnectionWriteLocalUpdateSequence)?
                    ],
                    |row| {
                        Ok((
                            row.get::<_, i64>(0)?,
                            row.get::<_, bool>(1)?,
                            row.get::<_, Option<i64>>(2)?,
                        ))
                    },
                )
                .optional()?;
            let Some((outbox_id, refused_by_current_authority, None)) = outbox else {
                transaction.rollback()?;
                return Ok(false);
            };
            if !refused_by_current_authority
                || !crate::delete_sync_outbox_item_in_transaction(
                    &transaction,
                    from_i64(outbox_id, crate::StoreNumericField::FilesTreeSqlDiscardUnpublishedPermanentFileDeleteToConnectionReadOutboxId)?,
                )?
            {
                transaction.rollback()?;
                return Ok(false);
            }
            crate::delete_opaque_update_and_mutation_ledger_in_transaction(
                &transaction,
                &discard.scope_id,
                &discard.stream_id,
                local_update_sequence,
            )?;
        }
        if transaction.execute(
            r#"
            DELETE FROM file_tree_operations
            WHERE space_id = ?1 AND stream_id = ?2 AND operation_id = ?3
              AND admission_status = 'local'
            "#,
            params![discard.space_id.as_str(), &discard.stream_id, operation_id],
        )? != 1
        {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    if crate::files::delete_pending_file_manifest_tombstone_in_transaction(
        &transaction,
        &discard.tombstone_id,
    )? != 1
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    transaction.commit()?;
    Ok(true)
}

fn insert_file_tree_operation_in_transaction(
    transaction: &Transaction<'_>,
    operation: NewFileTreeOperation,
) -> Result<StoredFileTreeOperation, StoreError> {
    validate_file_tree_operation(&operation)?;
    reject_file_tree_operation_position_conflict(transaction, &operation)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesTreeSqlInsertFileTreeOperationInTransactionCheckClock,
        prior_cause: None,
    })?;
    transaction.execute(
        r#"
        INSERT INTO file_tree_operations (
          space_id,
          stream_id,
          operation_id,
          actor_id,
          local_order,
          relay_sequence,
          authority_generation,
          admission_status,
          admitted_at_unix_ms,
          parent_node_id,
          child_node_id,
          metadata_kind,
          metadata_display_name,
          metadata_sibling_order_key,
          metadata_bytes,
          author_signature,
          envelope_sequence,
          applied_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
        "#,
        params![
            operation.space_id.as_str(),
            &operation.stream_id,
            &operation.operation_id,
            &operation.actor_id,
            operation.local_order.map(|value| to_i64(value, crate::StoreNumericField::FilesTreeSqlInsertFileTreeOperationInTransactionWriteValue)).transpose()?,
            operation.relay_sequence.map(|value| to_i64(value, crate::StoreNumericField::FilesTreeSqlInsertFileTreeOperationInTransactionWriteValue2)).transpose()?,
            to_i64(operation.authority_generation, crate::StoreNumericField::FilesTreeSqlInsertFileTreeOperationInTransactionWriteOperationAuthorityGeneration)?,
            operation.admission_status.as_storage_str(),
            to_i64(now_unix_ms, crate::StoreNumericField::FilesTreeSqlInsertFileTreeOperationInTransactionWriteNowUnixMs)?,
            &operation.parent_node_id,
            &operation.child_node_id,
            operation.metadata_kind.as_storage_str(),
            &operation.metadata_display_name,
            &operation.metadata_sibling_order_key,
            &operation.metadata_bytes,
            operation.author_signature.as_deref(),
            operation.envelope_sequence.map(|value| to_i64(value, crate::StoreNumericField::FilesTreeSqlInsertFileTreeOperationInTransactionWriteValue3)).transpose()?,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesTreeSqlInsertFileTreeOperationInTransactionWriteNowUnixMsStep2)?,
        ],
    )?;
    let stored = load_file_tree_operation_from_transaction(
        transaction,
        &operation.space_id,
        &operation.stream_id,
        &operation.operation_id,
    )?
    .ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::FileTreeOperationVanishedAfterInsert,
        )
    })?;
    Ok(stored)
}

pub(crate) fn list_file_tree_operations_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
) -> Result<Vec<StoredFileTreeOperation>, StoreError> {
    validate_space_id(space_id)?;
    validate_stream_id(stream_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT operation_id
        FROM file_tree_operations
        WHERE space_id = ?1 AND stream_id = ?2
        ORDER BY relay_sequence IS NULL ASC, relay_sequence ASC, local_order ASC, operation_id ASC
        "#,
    )?;
    let mut rows = statement.query(params![space_id.as_str(), stream_id])?;
    let mut operation_ids = Vec::new();
    while let Some(row) = rows.next()? {
        operation_ids.push(row.get::<_, String>(0)?);
    }
    operation_ids
        .into_iter()
        .map(|operation_id| {
            load_file_tree_operation_from_transaction(
                connection,
                space_id,
                stream_id,
                &operation_id,
            )?
            .ok_or({
                StoreError::InvariantViolation(
                    crate::StoreInvariantFailure::FileTreeOperationMissingDuringList,
                )
            })
        })
        .collect()
}

pub(crate) fn save_file_tree_snapshot_to_connection(
    connection: &mut Connection,
    snapshot: NewFileTreeSnapshot,
) -> Result<StoredFileTreeSnapshot, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_file_tree_snapshot_in_connection(&transaction, snapshot)?;
    transaction.commit()?;
    Ok(stored)
}

fn save_file_tree_snapshot_in_connection(
    connection: &Connection,
    snapshot: NewFileTreeSnapshot,
) -> Result<StoredFileTreeSnapshot, StoreError> {
    validate_file_tree_snapshot(&snapshot)?;
    if let Some(existing) = load_file_tree_snapshot_at_from_connection(
        connection,
        &snapshot.space_id,
        &snapshot.stream_id,
        snapshot.relay_sequence,
    )? {
        if existing.confirmed_state != snapshot.confirmed_state {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        return Ok(existing);
    }
    let now_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesTreeSqlSaveFileTreeSnapshotInConnectionCheckClock,
            prior_cause: None,
        })?;
    connection.execute(
        r#"
        INSERT INTO file_tree_snapshots (
          space_id,
          stream_id,
          relay_sequence,
          confirmed_state,
          created_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5)
        "#,
        params![
            snapshot.space_id.as_str(),
            &snapshot.stream_id,
            to_i64(snapshot.relay_sequence, crate::StoreNumericField::FilesTreeSqlSaveFileTreeSnapshotInConnectionWriteRelaySequence)?,
            &snapshot.confirmed_state,
            to_i64(now_unix_ms, crate::StoreNumericField::FilesTreeSqlSaveFileTreeSnapshotInConnectionWriteNowUnixMs)?,
        ],
    )?;
    Ok(StoredFileTreeSnapshot {
        space_id: snapshot.space_id,
        stream_id: snapshot.stream_id,
        relay_sequence: snapshot.relay_sequence,
        confirmed_state: snapshot.confirmed_state,
        created_at_unix_ms: now_unix_ms,
    })
}

pub(crate) fn adopt_join_bundle_file_tree_baseline_to_connection(
    connection: &mut Connection,
    adoption: NewFileTreeBaselineAdoption,
) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
    commit_file_tree_baseline_adoption(connection, adoption)
}

fn commit_file_tree_baseline_adoption(
    connection: &mut Connection,
    adoption: NewFileTreeBaselineAdoption,
) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
    let NewFileTreeBaselineAdoption {
        settlement,
        snapshot,
        join_relay_sequence,
        operations,
        files_index,
        content_keys,
        permanently_deleted_file_ids,
        projected_nodes,
        file_node_mappings,
        retained_node_ids,
    } = adoption;
    let (space_id, stream_id) = (settlement.space_id.clone(), settlement.stream_id.clone());
    if let Some(snapshot) = snapshot.as_ref() {
        validate_file_tree_snapshot(snapshot)?;
        if snapshot.space_id != space_id || snapshot.stream_id != stream_id {
            return Err(StoreError::InvalidKeyingState);
        }
    }
    let join_state_matches_pin = match snapshot.as_ref() {
        Some(snapshot) => snapshot.relay_sequence == join_relay_sequence,
        None => join_relay_sequence == 0 && operations.is_empty(),
    };
    if !join_state_matches_pin {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    for operation in &operations {
        validate_file_tree_operation(operation)?;
        if operation.space_id != space_id
            || operation.stream_id != stream_id
            || operation
                .relay_sequence
                .is_none_or(|relay_sequence| relay_sequence > join_relay_sequence)
        {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }
    for node in &projected_nodes {
        validate_new_file_tree_node(node)?;
        if node.space_id != space_id {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }
    for mapping in &file_node_mappings {
        validate_new_file_tree_file_node_mapping(mapping)?;
        if mapping.space_id != space_id {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    reject_deleted_file_tree_stream(&transaction, &space_id, &stream_id)?;
    let native_lane = {
        let scope_id = facets_sync::ScopeId::for_space(&space_id);
        match crate::join_bundle_entry_arrival_in_transaction(
            &transaction,
            &scope_id,
            settlement.target_epoch,
            &settlement.stream_id,
        )? {
            crate::JoinBundleEntryArrival::Pending => {}
            crate::JoinBundleEntryArrival::NotRequired => {
                crate::settle_join_bundle_entry_in_transaction(&transaction, &settlement, false)?;
                transaction.commit()?;
                return Ok(crate::ReceivedMlsApplicationOutcome::CursorAdvanced);
            }
            crate::JoinBundleEntryArrival::NoInstall
            | crate::JoinBundleEntryArrival::AwaitingStructure => {
                transaction.commit()?;
                return Ok(crate::ReceivedMlsApplicationOutcome::CursorAdvanced);
            }
            crate::JoinBundleEntryArrival::EpochMismatch => {
                return Err(StoreError::DocumentLaneAuthorityGap(
                    crate::DocumentLaneAuthorityGap::JoinBundleEpochDisagrees,
                ));
            }
        }
        let native_lane_id =
            crate::load_space_authority_record_from_connection(&transaction, &space_id)?
                .ok_or(StoreError::DocumentLaneAuthorityGap(
                    crate::DocumentLaneAuthorityGap::SpaceAuthorityMissing,
                ))?
                .sync_stream_id;
        (scope_id, native_lane_id)
    };

    let mut domain_effect_already_present = true;
    for operation in operations {
        if let Some(existing) = load_file_tree_operation_from_transaction(
            &transaction,
            &operation.space_id,
            &operation.stream_id,
            &operation.operation_id,
        )? {
            if !existing.matches(&operation) {
                return Err(StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                });
            }
        } else {
            insert_file_tree_operation_in_transaction(&transaction, operation)?;
            domain_effect_already_present = false;
        }
    }
    for projection in &files_index {
        crate::apply_remote_files_index_projection_in_connection(&transaction, projection)?;
    }
    let now_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::FilesTreeSqlCommitFileTreeBaselineAdoptionCheckClock,
            prior_cause: None,
        })?;
    for content_key in &content_keys {
        if !files_index.iter().any(|projection| {
            projection.manifest.file_id == content_key.file_id
                && projection.manifest.space_id == content_key.space_id
                && projection.manifest.revision_id == content_key.revision_id
        }) {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        crate::files::upsert_file_content_key_in_connection(
            &transaction,
            content_key,
            now_unix_ms,
        )?;
    }
    for file_id in permanently_deleted_file_ids {
        super::manifest_sql::remove_file_manifest_projection_for_permanent_delete_in_transaction(
            &transaction,
            &file_id,
        )?;
    }
    for node in projected_nodes {
        upsert_projected_file_tree_node_in_transaction(&transaction, node)?;
    }
    for mapping in file_node_mappings {
        upsert_projected_file_tree_file_node_mapping_in_transaction(&transaction, mapping)?;
    }
    prune_file_tree_projection_in_transaction(&transaction, &space_id, &retained_node_ids)?;

    if let Some(snapshot) = snapshot {
        if load_file_tree_snapshot_at_from_connection(
            &transaction,
            &space_id,
            &stream_id,
            snapshot.relay_sequence,
        )?
        .is_none()
        {
            domain_effect_already_present = false;
        }
        save_file_tree_snapshot_in_connection(&transaction, snapshot)?;
    }
    let join_position = crate::load_native_lane_join_position_from_connection(
        &transaction,
        &native_lane.0,
        &native_lane.1,
    )?;
    match join_position {
        None => {
            return Err(StoreError::DocumentLaneAuthorityGap(
                crate::DocumentLaneAuthorityGap::NativeJoinPositionMissing,
            ))
        }
        Some(join_position) if join_relay_sequence < join_position => {
            return Err(StoreError::DocumentLaneAuthorityGap(
                crate::DocumentLaneAuthorityGap::FilesBaselineBeforeJoinPosition,
            ))
        }
        Some(_) => {}
    }
    record_file_tree_projection_revision_in_transaction(&transaction, &space_id, &stream_id, None)?;
    crate::settle_join_bundle_entry_in_transaction(&transaction, &settlement, true)?;
    transaction.commit()?;
    Ok(if domain_effect_already_present {
        crate::ReceivedMlsApplicationOutcome::CursorAdvanced
    } else {
        crate::ReceivedMlsApplicationOutcome::Applied
    })
}

fn validate_received_file_tree_space_authority(
    connection: &Connection,
    state: &crate::ReceivedMlsApplicationState,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    let authority_space_id = connection
        .query_row(
            "SELECT space_id FROM sync_stream_authority WHERE scope_id = ?1 AND stream_id = ?2",
            params![&state.expected_epoch.scope_id, &state.logical_stream_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or(StoreError::InvalidKeyingState)?;
    if authority_space_id != *space_id {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(())
}

fn reject_file_tree_operation_position_conflict(
    connection: &Connection,
    operation: &NewFileTreeOperation,
) -> Result<(), StoreError> {
    for (column, position) in [
        ("relay_sequence", operation.relay_sequence),
        ("local_order", operation.local_order),
    ] {
        let Some(position) = position else {
            continue;
        };
        let occupied = connection.query_row(
            &format!(
                "SELECT EXISTS(SELECT 1 FROM file_tree_operations
                 WHERE space_id = ?1 AND stream_id = ?2 AND {column} = ?3)"
            ),
            params![
                operation.space_id.as_str(),
                &operation.stream_id,
                to_i64(position, crate::StoreNumericField::FilesTreeSqlRejectFileTreeOperationPositionConflictWritePosition)?,
            ],
            |row| row.get::<_, bool>(0),
        )?;
        if occupied {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }
    Ok(())
}

fn reject_deleted_file_tree_stream(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
) -> Result<(), StoreError> {
    if crate::is_deleted_surface_stream_in_connection(
        connection,
        &facets_sync::ScopeId::for_space(space_id),
        stream_id,
    )? {
        return Err(StoreError::DeletedSurfaceStream);
    }
    Ok(())
}

pub(crate) fn load_file_tree_snapshot_at_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    relay_sequence: u64,
) -> Result<Option<StoredFileTreeSnapshot>, StoreError> {
    validate_space_id(space_id)?;
    validate_stream_id(stream_id)?;
    if relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    connection
        .query_row(
            r#"
            SELECT space_id, stream_id, relay_sequence, confirmed_state, created_at_unix_ms
            FROM file_tree_snapshots
            WHERE space_id = ?1 AND stream_id = ?2 AND relay_sequence = ?3
            "#,
            params![space_id.as_str(), stream_id, to_i64(relay_sequence, crate::StoreNumericField::FilesTreeSqlLoadFileTreeSnapshotAtFromConnectionWriteRelaySequence)?],
            file_tree_snapshot_from_row,
        )
        .optional()
        .map_err(Into::into)
}

pub(crate) fn compact_file_tree_at_checkpoint_to_connection(
    connection: &mut Connection,
    snapshot: NewFileTreeSnapshot,
    retained_operation_ids: &std::collections::BTreeSet<String>,
) -> Result<StoredFileTreeSnapshot, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    reject_deleted_file_tree_stream(&transaction, &snapshot.space_id, &snapshot.stream_id)?;
    let covered = {
        let mut statement = transaction.prepare(
            r#"
            SELECT operation_id FROM file_tree_operations
            WHERE space_id = ?1 AND stream_id = ?2
              AND relay_sequence IS NOT NULL AND relay_sequence <= ?3
            "#,
        )?;
        let rows = statement.query_map(
            params![
                snapshot.space_id.as_str(),
                &snapshot.stream_id,
                to_i64(snapshot.relay_sequence, crate::StoreNumericField::FilesTreeSqlCompactFileTreeAtCheckpointToConnectionWriteRelaySequence)?
            ],
            |row| row.get::<_, String>(0),
        )?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    for operation_id in covered
        .iter()
        .filter(|operation_id| !retained_operation_ids.contains(*operation_id))
    {
        transaction.execute(
            "DELETE FROM file_tree_operations
             WHERE space_id = ?1 AND stream_id = ?2 AND operation_id = ?3",
            params![
                snapshot.space_id.as_str(),
                &snapshot.stream_id,
                operation_id
            ],
        )?;
    }
    transaction.execute(
        r#"
        DELETE FROM file_tree_snapshots
        WHERE space_id = ?1 AND stream_id = ?2 AND relay_sequence < ?3
        "#,
        params![
            snapshot.space_id.as_str(),
            &snapshot.stream_id,
            to_i64(snapshot.relay_sequence, crate::StoreNumericField::FilesTreeSqlCompactFileTreeAtCheckpointToConnectionWriteRelaySequenceStep2)?
        ],
    )?;
    let stored = save_file_tree_snapshot_in_connection(&transaction, snapshot)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn load_latest_file_tree_snapshot_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
) -> Result<Option<StoredFileTreeSnapshot>, StoreError> {
    validate_space_id(space_id)?;
    validate_stream_id(stream_id)?;
    connection
        .query_row(
            r#"
            SELECT space_id, stream_id, relay_sequence, confirmed_state, created_at_unix_ms
            FROM file_tree_snapshots
            WHERE space_id = ?1 AND stream_id = ?2
            ORDER BY relay_sequence DESC
            LIMIT 1
            "#,
            params![space_id.as_str(), stream_id],
            file_tree_snapshot_from_row,
        )
        .optional()
        .map_err(Into::into)
}

pub(crate) fn upsert_projected_file_tree_node_to_connection(
    connection: &mut Connection,
    node: NewFileTreeNode,
) -> Result<StoredFileTreeNode, StoreError> {
    validate_new_file_tree_node(&node)?;
    let transaction = connection.transaction()?;
    let stored = upsert_projected_file_tree_node_in_transaction(&transaction, node)?;
    transaction.commit()?;
    Ok(stored)
}

fn upsert_projected_file_tree_node_in_transaction(
    transaction: &Transaction<'_>,
    node: NewFileTreeNode,
) -> Result<StoredFileTreeNode, StoreError> {
    validate_new_file_tree_node(&node)?;
    validate_projected_file_tree_node_against_connection(transaction, &node)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesTreeSqlUpsertProjectedFileTreeNodeInTransactionCheckClock, prior_cause: None })?;
    let created_at_unix_ms =
        load_file_tree_node_from_connection(transaction, &node.space_id, &node.node_id)?
            .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);
    transaction.execute(
        r#"
        INSERT INTO file_tree_nodes (
          space_id,
          node_id,
          parent_node_id,
          node_kind,
          file_id,
          legacy_folder_id,
          display_name,
          sibling_order_key,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(space_id, node_id) DO UPDATE SET
          parent_node_id = excluded.parent_node_id,
          node_kind = excluded.node_kind,
          file_id = excluded.file_id,
          legacy_folder_id = excluded.legacy_folder_id,
          display_name = excluded.display_name,
          sibling_order_key = excluded.sibling_order_key,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            node.space_id.as_str(),
            &node.node_id,
            &node.parent_node_id,
            node.node_kind.as_storage_str(),
            &node.file_id,
            &node.legacy_folder_id,
            &node.display_name,
            &node.sibling_order_key,
            to_i64(
                created_at_unix_ms,
                crate::StoreNumericField::FilesTreeSqlUpsertProjectedFileTreeNodeInTransactionWriteCreatedAtUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesTreeSqlUpsertProjectedFileTreeNodeInTransactionWriteNowUnixMs
            )?,
        ],
    )?;
    let stored = load_file_tree_node_from_connection(transaction, &node.space_id, &node.node_id)?
        .ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::ProjectedFileTreeNodeVanishedAfterUpsert,
        )
    })?;
    Ok(stored)
}

pub(crate) fn upsert_projected_file_tree_file_node_mapping_to_connection(
    connection: &mut Connection,
    mapping: NewFileTreeFileNodeMapping,
) -> Result<StoredFileTreeFileNodeMapping, StoreError> {
    validate_new_file_tree_file_node_mapping(&mapping)?;
    let transaction = connection.transaction()?;
    let stored =
        upsert_projected_file_tree_file_node_mapping_in_transaction(&transaction, mapping)?;
    transaction.commit()?;
    Ok(stored)
}

fn upsert_projected_file_tree_file_node_mapping_in_transaction(
    transaction: &Transaction<'_>,
    mapping: NewFileTreeFileNodeMapping,
) -> Result<StoredFileTreeFileNodeMapping, StoreError> {
    validate_new_file_tree_file_node_mapping(&mapping)?;
    validate_projected_file_tree_file_node_mapping_against_connection(transaction, &mapping)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::FilesTreeSqlUpsertProjectedFileTreeFileNodeMappingInTransactionCheckClock, prior_cause: None })?;
    let created_at_unix_ms = load_file_tree_node_for_file_from_connection(
        transaction,
        &mapping.space_id,
        &mapping.file_id,
    )?
    .map_or(now_unix_ms, |stored| stored.created_at_unix_ms);
    transaction.execute(
        r#"
        INSERT INTO file_tree_file_node_mappings (
          space_id,
          file_id,
          node_id,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(space_id, file_id) DO UPDATE SET
          node_id = excluded.node_id,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            mapping.space_id.as_str(),
            &mapping.file_id,
            &mapping.node_id,
            to_i64(
                created_at_unix_ms,
                crate::StoreNumericField::FilesTreeSqlUpsertProjectedFileTreeFileNodeMappingInTransactionWriteCreatedAtUnixMs
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::FilesTreeSqlUpsertProjectedFileTreeFileNodeMappingInTransactionWriteNowUnixMs
            )?,
        ],
    )?;
    let stored = load_file_tree_node_for_file_from_connection(
        transaction,
        &mapping.space_id,
        &mapping.file_id,
    )?
    .ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::ProjectedFileNodeMappingVanishedAfterUpsert,
        )
    })?;
    Ok(stored)
}

pub(crate) fn load_file_tree_node_for_file_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    file_id: &str,
) -> Result<Option<StoredFileTreeFileNodeMapping>, StoreError> {
    validate_space_id(space_id)?;
    validate_file_id(file_id)?;
    connection
        .query_row(
            r#"
            SELECT space_id, file_id, node_id, created_at_unix_ms, updated_at_unix_ms
            FROM file_tree_file_node_mappings
            WHERE space_id = ?1 AND file_id = ?2
            "#,
            params![space_id.as_str(), file_id],
            |row| {
                Ok(StoredFileTreeFileNodeMapping {
                    space_id: row.get::<_, String>("space_id").map(Into::into)?,
                    file_id: row.get("file_id")?,
                    node_id: row.get("node_id")?,
                    created_at_unix_ms: from_i64(
                        row.get("created_at_unix_ms")?,
                        crate::StoreNumericField::FilesTreeSqlLoadFileTreeNodeForFileFromConnectionReadCreatedAtUnixMs,
                    )
                    .map_err(rusqlite::Error::from)?,
                    updated_at_unix_ms: from_i64(
                        row.get("updated_at_unix_ms")?,
                        crate::StoreNumericField::FilesTreeSqlLoadFileTreeNodeForFileFromConnectionReadUpdatedAtUnixMs,
                    )
                    .map_err(rusqlite::Error::from)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

pub(crate) fn list_file_tree_nodes_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredFileTreeNode>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT
          space_id,
          node_id,
          parent_node_id,
          node_kind,
          file_id,
          legacy_folder_id,
          display_name,
          sibling_order_key,
          created_at_unix_ms,
          updated_at_unix_ms
        FROM file_tree_nodes
        WHERE space_id = ?1
        ORDER BY node_kind ASC, node_id ASC
        "#,
    )?;
    let mut rows = statement.query(params![space_id.as_str()])?;
    let mut nodes = Vec::new();
    while let Some(row) = rows.next()? {
        nodes.push(file_tree_node_from_row(row)?);
    }
    Ok(nodes)
}

pub(crate) fn load_file_tree_projection_source_from_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
) -> Result<crate::FileTreeProjectionSource, StoreError> {
    let transaction = connection.transaction()?;
    let operations = list_file_tree_operations_from_connection(&transaction, space_id, stream_id)?;
    let confirmed =
        load_latest_file_tree_snapshot_from_connection(&transaction, space_id, stream_id)?;
    let (operations_revision, _) =
        load_file_tree_projection_revisions_in_transaction(&transaction, space_id, stream_id)?;
    transaction.commit()?;
    Ok(crate::FileTreeProjectionSource {
        operations,
        confirmed,
        operations_revision,
    })
}

fn load_file_tree_projection_revisions_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
) -> Result<(i64, i64), StoreError> {
    let revisions = transaction
        .query_row(
            "SELECT operations_revision, projected_revision FROM file_tree_projection_revisions
             WHERE space_id = ?1 AND stream_id = ?2",
            params![space_id.as_str(), stream_id],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    Ok(revisions.unwrap_or((0, 0)))
}

fn record_file_tree_projection_revision_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    projected_revision: Option<i64>,
) -> Result<(), StoreError> {
    match projected_revision {
        Some(projected_revision) => transaction.execute(
            "UPDATE file_tree_projection_revisions SET projected_revision = ?3
             WHERE space_id = ?1 AND stream_id = ?2",
            params![space_id.as_str(), stream_id, projected_revision],
        )?,
        None => transaction.execute(
            "UPDATE file_tree_projection_revisions SET projected_revision = operations_revision
             WHERE space_id = ?1 AND stream_id = ?2",
            params![space_id.as_str(), stream_id],
        )?,
    };
    Ok(())
}

pub(crate) fn replace_file_tree_projection_at_revision_in_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    operations_revision: i64,
    files_index: &[crate::NewRemoteFilesIndexProjection],
    projected_nodes: Vec<NewFileTreeNode>,
    file_node_mappings: Vec<NewFileTreeFileNodeMapping>,
    retained_node_ids: &[String],
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    validate_stream_id(stream_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let (current_revision, projected_revision) =
        load_file_tree_projection_revisions_in_transaction(&transaction, space_id, stream_id)?;
    if operations_revision > current_revision {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if projected_revision > operations_revision {
        transaction.commit()?;
        return Ok(false);
    }
    for projection in files_index {
        crate::apply_remote_files_index_projection_in_connection(&transaction, projection)?;
    }
    for node in projected_nodes {
        upsert_projected_file_tree_node_in_transaction(&transaction, node)?;
    }
    for mapping in file_node_mappings {
        upsert_projected_file_tree_file_node_mapping_in_transaction(&transaction, mapping)?;
    }
    prune_file_tree_projection_in_transaction(&transaction, space_id, retained_node_ids)?;
    record_file_tree_projection_revision_in_transaction(
        &transaction,
        space_id,
        stream_id,
        Some(operations_revision),
    )?;
    transaction.commit()?;
    Ok(true)
}

fn prune_file_tree_projection_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    retained_node_ids: &[String],
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    let retained_node_ids = retained_node_ids
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    if retained_node_ids.is_empty()
        || retained_node_ids
            .iter()
            .any(|node_id| required_text_is_invalid(node_id))
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let stale_mapping_file_ids = {
        let mut statement = transaction.prepare(
            r#"
            SELECT file_id, node_id
            FROM file_tree_file_node_mappings
            WHERE space_id = ?1
            "#,
        )?;
        let mut rows = statement.query(params![space_id.as_str()])?;
        let mut stale_file_ids = Vec::new();
        while let Some(row) = rows.next()? {
            let file_id: String = row.get("file_id")?;
            let node_id: String = row.get("node_id")?;
            if !retained_node_ids.contains(node_id.as_str()) {
                stale_file_ids.push(file_id);
            }
        }
        stale_file_ids
    };
    let stale_node_ids = list_file_tree_nodes_from_connection(transaction, space_id)?
        .into_iter()
        .filter(|node| !retained_node_ids.contains(node.node_id.as_str()))
        .map(|node| node.node_id)
        .collect::<Vec<_>>();

    for file_id in stale_mapping_file_ids {
        transaction.execute(
            r#"
            DELETE FROM file_tree_file_node_mappings
            WHERE space_id = ?1 AND file_id = ?2
            "#,
            params![space_id.as_str(), &file_id],
        )?;
    }
    for node_id in stale_node_ids {
        transaction.execute(
            r#"
            DELETE FROM file_tree_file_node_mappings
            WHERE space_id = ?1 AND node_id = ?2
            "#,
            params![space_id.as_str(), &node_id],
        )?;
        transaction.execute(
            r#"
            DELETE FROM file_tree_nodes
            WHERE space_id = ?1 AND node_id = ?2
            "#,
            params![space_id.as_str(), &node_id],
        )?;
    }
    Ok(())
}

fn load_file_tree_node_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    node_id: &str,
) -> Result<Option<StoredFileTreeNode>, StoreError> {
    validate_space_id(space_id)?;
    validate_required("node_id", node_id)?;
    connection
        .query_row(
            r#"
            SELECT
              space_id,
              node_id,
              parent_node_id,
              node_kind,
              file_id,
              legacy_folder_id,
              display_name,
              sibling_order_key,
              created_at_unix_ms,
              updated_at_unix_ms
            FROM file_tree_nodes
            WHERE space_id = ?1 AND node_id = ?2
            "#,
            params![space_id.as_str(), node_id],
            file_tree_node_from_row,
        )
        .optional()
        .map_err(Into::into)
}

fn load_file_tree_operation_from_transaction(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    operation_id: &str,
) -> Result<Option<StoredFileTreeOperation>, StoreError> {
    connection
        .query_row(
            r#"
            SELECT
              space_id,
              stream_id,
              operation_id,
              actor_id,
              local_order,
              relay_sequence,
              authority_generation,
              admission_status,
              admitted_at_unix_ms,
              parent_node_id,
              child_node_id,
              metadata_kind,
              metadata_display_name,
              metadata_sibling_order_key,
              metadata_bytes,
              author_signature,
              envelope_sequence,
              applied_at_unix_ms
            FROM file_tree_operations
            WHERE space_id = ?1 AND stream_id = ?2 AND operation_id = ?3
            "#,
            params![space_id.as_str(), stream_id, operation_id],
            |row| {
                Ok(StoredFileTreeOperation {
                    space_id: row.get::<_, String>("space_id").map(Into::into)?,
                    stream_id: row.get("stream_id")?,
                    operation_id: row.get("operation_id")?,
                    actor_id: row.get("actor_id")?,
                    local_order: row
                        .get::<_, Option<i64>>("local_order")?
                        .map(|value| from_i64(value, crate::StoreNumericField::FilesTreeSqlLoadFileTreeOperationFromTransactionReadValue))
                        .transpose()
                        .map_err(rusqlite::Error::from)?,
                    relay_sequence: row
                        .get::<_, Option<i64>>("relay_sequence")?
                        .map(|value| from_i64(value, crate::StoreNumericField::FilesTreeSqlLoadFileTreeOperationFromTransactionReadValueStep2))
                        .transpose()
                        .map_err(rusqlite::Error::from)?,
                    authority_generation: from_i64(row.get("authority_generation")?, crate::StoreNumericField::FilesTreeSqlLoadFileTreeOperationFromTransactionReadAuthorityGeneration)
                        .map_err(rusqlite::Error::from)?,
                    admission_status: FileTreeAdmissionStatus::from_storage_str(
                        &row.get::<_, String>("admission_status")?,
                    )
                    .map_err(rusqlite::Error::from)?,
                    admitted_at_unix_ms: from_i64(row.get("admitted_at_unix_ms")?, crate::StoreNumericField::FilesTreeSqlLoadFileTreeOperationFromTransactionReadAdmittedAtUnixMs)
                        .map_err(rusqlite::Error::from)?,
                    parent_node_id: row.get("parent_node_id")?,
                    child_node_id: row.get("child_node_id")?,
                    metadata_kind: FileTreeNodeKind::from_storage_str(
                        &row.get::<_, String>("metadata_kind")?,
                    )
                    .map_err(rusqlite::Error::from)?,
                    metadata_display_name: row.get("metadata_display_name")?,
                    metadata_sibling_order_key: row.get("metadata_sibling_order_key")?,
                    metadata_bytes: row.get("metadata_bytes")?,
                    author_signature: row.get("author_signature")?,
                    envelope_sequence: row
                        .get::<_, Option<i64>>("envelope_sequence")?
                        .map(|value| from_i64(value, crate::StoreNumericField::FilesTreeSqlLoadFileTreeOperationFromTransactionReadValueStep3))
                        .transpose()
                        .map_err(rusqlite::Error::from)?,
                    applied_at_unix_ms: from_i64(row.get("applied_at_unix_ms")?, crate::StoreNumericField::FilesTreeSqlLoadFileTreeOperationFromTransactionReadAppliedAtUnixMs)
                        .map_err(rusqlite::Error::from)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

fn file_tree_snapshot_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredFileTreeSnapshot, rusqlite::Error> {
    let confirmed_state: Vec<u8> = row.get("confirmed_state")?;
    if confirmed_state.is_empty() {
        return Err(rusqlite::Error::from(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }));
    }
    Ok(StoredFileTreeSnapshot {
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        stream_id: row.get("stream_id")?,
        relay_sequence: from_i64(
            row.get("relay_sequence")?,
            crate::StoreNumericField::FilesTreeSqlFileTreeSnapshotFromRowReadRelaySequence,
        )
        .map_err(rusqlite::Error::from)?,
        confirmed_state,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesTreeSqlFileTreeSnapshotFromRowReadCreatedAtUnixMs,
        )
        .map_err(rusqlite::Error::from)?,
    })
}

fn file_tree_node_from_row(row: &rusqlite::Row<'_>) -> Result<StoredFileTreeNode, rusqlite::Error> {
    Ok(StoredFileTreeNode {
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        node_id: row.get("node_id")?,
        parent_node_id: row.get("parent_node_id")?,
        node_kind: FileTreeNodeKind::from_storage_str(&row.get::<_, String>("node_kind")?)
            .map_err(rusqlite::Error::from)?,
        file_id: row.get("file_id")?,
        legacy_folder_id: row.get("legacy_folder_id")?,
        display_name: row.get("display_name")?,
        sibling_order_key: row.get("sibling_order_key")?,
        created_at_unix_ms: from_i64(
            row.get("created_at_unix_ms")?,
            crate::StoreNumericField::FilesTreeSqlFileTreeNodeFromRowReadCreatedAtUnixMs,
        )
        .map_err(rusqlite::Error::from)?,
        updated_at_unix_ms: from_i64(
            row.get("updated_at_unix_ms")?,
            crate::StoreNumericField::FilesTreeSqlFileTreeNodeFromRowReadUpdatedAtUnixMs,
        )
        .map_err(rusqlite::Error::from)?,
    })
}

fn validate_projected_file_tree_node_against_connection(
    connection: &Connection,
    node: &NewFileTreeNode,
) -> Result<(), StoreError> {
    if file_tree_identifier_exists_in_other_space(
        connection,
        &node.space_id,
        &node.node_id,
        r#"
            SELECT 1
            FROM file_tree_nodes
            WHERE node_id = ?1 AND space_id != ?2
            LIMIT 1
            "#,
    )? {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if let Some(existing) =
        load_file_tree_node_from_connection(connection, &node.space_id, &node.node_id)?
    {
        if existing.node_kind != node.node_kind || existing.file_id != node.file_id {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    if matches!(
        node.node_kind,
        FileTreeNodeKind::SpaceRoot | FileTreeNodeKind::Trash
    ) {
        reject_duplicate_singleton_node_kind(
            connection,
            &node.space_id,
            node.node_kind,
            &node.node_id,
        )?;
    }
    if let Some(parent_node_id) = node.parent_node_id.as_deref() {
        let parent =
            load_file_tree_node_from_connection(connection, &node.space_id, parent_node_id)?
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                })?;
        if parent.node_kind == FileTreeNodeKind::File {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        if projected_parent_would_cycle(connection, &node.space_id, &node.node_id, parent_node_id)?
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    match node.node_kind {
        FileTreeNodeKind::File => {
            let file_id = node
                .file_id
                .as_deref()
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                })?;
            if let Some(mapping) =
                load_file_tree_node_for_file_from_connection(connection, &node.space_id, file_id)?
            {
                if mapping.node_id != node.node_id {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    });
                }
            }
            if let Some(mapping) = load_file_tree_file_node_mapping_for_node_from_connection(
                connection,
                &node.space_id,
                &node.node_id,
            )? {
                if mapping.file_id != file_id {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    });
                }
            }
        }
        FileTreeNodeKind::Folder | FileTreeNodeKind::SpaceRoot | FileTreeNodeKind::Trash => {
            if load_file_tree_file_node_mapping_for_node_from_connection(
                connection,
                &node.space_id,
                &node.node_id,
            )?
            .is_some()
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
        }
    }
    Ok(())
}

fn projected_parent_would_cycle(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    node_id: &str,
    parent_node_id: &str,
) -> Result<bool, StoreError> {
    let mut seen = BTreeSet::new();
    let mut current = Some(parent_node_id.to_string());
    while let Some(current_node_id) = current {
        if current_node_id == node_id {
            return Ok(true);
        }
        if !seen.insert(current_node_id.clone()) {
            return Ok(true);
        }
        current = load_file_tree_node_from_connection(connection, space_id, &current_node_id)?
            .and_then(|node| node.parent_node_id);
    }
    Ok(false)
}

fn validate_projected_file_tree_file_node_mapping_against_connection(
    connection: &Connection,
    mapping: &NewFileTreeFileNodeMapping,
) -> Result<(), StoreError> {
    if file_tree_identifier_exists_in_other_space(
        connection,
        &mapping.space_id,
        &mapping.file_id,
        r#"
            SELECT 1
            FROM file_tree_file_node_mappings
            WHERE file_id = ?1 AND space_id != ?2
            LIMIT 1
            "#,
    )? || file_tree_identifier_exists_in_other_space(
        connection,
        &mapping.space_id,
        &mapping.node_id,
        r#"
            SELECT 1
            FROM file_tree_file_node_mappings
            WHERE node_id = ?1 AND space_id != ?2
            LIMIT 1
            "#,
    )? {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let node =
        load_file_tree_node_from_connection(connection, &mapping.space_id, &mapping.node_id)?
            .ok_or(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })?;
    if node.node_kind != FileTreeNodeKind::File
        || node.file_id.as_deref() != Some(mapping.file_id.as_str())
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if let Some(existing) = load_file_tree_node_for_file_from_connection(
        connection,
        &mapping.space_id,
        &mapping.file_id,
    )? {
        if existing.node_id != mapping.node_id {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    if let Some(existing) = load_file_tree_file_node_mapping_for_node_from_connection(
        connection,
        &mapping.space_id,
        &mapping.node_id,
    )? {
        if existing.file_id != mapping.file_id {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    Ok(())
}

fn reject_duplicate_singleton_node_kind(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    node_kind: FileTreeNodeKind,
    node_id: &str,
) -> Result<(), StoreError> {
    let existing_node_id: Option<String> = connection
        .query_row(
            r#"
            SELECT node_id
            FROM file_tree_nodes
            WHERE space_id = ?1 AND node_kind = ?2
            LIMIT 1
            "#,
            params![space_id.as_str(), node_kind.as_storage_str()],
            |row| row.get(0),
        )
        .optional()?;
    if existing_node_id.is_some_and(|existing_node_id| existing_node_id != node_id) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn file_tree_identifier_exists_in_other_space(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    identifier: &str,
    sql: &'static str,
) -> Result<bool, StoreError> {
    Ok(connection
        .query_row(sql, params![identifier, space_id.as_str()], |_row| Ok(()))
        .optional()?
        .is_some())
}

fn load_file_tree_file_node_mapping_for_node_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    node_id: &str,
) -> Result<Option<StoredFileTreeFileNodeMapping>, StoreError> {
    validate_space_id(space_id)?;
    validate_required("node_id", node_id)?;
    connection
        .query_row(
            r#"
            SELECT space_id, file_id, node_id, created_at_unix_ms, updated_at_unix_ms
            FROM file_tree_file_node_mappings
            WHERE space_id = ?1 AND node_id = ?2
            "#,
            params![space_id.as_str(), node_id],
            |row| {
                Ok(StoredFileTreeFileNodeMapping {
                    space_id: row.get::<_, String>("space_id").map(Into::into)?,
                    file_id: row.get("file_id")?,
                    node_id: row.get("node_id")?,
                    created_at_unix_ms: from_i64(
                        row.get("created_at_unix_ms")?,
                        crate::StoreNumericField::FilesTreeSqlLoadFileTreeFileNodeMappingForNodeFromConnectionReadCreatedAtUnixMs,
                    )
                    .map_err(rusqlite::Error::from)?,
                    updated_at_unix_ms: from_i64(
                        row.get("updated_at_unix_ms")?,
                        crate::StoreNumericField::FilesTreeSqlLoadFileTreeFileNodeMappingForNodeFromConnectionReadUpdatedAtUnixMs,
                    )
                    .map_err(rusqlite::Error::from)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
}

pub fn validate_file_tree_operation(operation: &NewFileTreeOperation) -> Result<(), StoreError> {
    validate_space_id(&operation.space_id)?;
    validate_stream_id(&operation.stream_id)?;
    validate_required("operation_id", &operation.operation_id)?;
    validate_required("actor_id", &operation.actor_id)?;
    validate_required("parent_node_id", &operation.parent_node_id)?;
    validate_required("child_node_id", &operation.child_node_id)?;
    validate_required("metadata_display_name", &operation.metadata_display_name)?;
    validate_required(
        "metadata_sibling_order_key",
        &operation.metadata_sibling_order_key,
    )?;
    if operation.parent_node_id == operation.child_node_id {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if operation.authority_generation == 0
        || operation.envelope_sequence == Some(0)
        || operation.local_order == Some(0)
        || operation.relay_sequence == Some(0)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let local = operation.admission_status == FileTreeAdmissionStatus::Local;
    if local != operation.local_order.is_some()
        || (!local && (operation.relay_sequence.is_none() || operation.envelope_sequence.is_some()))
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_file_tree_snapshot(snapshot: &NewFileTreeSnapshot) -> Result<(), StoreError> {
    validate_space_id(&snapshot.space_id)?;
    validate_stream_id(&snapshot.stream_id)?;
    if snapshot.relay_sequence == 0 || snapshot.confirmed_state.is_empty() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    reject_sensitive_snapshot_bytes(&snapshot.confirmed_state)?;
    Ok(())
}

fn validate_required(_field: &str, value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn reject_sensitive_snapshot_bytes(bytes: &[u8]) -> Result<(), StoreError> {
    let lowered = bytes
        .iter()
        .map(|byte| byte.to_ascii_lowercase())
        .collect::<Vec<_>>();
    for token in SENSITIVE_SNAPSHOT_TOKENS {
        let lowered_token = token
            .iter()
            .map(|byte| byte.to_ascii_lowercase())
            .collect::<Vec<_>>();
        if lowered
            .windows(lowered_token.len())
            .any(|window| window == lowered_token.as_slice())
        {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    Ok(())
}

fn file_tree_metadata_file_id(metadata_bytes: &[u8], section: &str) -> Option<String> {
    match serde_json::from_slice::<serde_json::Value>(metadata_bytes) {
        Ok(metadata) => metadata
            .get(section)?
            .get("fileId")?
            .as_str()
            .map(str::to_string),
        Err(serde_json::Error { .. }) => None,
    }
}

fn load_file_tree_operations_for_node(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    stream_id: &str,
    child_node_id: &str,
) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM file_tree_operations
         WHERE space_id = ?1 AND stream_id = ?2 AND child_node_id = ?3)",
        params![space_id.as_str(), stream_id, child_node_id],
        |row| row.get::<_, bool>(0),
    )?)
}
