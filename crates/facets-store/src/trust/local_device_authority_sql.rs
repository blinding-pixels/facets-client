use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};
use zeroize::Zeroizing;

use crate::{
    from_i64, to_i64, validate_loaded_local_device_identity_certificate_record,
    validate_new_local_device_identity_certificate_record, NewLocalDeviceIdentityCertificateRecord,
    StoreError, StoredLocalDeviceIdentityCertificateRecord,
};

pub(crate) fn retire_recovery_bridge_device_if_unused_in_transaction(
    connection: &Transaction<'_>,
    account_subject: &str,
    prior_device_id: &str,
) -> Result<bool, StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    crate::validate_device_id(prior_device_id)?;
    let still_needed = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM vault_workspace_grants \
         WHERE account_subject = ?1 AND local_device_id = ?2 AND grant_state = 'paused')",
        params![account_subject, prior_device_id],
        |row| row.get::<_, bool>(0),
    )?;
    if still_needed {
        return Ok(false);
    }
    connection.execute(
        "DELETE FROM local_device_identity_certificates \
         WHERE account_subject = ?1 AND device_id = ?2",
        params![account_subject, prior_device_id],
    )?;
    Ok(true)
}

pub(crate) fn save_local_device_identity_certificate_record_to_connection(
    connection: &mut Connection,
    record: NewLocalDeviceIdentityCertificateRecord,
) -> Result<StoredLocalDeviceIdentityCertificateRecord, StoreError> {
    validate_new_local_device_identity_certificate_record(&record)?;
    if let Some(existing) = load_local_device_identity_certificate_record_from_connection(
        connection,
        &record.account_subject,
        &record.device_id,
        &record.device_binding_id,
    )? {
        if existing.authority_generation > record.authority_generation {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        if existing.authority_generation == record.authority_generation
            && (existing.account_binding_public_key != record.account_binding_public_key
                || existing.device_identity_public_key != record.device_identity_public_key
                || existing.device_identity_private_key != record.device_identity_private_key
                || existing.device_identity_certificate_bytes
                    != record.device_identity_certificate_bytes)
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }

    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveLocalDeviceIdentityCertificateRecordToConnectionCheckClock, prior_cause: None })?;
    let created_at_unix_ms = connection
        .query_row(
            r#"
            SELECT created_at_unix_ms
            FROM local_device_identity_certificates
            WHERE account_subject = ?1 AND device_id = ?2 AND device_binding_id = ?3
            "#,
            params![
                &record.account_subject,
                &record.device_id,
                &record.device_binding_id
            ],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|value| from_i64(value, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveLocalDeviceIdentityCertificateRecordToConnectionReadValue))
        .transpose()?
        .unwrap_or(now);
    connection.execute(
        r#"
        INSERT INTO local_device_identity_certificates
          (account_subject, device_id, device_binding_id, account_binding_public_key,
           authority_generation, device_identity_public_key, device_identity_private_key,
           device_identity_certificate_bytes, created_at_unix_ms, updated_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
        ON CONFLICT(account_subject, device_id, device_binding_id) DO UPDATE SET
          account_binding_public_key = excluded.account_binding_public_key,
          authority_generation = excluded.authority_generation,
          device_identity_public_key = excluded.device_identity_public_key,
          device_identity_private_key = excluded.device_identity_private_key,
          device_identity_certificate_bytes = excluded.device_identity_certificate_bytes,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            &record.account_subject,
            &record.device_id,
            &record.device_binding_id,
            &record.account_binding_public_key,
            to_i64(record.authority_generation, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveLocalDeviceIdentityCertificateRecordToConnectionWriteRecordAuthorityGeneration)?,
            &record.device_identity_public_key,
            record.device_identity_private_key.as_slice(),
            &record.device_identity_certificate_bytes,
            to_i64(created_at_unix_ms, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveLocalDeviceIdentityCertificateRecordToConnectionWriteCreatedAtUnixMs)?,
            to_i64(now, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveLocalDeviceIdentityCertificateRecordToConnectionWriteNow)?,
        ],
    )?;

    load_local_device_identity_certificate_record_from_connection(
        connection,
        &record.account_subject,
        &record.device_id,
        &record.device_binding_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })
}

pub(crate) fn load_local_device_identity_certificate_record_from_connection(
    connection: &Connection,
    account_subject: &str,
    device_id: &str,
    device_binding_id: &str,
) -> Result<Option<StoredLocalDeviceIdentityCertificateRecord>, StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    crate::validate_device_id(device_id)?;
    crate::validate_device_binding_id(device_binding_id)?;
    let raw = connection
        .query_row(
            r#"
            SELECT account_subject, device_id, device_binding_id, account_binding_public_key,
                   authority_generation, device_identity_public_key, device_identity_private_key,
                   device_identity_certificate_bytes, created_at_unix_ms, updated_at_unix_ms
            FROM local_device_identity_certificates
            WHERE account_subject = ?1 AND device_id = ?2 AND device_binding_id = ?3
            LIMIT 1
            "#,
            params![account_subject, device_id, device_binding_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Vec<u8>>(3)?,
                    row.get::<_, i64>(4)?,
                    row.get::<_, Vec<u8>>(5)?,
                    row.get::<_, Vec<u8>>(6)?,
                    row.get::<_, Vec<u8>>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, i64>(9)?,
                ))
            },
        )
        .optional()?;
    raw.map(row_to_local_device_identity_certificate_record)
        .transpose()
}

pub(crate) fn load_account_authority_generation_from_connection(
    connection: &Connection,
    account_subject: &str,
) -> Result<u64, StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    connection
        .query_row(
            r#"
            SELECT authority_generation
            FROM local_account_authority_generation
            WHERE account_subject = ?1
            "#,
            params![account_subject],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|value| from_i64(value, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlLoadAccountAuthorityGenerationFromConnectionReadValue))
        .transpose()
        .map(|generation| generation.unwrap_or(1))
}

pub(crate) fn save_account_authority_binding_public_key_to_connection(
    connection: &Connection,
    account_subject: &str,
    account_binding_public_key: Vec<u8>,
) -> Result<(), StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    if account_binding_public_key.is_empty() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if load_account_authority_binding_public_key_from_connection(connection, account_subject)?
        .is_some_and(|existing| existing != account_binding_public_key)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let current_generation =
        load_account_authority_generation_from_connection(connection, account_subject)?;
    connection.execute(
        r#"
        INSERT INTO local_account_authority_generation
          (account_subject, authority_generation, account_binding_public_key, updated_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(account_subject) DO UPDATE SET
          account_binding_public_key = excluded.account_binding_public_key,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            account_subject,
            to_i64(current_generation, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveAccountAuthorityBindingPublicKeyToConnectionWriteCurrentGeneration)?,
            account_binding_public_key,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveAccountAuthorityBindingPublicKeyToConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlSaveAccountAuthorityBindingPublicKeyToConnectionWriteValue)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn load_account_authority_binding_public_key_from_connection(
    connection: &Connection,
    account_subject: &str,
) -> Result<Option<Vec<u8>>, StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    connection
        .query_row(
            r#"
            SELECT account_binding_public_key
            FROM local_account_authority_generation
            WHERE account_subject = ?1
            "#,
            params![account_subject],
            |row| row.get::<_, Option<Vec<u8>>>(0),
        )
        .optional()
        .map(|value| value.flatten())
        .map_err(StoreError::from)
}

pub(crate) fn align_account_authority_to_pinned_generation_in_connection(
    connection: &mut Connection,
    account_subject: &str,
    account_binding_public_key: Vec<u8>,
    pinned_authority_generation: u64,
) -> Result<(), StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    if account_binding_public_key.is_empty() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let current_generation =
        load_account_authority_generation_from_connection(&transaction, account_subject)?;
    if current_generation > pinned_authority_generation {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if load_account_authority_binding_public_key_from_connection(&transaction, account_subject)?
        .is_some_and(|existing| existing != account_binding_public_key)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    transaction.execute(
        r#"
        INSERT INTO local_account_authority_generation
          (account_subject, authority_generation, account_binding_public_key, updated_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(account_subject) DO UPDATE SET
          authority_generation = excluded.authority_generation,
          account_binding_public_key = excluded.account_binding_public_key,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            account_subject,
            to_i64(pinned_authority_generation, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlAlignAccountAuthorityToPinnedGenerationInConnectionWritePinnedAuthorityGeneration)?,
            account_binding_public_key,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::TrustLocalDeviceAuthoritySqlAlignAccountAuthorityToPinnedGenerationInConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlAlignAccountAuthorityToPinnedGenerationInConnectionWriteValue)?,
        ],
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn bump_account_authority_generation_in_connection(
    connection: &Connection,
    account_subject: &str,
) -> Result<u64, StoreError> {
    let next = load_account_authority_generation_from_connection(connection, account_subject)?
        .saturating_add(1)
        .max(1);
    set_account_authority_generation_in_connection(connection, account_subject, next)?;
    Ok(next)
}

pub(crate) fn set_account_authority_generation_in_connection(
    connection: &Connection,
    account_subject: &str,
    generation: u64,
) -> Result<(), StoreError> {
    crate::validation::validate_text(crate::StoreValidationField::AccountSubject, account_subject)?;
    if account_subject.trim().is_empty() {
        return Err(StoreError::EmptyAccountSubject);
    }
    if generation == 0
        || load_account_authority_generation_from_connection(connection, account_subject)?
            > generation
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    connection.execute(
        r#"
        INSERT INTO local_account_authority_generation
          (account_subject, authority_generation, updated_at_unix_ms)
        VALUES (?1, ?2, ?3)
        ON CONFLICT(account_subject) DO UPDATE SET
          authority_generation = excluded.authority_generation,
          updated_at_unix_ms = excluded.updated_at_unix_ms
        "#,
        params![
            account_subject,
            to_i64(generation, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlBumpAccountAuthorityGenerationInConnectionWriteNext)?,
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::TrustLocalDeviceAuthoritySqlBumpAccountAuthorityGenerationInConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlBumpAccountAuthorityGenerationInConnectionWriteValue)?
        ],
    )?;
    Ok(())
}

type RawLocalDeviceIdentityCertificateRecord = (
    String,
    String,
    String,
    Vec<u8>,
    i64,
    Vec<u8>,
    Vec<u8>,
    Vec<u8>,
    i64,
    i64,
);

fn row_to_local_device_identity_certificate_record(
    raw: RawLocalDeviceIdentityCertificateRecord,
) -> Result<StoredLocalDeviceIdentityCertificateRecord, StoreError> {
    validate_loaded_local_device_identity_certificate_record(
        StoredLocalDeviceIdentityCertificateRecord {
            account_subject: raw.0,
            device_id: raw.1,
            device_binding_id: raw.2,
            account_binding_public_key: raw.3,
            authority_generation: from_i64(raw.4, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlRowToLocalDeviceIdentityCertificateRecordReadRaw4)?,
            device_identity_public_key: raw.5,
            device_identity_private_key: Zeroizing::new(raw.6),
            device_identity_certificate_bytes: raw.7,
            created_at_unix_ms: from_i64(raw.8, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlRowToLocalDeviceIdentityCertificateRecordReadRaw8)?,
            updated_at_unix_ms: from_i64(raw.9, crate::StoreNumericField::TrustLocalDeviceAuthoritySqlRowToLocalDeviceIdentityCertificateRecordReadRaw9)?,
        },
    )
}
