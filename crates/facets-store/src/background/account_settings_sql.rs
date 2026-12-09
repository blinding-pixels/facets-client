use rusqlite::{params, Connection, TransactionBehavior};

use crate::{
    from_i64, insert_shell_mutation_ledger_entry_in_transaction, to_i64, validate_required,
    NewShellMutationLedgerEntry, StoreError,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredAccountSetting {
    pub setting: String,
    pub value_json: String,
    pub updated_at_unix_ms: u64,
}

pub(crate) fn list_account_settings_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredAccountSetting>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT setting, value_json, updated_at_unix_ms FROM account_settings ORDER BY setting",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
        ))
    })?;
    rows.map(|row| {
        let (setting, value_json, updated_at) = row?;
        Ok(StoredAccountSetting {
            setting,
            value_json,
            updated_at_unix_ms: from_i64(
                updated_at,
                crate::StoreNumericField::BackgroundAccountSettingsSqlListAccountSettingsFromConnectionReadUpdatedAt,
            )?,
        })
    })
    .collect()
}

pub(crate) fn write_account_setting_in_connection(
    connection: &mut Connection,
    setting: &str,
    value_json: Option<&str>,
    mutation: &NewShellMutationLedgerEntry,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::Setting, setting)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::BackgroundAccountSettingsSqlWriteAccountSettingInConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    match value_json {
        Some(value_json) => {
            transaction.execute(
                r#"
                INSERT INTO account_settings (setting, value_json, updated_at_unix_ms)
                VALUES (?1, ?2, ?3)
                ON CONFLICT(setting) DO UPDATE SET
                  value_json = excluded.value_json,
                  updated_at_unix_ms = excluded.updated_at_unix_ms
                "#,
                params![
                    setting,
                    value_json,
                    to_i64(
                        now,
                        crate::StoreNumericField::BackgroundAccountSettingsSqlWriteAccountSettingInConnectionWriteNow
                    )?
                ],
            )?;
        }
        None => {
            transaction.execute(
                "DELETE FROM account_settings WHERE setting = ?1",
                params![setting],
            )?;
        }
    }
    insert_shell_mutation_ledger_entry_in_transaction(&transaction, mutation)?;
    transaction.commit()?;
    Ok(())
}
