use facets_crypto::{VaultPortabilityClass, VaultProviderKind};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::{
    from_i64, to_i64, validate_account_subject, validate_device_id, validate_locator,
    validate_new_space_grant_record, validate_new_vault_account_binding,
    validate_new_vault_device_binding, validate_new_vault_metadata,
    validate_new_vault_session_checkpoint, validate_participant_id, validate_scope_id,
    validate_space_id, validate_vault_id, NewSpaceGrantRecord, NewVaultAccountBinding,
    NewVaultDeviceBinding, NewVaultMetadata, NewVaultSessionCheckpoint, SpaceGrantState,
    StoreError, StoredSpaceGrantRecord, StoredVaultAccountBinding, StoredVaultDeviceBinding,
    StoredVaultMetadata, StoredVaultSessionCheckpoint, VaultLockState,
    VaultRecoveryDeviceReplacement,
};

pub(crate) fn save_vault_metadata_to_connection(
    connection: &Connection,
    metadata: NewVaultMetadata,
) -> Result<StoredVaultMetadata, StoreError> {
    validate_new_vault_metadata(&metadata)?;
    ensure_no_other_vault_metadata(connection, &metadata.vault_id)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultMetadataToConnectionCheckClock,
        prior_cause: None,
    })?;
    connection.execute(
        "INSERT INTO vault_metadata (
            vault_id,
            schema_version,
            created_at_unix_ms,
            updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?3)
        ON CONFLICT(vault_id) DO UPDATE SET
            schema_version = excluded.schema_version,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            metadata.vault_id,
            to_i64(
                metadata.schema_version,
                crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultMetadataToConnectionWriteMetadataSchemaVersion
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultMetadataToConnectionWriteNowUnixMs
            )?,
        ],
    )?;

    load_vault_metadata_from_connection(connection, &metadata.vault_id)?.ok_or(
        StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        },
    )
}

pub(crate) fn load_vault_metadata_from_connection(
    connection: &Connection,
    vault_id: &str,
) -> Result<Option<StoredVaultMetadata>, StoreError> {
    validate_vault_id(vault_id)?;
    let metadata = connection
        .query_row(
            "SELECT vault_id, schema_version, created_at_unix_ms, updated_at_unix_ms
            FROM vault_metadata
            WHERE vault_id = ?1",
            params![vault_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()
        .map_err(StoreError::from)?;
    metadata.map(stored_vault_metadata_from_raw).transpose()
}

pub(crate) fn load_any_vault_metadata_from_connection(
    connection: &Connection,
) -> Result<Option<StoredVaultMetadata>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT vault_id, schema_version, created_at_unix_ms, updated_at_unix_ms
        FROM vault_metadata
        ORDER BY created_at_unix_ms ASC
        LIMIT 2",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
    })?;
    let metadata = rows
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_vault_metadata_from_raw)
        .collect::<Result<Vec<_>, _>>()?;
    match metadata.len() {
        0 => Ok(None),
        1 => Ok(metadata.into_iter().next()),
        _ => Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        }),
    }
}

pub(crate) fn save_vault_account_binding_to_connection(
    connection: &Connection,
    binding: NewVaultAccountBinding,
) -> Result<StoredVaultAccountBinding, StoreError> {
    validate_new_vault_account_binding(&binding)?;
    ensure_known_vault_metadata(connection, &binding.vault_id)?;
    if load_vault_account_binding_from_connection(connection, &binding.vault_id)?
        .is_some_and(|stored| stored.account_subject != binding.account_subject)
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultAccountBindingToConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO vault_account_binding (vault_id, account_subject, updated_at_unix_ms)
        VALUES (?1, ?2, ?3)
        ON CONFLICT(vault_id) DO UPDATE SET
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            binding.vault_id,
            binding.account_subject,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultAccountBindingToConnectionWriteNowUnixMs
            )?,
        ],
    )?;

    load_vault_account_binding_from_connection(connection, &binding.vault_id)?.ok_or(
        StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        },
    )
}

pub(crate) fn load_vault_account_binding_from_connection(
    connection: &Connection,
    vault_id: &str,
) -> Result<Option<StoredVaultAccountBinding>, StoreError> {
    validate_vault_id(vault_id)?;
    let binding = connection
        .query_row(
            "SELECT vault_id, account_subject, updated_at_unix_ms
            FROM vault_account_binding
            WHERE vault_id = ?1",
            params![vault_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()
        .map_err(StoreError::from)?;
    binding
        .map(stored_vault_account_binding_from_raw)
        .transpose()
}

pub(crate) fn save_vault_device_binding_to_connection(
    connection: &Connection,
    binding: NewVaultDeviceBinding,
) -> Result<StoredVaultDeviceBinding, StoreError> {
    validate_new_vault_device_binding(&binding)?;
    ensure_known_vault_metadata(connection, &binding.vault_id)?;
    if load_vault_device_binding_from_connection(connection, &binding.vault_id)?.is_some_and(
        |stored| {
            stored.device_binding_id != binding.device_binding_id
                || stored.provider_kind != binding.provider_kind
                || stored.portability_class != binding.portability_class
        },
    ) {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultDeviceBindingToConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO vault_device_binding (
            vault_id,
            device_binding_id,
            provider_kind,
            portability_class,
            updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(vault_id) DO UPDATE SET
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            binding.vault_id,
            binding.device_binding_id,
            binding.provider_kind.as_str(),
            binding.portability_class.as_str(),
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultDeviceBindingToConnectionWriteNowUnixMs
            )?,
        ],
    )?;

    load_vault_device_binding_from_connection(connection, &binding.vault_id)?.ok_or(
        StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        },
    )
}

pub(crate) fn load_vault_device_binding_from_connection(
    connection: &Connection,
    vault_id: &str,
) -> Result<Option<StoredVaultDeviceBinding>, StoreError> {
    validate_vault_id(vault_id)?;
    let binding = connection
        .query_row(
            "SELECT vault_id, device_binding_id, provider_kind, portability_class, updated_at_unix_ms
            FROM vault_device_binding
            WHERE vault_id = ?1",
            params![vault_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )
        .optional()
        .map_err(StoreError::from)?;
    binding
        .map(stored_vault_device_binding_from_raw)
        .transpose()
}

pub(crate) fn replace_vault_device_binding_after_recovery_in_transaction(
    transaction: &Transaction<'_>,
    replacement: VaultRecoveryDeviceReplacement,
) -> Result<(), StoreError> {
    validate_new_vault_device_binding(&replacement.replacement)?;
    let changed = transaction.execute(
        "UPDATE vault_device_binding
         SET device_binding_id = ?1,
             provider_kind = ?2,
             portability_class = ?3,
             updated_at_unix_ms = ?4
         WHERE vault_id = ?5
           AND device_binding_id = ?6",
        params![
            replacement.replacement.device_binding_id,
            replacement.replacement.provider_kind.as_str(),
            replacement.replacement.portability_class.as_str(),
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::VaultVaultAuthoritySqlReplaceVaultDeviceBindingAfterRecoveryInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::VaultVaultAuthoritySqlReplaceVaultDeviceBindingAfterRecoveryInTransactionWriteValue)?,
            replacement.replacement.vault_id,
            replacement.expected_device_binding_id,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn save_space_grant_record_to_connection(
    connection: &mut Connection,
    grant: NewSpaceGrantRecord,
) -> Result<StoredSpaceGrantRecord, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_space_grant_record_in_transaction(&transaction, grant)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn mark_space_grants_removal_pending_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
    account_subject: &str,
    participant_id: &str,
    space_device_label: &str,
    admitted_at_epoch: u64,
    now_unix_ms: u64,
) -> Result<u64, StoreError> {
    validate_vault_id(vault_id)?;
    validate_space_id(space_id)?;
    validate_account_subject(account_subject)?;
    validate_participant_id(participant_id)?;
    validate_device_id(space_device_label)?;
    if admitted_at_epoch == 0 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let changed = transaction.execute(
        "UPDATE vault_workspace_grants
         SET grant_state = 'removal-pending',
             updated_at_unix_ms = ?1
         WHERE vault_id = ?2
           AND space_id = ?3
           AND account_subject = ?4
           AND participant_id = ?5
           AND space_device_label = ?6
           AND grant_epoch = ?7
           AND grant_state = 'active'",
        params![
            to_i64(now_unix_ms, crate::StoreNumericField::VaultVaultAuthoritySqlMarkSpaceGrantsRemovalPendingInTransactionWriteNowUnixMs)?,
            vault_id,
            space_id.as_str(),
            account_subject,
            participant_id,
            space_device_label,
            to_i64(admitted_at_epoch, crate::StoreNumericField::VaultVaultAuthoritySqlMarkSpaceGrantsRemovalPendingInTransactionWriteAdmittedAtEpoch)?,
        ],
    )?;
    u64::try_from(changed).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::VaultVaultAuthoritySqlMarkSpaceGrantsRemovalPendingInTransactionCheckChanged, prior_cause: None })
}

pub(crate) fn revoke_space_grants_for_participant_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    scope_id: &facets_sync::ScopeId,
    participant_id: &str,
    now_unix_ms: u64,
) -> Result<u64, StoreError> {
    validate_vault_id(vault_id)?;
    validate_scope_id(scope_id)?;
    validate_participant_id(participant_id)?;
    let changed = transaction.execute(
        "UPDATE vault_workspace_grants
         SET grant_state = 'revoked',
             updated_at_unix_ms = ?1
         WHERE vault_id = ?2
           AND scope_id = ?3
           AND participant_id = ?4
           AND grant_state IN ('active', 'removal-pending', 'paused')",
        params![
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::VaultVaultAuthoritySqlRevokeSpaceGrantsForParticipantInTransactionWriteNowUnixMs
            )?,
            vault_id,
            scope_id.as_str(),
            participant_id
        ],
    )?;
    u64::try_from(changed).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::VaultVaultAuthoritySqlRevokeSpaceGrantsForParticipantInTransactionCheckChanged, prior_cause: None })
}

pub(crate) fn revoke_space_grants_for_scope_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    scope_id: &facets_sync::ScopeId,
    now_unix_ms: u64,
) -> Result<u64, StoreError> {
    validate_vault_id(vault_id)?;
    validate_scope_id(scope_id)?;
    let changed = transaction.execute(
        "UPDATE vault_workspace_grants
         SET grant_state = 'revoked', updated_at_unix_ms = ?1
         WHERE vault_id = ?2 AND scope_id = ?3
           AND grant_state IN ('active', 'removal-pending', 'paused')",
        params![
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::VaultVaultAuthoritySqlRevokeSpaceGrantsForScopeInTransactionWriteNowUnixMs
            )?,
            vault_id,
            scope_id.as_str()
        ],
    )?;
    u64::try_from(changed).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::VaultVaultAuthoritySqlRevokeSpaceGrantsForScopeInTransactionCheckChanged, prior_cause: None })
}

pub(crate) fn delete_space_grants_for_scope_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    scope_id: &facets_sync::ScopeId,
) -> Result<u64, StoreError> {
    validate_vault_id(vault_id)?;
    validate_scope_id(scope_id)?;
    let changed = transaction.execute(
        "DELETE FROM vault_workspace_grants WHERE vault_id = ?1 AND scope_id = ?2",
        params![vault_id, scope_id.as_str()],
    )?;
    u64::try_from(changed).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange {
        field: crate::StoreNumericField::VaultVaultAuthoritySqlDeleteSpaceGrantsForScopeInTransactionCheckChanged, prior_cause: None })
}

pub(crate) fn save_space_grant_record_in_transaction(
    transaction: &Transaction<'_>,
    grant: NewSpaceGrantRecord,
) -> Result<StoredSpaceGrantRecord, StoreError> {
    validate_new_space_grant_record(&grant)?;
    if grant.grant_state != SpaceGrantState::Revoked {
        crate::reject_admission_to_closed_space(
            transaction,
            grant.space_id.as_ref(),
            Some(&grant.scope_id),
        )?;
    }
    ensure_known_vault_metadata(transaction, &grant.vault_id)?;
    let bound_account = load_vault_account_binding_from_connection(transaction, &grant.vault_id)?
        .ok_or(StoreError::InvalidVaultAuthorityState {
        cause: crate::StoreVaultAuthorityCause::Direct,
    })?;
    if bound_account.account_subject != grant.account_subject {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let mut terminalizes_paused_recovery_grant = false;
    if let Some(existing) = load_space_grant_record_from_connection(
        transaction,
        &grant.vault_id,
        &grant.scope_id,
        &grant.stream_id,
    )? {
        if existing.space_id != grant.space_id
            || existing.account_subject != grant.account_subject
            || existing.participant_id != grant.participant_id
            || existing.space_device_label != grant.space_device_label
            || existing.accepted_epoch > grant.accepted_epoch
            || existing.grant_epoch > grant.grant_epoch
            || (existing.grant_state == SpaceGrantState::Revoked
                && grant.grant_state != SpaceGrantState::Revoked)
            || (existing.grant_state == SpaceGrantState::RemovalPending
                && (!matches!(
                    grant.grant_state,
                    SpaceGrantState::RemovalPending | SpaceGrantState::Revoked
                ) || existing.grant_epoch != grant.grant_epoch))
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        terminalizes_paused_recovery_grant = existing.grant_state == SpaceGrantState::Paused
            && matches!(
                grant.grant_state,
                SpaceGrantState::Denied | SpaceGrantState::Unavailable | SpaceGrantState::Revoked
            );
    }
    let now_unix_ms =
        next_space_grant_updated_at_unix_ms_in_transaction(transaction, &grant.vault_id)?;
    transaction.execute(
        "INSERT INTO vault_workspace_grants (
            vault_id,
            space_id,
            scope_id,
            stream_id,
            account_subject,
            participant_id,
            space_device_label,
            accepted_epoch,
            grant_epoch,
            grant_state,
            updated_at_unix_ms,
            local_device_id
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
        ON CONFLICT(vault_id, scope_id, stream_id) DO UPDATE SET
            local_device_id = excluded.local_device_id,
            space_id = excluded.space_id,
            account_subject = excluded.account_subject,
            participant_id = excluded.participant_id,
            space_device_label = excluded.space_device_label,
            accepted_epoch = excluded.accepted_epoch,
            grant_epoch = excluded.grant_epoch,
            grant_state = excluded.grant_state,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            grant.vault_id,
            grant.space_id.as_deref(),
            grant.scope_id.as_str(),
            grant.stream_id,
            grant.account_subject,
            grant.participant_id,
            grant.space_device_label,
            to_i64(
                grant.accepted_epoch,
                crate::StoreNumericField::VaultVaultAuthoritySqlSaveSpaceGrantRecordInTransactionWriteGrantAcceptedEpoch
            )?,
            to_i64(
                grant.grant_epoch,
                crate::StoreNumericField::VaultVaultAuthoritySqlSaveSpaceGrantRecordInTransactionWriteGrantGrantEpoch
            )?,
            grant.grant_state.as_str(),
            to_i64(now_unix_ms, crate::StoreNumericField::VaultVaultAuthoritySqlSaveSpaceGrantRecordInTransactionWriteNowUnixMs)?,
            grant.local_device_id,
        ],
    )?;
    if matches!(
        grant.grant_state,
        SpaceGrantState::Denied | SpaceGrantState::Unavailable | SpaceGrantState::Revoked
    ) {
        crate::revoke_pending_invites_for_inactive_space_grant_in_transaction(
            transaction,
            &facets_sync::SpaceId::from(grant.space_id.as_deref().ok_or(
                StoreError::InvalidVaultAuthorityState {
                    cause: crate::StoreVaultAuthorityCause::Direct,
                },
            )?),
            &grant.participant_id,
            now_unix_ms,
        )?;
    }
    if terminalizes_paused_recovery_grant {
        crate::retire_recovery_bridge_device_if_unused_in_transaction(
            transaction,
            &grant.account_subject,
            &grant.local_device_id,
        )?;
    }

    load_space_grant_record_from_connection(
        transaction,
        &grant.vault_id,
        &grant.scope_id,
        &grant.stream_id,
    )?
    .ok_or(StoreError::InvalidVaultAuthorityState {
        cause: crate::StoreVaultAuthorityCause::Direct,
    })
}

pub(crate) fn replace_space_grant_device_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    account_subject: &str,
    participant_id: &str,
    prior_space_device_label: &str,
    replacement_space_device_label: &str,
    replacement_local_device_id: &str,
    previous_epoch: u64,
    accepted_epoch: u64,
) -> Result<Vec<String>, StoreError> {
    if previous_epoch == 0 || previous_epoch >= accepted_epoch {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let matching_grant_count = transaction.query_row(
        "SELECT COUNT(*) FROM vault_workspace_grants \
         WHERE vault_id = ?1 AND space_id = ?2 AND scope_id = ?3 \
           AND account_subject = ?4 AND participant_id = ?5 AND space_device_label = ?6 \
           AND accepted_epoch = ?7 AND grant_state = 'paused'",
        params![
            vault_id,
            space_id.as_str(),
            scope_id.as_str(),
            account_subject,
            participant_id,
            prior_space_device_label,
            to_i64(
                previous_epoch,
                crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionWritePreviousEpoch
            )?,
        ],
        |row| row.get::<_, i64>(0),
    )?;
    let matching_grant_count = from_i64(
        matching_grant_count,
        crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionReadMatchingGrantCount,
    )?;
    if matching_grant_count == 0 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let installed_authority_count = transaction.query_row(
        "SELECT COUNT(*) FROM vault_workspace_grants g \
         JOIN sync_stream_authority a \
           ON a.scope_id = g.scope_id AND a.stream_id = g.stream_id \
         WHERE g.vault_id = ?1 AND g.space_id = ?2 AND g.scope_id = ?3 \
           AND g.account_subject = ?4 AND g.participant_id = ?5 AND g.space_device_label = ?6 \
           AND g.accepted_epoch = ?7 AND g.grant_state = 'paused' \
           AND a.accepted_epoch = ?8",
        params![
            vault_id,
            space_id.as_str(),
            scope_id.as_str(),
            account_subject,
            participant_id,
            prior_space_device_label,
            to_i64(
                previous_epoch,
                crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionWritePreviousEpochStep2
            )?,
            to_i64(
                accepted_epoch,
                crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionWriteGrantAcceptedEpoch
            )?,
        ],
        |row| row.get::<_, i64>(0),
    )?;
    if from_i64(
        installed_authority_count,
        crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionReadInstalledAuthorityCount,
    )? != matching_grant_count
    {
        return Err(StoreError::InvalidVaultAuthorityState { cause: crate::StoreVaultAuthorityCause::Direct });
    }
    let prior_local_device_ids = transaction
        .prepare(
            "SELECT DISTINCT local_device_id FROM vault_workspace_grants \
             WHERE vault_id = ?1 AND space_id = ?2 AND scope_id = ?3 \
               AND account_subject = ?4 AND participant_id = ?5 AND space_device_label = ?6 \
               AND accepted_epoch = ?7 AND grant_state = 'paused' \
             ORDER BY local_device_id",
        )?
        .query_map(
            params![
                vault_id,
                space_id.as_str(),
                scope_id.as_str(),
                account_subject,
                participant_id,
                prior_space_device_label,
                to_i64(
                    previous_epoch,
                    crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionWritePreviousEpochStep4
                )?,
            ],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let now_unix_ms = next_space_grant_updated_at_unix_ms_in_transaction(transaction, vault_id)?;
    let changed = transaction.execute(
        "UPDATE vault_workspace_grants SET space_device_label = ?1, accepted_epoch = ?2, grant_epoch = ?2, \
             grant_state = 'active', updated_at_unix_ms = ?3, local_device_id = ?11 \
         WHERE vault_id = ?4 AND space_id = ?5 AND scope_id = ?6 \
           AND account_subject = ?7 AND participant_id = ?8 AND space_device_label = ?9 \
           AND accepted_epoch = ?10 AND grant_state = 'paused'",
        params![
            replacement_space_device_label,
            to_i64(
                accepted_epoch,
                crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionWriteGrantAcceptedEpochStep2
            )?,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionWriteNowUnixMs
            )?,
            vault_id,
            space_id.as_str(),
            scope_id.as_str(),
            account_subject,
            participant_id,
            prior_space_device_label,
            to_i64(previous_epoch, crate::StoreNumericField::VaultVaultAuthoritySqlReplaceSpaceGrantDeviceInTransactionWritePreviousEpochStep3)?,
            replacement_local_device_id,
        ],
    )?;
    if changed as u64 != matching_grant_count {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(prior_local_device_ids)
}

pub(crate) fn load_paused_space_grants_for_device_admission_from_connection(
    connection: &Connection,
    activation: &crate::NewSpaceGrantDeviceAdmissionActivation,
    previous_epoch: u64,
) -> Result<Vec<StoredSpaceGrantRecord>, StoreError> {
    load_paused_space_grants_for_device_transition_from_connection(
        connection,
        &activation.space_id,
        &activation.scope_id,
        &activation.account_subject,
        &activation.participant_id,
        &activation.prior_device_id,
        previous_epoch,
    )
}

pub(crate) fn load_paused_space_grants_for_backup_recovery_catchup_from_connection(
    connection: &Connection,
    catchup: &crate::NewSpaceGrantBackupRecoveryCatchup,
    previous_epoch: u64,
) -> Result<Vec<StoredSpaceGrantRecord>, StoreError> {
    load_paused_space_grants_for_device_transition_from_connection(
        connection,
        &catchup.space_id,
        &catchup.scope_id,
        &catchup.account_subject,
        &catchup.participant_id,
        &catchup.device_id,
        previous_epoch,
    )
}

fn load_paused_space_grants_for_device_transition_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    account_subject: &str,
    participant_id: &str,
    prior_space_device_label: &str,
    previous_epoch: u64,
) -> Result<Vec<StoredSpaceGrantRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT vault_id, space_id, scope_id, stream_id, account_subject, participant_id, \
                space_device_label, accepted_epoch, grant_epoch, grant_state, updated_at_unix_ms, local_device_id \
         FROM vault_workspace_grants \
         WHERE space_id = ?1 AND scope_id = ?2 AND account_subject = ?3 \
           AND participant_id = ?4 AND space_device_label = ?5 AND accepted_epoch = ?6 \
           AND grant_state = 'paused' \
         ORDER BY stream_id ASC, vault_id ASC",
    )?;
    let rows = statement.query_map(
        params![
            space_id.as_str(),
            scope_id.as_str(),
            account_subject,
            participant_id,
            prior_space_device_label,
            to_i64(
                previous_epoch,
                crate::StoreNumericField::VaultVaultAuthoritySqlLoadPausedSpaceGrantsForDeviceTransitionFromConnectionWritePreviousEpoch
            )?,
        ],
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
                row.get(9)?,
                row.get(10)?,
                row.get(11)?,
            ))
        },
    )?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_grant_from_raw)
        .collect()
}

fn next_space_grant_updated_at_unix_ms_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
) -> Result<u64, StoreError> {
    validate_vault_id(vault_id)?;
    let max_updated_at_unix_ms = transaction
        .query_row(
            "SELECT MAX(updated_at_unix_ms) FROM vault_workspace_grants WHERE vault_id = ?1",
            params![vault_id],
            |row| row.get::<_, Option<i64>>(0),
        )
        .optional()
        .map_err(StoreError::from)?
        .flatten()
        .map(|value| {
            from_i64(
                value,
                crate::StoreNumericField::VaultVaultAuthoritySqlNextSpaceGrantUpdatedAtUnixMsInTransactionReadValue,
            )
        })
        .transpose()?
        .unwrap_or(0);

    Ok(facets_clock_entropy::positive_unix_time_ms()
        .ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::VaultVaultAuthoritySqlNextSpaceGrantUpdatedAtUnixMsInTransactionCheckClock, prior_cause: None })?
        .max(max_updated_at_unix_ms.saturating_add(1)))
}

pub(crate) fn load_space_grant_record_from_connection(
    connection: &Connection,
    vault_id: &str,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSpaceGrantRecord>, StoreError> {
    validate_vault_id(vault_id)?;
    validate_locator(scope_id, stream_id)?;
    let grant = connection
        .query_row(
            "SELECT
                vault_id,
                space_id,
                scope_id,
                stream_id,
                account_subject,
                participant_id,
                space_device_label,
                accepted_epoch,
                grant_epoch,
                grant_state,
                updated_at_unix_ms,
                local_device_id
            FROM vault_workspace_grants
            WHERE vault_id = ?1 AND scope_id = ?2 AND stream_id = ?3",
            params![vault_id, scope_id.as_str(), stream_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                    row.get(7)?,
                    row.get(8)?,
                    row.get(9)?,
                    row.get(10)?,
                    row.get(11)?,
                ))
            },
        )
        .optional()
        .map_err(StoreError::from)?;
    grant.map(stored_space_grant_from_raw).transpose()
}

pub(crate) fn load_space_grant_records_from_connection(
    connection: &Connection,
    vault_id: &str,
) -> Result<Vec<StoredSpaceGrantRecord>, StoreError> {
    validate_vault_id(vault_id)?;
    let mut statement = connection.prepare(
        "SELECT
            vault_id,
            space_id,
            scope_id,
            stream_id,
            account_subject,
            participant_id,
            space_device_label,
            accepted_epoch,
            grant_epoch,
            grant_state,
            updated_at_unix_ms,
            local_device_id
        FROM vault_workspace_grants
        WHERE vault_id = ?1
        ORDER BY updated_at_unix_ms DESC",
    )?;
    let rows = statement.query_map(params![vault_id], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
            row.get(7)?,
            row.get(8)?,
            row.get(9)?,
            row.get(10)?,
            row.get(11)?,
        ))
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_grant_from_raw)
        .collect()
}

pub(crate) fn load_active_space_grant_records_for_space_scope_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
) -> Result<Vec<StoredSpaceGrantRecord>, StoreError> {
    validate_space_id(space_id)?;
    validate_scope_id(scope_id)?;
    let mut statement = connection.prepare(
        "SELECT
            vault_id,
            space_id,
            scope_id,
            stream_id,
            account_subject,
            participant_id,
            space_device_label,
            accepted_epoch,
            grant_epoch,
            grant_state,
            updated_at_unix_ms,
            local_device_id
        FROM vault_workspace_grants
        WHERE space_id = ?1 AND scope_id = ?2 AND grant_state = ?3
        ORDER BY stream_id ASC, vault_id ASC",
    )?;
    let rows = statement.query_map(
        params![
            space_id.as_str(),
            scope_id.as_str(),
            SpaceGrantState::Active.as_str()
        ],
        |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
                row.get(9)?,
                row.get(10)?,
                row.get(11)?,
            ))
        },
    )?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_grant_from_raw)
        .collect()
}

pub(crate) fn load_membership_lifecycle_space_grant_records_for_space_scope_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
) -> Result<Vec<StoredSpaceGrantRecord>, StoreError> {
    validate_space_id(space_id)?;
    validate_scope_id(scope_id)?;
    let mut statement = connection.prepare(
        "SELECT
            vault_id,
            space_id,
            scope_id,
            stream_id,
            account_subject,
            participant_id,
            space_device_label,
            accepted_epoch,
            grant_epoch,
            grant_state,
            updated_at_unix_ms,
            local_device_id
        FROM vault_workspace_grants
        WHERE space_id = ?1
          AND scope_id = ?2
          AND grant_state IN ('active', 'removal-pending')
        ORDER BY stream_id ASC, vault_id ASC",
    )?;
    let rows = statement.query_map(params![space_id.as_str(), scope_id.as_str()], |row| {
        Ok((
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
            row.get(5)?,
            row.get(6)?,
            row.get(7)?,
            row.get(8)?,
            row.get(9)?,
            row.get(10)?,
            row.get(11)?,
        ))
    })?;
    rows.collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .map(stored_space_grant_from_raw)
        .collect()
}

pub(crate) fn reject_removal_pending_space_grant_for_scope_stream(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    reject_removal_pending_space_grant_for_locator(
        connection,
        scope_id,
        stream_id,
        "SELECT EXISTS(
           SELECT 1
           FROM vault_workspace_grants
           WHERE scope_id = ?1
             AND stream_id = ?2
             AND grant_state = 'removal-pending'
         )",
    )
}

fn reject_removal_pending_space_grant_for_locator(
    connection: &Connection,
    locator_id: &str,
    stream_id: &str,
    query: &'static str,
) -> Result<(), StoreError> {
    crate::validate_stream_id(stream_id)?;
    let removal_pending = connection.query_row(query, params![locator_id, stream_id], |row| {
        row.get::<_, bool>(0)
    })?;
    if removal_pending {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn save_vault_session_checkpoint_to_connection(
    connection: &Connection,
    checkpoint: NewVaultSessionCheckpoint,
) -> Result<StoredVaultSessionCheckpoint, StoreError> {
    validate_new_vault_session_checkpoint(&checkpoint)?;
    ensure_known_vault_metadata(connection, &checkpoint.vault_id)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultSessionCheckpointToConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO vault_session_checkpoints (
            vault_id,
            lock_state,
            last_unlock_at_unix_ms,
            last_lock_reason,
            updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5)
        ON CONFLICT(vault_id) DO UPDATE SET
            lock_state = excluded.lock_state,
            last_unlock_at_unix_ms = excluded.last_unlock_at_unix_ms,
            last_lock_reason = excluded.last_lock_reason,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            checkpoint.vault_id,
            checkpoint.lock_state.as_str(),
            checkpoint
                .last_unlock_at_unix_ms
                .map(|value| to_i64(
                    value,
                    crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultSessionCheckpointToConnectionWriteValue
                ))
                .transpose()?,
            checkpoint.last_lock_reason,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::VaultVaultAuthoritySqlSaveVaultSessionCheckpointToConnectionWriteNowUnixMs
            )?,
        ],
    )?;

    load_vault_session_checkpoint_from_connection(connection, &checkpoint.vault_id)?.ok_or(
        StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        },
    )
}

pub(crate) fn load_vault_session_checkpoint_from_connection(
    connection: &Connection,
    vault_id: &str,
) -> Result<Option<StoredVaultSessionCheckpoint>, StoreError> {
    validate_vault_id(vault_id)?;
    let checkpoint = connection
        .query_row(
            "SELECT
                vault_id,
                lock_state,
                last_unlock_at_unix_ms,
                last_lock_reason,
                updated_at_unix_ms
            FROM vault_session_checkpoints
            WHERE vault_id = ?1",
            params![vault_id],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()
        .map_err(StoreError::from)?;
    checkpoint
        .map(stored_vault_session_checkpoint_from_raw)
        .transpose()
}

fn provider_kind_from_sql(value: &str) -> Result<VaultProviderKind, StoreError> {
    value
        .parse::<VaultProviderKind>()
        .map_err(|facets_crypto::VaultProviderFailure { .. }| {
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }
        })
}

fn portability_class_from_sql(value: &str) -> Result<VaultPortabilityClass, StoreError> {
    value.parse::<VaultPortabilityClass>().map_err(
        |facets_crypto::VaultProviderFailure { .. }| StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        },
    )
}

fn space_grant_state_from_sql(value: &str) -> Result<SpaceGrantState, StoreError> {
    SpaceGrantState::from_str(value)
}

fn lock_state_from_sql(value: &str) -> Result<VaultLockState, StoreError> {
    VaultLockState::from_str(value)
}

fn ensure_known_vault_metadata(connection: &Connection, vault_id: &str) -> Result<(), StoreError> {
    if load_vault_metadata_from_connection(connection, vault_id)?.is_some() {
        Ok(())
    } else {
        Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        })
    }
}

pub(crate) fn ensure_no_other_vault_metadata(
    connection: &Connection,
    vault_id: &str,
) -> Result<(), StoreError> {
    let other_vault_id = connection
        .query_row(
            "SELECT vault_id FROM vault_metadata WHERE vault_id != ?1 LIMIT 1",
            params![vault_id],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(StoreError::from)?;
    if other_vault_id.is_some() {
        Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        })
    } else {
        Ok(())
    }
}

fn stored_vault_metadata_from_raw(
    raw: (String, i64, i64, i64),
) -> Result<StoredVaultMetadata, StoreError> {
    let metadata = StoredVaultMetadata {
        vault_id: raw.0,
        schema_version: u64::try_from(raw.1).map_err(|std::num::TryFromIntError { .. }| {
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }
        })?,
        created_at_unix_ms: u64::try_from(raw.2).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
        updated_at_unix_ms: u64::try_from(raw.3).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
    };
    validate_new_vault_metadata(&NewVaultMetadata {
        vault_id: metadata.vault_id.clone(),
        schema_version: metadata.schema_version,
    })
    .map_err(|cause| StoreError::InvalidVaultAuthorityState {
        cause: crate::StoreVaultAuthorityCause::LoadedMetadataValidation(cause),
    })?;
    Ok(metadata)
}

fn stored_vault_account_binding_from_raw(
    raw: (String, String, i64),
) -> Result<StoredVaultAccountBinding, StoreError> {
    let binding = StoredVaultAccountBinding {
        vault_id: raw.0,
        account_subject: raw.1,
        updated_at_unix_ms: u64::try_from(raw.2).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
    };
    validate_new_vault_account_binding(&NewVaultAccountBinding {
        vault_id: binding.vault_id.clone(),
        account_subject: binding.account_subject.clone(),
    })
    .map_err(|cause| StoreError::InvalidVaultAuthorityState {
        cause: crate::StoreVaultAuthorityCause::LoadedAccountBindingValidation(cause),
    })?;
    Ok(binding)
}

fn stored_vault_device_binding_from_raw(
    raw: (String, String, String, String, i64),
) -> Result<StoredVaultDeviceBinding, StoreError> {
    let binding = StoredVaultDeviceBinding {
        vault_id: raw.0,
        device_binding_id: raw.1,
        provider_kind: provider_kind_from_sql(raw.2.as_str())?,
        portability_class: portability_class_from_sql(raw.3.as_str())?,
        updated_at_unix_ms: u64::try_from(raw.4).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
    };
    validate_new_vault_device_binding(&NewVaultDeviceBinding {
        vault_id: binding.vault_id.clone(),
        device_binding_id: binding.device_binding_id.clone(),
        provider_kind: binding.provider_kind,
        portability_class: binding.portability_class,
    })
    .map_err(|cause| StoreError::InvalidVaultAuthorityState {
        cause: crate::StoreVaultAuthorityCause::LoadedDeviceBindingValidation(cause),
    })?;
    Ok(binding)
}

fn stored_space_grant_from_raw(
    raw: (
        String,
        Option<String>,
        String,
        String,
        String,
        String,
        String,
        i64,
        i64,
        String,
        i64,
        String,
    ),
) -> Result<StoredSpaceGrantRecord, StoreError> {
    Ok(StoredSpaceGrantRecord {
        vault_id: raw.0,
        space_id: raw.1.map(Into::into),
        scope_id: raw.2.into(),
        stream_id: raw.3,
        account_subject: raw.4,
        participant_id: raw.5,
        space_device_label: raw.6,
        accepted_epoch: u64::try_from(raw.7).map_err(|std::num::TryFromIntError { .. }| {
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }
        })?,
        grant_epoch: u64::try_from(raw.8).map_err(|std::num::TryFromIntError { .. }| {
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }
        })?,
        grant_state: space_grant_state_from_sql(raw.9.as_str())?,
        updated_at_unix_ms: u64::try_from(raw.10).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
        local_device_id: raw.11,
    })
}

fn stored_vault_session_checkpoint_from_raw(
    raw: (String, String, Option<i64>, Option<String>, i64),
) -> Result<StoredVaultSessionCheckpoint, StoreError> {
    let checkpoint = StoredVaultSessionCheckpoint {
        vault_id: raw.0,
        lock_state: lock_state_from_sql(raw.1.as_str())?,
        last_unlock_at_unix_ms: raw.2.map(u64::try_from).transpose().map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
        last_lock_reason: raw.3,
        updated_at_unix_ms: u64::try_from(raw.4).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
    };
    validate_new_vault_session_checkpoint(&NewVaultSessionCheckpoint {
        vault_id: checkpoint.vault_id.clone(),
        lock_state: checkpoint.lock_state,
        last_unlock_at_unix_ms: checkpoint.last_unlock_at_unix_ms,
        last_lock_reason: checkpoint.last_lock_reason.clone(),
    })
    .map_err(|cause| StoreError::InvalidVaultAuthorityState {
        cause: crate::StoreVaultAuthorityCause::LoadedSessionCheckpointValidation(cause),
    })?;
    Ok(checkpoint)
}
