use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};

use crate::StoreError;

const JOURNAL_TABLE: &str = "facets_schema_migrations";
const JOURNAL_SCHEMA_SHA256: &str =
    "384036928d64cbe464a137226a0a2783437d12ad745c078b9ee9076c44faa47c";

#[derive(Clone, Copy)]
struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/store_migrations.rs"));

#[derive(Clone, Copy)]
enum MigrationDomain {
    MainStore,
    VaultBootstrap,
}

impl MigrationDomain {
    fn migrations(self) -> &'static [Migration] {
        match self {
            Self::MainStore => MAIN_STORE_MIGRATIONS,
            Self::VaultBootstrap => VAULT_BOOTSTRAP_MIGRATIONS,
        }
    }
}

#[cfg_attr(
    not(test),
    allow(dead_code, reason = "only cfg(test) code calls this today")
)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SchemaMigrationFault {
    BeforeMigration,
    AfterMigrationBody,
    AfterVersionRow,
    BeforeCommit,
    CommitFailure,
    AfterCommit,
}

pub(crate) fn run_main_store_migrations(connection: &mut Connection) -> Result<(), StoreError> {
    run_migrations_inner(connection, MigrationDomain::MainStore, None, None)
}

pub(crate) fn preflight_main_store_migrations(connection: &Connection) -> Result<(), StoreError> {
    inspect_applied_prefix(connection, MigrationDomain::MainStore.migrations()).map(|_| ())
}

pub(crate) fn run_vault_bootstrap_migrations(
    connection: &mut Connection,
) -> Result<(), StoreError> {
    run_migrations_inner(connection, MigrationDomain::VaultBootstrap, None, None)
}

#[cfg(test)]
pub(crate) fn run_main_store_migrations_with_fault(
    connection: &mut Connection,
    fault: SchemaMigrationFault,
) -> Result<(), StoreError> {
    run_migrations_inner(connection, MigrationDomain::MainStore, Some(fault), None)
}

#[cfg(test)]
pub(crate) fn run_main_store_migrations_through(
    connection: &mut Connection,
    last_version: u32,
) -> Result<(), StoreError> {
    run_migrations_inner(
        connection,
        MigrationDomain::MainStore,
        None,
        Some(i64::from(last_version)),
    )
}

fn run_migrations_inner(
    connection: &mut Connection,
    domain: MigrationDomain,
    #[cfg_attr(
        not(test),
        allow(
            unused_variables,
            reason = "read only by the cfg(test) fault-injection path"
        )
    )]
    fault: Option<SchemaMigrationFault>,
    through_version: Option<i64>,
) -> Result<(), StoreError> {
    let migrations = applied_manifest_prefix(domain.migrations(), through_version)?;
    let applied = inspect_applied_prefix(connection, migrations)?;
    let applied_before = applied.len();
    let transaction = connection.unchecked_transaction()?;

    for migration in migrations
        .iter()
        .filter(|migration| !applied.contains(migration.name))
    {
        #[cfg(test)]
        fail_at(fault, SchemaMigrationFault::BeforeMigration)?;
        transaction.execute_batch(migration.sql)?;
        #[cfg(test)]
        fail_at(fault, SchemaMigrationFault::AfterMigrationBody)?;
        transaction.execute(
            "INSERT INTO facets_schema_migrations(version, name, sha256)
             SELECT COALESCE(MAX(version), 0) + 1, ?1, ?2 FROM facets_schema_migrations",
            params![
                migration.name,
                facets_crypto::store_migration_sql_sha256_hex(migration.sql)
            ],
        )?;
        #[cfg(test)]
        fail_at(fault, SchemaMigrationFault::AfterVersionRow)?;
    }

    #[cfg(test)]
    fail_at(fault, SchemaMigrationFault::BeforeCommit)?;

    #[cfg(test)]
    if fault == Some(SchemaMigrationFault::CommitFailure) {
        drop(transaction);
        return resolve_ambiguous_commit(
            connection,
            migrations,
            applied_before,
            StoreError::StoreUnavailable {
                cause: crate::StoreUnavailableCause::Direct,
                prior_cause: None,
            },
        );
    }

    let commit_result = transaction.commit().map_err(StoreError::from);
    if let Err(error) = commit_result {
        return resolve_ambiguous_commit(connection, migrations, applied_before, error);
    }

    #[cfg(test)]
    if fault == Some(SchemaMigrationFault::AfterCommit) {
        return resolve_ambiguous_commit(
            connection,
            migrations,
            applied_before,
            StoreError::StoreUnavailable {
                cause: crate::StoreUnavailableCause::Direct,
                prior_cause: None,
            },
        );
    }
    Ok(())
}

#[cfg(test)]
fn fail_at(
    actual: Option<SchemaMigrationFault>,
    expected: SchemaMigrationFault,
) -> Result<(), StoreError> {
    if actual == Some(expected) {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    } else {
        Ok(())
    }
}

fn resolve_ambiguous_commit(
    connection: &Connection,
    migrations: &'static [Migration],
    applied_before: usize,
    original_error: StoreError,
) -> Result<(), StoreError> {
    match inspect_applied_prefix(connection, migrations) {
        Ok(applied) if applied.len() == migrations.len() && applied.len() > applied_before => {
            Ok(())
        }
        Ok(_) => Err(original_error),
        Err(error) => Err(error),
    }
}

fn applied_manifest_prefix(
    migrations: &'static [Migration],
    through_version: Option<i64>,
) -> Result<&'static [Migration], StoreError> {
    let Some(through_version) = through_version else {
        return Ok(migrations);
    };
    let end = migrations
        .iter()
        .position(|migration| migration.version == through_version)
        .ok_or(StoreError::SchemaMigrationManifestInvalid)?
        + 1;
    Ok(&migrations[..end])
}

fn inspect_applied_prefix(
    connection: &Connection,
    migrations: &'static [Migration],
) -> Result<BTreeSet<&'static str>, StoreError> {
    let journal_object = connection
        .query_row(
            "SELECT type, sql FROM sqlite_schema WHERE name = ?1",
            [JOURNAL_TABLE],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
        )
        .optional()
        .map_err(StoreError::from)?;

    let Some((object_type, journal_sql)) = journal_object else {
        let has_schema: bool = connection
            .query_row(
                "SELECT EXISTS(
                   SELECT 1 FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%'
                 )",
                [],
                |row| row.get(0),
            )
            .map_err(StoreError::from)?;
        return if has_schema {
            Err(StoreError::SchemaRebaselineRequired)
        } else {
            Ok(BTreeSet::new())
        };
    };

    let Some(journal_sql) = journal_sql else {
        return Err(StoreError::SchemaMigrationHistoryInvalid {
            cause: crate::StoreSchemaHistoryCause::JournalSqlMissing,
        });
    };
    if object_type != "table"
        || facets_crypto::store_migration_sql_sha256_hex(&journal_sql) != JOURNAL_SCHEMA_SHA256
    {
        return Err(StoreError::SchemaMigrationHistoryInvalid {
            cause: crate::StoreSchemaHistoryCause::JournalSchemaInvalid,
        });
    }

    let mut statement = connection
        .prepare(
            "SELECT version, name, sha256
             FROM facets_schema_migrations
             ORDER BY version",
        )
        .map_err(StoreError::from)?;
    let mut rows = statement.query([]).map_err(StoreError::from)?;
    let mut applied = BTreeSet::new();
    let mut expected_version = 0_i64;
    while let Some(row) = rows.next().map_err(StoreError::from)? {
        expected_version += 1;
        let version =
            row.get::<_, i64>(0)
                .map_err(|error| StoreError::SchemaMigrationHistoryInvalid {
                    cause: crate::StoreSchemaHistoryCause::VersionRead(
                        crate::SqliteFailure::from_sqlite_error(&error),
                    ),
                })?;
        if version > migrations.last().map_or(0, |migration| migration.version) {
            return Err(StoreError::SchemaMigrationVersionTooNew);
        }
        let name =
            row.get::<_, String>(1)
                .map_err(|error| StoreError::SchemaMigrationHistoryInvalid {
                    cause: crate::StoreSchemaHistoryCause::NameRead(
                        crate::SqliteFailure::from_sqlite_error(&error),
                    ),
                })?;
        let digest =
            row.get::<_, String>(2)
                .map_err(|error| StoreError::SchemaMigrationHistoryInvalid {
                    cause: crate::StoreSchemaHistoryCause::DigestRead(
                        crate::SqliteFailure::from_sqlite_error(&error),
                    ),
                })?;
        let Some(migration) = migrations.iter().find(|migration| migration.name == name) else {
            return Err(StoreError::SchemaMigrationHistoryInvalid {
                cause: crate::StoreSchemaHistoryCause::MigrationUnknown,
            });
        };
        if version != expected_version
            || digest != facets_crypto::store_migration_sql_sha256_hex(migration.sql)
        {
            return Err(StoreError::SchemaMigrationHistoryInvalid {
                cause: crate::StoreSchemaHistoryCause::VersionOrDigestMismatch,
            });
        }
        applied.insert(migration.name);
    }
    if applied.is_empty() {
        return Err(StoreError::SchemaMigrationHistoryInvalid {
            cause: crate::StoreSchemaHistoryCause::AppliedPrefixEmpty,
        });
    }
    Ok(applied)
}
