use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use zeroize::Zeroizing;

use crate::{
    from_i64, to_i64, validate_new_openmls_key_package_state, validate_sha256_hex,
    validate_space_id, NewOpenMlsKeyPackageState, StoreError, StoredOpenMlsKeyPackageState,
};

pub(crate) fn save_openmls_key_package_state_to_connection(
    connection: &Connection,
    state: NewOpenMlsKeyPackageState,
) -> Result<StoredOpenMlsKeyPackageState, StoreError> {
    validate_new_openmls_key_package_state(&state)?;
    let key_package_sha256 = openmls_key_package_content_identity(&state.key_package_bytes)?;
    if let Some(existing) =
        load_openmls_key_package_state_from_connection(connection, &key_package_sha256)?
    {
        if existing.account_subject == state.account_subject
            && existing.device_id == state.device_id
            && existing.device_binding_id == state.device_binding_id
            && existing.mls_leaf_signing_public_key == state.mls_leaf_signing_public_key
            && existing.key_package_bytes == state.key_package_bytes
            && existing.provider_state_bytes == state.provider_state_bytes
        {
            return Ok(existing);
        }
        return Err(StoreError::InvalidKeyingState);
    }

    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::TrustMlsArtifactTransportSqlSaveOpenmlsKeyPackageStateToConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        r#"
        INSERT INTO local_openmls_key_package_state
          (key_package_sha256, account_subject, device_id, device_binding_id,
           mls_leaf_signing_public_key, key_package_bytes, provider_state_bytes,
           created_at_unix_ms, used_at_unix_ms, published_at_unix_ms,
           relay_consumed_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, NULL)
        "#,
        params![
            &key_package_sha256,
            &state.account_subject,
            &state.device_id,
            &state.device_binding_id,
            &state.mls_leaf_signing_public_key,
            &state.key_package_bytes,
            state.provider_state_bytes.as_slice(),
            to_i64(
                now,
                crate::StoreNumericField::TrustMlsArtifactTransportSqlSaveOpenmlsKeyPackageStateToConnectionWriteNow
            )?,
        ],
    )?;

    Ok(StoredOpenMlsKeyPackageState {
        key_package_sha256,
        account_subject: state.account_subject,
        device_id: state.device_id,
        device_binding_id: state.device_binding_id,
        mls_leaf_signing_public_key: state.mls_leaf_signing_public_key,
        key_package_bytes: state.key_package_bytes,
        provider_state_bytes: state.provider_state_bytes,
        created_at_unix_ms: now,
        used_at_unix_ms: None,
        published_at_unix_ms: None,
        relay_consumed_at_unix_ms: None,
    })
}

pub(crate) fn record_published_key_package_states_in_connection(
    connection: &mut Connection,
    states: Vec<NewOpenMlsKeyPackageState>,
) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError> {
    if states.is_empty() {
        return Err(StoreError::InvalidKeyingState);
    }
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::TrustMlsArtifactTransportSqlRecordPublishedKeyPackageStatesInConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let mut stored = Vec::with_capacity(states.len());
    for state in states {
        let saved = save_openmls_key_package_state_to_connection(&transaction, state)?;
        let changed = transaction.execute(
            r#"
            UPDATE local_openmls_key_package_state
            SET published_at_unix_ms = ?2
            WHERE key_package_sha256 = ?1
              AND published_at_unix_ms IS NULL
              AND used_at_unix_ms IS NULL
            "#,
            params![&saved.key_package_sha256, to_i64(now, crate::StoreNumericField::TrustMlsArtifactTransportSqlRecordPublishedKeyPackageStatesInConnectionWriteNow)?],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidKeyingState);
        }
        stored.push(StoredOpenMlsKeyPackageState {
            published_at_unix_ms: Some(now),
            ..saved
        });
    }
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn mark_published_key_package_states_unpublished_in_connection(
    connection: &mut Connection,
    key_package_sha256s: &[String],
) -> Result<(), StoreError> {
    for key_package_sha256 in key_package_sha256s {
        validate_sha256_hex(key_package_sha256)?;
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for key_package_sha256 in key_package_sha256s {
        transaction.execute(
            r#"
            UPDATE local_openmls_key_package_state
            SET published_at_unix_ms = NULL
            WHERE key_package_sha256 = ?1
              AND published_at_unix_ms IS NOT NULL
              AND relay_consumed_at_unix_ms IS NULL
              AND used_at_unix_ms IS NULL
            "#,
            params![key_package_sha256],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn list_last_resort_key_package_states_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError> {
    let mut statement = connection.prepare(
        r#"
        SELECT key_package_sha256, account_subject, device_id, device_binding_id,
               mls_leaf_signing_public_key, key_package_bytes, provider_state_bytes,
               created_at_unix_ms, used_at_unix_ms, published_at_unix_ms,
               relay_consumed_at_unix_ms
        FROM local_openmls_key_package_state
        ORDER BY created_at_unix_ms, key_package_sha256
        "#,
    )?;
    let rows = statement.query_map([], row_to_openmls_key_package_state)?;
    Ok(rows
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(StoredOpenMlsKeyPackageState::last_resort)
        .collect())
}

pub(crate) fn delete_last_resort_key_package_states_not_held_in_connection(
    connection: &mut Connection,
    account_subject: &str,
    device_id: &str,
    held_key_package_sha256s: &[String],
) -> Result<(), StoreError> {
    if required_text_is_invalid(account_subject) || required_text_is_invalid(device_id) {
        return Err(StoreError::InvalidKeyingState);
    }
    for key_package_sha256 in held_key_package_sha256s {
        validate_sha256_hex(key_package_sha256)?;
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let retired = {
        let mut statement = transaction.prepare(
            r#"
            SELECT key_package_sha256, key_package_bytes
            FROM local_openmls_key_package_state
            WHERE account_subject = ?1 AND device_id = ?2
              AND published_at_unix_ms IS NOT NULL
            "#,
        )?;
        let rows = statement.query_map(params![account_subject, device_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        })?;
        rows.collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .filter(|(id, bytes)| {
                facets_crypto::openmls_key_package_terms(bytes).is_ok_and(|terms| terms.last_resort)
                    && !held_key_package_sha256s.contains(id)
            })
            .map(|(id, _)| id)
            .collect::<Vec<_>>()
    };
    for key_package_sha256 in retired {
        transaction.execute(
            "DELETE FROM local_openmls_key_package_state WHERE key_package_sha256 = ?1",
            params![key_package_sha256],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn list_published_unconsumed_key_package_states_from_connection(
    connection: &Connection,
    account_subject: &str,
    device_id: &str,
) -> Result<Vec<StoredOpenMlsKeyPackageState>, StoreError> {
    if required_text_is_invalid(account_subject) || required_text_is_invalid(device_id) {
        return Err(StoreError::InvalidKeyingState);
    }
    let mut statement = connection.prepare(
        r#"
        SELECT key_package_sha256, account_subject, device_id, device_binding_id,
               mls_leaf_signing_public_key, key_package_bytes, provider_state_bytes,
               created_at_unix_ms, used_at_unix_ms, published_at_unix_ms,
               relay_consumed_at_unix_ms
        FROM local_openmls_key_package_state
        WHERE account_subject = ?1
          AND device_id = ?2
          AND published_at_unix_ms IS NOT NULL
        ORDER BY published_at_unix_ms, key_package_sha256
        "#,
    )?;
    let rows = statement.query_map(
        params![account_subject, device_id],
        row_to_openmls_key_package_state,
    )?;
    let mut states = Vec::new();
    for row in rows {
        let state = row?;
        if state.last_resort()
            || (state.relay_consumed_at_unix_ms.is_none() && state.used_at_unix_ms.is_none())
        {
            states.push(state);
        }
    }
    Ok(states)
}

pub(crate) fn count_published_key_package_states_from_connection(
    connection: &Connection,
    account_subject: &str,
    device_id: &str,
) -> Result<u32, StoreError> {
    if required_text_is_invalid(account_subject) || required_text_is_invalid(device_id) {
        return Err(StoreError::InvalidKeyingState);
    }
    let count: i64 = connection.query_row(
        r#"
        SELECT COUNT(*)
        FROM local_openmls_key_package_state
        WHERE account_subject = ?1
          AND device_id = ?2
          AND published_at_unix_ms IS NOT NULL
        "#,
        params![account_subject, device_id],
        |row| row.get(0),
    )?;
    u32::try_from(count).map_err(|std::num::TryFromIntError { .. }| StoreError::InvalidKeyingState)
}

pub(crate) fn mark_key_package_state_relay_consumed_in_connection(
    connection: &Connection,
    key_package_sha256: &str,
) -> Result<(), StoreError> {
    validate_sha256_hex(key_package_sha256)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::TrustMlsArtifactTransportSqlMarkKeyPackageStateRelayConsumedInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE local_openmls_key_package_state
        SET relay_consumed_at_unix_ms = COALESCE(relay_consumed_at_unix_ms, ?2)
        WHERE key_package_sha256 = ?1
          AND published_at_unix_ms IS NOT NULL
        "#,
        params![
            key_package_sha256,
            to_i64(
                now,
                crate::StoreNumericField::TrustMlsArtifactTransportSqlMarkKeyPackageStateRelayConsumedInConnectionWriteNow
            )?
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(())
}

pub fn openmls_key_package_content_identity(
    key_package_bytes: &[u8],
) -> Result<String, StoreError> {
    if key_package_bytes.is_empty() {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(facets_crypto::mls_key_package_sha256_hex(key_package_bytes))
}

pub(crate) fn load_openmls_key_package_state_from_connection(
    connection: &Connection,
    key_package_sha256: &str,
) -> Result<Option<StoredOpenMlsKeyPackageState>, StoreError> {
    validate_sha256_hex(key_package_sha256)?;
    connection
        .query_row(
            r#"
            SELECT key_package_sha256, account_subject, device_id, device_binding_id,
                   mls_leaf_signing_public_key, key_package_bytes, provider_state_bytes,
                   created_at_unix_ms, used_at_unix_ms, published_at_unix_ms,
                   relay_consumed_at_unix_ms
            FROM local_openmls_key_package_state
            WHERE key_package_sha256 = ?1
            "#,
            params![key_package_sha256],
            row_to_openmls_key_package_state,
        )
        .optional()
        .map_err(StoreError::from)
}

pub(crate) fn mark_openmls_key_package_state_used_in_connection(
    connection: &Connection,
    key_package_sha256: &str,
) -> Result<(), StoreError> {
    validate_sha256_hex(key_package_sha256)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::TrustMlsArtifactTransportSqlMarkOpenmlsKeyPackageStateUsedInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE local_openmls_key_package_state
        SET used_at_unix_ms = COALESCE(used_at_unix_ms, ?2)
        WHERE key_package_sha256 = ?1
        "#,
        params![
            key_package_sha256,
            to_i64(
                now,
                crate::StoreNumericField::TrustMlsArtifactTransportSqlMarkOpenmlsKeyPackageStateUsedInConnectionWriteNow
            )?
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(())
}

pub(crate) fn mark_openmls_key_package_state_used_for_joiner_welcome_in_connection(
    connection: &mut Connection,
    key_package_sha256: &str,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    keying: crate::NewSyncKeyingEpoch,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    crate::validate_new_sync_keying_epoch(&keying)?;
    let admitted_at_epoch = keying.epoch.epoch;
    if required_text_is_invalid(participant_id) || admitted_at_epoch == 0 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    crate::reject_admission_to_closed_space(&transaction, Some(space_id), None)?;
    crate::sync::insert_sync_keying_epoch_in_transaction(&transaction, keying)?;
    mark_openmls_key_package_state_used_in_connection(&transaction, key_package_sha256)?;
    crate::move_unfinished_recipient_lifecycle_to_welcome_epoch_in_connection(
        &transaction,
        space_id,
        participant_id,
        admitted_at_epoch,
    )?;
    crate::advance_membership_lifecycle_for_space_epoch_in_connection(
        &transaction,
        space_id,
        admitted_at_epoch,
        crate::MembershipLifecycleObserverRole::Recipient,
        crate::MembershipLifecycleMilestone::WelcomeInstalled,
    )?;
    transaction.commit()?;
    Ok(())
}

fn row_to_openmls_key_package_state(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<StoredOpenMlsKeyPackageState> {
    Ok(StoredOpenMlsKeyPackageState {
        key_package_sha256: row.get(0)?,
        account_subject: row.get(1)?,
        device_id: row.get(2)?,
        device_binding_id: row.get(3)?,
        mls_leaf_signing_public_key: row.get(4)?,
        key_package_bytes: row.get(5)?,
        provider_state_bytes: Zeroizing::new(row.get(6)?),
        created_at_unix_ms: from_i64(row.get(7)?, crate::StoreNumericField::TrustMlsArtifactTransportSqlRowToOpenmlsKeyPackageStateReadColumn7).map_err(rusqlite::Error::from)?,
        used_at_unix_ms: row
            .get::<_, Option<i64>>(8)?
            .map(|value| from_i64(value, crate::StoreNumericField::TrustMlsArtifactTransportSqlRowToOpenmlsKeyPackageStateReadValue))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        published_at_unix_ms: row
            .get::<_, Option<i64>>(9)?
            .map(|value| from_i64(value, crate::StoreNumericField::TrustMlsArtifactTransportSqlRowToOpenmlsKeyPackageStateReadValueStep2))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        relay_consumed_at_unix_ms: row
            .get::<_, Option<i64>>(10)?
            .map(|value| from_i64(value, crate::StoreNumericField::TrustMlsArtifactTransportSqlRowToOpenmlsKeyPackageStateReadValueStep3))
            .transpose()
            .map_err(rusqlite::Error::from)?,
    })
}
