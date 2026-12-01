use rusqlite::{params, Connection, OptionalExtension};

use crate::sqlite_stores::sync_step_retry_store::{
    load_sync_step_retry_from_connection, mark_account_checks_owed_in_connection,
};
use crate::{AccountCheck, SqlcipherLocalUpdateStore, StoreError, SyncStepKind};

pub const CLOUD_BACKUP_STATUS_FRESHNESS_MS: u64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudBackupGeneration {
    pub backup_generation: u64,
    pub artifact_size_bytes: u64,
    pub artifact_created_at_unix_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CloudBackupObservation {
    pub newest: Option<CloudBackupGeneration>,
    pub checked_at_unix_ms: u64,
}

impl crate::CloudBackupObservationStore for SqlcipherLocalUpdateStore {
    fn load_cloud_backup_observation(
        &mut self,
    ) -> Result<Option<CloudBackupObservation>, StoreError> {
        measure_store_call!();
        Ok(self
            .connection
            .query_row(
                "SELECT backup_generation, artifact_size_bytes, artifact_created_at_unix_ms,
                        checked_at_unix_ms
                 FROM cloud_backup_observation WHERE singleton = 1",
                [],
                |row| {
                    let generation: Option<u64> = row.get(0)?;
                    Ok(CloudBackupObservation {
                        newest: match generation {
                            Some(backup_generation) => Some(CloudBackupGeneration {
                                backup_generation,
                                artifact_size_bytes: row.get(1)?,
                                artifact_created_at_unix_ms: row.get(2)?,
                            }),
                            None => None,
                        },
                        checked_at_unix_ms: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    fn save_cloud_backup_observation(
        &mut self,
        observation: &CloudBackupObservation,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let newest = observation.newest.as_ref();
        self.connection.execute(
            "INSERT INTO cloud_backup_observation (singleton, backup_generation,
               artifact_size_bytes, artifact_created_at_unix_ms, checked_at_unix_ms)
             VALUES (1, ?1, ?2, ?3, ?4)
             ON CONFLICT (singleton) DO UPDATE SET
               backup_generation = excluded.backup_generation,
               artifact_size_bytes = excluded.artifact_size_bytes,
               artifact_created_at_unix_ms = excluded.artifact_created_at_unix_ms,
               checked_at_unix_ms = excluded.checked_at_unix_ms",
            params![
                newest.map(|newest| newest.backup_generation),
                newest.map(|newest| newest.artifact_size_bytes),
                newest.map(|newest| newest.artifact_created_at_unix_ms),
                observation.checked_at_unix_ms,
            ],
        )?;
        Ok(())
    }

    fn owe_cloud_backup_listing(
        &mut self,
        unless_checked_since_unix_ms: u64,
        restart_backoff: bool,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        owe_cloud_backup_listing_in_connection(
            &self.connection,
            unless_checked_since_unix_ms,
            restart_backoff,
        )
    }
}

fn owe_cloud_backup_listing_in_connection(
    connection: &Connection,
    unless_checked_since_unix_ms: u64,
    restart_backoff: bool,
) -> Result<(), StoreError> {
    let fresh = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM cloud_backup_observation WHERE checked_at_unix_ms >= ?1)",
        params![unless_checked_since_unix_ms],
        |row| row.get::<_, bool>(0),
    )?;
    let owed = || {
        load_sync_step_retry_from_connection(
            connection,
            SyncStepKind::AccountCheck,
            AccountCheck::CloudBackups.key(),
        )
        .map(|retry| retry.is_some())
    };
    if fresh || (!restart_backoff && owed()?) {
        return Ok(());
    }
    mark_account_checks_owed_in_connection(connection, &[AccountCheck::CloudBackups])
}
