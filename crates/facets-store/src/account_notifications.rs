use rusqlite::{params, Connection, Transaction};
use serde::{Deserialize, Serialize};

use crate::StoreError;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountNotification {
    pub notification_id: String,
    pub space_id: Option<facets_sync::SpaceId>,
    pub reason: String,
    pub entity_kind: Option<String>,
    pub entity_id: Option<String>,
    pub summary_json: String,
    pub notification_scope: String,
    pub read_at: Option<String>,
    pub created_at: String,
}

impl AccountNotification {
    pub fn syncs_to_every_device(&self) -> bool {
        self.entity_kind.as_deref() == Some("space-invite") || self.reason == "account-recovered"
    }
}

pub(crate) fn insert_account_notification_in_transaction(
    transaction: &Transaction<'_>,
    notification: &AccountNotification,
) -> Result<bool, StoreError> {
    let inserted = insert_account_notification_row(transaction, notification)?;
    if inserted && notification.syncs_to_every_device() {
        crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
            transaction,
            facets_crypto::AccountSealedRecordKind::Notices,
        )?;
    }
    Ok(inserted)
}

fn insert_account_notification_row(
    transaction: &Transaction<'_>,
    notification: &AccountNotification,
) -> Result<bool, StoreError> {
    crate::validate_required(
        crate::StoreValidationField::NotificationId,
        &notification.notification_id,
    )?;
    crate::validate_required(crate::StoreValidationField::Reason, &notification.reason)?;
    crate::validate_required(
        crate::StoreValidationField::SummaryJson,
        &notification.summary_json,
    )?;
    crate::validate_required(
        crate::StoreValidationField::NotificationScope,
        &notification.notification_scope,
    )?;
    crate::validate_required(
        crate::StoreValidationField::CreatedAt,
        &notification.created_at,
    )?;
    Ok(transaction.execute(
        "INSERT INTO account_notifications
           (notification_id, space_id, reason, entity_kind, entity_id, summary_json,
            notification_scope, read_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(notification_id) DO NOTHING",
        params![
            &notification.notification_id,
            notification.space_id.as_deref(),
            &notification.reason,
            &notification.entity_kind,
            &notification.entity_id,
            &notification.summary_json,
            &notification.notification_scope,
            &notification.read_at,
            &notification.created_at,
        ],
    )? == 1)
}

pub(crate) fn insert_account_notification_to_connection(
    connection: &mut Connection,
    notification: &AccountNotification,
) -> Result<bool, StoreError> {
    let transaction = connection.transaction()?;
    let inserted = insert_account_notification_in_transaction(&transaction, notification)?;
    transaction.commit()?;
    Ok(inserted)
}

pub(crate) fn list_account_notifications_from_connection(
    connection: &Connection,
) -> Result<Vec<AccountNotification>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT notification_id, space_id, reason, entity_kind, entity_id, summary_json,
                notification_scope, read_at, created_at
         FROM account_notifications
         ORDER BY created_at DESC, notification_id ASC",
    )?;
    let notifications = statement
        .query_map([], |row| {
            Ok(AccountNotification {
                notification_id: row.get(0)?,
                space_id: row.get::<_, Option<String>>(1)?.map(Into::into),
                reason: row.get(2)?,
                entity_kind: row.get(3)?,
                entity_id: row.get(4)?,
                summary_json: row.get(5)?,
                notification_scope: row.get(6)?,
                read_at: row.get(7)?,
                created_at: row.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(notifications)
}

pub(crate) fn mark_account_notification_read_to_connection(
    connection: &Connection,
    notification_id: &str,
    read_at: &str,
) -> Result<(), StoreError> {
    let changed = connection.execute(
        "UPDATE account_notifications SET read_at = COALESCE(read_at, ?2)
         WHERE notification_id = ?1",
        params![notification_id, read_at],
    )?;
    if changed == 0 {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::ShellNotificationNotFound,
        ));
    }
    crate::sqlite_stores::sync_step_retry_store::mark_account_record_owed_in_connection(
        connection,
        facets_crypto::AccountSealedRecordKind::Notices,
    )
}

pub(crate) fn merge_account_notifications_to_connection(
    connection: &mut Connection,
    notifications: &[AccountNotification],
) -> Result<(Vec<String>, bool), StoreError> {
    let transaction = connection.transaction()?;
    let mut arrived = Vec::new();
    let mut read = false;
    for notification in notifications {
        if insert_account_notification_row(&transaction, notification)? {
            arrived.push(notification.notification_id.clone());
        } else if let Some(read_at) = notification.read_at.as_deref() {
            read |= transaction.execute(
                "UPDATE account_notifications SET read_at = ?2
                 WHERE notification_id = ?1 AND read_at IS NULL",
                params![&notification.notification_id, read_at],
            )? > 0;
        }
    }
    transaction.commit()?;
    let changed = read || !arrived.is_empty();
    Ok((arrived, changed))
}
