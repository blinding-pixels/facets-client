use rusqlite::{params, OptionalExtension};

use crate::{
    from_i64, to_i64, validate_account_subject, validate_new_local_account_bootstrap_record,
    FirstRunStep, LocalAccountBootstrapStore, LocalBootstrapState, NewLocalAccountBootstrapRecord,
    SqlcipherLocalUpdateStore, StoreError, StoredLocalAccountBootstrapRecord,
};

pub(crate) fn save_local_account_bootstrap_record_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    record: NewLocalAccountBootstrapRecord,
    expected: Option<&StoredLocalAccountBootstrapRecord>,
) -> Result<StoredLocalAccountBootstrapRecord, StoreError> {
    validate_new_local_account_bootstrap_record(&record)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionCheckClock, prior_cause: None })?;
    let existing = load_local_account_bootstrap_record_from_connection(
        transaction,
        &record.facets_account_id,
    )?;
    let created_at_unix_ms = existing
        .as_ref()
        .map(|stored| stored.created_at_unix_ms)
        .unwrap_or(now_unix_ms);
    if let Some(existing) = existing.as_ref() {
        if existing.device_id != record.device_id || existing.vault_id != record.vault_id {
            return Err(StoreError::InvalidLocalAccountState);
        }
    }
    let changed = transaction.execute(
        "INSERT INTO local_account_bootstrap (
            facets_account_id,
            device_id,
            vault_id,
            bootstrap_state,
            profile_first_name,
            profile_last_name,
            profile_email,
            profile_picture_ref,
            vault_lineage_id,
            platform_unlock_key_id,
            platform_unlock_public_key,
            binding_public_key_base64,
            binding_payload_base64,
            binding_signature_base64,
            binding_created_at_unix_ms,
            recovery_phrase_revealed_at_unix_ms,
            recovery_phrase_confirmed_at_unix_ms,
            onboarding_completed_at_unix_ms,
            account_recovery_completed_at_unix_ms,
            device_transfer_completed_at_unix_ms,
            created_at_unix_ms,
            updated_at_unix_ms,
            device_link_completed_at_unix_ms,
            first_run_step
        ) SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?31, ?33
        WHERE ?23 = 0 OR EXISTS (SELECT 1 FROM local_account_bootstrap WHERE facets_account_id = ?1)
        ON CONFLICT(facets_account_id) DO UPDATE SET
            device_id = excluded.device_id,
            vault_id = excluded.vault_id,
            bootstrap_state = excluded.bootstrap_state,
            profile_first_name = excluded.profile_first_name,
            profile_last_name = excluded.profile_last_name,
            profile_email = excluded.profile_email,
            profile_picture_ref = excluded.profile_picture_ref,
            vault_lineage_id = excluded.vault_lineage_id,
            platform_unlock_key_id = excluded.platform_unlock_key_id,
            platform_unlock_public_key = excluded.platform_unlock_public_key,
            binding_public_key_base64 = excluded.binding_public_key_base64,
            binding_payload_base64 = excluded.binding_payload_base64,
            binding_signature_base64 = excluded.binding_signature_base64,
            binding_created_at_unix_ms = excluded.binding_created_at_unix_ms,
            recovery_phrase_revealed_at_unix_ms = excluded.recovery_phrase_revealed_at_unix_ms,
            recovery_phrase_confirmed_at_unix_ms = excluded.recovery_phrase_confirmed_at_unix_ms,
            onboarding_completed_at_unix_ms = excluded.onboarding_completed_at_unix_ms,
            account_recovery_completed_at_unix_ms = excluded.account_recovery_completed_at_unix_ms,
            device_transfer_completed_at_unix_ms = excluded.device_transfer_completed_at_unix_ms,
            device_link_completed_at_unix_ms = excluded.device_link_completed_at_unix_ms,
            first_run_step = excluded.first_run_step,
            updated_at_unix_ms = excluded.updated_at_unix_ms
        WHERE ?23 = 1
          AND local_account_bootstrap.bootstrap_state IS ?24
          AND local_account_bootstrap.binding_created_at_unix_ms IS ?25
          AND local_account_bootstrap.recovery_phrase_revealed_at_unix_ms IS ?26
          AND local_account_bootstrap.recovery_phrase_confirmed_at_unix_ms IS ?27
          AND local_account_bootstrap.onboarding_completed_at_unix_ms IS ?28
          AND local_account_bootstrap.account_recovery_completed_at_unix_ms IS ?29
          AND local_account_bootstrap.device_transfer_completed_at_unix_ms IS ?30
          AND local_account_bootstrap.device_link_completed_at_unix_ms IS ?32
          AND local_account_bootstrap.first_run_step IS ?34",
        params![
            record.facets_account_id,
            record.device_id,
            record.vault_id,
            record.bootstrap_state.as_str(),
            record.profile_first_name,
            record.profile_last_name,
            record.profile_email,
            record.profile_picture_ref,
            record.vault_lineage_id,
            record.platform_unlock_key_id,
            record.platform_unlock_public_key,
            record.binding_public_key_base64,
            record.binding_payload_base64,
            record.binding_signature_base64,
            record.binding_created_at_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteValue)).transpose()?,
            record
                .recovery_phrase_revealed_at_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteValue2))
                .transpose()?,
            record
                .recovery_phrase_confirmed_at_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteValue2Step2))
                .transpose()?,
            record.onboarding_completed_at_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteValue3)).transpose()?,
            record
                .account_recovery_completed_at_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteValue2Step3))
                .transpose()?,
            record
                .device_transfer_completed_at_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteValue2Step4))
                .transpose()?,
            to_i64(created_at_unix_ms, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteCreatedAtUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteNowUnixMs)?,
            i64::from(expected.is_some()),
            expected.map(|value| value.bootstrap_state.as_str()),
            expected.and_then(|value| value.binding_created_at_unix_ms),
            expected.and_then(|value| value.recovery_phrase_revealed_at_unix_ms),
            expected.and_then(|value| value.recovery_phrase_confirmed_at_unix_ms),
            expected.and_then(|value| value.onboarding_completed_at_unix_ms),
            expected.and_then(|value| value.account_recovery_completed_at_unix_ms),
            expected.and_then(|value| value.device_transfer_completed_at_unix_ms),
            record
                .device_link_completed_at_unix_ms
                .map(|value| to_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreSaveLocalAccountBootstrapRecordInTransactionWriteDeviceLinkCompletedAtUnixMs))
                .transpose()?,
            expected.and_then(|value| value.device_link_completed_at_unix_ms),
            record.first_run_step.map(FirstRunStep::as_str),
            expected.and_then(|value| value.first_run_step).map(FirstRunStep::as_str),
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::LocalAccountBootstrapConflict);
    }
    let stored = load_local_account_bootstrap_record_from_connection(
        transaction,
        &record.facets_account_id,
    )?
    .ok_or(StoreError::InvalidLocalAccountState)?;
    Ok(stored)
}

pub(crate) fn rebind_local_account_bootstrap_device_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    facets_account_id: &str,
    prior_device_id: &str,
    replacement_device_id: &str,
) -> Result<(), StoreError> {
    validate_account_subject(facets_account_id)?;
    let changed = transaction.execute(
        "UPDATE local_account_bootstrap
         SET device_id = ?1
         WHERE facets_account_id = ?2
           AND device_id = ?3",
        params![replacement_device_id, facets_account_id, prior_device_id],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidLocalAccountState);
    }
    Ok(())
}

pub(crate) fn save_local_account_bootstrap_record_to_connection(
    connection: &mut rusqlite::Connection,
    record: NewLocalAccountBootstrapRecord,
    expected: Option<&StoredLocalAccountBootstrapRecord>,
) -> Result<StoredLocalAccountBootstrapRecord, StoreError> {
    let transaction = connection.unchecked_transaction()?;
    let stored =
        save_local_account_bootstrap_record_in_transaction(&transaction, record, expected)?;
    transaction.commit()?;
    Ok(stored)
}

fn load_local_account_bootstrap_record_from_connection(
    connection: &rusqlite::Connection,
    facets_account_id: &str,
) -> Result<Option<StoredLocalAccountBootstrapRecord>, StoreError> {
    validate_account_subject(facets_account_id)?;
    let row = connection
        .query_row(
            "SELECT
                facets_account_id,
                device_id,
                vault_id,
                bootstrap_state,
                profile_first_name,
                profile_last_name,
                profile_email,
                profile_picture_ref,
                vault_lineage_id,
                platform_unlock_key_id,
                platform_unlock_public_key,
                binding_public_key_base64,
                binding_payload_base64,
                binding_signature_base64,
                binding_created_at_unix_ms,
                recovery_phrase_revealed_at_unix_ms,
                recovery_phrase_confirmed_at_unix_ms,
                onboarding_completed_at_unix_ms,
                account_recovery_completed_at_unix_ms,
                device_transfer_completed_at_unix_ms,
                created_at_unix_ms,
                updated_at_unix_ms,
                device_link_completed_at_unix_ms,
                first_run_step
            FROM local_account_bootstrap
            WHERE facets_account_id = ?1",
            params![facets_account_id],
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
                    row.get(12)?,
                    row.get(13)?,
                    row.get(14)?,
                    row.get(15)?,
                    row.get(16)?,
                    row.get(17)?,
                    row.get(18)?,
                    row.get(19)?,
                    row.get(20)?,
                    row.get("updated_at_unix_ms")?,
                    row.get("device_link_completed_at_unix_ms")?,
                    row.get("first_run_step")?,
                ))
            },
        )
        .optional()?;
    row.map(stored_local_account_bootstrap_from_raw).transpose()
}

fn load_any_local_account_bootstrap_record_from_connection(
    connection: &rusqlite::Connection,
) -> Result<Option<StoredLocalAccountBootstrapRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT
            facets_account_id,
            device_id,
            vault_id,
            bootstrap_state,
            profile_first_name,
            profile_last_name,
            profile_email,
            profile_picture_ref,
            vault_lineage_id,
            platform_unlock_key_id,
            platform_unlock_public_key,
            binding_public_key_base64,
            binding_payload_base64,
            binding_signature_base64,
            binding_created_at_unix_ms,
            recovery_phrase_revealed_at_unix_ms,
            recovery_phrase_confirmed_at_unix_ms,
            onboarding_completed_at_unix_ms,
            account_recovery_completed_at_unix_ms,
            device_transfer_completed_at_unix_ms,
            created_at_unix_ms,
            updated_at_unix_ms,
            device_link_completed_at_unix_ms,
            first_run_step
        FROM local_account_bootstrap
        ORDER BY created_at_unix_ms ASC
        LIMIT 2",
    )?;
    let rows = statement
        .query_map([], |row| {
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
                row.get(12)?,
                row.get(13)?,
                row.get(14)?,
                row.get(15)?,
                row.get(16)?,
                row.get(17)?,
                row.get(18)?,
                row.get(19)?,
                row.get(20)?,
                row.get("updated_at_unix_ms")?,
                row.get("device_link_completed_at_unix_ms")?,
                row.get("first_run_step")?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    match rows.len() {
        0 => Ok(None),
        1 => stored_local_account_bootstrap_from_raw(rows.into_iter().next().expect("row exists"))
            .map(Some),
        _ => Err(StoreError::InvalidLocalAccountState),
    }
}

type RawLocalAccountBootstrap = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    Option<i64>,
    i64,
    i64,
    Option<i64>,
    Option<String>,
);

fn stored_local_account_bootstrap_from_raw(
    raw: RawLocalAccountBootstrap,
) -> Result<StoredLocalAccountBootstrapRecord, StoreError> {
    let updated_at_unix_ms = raw.21;
    let stored = StoredLocalAccountBootstrapRecord {
        facets_account_id: raw.0,
        device_id: raw.1,
        vault_id: raw.2,
        bootstrap_state: LocalBootstrapState::from_str(&raw.3)?,
        profile_first_name: raw.4,
        profile_last_name: raw.5,
        profile_email: raw.6,
        profile_picture_ref: raw.7,
        vault_lineage_id: raw.8,
        platform_unlock_key_id: raw.9,
        platform_unlock_public_key: raw.10,
        binding_public_key_base64: raw.11,
        binding_payload_base64: raw.12,
        binding_signature_base64: raw.13,
        binding_created_at_unix_ms: raw.14.map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadValue)).transpose()?,
        recovery_phrase_revealed_at_unix_ms: raw.15.map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadValue2)).transpose()?,
        recovery_phrase_confirmed_at_unix_ms: raw.16.map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadValue3)).transpose()?,
        onboarding_completed_at_unix_ms: raw.17.map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadValue4)).transpose()?,
        account_recovery_completed_at_unix_ms: raw.18.map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadValue5)).transpose()?,
        device_transfer_completed_at_unix_ms: raw.19.map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadValue6)).transpose()?,
        device_link_completed_at_unix_ms: raw.22.map(|value| from_i64(value, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadDeviceLinkCompletedAtUnixMs)).transpose()?,
        first_run_step: raw.23.as_deref().map(FirstRunStep::from_str).transpose()?,
        created_at_unix_ms: from_i64(raw.20, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadRaw20)?,
        updated_at_unix_ms: from_i64(updated_at_unix_ms, crate::StoreNumericField::SqliteStoresLocalAccountBootstrapStoreStoredLocalAccountBootstrapFromRawReadUpdatedAtUnixMs)?,
    };
    validate_new_local_account_bootstrap_record(&NewLocalAccountBootstrapRecord {
        facets_account_id: stored.facets_account_id.clone(),
        device_id: stored.device_id.clone(),
        vault_id: stored.vault_id.clone(),
        bootstrap_state: stored.bootstrap_state,
        profile_first_name: stored.profile_first_name.clone(),
        profile_last_name: stored.profile_last_name.clone(),
        profile_email: stored.profile_email.clone(),
        profile_picture_ref: stored.profile_picture_ref.clone(),
        vault_lineage_id: stored.vault_lineage_id.clone(),
        platform_unlock_key_id: stored.platform_unlock_key_id.clone(),
        platform_unlock_public_key: stored.platform_unlock_public_key.clone(),
        binding_public_key_base64: stored.binding_public_key_base64.clone(),
        binding_payload_base64: stored.binding_payload_base64.clone(),
        binding_signature_base64: stored.binding_signature_base64.clone(),
        binding_created_at_unix_ms: stored.binding_created_at_unix_ms,
        recovery_phrase_revealed_at_unix_ms: stored.recovery_phrase_revealed_at_unix_ms,
        recovery_phrase_confirmed_at_unix_ms: stored.recovery_phrase_confirmed_at_unix_ms,
        onboarding_completed_at_unix_ms: stored.onboarding_completed_at_unix_ms,
        account_recovery_completed_at_unix_ms: stored.account_recovery_completed_at_unix_ms,
        device_transfer_completed_at_unix_ms: stored.device_transfer_completed_at_unix_ms,
        device_link_completed_at_unix_ms: stored.device_link_completed_at_unix_ms,
        first_run_step: stored.first_run_step,
    })?;
    Ok(stored)
}

impl LocalAccountBootstrapStore for SqlcipherLocalUpdateStore {
    fn save_local_account_bootstrap_record(
        &mut self,
        record: NewLocalAccountBootstrapRecord,
        expected: Option<&StoredLocalAccountBootstrapRecord>,
    ) -> Result<StoredLocalAccountBootstrapRecord, StoreError> {
        measure_store_call!();
        save_local_account_bootstrap_record_to_connection(&mut self.connection, record, expected)
    }

    fn load_local_account_bootstrap_record(
        &mut self,
        facets_account_id: &str,
    ) -> Result<Option<StoredLocalAccountBootstrapRecord>, StoreError> {
        measure_store_call!();
        load_local_account_bootstrap_record_from_connection(&self.connection, facets_account_id)
    }

    fn load_any_local_account_bootstrap_record(
        &mut self,
    ) -> Result<Option<StoredLocalAccountBootstrapRecord>, StoreError> {
        measure_store_call!();
        load_any_local_account_bootstrap_record_from_connection(&self.connection)
    }

    fn finish_first_run_step(
        &mut self,
        facets_account_id: &str,
        step: FirstRunStep,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let Some(stored) = load_local_account_bootstrap_record_from_connection(
            &self.connection,
            facets_account_id,
        )?
        else {
            return Err(StoreError::InvalidLocalAccountState);
        };
        let next = (step == FirstRunStep::Notifications && !stored.joined_existing_account())
            .then_some(FirstRunStep::FirstSpace);
        let now_unix_ms =
            facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
                field: crate::StoreNumericField::FirstRunStepCheckClock,
                prior_cause: None,
            })?;
        self.connection.execute(
            "UPDATE local_account_bootstrap
             SET first_run_step = ?1, updated_at_unix_ms = max(updated_at_unix_ms, ?2)
             WHERE facets_account_id = ?3 AND first_run_step = ?4",
            params![
                next.map(FirstRunStep::as_str),
                to_i64(now_unix_ms, crate::StoreNumericField::FirstRunStepWriteNow)?,
                facets_account_id,
                step.as_str(),
            ],
        )?;
        Ok(())
    }

    fn load_account_deletion_request(
        &mut self,
        facets_account_id: &str,
    ) -> Result<Option<crate::StoredAccountDeletionRequest>, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::load_account_deletion_request_from_connection(
            &self.connection,
            facets_account_id,
        )
    }

    fn account_deletion_relay_step_due(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::account_deletion_relay_step_due_in_connection(
            &self.connection,
            facets_account_id,
            now_unix_ms,
        )
    }

    fn account_backup_cleanup_due(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::account_backup_cleanup_due_in_connection(
            &self.connection,
            facets_account_id,
            now_unix_ms,
        )
    }

    fn request_account_deletion(
        &mut self,
        facets_account_id: &str,
        client_mutation_id: &facets_crypto::ClientMutationId,
        signed_backup_cleanup_request: crate::SignedProviderCleanupRequest,
        requested_at_unix_ms: u64,
    ) -> Result<crate::StoredAccountDeletionRequest, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::request_account_deletion_in_connection(
            &mut self.connection,
            facets_account_id,
            client_mutation_id,
            signed_backup_cleanup_request,
            requested_at_unix_ms,
        )
    }

    fn record_owned_space_closure(
        &mut self,
        scope_id: &str,
        facets_account_id: &str,
        signed_closure_notice: &[u8],
        signed_cleanup_request: crate::SignedProviderCleanupRequest,
    ) -> Result<crate::StoredOwnedSpaceClosure, StoreError> {
        measure_store_call!();
        super::owned_space_closure_store::record_owned_space_closure_in_connection(
            &self.connection,
            scope_id,
            facets_account_id,
            signed_closure_notice,
            signed_cleanup_request,
        )
    }

    fn list_owned_space_closures(
        &mut self,
        facets_account_id: &str,
    ) -> Result<Vec<crate::StoredOwnedSpaceClosure>, StoreError> {
        measure_store_call!();
        super::owned_space_closure_store::list_owned_space_closures_in_connection(
            &self.connection,
            facets_account_id,
        )
    }

    fn list_due_owned_space_cleanups(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<Vec<crate::StoredOwnedSpaceClosure>, StoreError> {
        measure_store_call!();
        super::owned_space_closure_store::list_due_owned_space_cleanups_in_connection(
            &self.connection,
            facets_account_id,
            now_unix_ms,
        )
    }

    fn mark_owned_space_closed(&mut self, scope_id: &str) -> Result<(), StoreError> {
        measure_store_call!();
        super::owned_space_closure_store::mark_owned_space_closed_in_connection(
            &self.connection,
            scope_id,
        )
    }

    fn settle_owned_space_cleanup(
        &mut self,
        expected: &crate::StoredOwnedSpaceClosure,
        complete: bool,
        outcome: &str,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::owned_space_closure_store::settle_owned_space_cleanup_in_connection(
            &self.connection,
            expected,
            complete,
            outcome,
            next_retry_unix_ms,
        )
    }

    fn load_account_recovery_relay_work(
        &mut self,
        facets_account_id: &str,
        kind: crate::AccountRecoveryRelayWorkKind,
    ) -> Result<Option<crate::StoredAccountRecoveryRelayWork>, StoreError> {
        measure_store_call!();
        super::account_recovery_relay_work_store::load_account_recovery_relay_work_from_connection(
            &self.connection,
            facets_account_id,
            kind,
        )
    }

    fn account_recovery_relay_work_due(
        &mut self,
        facets_account_id: &str,
        kind: crate::AccountRecoveryRelayWorkKind,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        super::account_recovery_relay_work_store::account_recovery_relay_work_due_in_connection(
            &self.connection,
            facets_account_id,
            kind,
            now_unix_ms,
        )
    }

    fn settle_account_recovery_relay_work(
        &mut self,
        facets_account_id: &str,
        kind: crate::AccountRecoveryRelayWorkKind,
        request_id: &str,
        state: crate::AccountRecoveryRelayWorkState,
        attempt_count: u64,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::account_recovery_relay_work_store::settle_account_recovery_relay_work_in_connection(
            &self.connection,
            facets_account_id,
            kind,
            request_id,
            state,
            attempt_count,
            next_retry_unix_ms,
        )
    }

    fn reopen_refused_account_recovery_relay_work(&mut self) -> Result<(), StoreError> {
        measure_store_call!();
        super::account_recovery_relay_work_store::reopen_refused_account_recovery_relay_work_in_connection(
            &self.connection,
        )
    }

    fn record_recipient_join_attempt(
        &mut self,
        attempted_at_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::recipient_join_poll_store::record_recipient_join_attempt_in_connection(
            &self.connection,
            attempted_at_unix_ms,
        )
    }

    fn load_recipient_join_last_attempt(&mut self) -> Result<Option<u64>, StoreError> {
        measure_store_call!();
        super::recipient_join_poll_store::load_recipient_join_last_attempt_from_connection(
            &self.connection,
        )
    }

    fn schedule_recipient_join_poll(
        &mut self,
        next_attempt_unix_ms: Option<u64>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::recipient_join_poll_store::schedule_recipient_join_poll_in_connection(
            &self.connection,
            next_attempt_unix_ms,
        )
    }

    fn load_device_retirement(
        &mut self,
    ) -> Result<Option<crate::DeviceRetirementReason>, StoreError> {
        measure_store_call!();
        super::device_retirement_store::load_device_retirement_from_connection(&self.connection)
    }

    fn device_retirement_in_effect(
        &mut self,
    ) -> Result<Option<crate::DeviceRetirementReason>, StoreError> {
        measure_store_call!();
        super::device_retirement_store::device_retirement_in_effect_in_connection(&self.connection)
    }

    fn complete_device_handover(
        &mut self,
        facets_account_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        super::device_retirement_store::complete_device_handover_in_connection(
            &mut self.connection,
            facets_account_id,
            now_unix_ms,
        )
    }

    fn record_device_retirement(
        &mut self,
        facets_account_id: &str,
        reason: crate::DeviceRetirementReason,
        retired_at_unix_ms: u64,
        never_sent_rows: Option<facets_sync::RowSettlement>,
    ) -> Result<crate::DeviceRetirementReason, StoreError> {
        measure_store_call!();
        super::device_retirement_store::record_device_retirement_in_connection(
            &mut self.connection,
            facets_account_id,
            reason,
            retired_at_unix_ms,
            never_sent_rows,
        )
    }

    fn settle_account_deletion_step(
        &mut self,
        expected: &crate::StoredAccountDeletionRequest,
        next_state: crate::AccountDeletionState,
        outcome: &str,
        next_retry_unix_ms: Option<u64>,
    ) -> Result<crate::StoredAccountDeletionRequest, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::settle_account_deletion_step_in_connection(
            &mut self.connection,
            expected,
            next_state,
            outcome,
            next_retry_unix_ms,
        )
    }

    fn record_account_deleted_owing_backup_cleanup(
        &mut self,
        expected: &crate::StoredAccountDeletionRequest,
        outcome: &str,
        retired_at_unix_ms: u64,
        never_sent_rows: Option<facets_sync::RowSettlement>,
    ) -> Result<crate::StoredAccountDeletionRequest, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::record_account_deleted_owing_backup_cleanup_in_connection(
            &mut self.connection,
            expected,
            outcome,
            retired_at_unix_ms,
            never_sent_rows,
        )
    }

    fn settle_owed_account_backup_cleanup(
        &mut self,
        expected: &crate::StoredAccountDeletionRequest,
        complete: bool,
        outcome: &str,
        next_retry_unix_ms: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<crate::StoredAccountDeletionRequest, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::settle_owed_account_backup_cleanup_in_connection(
            &mut self.connection,
            expected,
            complete,
            outcome,
            next_retry_unix_ms,
            now_unix_ms,
        )
    }

    fn settle_local_unlinked_owing_final_backup_sweep(
        &mut self,
        expected: &crate::StoredAccountDeletionRequest,
        outcome: &str,
        now_unix_ms: u64,
    ) -> Result<crate::StoredAccountDeletionRequest, StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::settle_local_unlinked_owing_final_backup_sweep_in_connection(
            &mut self.connection,
            expected,
            outcome,
            now_unix_ms,
        )
    }

    fn clear_relay_deleted_account_deletion_request(
        &mut self,
        facets_account_id: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        super::account_deletion_request_store::clear_relay_deleted_account_deletion_request_in_connection(
            &self.connection,
            facets_account_id,
        )
    }

    fn save_account_relay_billing_status(
        &mut self,
        status: crate::StoredAccountRelayBillingStatus,
        quota_parked_failure: &str,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::save_account_relay_billing_status_to_connection(
            &mut self.connection,
            status,
            quota_parked_failure,
        )
    }

    fn load_account_relay_billing_status(
        &mut self,
    ) -> Result<Option<crate::StoredAccountRelayBillingStatus>, StoreError> {
        measure_store_call!();
        crate::load_account_relay_billing_status_from_connection(&self.connection)
    }

    fn mark_account_relay_billing_refresh_due(
        &mut self,
        observed_before_unix_ms: u64,
    ) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::mark_account_relay_billing_refresh_due_to_connection(
            &self.connection,
            observed_before_unix_ms,
        )
    }

    fn account_relay_billing_refresh_due(&mut self) -> Result<bool, StoreError> {
        measure_store_call!();
        crate::account_relay_billing_refresh_due_from_connection(&self.connection)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SqlcipherStoreConfig;
    use facets_crypto::SqlcipherDatabaseKey;
    use tempfile::tempdir;

    fn inject_local_account_bootstrap_row_with_empty_account_subject(
        store: &SqlcipherLocalUpdateStore,
    ) {
        store
            .connection
            .execute_batch("PRAGMA ignore_check_constraints = ON;")
            .expect("test should bypass check constraints for tamper coverage");
        store
            .connection
            .execute(
                "INSERT INTO local_account_bootstrap (
                    facets_account_id,
                    device_id,
                    vault_id,
                    bootstrap_state,
                    vault_lineage_id,
                    platform_unlock_key_id,
                    binding_public_key_base64,
                    binding_payload_base64,
                    binding_signature_base64,
                    binding_created_at_unix_ms,
                    recovery_phrase_revealed_at_unix_ms,
                    recovery_phrase_confirmed_at_unix_ms,
                    onboarding_completed_at_unix_ms,
                    created_at_unix_ms,
                    updated_at_unix_ms
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    "",
                    "device-a",
                    "vault-a",
                    "bootstrap-complete",
                    Option::<String>::None,
                    Option::<String>::None,
                    Option::<String>::None,
                    Option::<String>::None,
                    Option::<String>::None,
                    Option::<i64>::None,
                    Option::<i64>::None,
                    Option::<i64>::None,
                    Option::<i64>::None,
                    10_i64,
                    11_i64,
                ],
            )
            .expect("tampered row should insert for load-path coverage");
        store
            .connection
            .execute_batch("PRAGMA ignore_check_constraints = OFF;")
            .expect("test should restore check constraints");
    }

    #[test]
    fn load_any_local_account_bootstrap_record_fails_closed_for_tampered_rows() {
        let tempdir = tempdir().expect("tempdir should exist");
        let db_path = tempdir.path().join("local-account-bootstrap.sqlite3");
        let mut store = SqlcipherLocalUpdateStore::open(SqlcipherStoreConfig::new(
            &db_path,
            SqlcipherDatabaseKey::from_passphrase("local-account-bootstrap-tamper"),
        ))
        .expect("SQLCipher store should open");
        inject_local_account_bootstrap_row_with_empty_account_subject(&store);

        let result = store.load_any_local_account_bootstrap_record();

        assert!(matches!(
            result,
            Err(StoreError::EmptyAccountSubject | StoreError::InvalidLocalAccountState)
        ));
    }
}
