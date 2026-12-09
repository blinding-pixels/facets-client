use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::{
    from_i64, load_space_authority_record_by_sync_from_connection, to_i64, validate_locator,
    validate_new_sync_authority_state, validate_scope_id,
    validate_space_scoped_sync_authority_link, validate_stream_id, validate_sync_authority_state,
    DocumentBaselineEpochAuthorBinding, DocumentBaselineEpochAuthorSource, NewSyncAuthorityState,
    StoreError, StoredSyncAuthorityState, SyncDeviceAuthority, SyncDeviceState, SyncMemberState,
    SyncParticipantAuthority, SyncParticipantPublishAuthority, SyncParticipantRoleAssignment,
    SyncStreamAuthorityState,
};

pub(crate) fn save_sync_authority_state_to_connection(
    connection: &mut Connection,
    authority: NewSyncAuthorityState,
) -> Result<StoredSyncAuthorityState, StoreError> {
    validate_new_sync_authority_state(&authority)?;

    let transaction = connection.transaction()?;
    let stored = replace_sync_authority_state_in_transaction(&transaction, authority)?;
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn load_sync_authority_state_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSyncAuthorityState>, StoreError> {
    validate_locator(scope_id, stream_id)?;

    let transaction = connection.transaction()?;
    let stored = load_sync_authority_state_from_transaction(&transaction, scope_id, stream_id)?;
    transaction.commit()?;

    Ok(stored)
}
pub(crate) fn raise_native_accepted_cursor_past_removed_history_to_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    through_relay_sequence: u64,
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    connection.execute(
        "UPDATE sync_stream_authority
         SET accepted_cursor_sequence = MAX(COALESCE(accepted_cursor_sequence, 0), ?1)
         WHERE scope_id = ?2 AND stream_id = ?3",
        params![
            to_i64(through_relay_sequence, crate::StoreNumericField::SyncSyncAuthoritySqlRaiseNativeAcceptedCursorPastRemovedHistoryToConnectionWriteThroughRelaySequence)?,
            scope_id.as_str(),
            stream_id
        ],
    )?;
    Ok(())
}

pub(crate) fn sync_accepted_cursor_sequence_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<u64>, StoreError> {
    connection
        .query_row(
            "SELECT accepted_cursor_sequence FROM sync_stream_authority
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten()
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncSyncAuthoritySqlSyncAcceptedCursorSequenceInConnectionReadValue,
            )
        })
        .transpose()
}

pub(crate) fn load_sync_accepted_cursor_sequence_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<u64>, StoreError> {
    validate_locator(scope_id, stream_id)?;

    let transaction = connection.transaction()?;
    let sequence = transaction
        .query_row(
            r#"
            SELECT accepted_cursor_sequence
            FROM sync_stream_authority
            WHERE scope_id = ?1 AND stream_id = ?2
            "#,
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, Option<i64>>("accepted_cursor_sequence"),
        )
        .optional()?
        .flatten()
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncSyncAuthoritySqlLoadSyncAcceptedCursorSequenceFromConnectionReadValue,
            )
        })
        .transpose()?;
    transaction.commit()?;

    Ok(sequence)
}

pub(crate) fn load_document_baseline_epoch_author_binding_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    native_stream_id: &str,
) -> Result<Option<DocumentBaselineEpochAuthorBinding>, StoreError> {
    validate_locator(scope_id, native_stream_id)?;
    let row = connection
        .query_row(
            "SELECT accepted_epoch,
                    document_baseline_epoch_author_epoch,
                    document_baseline_epoch_author_participant_id,
                    document_baseline_epoch_author_device_id,
                    document_baseline_epoch_author_source
             FROM sync_stream_authority
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), native_stream_id],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, Option<String>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<String>>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((accepted_epoch, epoch, participant_id, device_id, source)) = row else {
        return Ok(None);
    };
    match (epoch, participant_id, device_id, source) {
        (None, None, None, None) => Ok(None),
        (Some(epoch), Some(participant_id), Some(device_id), Some(source)) => {
            let epoch = from_i64(epoch, crate::StoreNumericField::SyncSyncAuthoritySqlLoadDocumentBaselineEpochAuthorBindingFromConnectionReadEpoch)?;
            if epoch != from_i64(accepted_epoch, crate::StoreNumericField::SyncSyncAuthoritySqlLoadDocumentBaselineEpochAuthorBindingFromConnectionReadAcceptedEpoch)? {
                return Err(StoreError::DocumentLaneAuthorityGap(
                    crate::DocumentLaneAuthorityGap::PublisherBindingEpochDisagrees,
                ));
            }
            crate::validate_participant_id(&participant_id)?;
            crate::validate_device_id(&device_id)?;
            Ok(Some(DocumentBaselineEpochAuthorBinding {
                epoch,
                participant_id,
                device_id,
                source: DocumentBaselineEpochAuthorSource::from_str(&source)?,
            }))
        }
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

pub(crate) fn record_document_baseline_epoch_author_binding_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    native_stream_id: &str,
    binding: &DocumentBaselineEpochAuthorBinding,
) -> Result<(), StoreError> {
    validate_locator(scope_id, native_stream_id)?;
    crate::validate_participant_id(&binding.participant_id)?;
    crate::validate_device_id(&binding.device_id)?;
    if binding.epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let changed = transaction.execute(
        "UPDATE sync_stream_authority
         SET document_baseline_epoch_author_epoch = ?3,
             document_baseline_epoch_author_participant_id = ?4,
             document_baseline_epoch_author_device_id = ?5,
             document_baseline_epoch_author_source = ?6,
             updated_at_unix_ms = ?7
         WHERE scope_id = ?1
           AND stream_id = ?2
           AND accepted_epoch = ?3
           AND (
             (
               document_baseline_epoch_author_epoch IS NULL
               AND document_baseline_epoch_author_participant_id IS NULL
               AND document_baseline_epoch_author_device_id IS NULL
               AND document_baseline_epoch_author_source IS NULL
             )
             OR (
               document_baseline_epoch_author_epoch = ?3
               AND document_baseline_epoch_author_participant_id = ?4
               AND document_baseline_epoch_author_device_id = ?5
               AND document_baseline_epoch_author_source = ?6
             )
           )",
        params![
            scope_id.as_str(),
            native_stream_id,
            to_i64(binding.epoch, crate::StoreNumericField::SyncSyncAuthoritySqlRecordDocumentBaselineEpochAuthorBindingInTransactionWriteBindingEpoch)?,
            &binding.participant_id,
            &binding.device_id,
            binding.source.as_str(),
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSyncAuthoritySqlRecordDocumentBaselineEpochAuthorBindingInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncSyncAuthoritySqlRecordDocumentBaselineEpochAuthorBindingInTransactionWriteValue)?,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn update_sync_accepted_cursor_sequence_in_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    expected_epoch: u64,
    sequence: u64,
) -> Result<(), StoreError> {
    validate_locator(scope_id, stream_id)?;
    if expected_epoch == 0 || sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction()?;
    update_sync_accepted_cursor_sequence_in_transaction(
        &transaction,
        scope_id,
        stream_id,
        expected_epoch,
        sequence,
    )?;
    transaction.commit()?;

    Ok(())
}

pub(crate) fn load_sync_relay_history_generation_from_connection(
    connection: &mut rusqlite::Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<String>, StoreError> {
    validate_locator(scope_id, stream_id)?;
    let transaction = connection.transaction()?;
    let generation = transaction
        .query_row(
            r#"
            SELECT history_generation
            FROM sync_relay_history
            WHERE scope_id = ?1 AND stream_id = ?2
            "#,
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, String>("history_generation"),
        )
        .optional()?;
    transaction.commit()?;
    Ok(generation)
}

pub(crate) fn update_sync_accepted_cursor_sequence_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    expected_epoch: u64,
    sequence: u64,
) -> Result<bool, StoreError> {
    let current = {
        let mut statement = transaction.prepare(
            r#"
            SELECT accepted_epoch, accepted_cursor_sequence
            FROM sync_stream_authority
            WHERE scope_id = ?1 AND stream_id = ?2
            "#,
        )?;
        let mut rows = statement.query(params![scope_id.as_str(), stream_id])?;
        rows.next()?
            .map(|row| {
                Ok::<_, StoreError>((
                    from_i64(row.get("accepted_epoch")?, crate::StoreNumericField::SyncSyncAuthoritySqlUpdateSyncAcceptedCursorSequenceInTransactionReadAcceptedEpoch)?,
                    row.get::<_, Option<i64>>("accepted_cursor_sequence")?
                        .map(|value| from_i64(value, crate::StoreNumericField::SyncSyncAuthoritySqlUpdateSyncAcceptedCursorSequenceInTransactionReadValue))
                        .transpose()?,
                ))
            })
            .transpose()?
    };

    let Some((accepted_epoch, current)) = current else {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    };
    if accepted_epoch != expected_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let next_sequence = current.map_or(sequence, |current| current.max(sequence));
    transaction.execute(
        r#"
        UPDATE sync_stream_authority
        SET accepted_cursor_sequence = ?3
        WHERE scope_id = ?1 AND stream_id = ?2
        "#,
        params![scope_id.as_str(), stream_id, to_i64(next_sequence, crate::StoreNumericField::SyncSyncAuthoritySqlUpdateSyncAcceptedCursorSequenceInTransactionWriteNextSequence)?],
    )?;

    Ok(current.is_none_or(|current| next_sequence > current))
}
pub(crate) fn delete_sync_stream_authority_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM sync_stream_authority WHERE scope_id = ?1 AND stream_id = ?2",
        params![scope_id.as_str(), stream_id],
    )?;
    Ok(())
}

pub(crate) fn delete_sync_stream_authority_for_scope_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM sync_stream_authority WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn replace_sync_authority_state_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    authority: NewSyncAuthorityState,
) -> Result<StoredSyncAuthorityState, StoreError> {
    validate_new_sync_authority_state(&authority)?;
    crate::reject_admission_to_closed_space(
        transaction,
        Some(&authority.authority.space_id),
        Some(&authority.authority.scope_id),
    )?;
    let updated_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionCheckClock, prior_cause: None })?;
    transaction.execute(
        r#"
        INSERT INTO sync_stream_authority
          (space_id, scope_id, stream_id, accepted_epoch, authority_frontier_id, frontier_epoch,
           accepted_cursor_sequence, updated_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7)
        ON CONFLICT(scope_id, stream_id) DO UPDATE SET
          space_id = excluded.space_id,
          accepted_epoch = excluded.accepted_epoch,
          authority_frontier_id = excluded.authority_frontier_id,
          frontier_epoch = excluded.frontier_epoch,
          accepted_cursor_sequence = COALESCE(
            excluded.accepted_cursor_sequence,
            sync_stream_authority.accepted_cursor_sequence
          ),
          document_baseline_epoch_author_epoch = CASE
            WHEN sync_stream_authority.accepted_epoch = excluded.accepted_epoch
            THEN sync_stream_authority.document_baseline_epoch_author_epoch
            ELSE NULL
          END,
          document_baseline_epoch_author_participant_id = CASE
            WHEN sync_stream_authority.accepted_epoch = excluded.accepted_epoch
            THEN sync_stream_authority.document_baseline_epoch_author_participant_id
            ELSE NULL
          END,
          document_baseline_epoch_author_device_id = CASE
            WHEN sync_stream_authority.accepted_epoch = excluded.accepted_epoch
            THEN sync_stream_authority.document_baseline_epoch_author_device_id
            ELSE NULL
          END,
          document_baseline_epoch_author_source = CASE
            WHEN sync_stream_authority.accepted_epoch = excluded.accepted_epoch
            THEN sync_stream_authority.document_baseline_epoch_author_source
            ELSE NULL
          END,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            authority.authority.space_id.as_str(),
            authority.authority.scope_id.as_str(),
            &authority.authority.stream_id,
            to_i64(authority.authority.accepted_epoch, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteAuthorityAuthorityAcceptedEpoch)?,
            &authority.authority.authority_frontier_id,
            to_i64(authority.authority.frontier_epoch, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteAuthorityAuthorityFrontierEpoch)?,
            to_i64(updated_at_unix_ms, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteUpdatedAtUnixMs)?,
        ],
    )?;
    let known_profile_keys = transaction
        .prepare(
            "SELECT profile_key FROM sync_participant_authority WHERE scope_id = ?1 AND stream_id = ?2",
        )?
        .query_map(
            params![
                authority.authority.scope_id.as_str(),
                &authority.authority.stream_id
            ],
            |row| row.get::<_, Vec<u8>>(0),
        )?
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    if authority.authority.participants.iter().any(|participant| {
        !participant.profile_key.is_empty()
            && !known_profile_keys.contains(&participant.profile_key)
    }) {
        crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
            transaction,
            &[crate::AccountCheck::MemberProfiles],
        )?;
    }
    transaction.execute(
        "DELETE FROM sync_participant_authority WHERE scope_id = ?1 AND stream_id = ?2",
        params![
            authority.authority.scope_id.as_str(),
            &authority.authority.stream_id
        ],
    )?;
    transaction.execute(
        "DELETE FROM sync_device_authority WHERE scope_id = ?1 AND stream_id = ?2",
        params![
            authority.authority.scope_id.as_str(),
            &authority.authority.stream_id
        ],
    )?;

    for participant in &authority.authority.participants {
        transaction.execute(
            r#"
            INSERT INTO sync_participant_authority
              (scope_id, stream_id, participant_id, account_subject, account_binding_public_key,
               role_label, role_history_json, member_state, granted_at_epoch, publish_authority,
               publish_denied_at_epoch, removed_at_epoch, updated_at_unix_ms, profile_key)
            VALUES
              (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
            "#,
            params![
                authority.authority.scope_id.as_str(),
                &authority.authority.stream_id,
                &participant.participant_id,
                &participant.account_subject,
                &participant.account_binding_public_key,
                participant.role.as_str(),
                serde_json::to_string(&participant.role_history)
                    .map_err(|error| StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::ParticipantRoleHistoryEncode(error.classify()) })?,
                member_state_to_sql(participant.member_state),
                to_i64(participant.granted_at_epoch, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteParticipantGrantedAtEpoch)?,
                publish_authority_to_sql(participant.publish_authority),
                participant
                    .publish_denied_at_epoch
                    .map(|value| to_i64(value, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteValue))
                    .transpose()?,
                participant.removed_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteValue2)).transpose()?,
                to_i64(updated_at_unix_ms, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteUpdatedAtUnixMsStep3)?,
                &participant.profile_key,
            ],
        )?;
    }

    for device in &authority.authority.devices {
        transaction.execute(
            r#"
            INSERT INTO sync_device_authority
              (scope_id, stream_id, device_id, device_binding_id, participant_id, signing_public_key,
               device_state, granted_at_epoch, revoked_at_epoch, updated_at_unix_ms)
            VALUES
              (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                authority.authority.scope_id.as_str(),
                &authority.authority.stream_id,
                &device.device_id,
                &device.device_binding_id,
                &device.participant_id,
                &device.signing_public_key,
                device_state_to_sql(device.device_state),
                to_i64(device.granted_at_epoch, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteParticipantGrantedAtEpochStep2)?,
                device.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteValue3)).transpose()?,
                to_i64(updated_at_unix_ms, crate::StoreNumericField::SyncSyncAuthoritySqlReplaceSyncAuthorityStateInTransactionWriteUpdatedAtUnixMsStep4)?,
            ],
        )?;
    }

    Ok(StoredSyncAuthorityState {
        authority: authority.authority,
        updated_at_unix_ms,
    })
}

fn load_participants(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Vec<SyncParticipantAuthority>, StoreError> {
    let mut statement = transaction.prepare(
        r#"
        SELECT participant_id, removed_at_epoch,
               account_subject, account_binding_public_key, member_state, granted_at_epoch,
               role_label, role_history_json, publish_authority, publish_denied_at_epoch,
               profile_key
        FROM sync_participant_authority
        WHERE scope_id = ?1 AND stream_id = ?2
        ORDER BY participant_id ASC
        "#,
    )?;
    let mut rows = statement.query(params![scope_id.as_str(), stream_id])?;
    let mut participants = Vec::new();
    while let Some(row) = rows.next()? {
        participants.push(SyncParticipantAuthority {
            participant_id: row.get("participant_id")?,
            account_subject: row
                .get::<_, Option<String>>("account_subject")?
                .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
            account_binding_public_key: row.get("account_binding_public_key")?,
            profile_key: row.get("profile_key")?,
            role: crate::space_role_from_str(
                row.get::<_, Option<String>>("role_label")?
                    .as_deref()
                    .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
            )?,
            role_history: serde_json::from_str::<Vec<SyncParticipantRoleAssignment>>(
                &row.get::<_, String>("role_history_json")?,
            )
            .map_err(|error| StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::ParticipantRoleHistoryDecode(error.classify()) })?,
            member_state: parse_member_state(
                row.get::<_, Option<String>>("member_state")?
                    .as_deref()
                    .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
            )?,
            granted_at_epoch: row
                .get::<_, Option<i64>>("granted_at_epoch")?
                .map(|value| {
                    from_i64(
                        value,
                        crate::StoreNumericField::SyncSyncAuthoritySqlLoadParticipantsReadValue,
                    )
                })
                .transpose()?
                .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
            publish_authority: parse_publish_authority(
                row.get::<_, Option<String>>("publish_authority")?
                    .as_deref()
                    .ok_or(StoreError::InvalidAuthorityState { cause: crate::StoreSyncAuthorityCause::Direct })?,
            )?,
            publish_denied_at_epoch: row
                .get::<_, Option<i64>>("publish_denied_at_epoch")?
                .map(|value| {
                    from_i64(
                        value,
                        crate::StoreNumericField::SyncSyncAuthoritySqlLoadParticipantsReadValueStep2,
                    )
                })
                .transpose()?,
            removed_at_epoch: row
                .get::<_, Option<i64>>("removed_at_epoch")?
                .map(|value| {
                    from_i64(
                        value,
                        crate::StoreNumericField::SyncSyncAuthoritySqlLoadParticipantsReadValueStep3,
                    )
                })
                .transpose()?,
        });
    }

    Ok(participants)
}

fn load_devices(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Vec<SyncDeviceAuthority>, StoreError> {
    let mut statement = transaction.prepare(
        r#"
        SELECT device_id, device_binding_id, participant_id, signing_public_key,
               device_state, granted_at_epoch, revoked_at_epoch
        FROM sync_device_authority
        WHERE scope_id = ?1 AND stream_id = ?2
        ORDER BY device_id ASC, granted_at_epoch ASC, participant_id ASC
        "#,
    )?;
    let mut rows = statement.query(params![scope_id.as_str(), stream_id])?;
    let mut devices = Vec::new();
    while let Some(row) = rows.next()? {
        devices.push(SyncDeviceAuthority {
            device_id: row.get("device_id")?,
            device_binding_id: row.get::<_, Option<String>>("device_binding_id")?.ok_or(
                StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                },
            )?,
            participant_id: row.get("participant_id")?,
            signing_public_key: row.get("signing_public_key")?,
            device_state: parse_device_state(
                row.get::<_, Option<String>>("device_state")?
                    .as_deref()
                    .ok_or(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    })?,
            )?,
            granted_at_epoch: row
                .get::<_, Option<i64>>("granted_at_epoch")?
                .map(|value| {
                    from_i64(
                        value,
                        crate::StoreNumericField::SyncSyncAuthoritySqlLoadDevicesReadValue,
                    )
                })
                .transpose()?
                .ok_or(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                })?,
            revoked_at_epoch: row
                .get::<_, Option<i64>>("revoked_at_epoch")?
                .map(|value| {
                    from_i64(
                        value,
                        crate::StoreNumericField::SyncSyncAuthoritySqlLoadDevicesReadValueStep2,
                    )
                })
                .transpose()?,
        });
    }

    Ok(devices)
}

pub(crate) fn sync_mls_group_held_at_accepted_epoch_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<bool, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    Ok(transaction.query_row(
        r#"
        SELECT EXISTS (
          SELECT 1
          FROM sync_stream_authority AS authority
          JOIN sync_mls_group_epochs AS canonical
            ON canonical.scope_id = authority.scope_id
           AND canonical.epoch = authority.accepted_epoch
          WHERE authority.scope_id = ?1 AND authority.stream_id = ?2
        )
        "#,
        params![scope_id.as_str(), stream_id],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn load_sync_authority_state_from_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSyncAuthorityState>, StoreError> {
    let stream_row = {
        let mut statement = transaction.prepare(
            r#"
            SELECT scope_id, stream_id, accepted_epoch, updated_at_unix_ms
                   , accepted_cursor_sequence, space_id, authority_frontier_id, frontier_epoch
            FROM sync_stream_authority
            WHERE scope_id = ?1 AND stream_id = ?2
            "#,
        )?;
        let mut rows = statement.query(params![scope_id.as_str(), stream_id])?;
        rows.next()?
            .map(|row| {
                Ok::<_, StoreError>((
                    row.get::<_, String>("scope_id")?,
                    row.get::<_, String>("stream_id")?,
                    from_i64(row.get("accepted_epoch")?, crate::StoreNumericField::SyncSyncAuthoritySqlLoadSyncAuthorityStateFromTransactionReadAcceptedEpoch)?,
                    from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::SyncSyncAuthoritySqlLoadSyncAuthorityStateFromTransactionReadUpdatedAtUnixMs)?,
                    row.get::<_, Option<i64>>("accepted_cursor_sequence")?
                        .map(|value| from_i64(value, crate::StoreNumericField::SyncSyncAuthoritySqlLoadSyncAuthorityStateFromTransactionReadValueStep7))
                        .transpose()?,
                    row.get::<_, Option<String>>("space_id")?,
                    row.get::<_, Option<String>>("authority_frontier_id")?,
                    row.get::<_, Option<i64>>("frontier_epoch")?
                        .map(|value| from_i64(value, crate::StoreNumericField::SyncSyncAuthoritySqlLoadSyncAuthorityStateFromTransactionReadValueStep8))
                        .transpose()?,
                ))
            })
            .transpose()?
    };

    stream_row
        .map(
            |(
                scope_id,
                stream_id,
                accepted_epoch,
                updated_at_unix_ms,
                _accepted_cursor_sequence,
                space_id,
                authority_frontier_id,
                frontier_epoch,
            )| {
                let Some(space_id) =
                    space_id.filter(|space_id| !required_text_is_invalid(space_id))
                else {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    });
                };
                let participants = load_participants(
                    transaction,
                    &facets_sync::ScopeId::from(scope_id.as_str()),
                    &stream_id,
                )?;
                let devices = load_devices(
                    transaction,
                    &facets_sync::ScopeId::from(scope_id.as_str()),
                    &stream_id,
                )?;
                let Some(authority_frontier_id) =
                    authority_frontier_id.filter(|value| !required_text_is_invalid(value))
                else {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    });
                };
                let Some(frontier_epoch) = frontier_epoch else {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    });
                };
                let stored = StoredSyncAuthorityState {
                    authority: SyncStreamAuthorityState {
                        space_id: space_id.into(),
                        scope_id: scope_id.into(),
                        stream_id,
                        accepted_epoch,
                        authority_frontier_id,
                        frontier_epoch,
                        participants,
                        devices,
                    },
                    updated_at_unix_ms,
                };
                validate_sync_authority_state(&stored.authority)?;
                let linked_space_authority = load_space_authority_record_by_sync_from_connection(
                    transaction,
                    &stored.authority.scope_id,
                    &stored.authority.stream_id,
                )
                .map_err(|error| match error {
                    StoreError::InvalidSpaceAuthorityState { .. }
                    | StoreError::InvalidSpaceMembershipState
                    | StoreError::InvalidSpaceRole
                    | StoreError::InvalidSpaceBillingState
                    | StoreError::InvalidSpaceDeviceState => StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    },
                    other => other,
                })?;
                validate_space_scoped_sync_authority_link(
                    &stored,
                    linked_space_authority.as_ref(),
                )?;
                Ok::<_, StoreError>(stored)
            },
        )
        .transpose()
}

fn member_state_to_sql(state: SyncMemberState) -> &'static str {
    match state {
        SyncMemberState::Active => "active",
        SyncMemberState::Removed => "removed",
    }
}

fn parse_member_state(value: &str) -> Result<SyncMemberState, StoreError> {
    match value {
        "active" => Ok(SyncMemberState::Active),
        "removed" => Ok(SyncMemberState::Removed),
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

fn publish_authority_to_sql(value: SyncParticipantPublishAuthority) -> &'static str {
    match value {
        SyncParticipantPublishAuthority::Allowed => "allowed",
        SyncParticipantPublishAuthority::Denied => "denied",
    }
}

fn parse_publish_authority(value: &str) -> Result<SyncParticipantPublishAuthority, StoreError> {
    match value {
        "allowed" => Ok(SyncParticipantPublishAuthority::Allowed),
        "denied" => Ok(SyncParticipantPublishAuthority::Denied),
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

fn device_state_to_sql(state: SyncDeviceState) -> &'static str {
    match state {
        SyncDeviceState::Active => "active",
        SyncDeviceState::Revoked => "revoked",
    }
}

fn parse_device_state(value: &str) -> Result<SyncDeviceState, StoreError> {
    match value {
        "active" => Ok(SyncDeviceState::Active),
        "revoked" => Ok(SyncDeviceState::Revoked),
        _ => Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }),
    }
}

pub(crate) fn load_native_lane_join_position_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
) -> Result<Option<u64>, StoreError> {
    connection
        .query_row(
            "SELECT join_relay_sequence FROM sync_stream_authority
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), lane_id],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()?
        .flatten()
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::SyncSyncAuthoritySqlLoadNativeLaneJoinPositionFromConnectionReadValue,
            )
        })
        .transpose()
}

pub(crate) fn pin_native_lane_join_position_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    relay_sequence: u64,
) -> Result<(), StoreError> {
    match load_native_lane_join_position_from_connection(transaction, scope_id, lane_id)? {
        Some(pinned) if pinned == relay_sequence => return Ok(()),
        Some(_) => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        None => {}
    }
    let changed = transaction.execute(
        "UPDATE sync_stream_authority SET join_relay_sequence = ?3
         WHERE scope_id = ?1 AND stream_id = ?2 AND join_relay_sequence IS NULL",
        params![
            scope_id.as_str(),
            lane_id,
            to_i64(
                relay_sequence,
                crate::StoreNumericField::SyncSyncAuthoritySqlPinNativeLaneJoinPositionInTransactionWriteRelaySequence
            )?
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}
