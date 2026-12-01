use facets_crypto::AccountSealedRecordKind;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::StoreError;

pub(crate) fn load_account_record_contents_from_connection(
    connection: &Connection,
    kind: AccountSealedRecordKind,
) -> Result<Option<String>, StoreError> {
    connection
        .query_row(
            "SELECT contents FROM account_record_contents WHERE record_kind = ?1",
            params![kind.slug()],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(StoreError::from)
}

pub(crate) fn save_account_record_contents_in_connection(
    connection: &Connection,
    kind: AccountSealedRecordKind,
    contents: &str,
    publication_owed: bool,
) -> Result<(), StoreError> {
    if publication_owed && kind != AccountSealedRecordKind::DeviceList {
        crate::sqlite_stores::device_retirement_store::reject_edit_on_retired_device_in_connection(
            connection,
        )?;
    }
    connection.execute(
        "INSERT INTO account_record_contents (record_kind, contents) VALUES (?1, ?2)
         ON CONFLICT(record_kind) DO UPDATE SET contents = excluded.contents",
        params![kind.slug(), contents],
    )?;
    if publication_owed {
        crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
            connection, kind,
        )?;
    }
    Ok(())
}

pub(crate) fn save_account_record_contents_to_connection(
    connection: &mut Connection,
    kind: AccountSealedRecordKind,
    contents: &str,
    publication_owed: bool,
) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    save_account_record_contents_in_connection(&transaction, kind, contents, publication_owed)?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn save_merged_device_list_to_connection(
    connection: &mut Connection,
    device_list: &str,
    retired_wake_addresses: &[String],
) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    save_account_record_contents_in_connection(
        &transaction,
        AccountSealedRecordKind::DeviceList,
        device_list,
        false,
    )?;
    for address in retired_wake_addresses {
        crate::sqlite_stores::sync_step_retry_store::mark_wake_secret_retire_owed_in_connection(
            &transaction,
            address,
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn save_device_signed_out_to_connection(
    connection: &mut Connection,
    device_id: &str,
    device_list: &str,
) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    save_account_record_contents_in_connection(
        &transaction,
        AccountSealedRecordKind::DeviceList,
        device_list,
        true,
    )?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
        &transaction,
        &[crate::AccountCheck::InviteInbox],
    )?;
    crate::sqlite_stores::sync_step_retry_store::clear_sync_step_retry_in_connection(
        &transaction,
        crate::SyncStepKind::DeviceSignOut,
        device_id,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn own_device_removal_in_connection(
    connection: &mut Connection,
    device_id: &str,
    device_list: &str,
    retired_wake_address: &str,
) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    crate::sqlite_stores::sync_step_retry_store::mark_device_sign_out_owed_in_connection(
        &transaction,
        device_id,
    )?;
    save_account_record_contents_in_connection(
        &transaction,
        AccountSealedRecordKind::DeviceList,
        device_list,
        true,
    )?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
        &transaction,
        AccountSealedRecordKind::Profile,
    )?;
    crate::sqlite_stores::sync_step_retry_store::mark_wake_secret_retire_owed_in_connection(
        &transaction,
        retired_wake_address,
    )?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
        &transaction,
        &[crate::AccountCheck::InviteInbox],
    )?;
    transaction.commit()?;
    Ok(())
}
