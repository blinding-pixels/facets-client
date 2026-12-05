use facets_sync::relay::transport::object_broker::{
    SpaceStorageLedgerUsage, SpaceStoragePool, SpaceStorageUsage,
};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{from_i64, to_i64, validate_space_id, StoreError, StoreNumericField as Field};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceStorageUsage {
    pub usage: SpaceStorageUsage,
    pub observed_at_unix_ms: u64,
}

pub(crate) fn save_space_storage_usage_to_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    usage: &SpaceStorageUsage,
    observed_at_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    if observed_at_unix_ms == 0 {
        return Err(StoreError::NumericRange {
            field: Field::SpaceStorageUsageCheckObservedAt,
            prior_cause: None,
        });
    }
    let saved = connection.execute(
        "INSERT INTO space_storage_usage
           (space_id, pool, files_bytes, used_bytes, limit_bytes, observed_at_unix_ms, refresh_due)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, 0
         WHERE EXISTS(SELECT 1 FROM space_authority WHERE space_id = ?1)
         ON CONFLICT(space_id) DO UPDATE SET
           pool = excluded.pool,
           files_bytes = excluded.files_bytes,
           used_bytes = excluded.used_bytes,
           limit_bytes = excluded.limit_bytes,
           observed_at_unix_ms = excluded.observed_at_unix_ms,
           refresh_due = 0",
        params![
            space_id.as_str(),
            match usage.pool {
                SpaceStoragePool::Space => "space",
                SpaceStoragePool::Account => "account",
            },
            to_i64(usage.files_bytes, Field::SpaceStorageUsageWriteFilesBytes)?,
            usage
                .ledger
                .map(|ledger| to_i64(ledger.used_bytes, Field::SpaceStorageUsageWriteUsedBytes))
                .transpose()?,
            usage
                .ledger
                .map(|ledger| to_i64(ledger.limit_bytes, Field::SpaceStorageUsageWriteLimitBytes))
                .transpose()?,
            to_i64(observed_at_unix_ms, Field::SpaceStorageUsageWriteObservedAt)?,
        ],
    )?;
    if saved == 0 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn load_space_storage_usage_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceStorageUsage>, StoreError> {
    validate_space_id(space_id)?;
    let row = connection
        .query_row(
            "SELECT pool, files_bytes, used_bytes, limit_bytes, observed_at_unix_ms
             FROM space_storage_usage WHERE space_id = ?1",
            params![space_id.as_str()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<i64>>(3)?,
                    row.get::<_, i64>(4)?,
                ))
            },
        )
        .optional()?;
    let Some((pool, files_bytes, used_bytes, limit_bytes, observed_at_unix_ms)) = row else {
        return Ok(None);
    };
    let ledger = match (used_bytes, limit_bytes) {
        (Some(used_bytes), Some(limit_bytes)) => Some(SpaceStorageLedgerUsage {
            used_bytes: from_i64(used_bytes, Field::SpaceStorageUsageReadUsedBytes)?,
            limit_bytes: from_i64(limit_bytes, Field::SpaceStorageUsageReadLimitBytes)?,
        }),
        _ => None,
    };
    Ok(Some(StoredSpaceStorageUsage {
        usage: SpaceStorageUsage {
            pool: match pool.as_str() {
                "space" => SpaceStoragePool::Space,
                "account" => SpaceStoragePool::Account,
                _ => return Err(StoreError::InvalidSpaceBillingState),
            },
            files_bytes: from_i64(files_bytes, Field::SpaceStorageUsageReadFilesBytes)?,
            ledger,
        },
        observed_at_unix_ms: from_i64(observed_at_unix_ms, Field::SpaceStorageUsageReadObservedAt)?,
    }))
}

pub(crate) fn load_account_pool_storage_used_from_connection(
    connection: &Connection,
) -> Result<Option<u64>, StoreError> {
    connection
        .query_row(
            "SELECT used_bytes FROM space_storage_usage
             WHERE pool = 'account' AND used_bytes IS NOT NULL
             ORDER BY observed_at_unix_ms DESC LIMIT 1",
            [],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|used_bytes| from_i64(used_bytes, Field::SpaceStorageUsageReadUsedBytes))
        .transpose()
}

pub(crate) fn space_storage_usage_refresh_due_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<bool, StoreError> {
    validate_space_id(space_id)?;
    Ok(connection
        .query_row(
            "SELECT refresh_due FROM space_storage_usage WHERE space_id = ?1",
            params![space_id.as_str()],
            |row| row.get::<_, bool>(0),
        )
        .optional()?
        .unwrap_or(true))
}

pub(crate) fn mark_space_storage_usage_due_after_file_change_in_connection(
    connection: &Connection,
    scope_id: &str,
) -> Result<(), StoreError> {
    mark_space_storage_usage_due_in_connection(connection, scope_id, i64::MAX.unsigned_abs())
        .map(|_| ())
}

pub(crate) fn mark_space_storage_usage_due_after_billing_change_in_connection(
    connection: &Connection,
    space_id: Option<&facets_sync::SpaceId>,
) -> Result<(), StoreError> {
    connection.execute(
        "UPDATE space_storage_usage SET refresh_due = 1
         WHERE refresh_due = 0
           AND (space_id = ?1 OR (pool = 'account' AND limit_bytes IS NOT NULL))",
        params![space_id.map(facets_sync::SpaceId::as_str)],
    )?;
    Ok(())
}

pub(crate) fn mark_space_storage_usage_due_in_connection(
    connection: &Connection,
    space_id: &str,
    observed_before_unix_ms: u64,
) -> Result<bool, StoreError> {
    Ok(connection.execute(
        "UPDATE space_storage_usage SET refresh_due = 1
         WHERE space_id = ?1 AND refresh_due = 0 AND observed_at_unix_ms < ?2",
        params![
            space_id,
            to_i64(
                observed_before_unix_ms,
                Field::SpaceStorageUsageWriteObservedBefore
            )?
        ],
    )? > 0)
}
