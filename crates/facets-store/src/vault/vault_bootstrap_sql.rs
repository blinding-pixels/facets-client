use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::{
    to_i64, validate_new_vault_authority_bootstrap, validate_vault_id,
    NewLocalAccountBootstrapRecord, NewSpaceGrantRecord, NewVaultAuthorityBootstrap, StoreError,
    StoredVaultBootstrapManifestState, VaultRecoveryAuthorityReplacement,
};

use crate::save_account_authority_binding_public_key_to_connection;

use super::vault_authority_sql::{
    ensure_no_other_vault_metadata, load_space_grant_records_from_connection,
    load_vault_account_binding_from_connection, load_vault_device_binding_from_connection,
    load_vault_metadata_from_connection, load_vault_session_checkpoint_from_connection,
    replace_vault_device_binding_after_recovery_in_transaction,
    save_space_grant_record_in_transaction, save_vault_account_binding_to_connection,
    save_vault_device_binding_to_connection, save_vault_metadata_to_connection,
    save_vault_session_checkpoint_to_connection,
};
use crate::sqlite_stores::local_account_bootstrap_store::{
    rebind_local_account_bootstrap_device_in_transaction,
    save_local_account_bootstrap_record_in_transaction,
};

pub(crate) fn save_vault_authority_bootstrap_to_connection(
    connection: &mut Connection,
    bootstrap: NewVaultAuthorityBootstrap,
) -> Result<(), StoreError> {
    validate_new_vault_authority_bootstrap(&bootstrap)?;

    let vault_id = bootstrap.metadata.vault_id.clone();
    let manifest_generation = bootstrap.bootstrap_manifest_generation;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    ensure_no_other_vault_metadata(&transaction, &vault_id)?;
    if load_vault_metadata_from_connection(&transaction, &vault_id)?.is_some()
        || load_vault_account_binding_from_connection(&transaction, &vault_id)?.is_some()
        || load_vault_device_binding_from_connection(&transaction, &vault_id)?.is_some()
        || load_vault_bootstrap_manifest_state_from_connection(&transaction, &vault_id)?.is_some()
        || load_vault_session_checkpoint_from_connection(&transaction, &vault_id)?.is_some()
        || !load_space_grant_records_from_connection(&transaction, &vault_id)?.is_empty()
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }

    save_vault_metadata_to_connection(&transaction, bootstrap.metadata)?;
    save_vault_account_binding_to_connection(&transaction, bootstrap.account_binding)?;
    save_vault_device_binding_to_connection(&transaction, bootstrap.device_binding)?;
    save_initial_vault_bootstrap_manifest_state_in_connection(
        &transaction,
        &vault_id,
        manifest_generation,
        &bootstrap.bootstrap_lineage_id,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::VaultVaultBootstrapSqlSaveVaultAuthorityBootstrapToConnectionCheckClock, prior_cause: None })?,
    )?;
    save_vault_session_checkpoint_to_connection(&transaction, bootstrap.session_checkpoint)?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn apply_recovered_unlock_key_authority_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    expected_manifest_generation: u64,
    next_manifest_generation: u64,
    paused_space_grants: &[NewSpaceGrantRecord],
    account_record: &NewLocalAccountBootstrapRecord,
    authority_replacement: Option<VaultRecoveryAuthorityReplacement>,
) -> Result<bool, StoreError> {
    validate_vault_id(vault_id)?;
    if account_record.vault_id != vault_id
        || paused_space_grants
            .iter()
            .any(|grant| grant.vault_id != vault_id)
        || authority_replacement.as_ref().is_some_and(|replacement| {
            replacement.account_binding_public_key.is_empty()
                || replacement.device.as_ref().is_some_and(|device| {
                    required_text_is_invalid(&device.expected_device_binding_id)
                        || device.replacement.vault_id != vault_id
                        || device.replacement.device_binding_id != account_record.device_id
                })
        })
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let authority_replacement_moves_device = authority_replacement
        .as_ref()
        .is_some_and(|replacement| replacement.join == crate::AccountJoin::Transfer);
    if authority_replacement
        .as_ref()
        .and_then(|replacement| replacement.device.as_ref())
        .is_none()
    {
        let existing = load_vault_device_binding_from_connection(transaction, vault_id)?.ok_or(
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?;
        if existing.device_binding_id != account_record.device_id {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
    }
    let device_replaced = authority_replacement
        .as_ref()
        .is_some_and(|replacement| replacement.device.is_some());
    if let Some(replacement) = authority_replacement {
        save_account_authority_binding_public_key_to_connection(
            transaction,
            &account_record.facets_account_id,
            replacement.account_binding_public_key,
        )?;
        match replacement.join {
            crate::AccountJoin::Transfer => {}
            crate::AccountJoin::Recovery {
                authority_generation,
            }
            | crate::AccountJoin::Link {
                authority_generation,
            } => crate::trust::local_device_authority_sql::set_account_authority_generation_in_connection(
                transaction,
                &account_record.facets_account_id,
                authority_generation,
            )?,
        }
        for entry in replacement.clerk_key_history {
            crate::trust::clerk_key_history_sql::append_direct_clerk_key_history_entry_in_transaction(
                transaction,
                entry,
            )?;
        }
        if let Some(contents) = &replacement.device_list_contents {
            crate::account_record_contents_sql::save_account_record_contents_in_connection(
                transaction,
                facets_crypto::AccountSealedRecordKind::DeviceList,
                contents,
                true,
            )?;
        }
        if let Some(address) = &replacement.retired_wake_address {
            crate::sqlite_stores::sync_step_retry_store::mark_wake_secret_retire_owed_in_connection(
                transaction,
                address,
            )?;
            crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
                transaction,
                facets_crypto::AccountSealedRecordKind::Profile,
            )?;
        }
        if let Some(public_key) = &replacement.recovery_phrase_public_key {
            crate::vault::recovery_phrase_public_key_sql::save_recovery_phrase_public_key_in_connection(
                transaction,
                &account_record.facets_account_id,
                public_key,
            )?;
        }
        if let Some(device) = replacement.device {
            if replacement.join == crate::AccountJoin::Transfer {
                rebind_local_account_bootstrap_device_in_transaction(
                    transaction,
                    &account_record.facets_account_id,
                    &device.expected_device_binding_id,
                    &device.replacement.device_binding_id,
                )?;
                crate::delete_identity_assertion_publication_state_for_device_in_connection(
                    transaction,
                    &account_record.facets_account_id,
                    &device.expected_device_binding_id,
                )?;
                crate::sqlite_stores::sync_step_retry_store::mark_device_sign_out_owed_in_connection(
                    transaction,
                    &device.expected_device_binding_id,
                )?;
            }
            replace_vault_device_binding_after_recovery_in_transaction(transaction, device)?;
        }
    }
    if authority_replacement_moves_device {
        rebase_vault_bootstrap_manifest_generation_in_transaction(
            transaction,
            vault_id,
            expected_manifest_generation,
            next_manifest_generation,
        )?;
    } else {
        advance_vault_bootstrap_manifest_generation_in_transaction(
            transaction,
            vault_id,
            expected_manifest_generation,
            next_manifest_generation,
        )?;
    }
    Ok(device_replaced)
}

pub(crate) fn save_recovered_grants_and_account_in_transaction(
    transaction: &Transaction<'_>,
    paused_space_grants: Vec<NewSpaceGrantRecord>,
    account_record: NewLocalAccountBootstrapRecord,
    expected_account_record: Option<&crate::StoredLocalAccountBootstrapRecord>,
    device_replaced: bool,
) -> Result<(), StoreError> {
    for grant in paused_space_grants {
        if device_replaced && grant.stream_id != facets_sync::SPACE_AUTHORITY_STREAM_ID {
            continue;
        }
        save_space_grant_record_in_transaction(transaction, grant)?;
    }
    save_local_account_bootstrap_record_in_transaction(
        transaction,
        account_record,
        expected_account_record,
    )?;
    Ok(())
}

pub(crate) fn save_account_bootstrap_manifest_transition_to_connection(
    connection: &mut Connection,
    vault_id: &str,
    expected_manifest_generation: u64,
    next_manifest_generation: u64,
    account_record: NewLocalAccountBootstrapRecord,
    expected_account_record: Option<&crate::StoredLocalAccountBootstrapRecord>,
) -> Result<(), StoreError> {
    validate_vault_id(vault_id)?;
    if account_record.vault_id != vault_id {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    advance_vault_bootstrap_manifest_generation_in_transaction(
        &transaction,
        vault_id,
        expected_manifest_generation,
        next_manifest_generation,
    )?;
    save_local_account_bootstrap_record_in_transaction(
        &transaction,
        account_record,
        expected_account_record,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn load_vault_bootstrap_manifest_state_from_connection(
    connection: &Connection,
    vault_id: &str,
) -> Result<Option<StoredVaultBootstrapManifestState>, StoreError> {
    validate_vault_id(vault_id)?;
    connection
        .query_row(
            "SELECT vault_id, manifest_generation, lineage_id, updated_at_unix_ms
             FROM vault_bootstrap_manifest_state
             WHERE vault_id = ?1",
            params![vault_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()?
        .map(stored_manifest_state)
        .transpose()
}

pub(crate) fn advance_vault_bootstrap_manifest_generation_to_connection(
    connection: &mut Connection,
    vault_id: &str,
    expected_manifest_generation: u64,
    next_manifest_generation: u64,
) -> Result<StoredVaultBootstrapManifestState, StoreError> {
    validate_vault_id(vault_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    advance_vault_bootstrap_manifest_generation_in_transaction(
        &transaction,
        vault_id,
        expected_manifest_generation,
        next_manifest_generation,
    )?;
    let advanced = load_vault_bootstrap_manifest_state_from_connection(&transaction, vault_id)?
        .ok_or(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        })?;
    transaction.commit()?;
    Ok(advanced)
}

pub(crate) fn save_initial_vault_bootstrap_manifest_state_in_connection(
    connection: &Connection,
    vault_id: &str,
    manifest_generation: u64,
    lineage_id: &str,
    updated_at_unix_ms: u64,
) -> Result<(), StoreError> {
    if manifest_generation == 0 || required_text_is_invalid(lineage_id) {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let changed = connection.execute(
        "INSERT INTO vault_bootstrap_manifest_state (
            vault_id,
            manifest_generation,
            lineage_id,
            updated_at_unix_ms
         ) VALUES (?1, ?2, ?3, ?4)",
        params![
            vault_id,
            to_i64(manifest_generation, crate::StoreNumericField::VaultVaultBootstrapSqlSaveInitialVaultBootstrapManifestStateInConnectionWriteManifestGeneration)?,
            lineage_id,
            to_i64(updated_at_unix_ms, crate::StoreNumericField::VaultVaultBootstrapSqlSaveInitialVaultBootstrapManifestStateInConnectionWriteUpdatedAtUnixMs)?,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn rebase_vault_bootstrap_manifest_generation_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    expected_manifest_generation: u64,
    next_manifest_generation: u64,
) -> Result<(), StoreError> {
    if expected_manifest_generation == 0 || next_manifest_generation == 0 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let changed = transaction.execute(
        "UPDATE vault_bootstrap_manifest_state
         SET manifest_generation = ?1,
             updated_at_unix_ms = ?2
         WHERE vault_id = ?3
           AND manifest_generation = ?4",
        params![
            to_i64(next_manifest_generation, crate::StoreNumericField::VaultVaultBootstrapSqlRebaseVaultBootstrapManifestGenerationInTransactionWriteNextManifestGeneration)?,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::VaultVaultBootstrapSqlRebaseVaultBootstrapManifestGenerationInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::VaultVaultBootstrapSqlRebaseVaultBootstrapManifestGenerationInTransactionWriteValue)?,
            vault_id,
            to_i64(expected_manifest_generation, crate::StoreNumericField::VaultVaultBootstrapSqlRebaseVaultBootstrapManifestGenerationInTransactionWriteExpectedManifestGeneration)?,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn advance_vault_bootstrap_manifest_generation_in_transaction(
    transaction: &Transaction<'_>,
    vault_id: &str,
    expected_manifest_generation: u64,
    next_manifest_generation: u64,
) -> Result<(), StoreError> {
    if expected_manifest_generation == 0
        || next_manifest_generation != expected_manifest_generation.saturating_add(1)
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let changed = transaction.execute(
        "UPDATE vault_bootstrap_manifest_state
         SET manifest_generation = ?1,
             updated_at_unix_ms = ?2
         WHERE vault_id = ?3
           AND manifest_generation = ?4",
        params![
            to_i64(next_manifest_generation, crate::StoreNumericField::VaultVaultBootstrapSqlAdvanceVaultBootstrapManifestGenerationInTransactionWriteNextManifestGeneration)?,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::VaultVaultBootstrapSqlAdvanceVaultBootstrapManifestGenerationInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::VaultVaultBootstrapSqlAdvanceVaultBootstrapManifestGenerationInTransactionWriteValue)?,
            vault_id,
            to_i64(expected_manifest_generation, crate::StoreNumericField::VaultVaultBootstrapSqlAdvanceVaultBootstrapManifestGenerationInTransactionWriteExpectedManifestGeneration)?,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn stored_manifest_state(
    raw: (String, i64, String, i64),
) -> Result<StoredVaultBootstrapManifestState, StoreError> {
    let state = StoredVaultBootstrapManifestState {
        vault_id: raw.0,
        manifest_generation: u64::try_from(raw.1).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
        lineage_id: raw.2,
        updated_at_unix_ms: u64::try_from(raw.3).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
    };
    if required_text_is_invalid(&state.vault_id)
        || state.manifest_generation == 0
        || required_text_is_invalid(&state.lineage_id)
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(state)
}
