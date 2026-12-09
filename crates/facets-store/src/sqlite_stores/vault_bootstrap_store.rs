use crate::validation::required_text_is_invalid;
use facets_crypto::{
    SqlcipherDatabaseKey, VaultPortabilityClass, VaultProviderKind, WrappedLocalRoot,
};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::{fs::OpenOptions, path::PathBuf};

use super::{
    configure_sqlite_busy_timeout, remove_sqlite_database_files, StoreProcessLock,
    StoreProcessLockMode,
};
use crate::{
    enable_sqlite_foreign_keys, prepare_sqlcipher_connection, run_vault_bootstrap_migrations,
    to_i64, validate_new_vault_root_wrap, NewVaultBootstrapManifest, NewVaultBootstrapProfile,
    NewVaultRootWrap, RootWrapPublicMetadata, StoreError, StoredVaultBootstrapManifest,
    StoredVaultBootstrapProfile, StoredVaultRootWrap, VaultBootstrapAuthorityStore,
    VaultBootstrapLifecycle, VaultBootstrapManifestStatus, VAULT_BOOTSTRAP_SCHEMA_VERSION,
};

pub struct SqlcipherVaultBootstrapStoreConfig {
    pub path: PathBuf,
    pub database_key: SqlcipherDatabaseKey,
    process_lock: StoreProcessLockMode,
}

impl SqlcipherVaultBootstrapStoreConfig {
    pub fn new(path: impl Into<PathBuf>, database_key: SqlcipherDatabaseKey) -> Self {
        Self {
            path: path.into(),
            database_key,
            process_lock: StoreProcessLockMode::Enforced,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn without_process_lock_for_tests(mut self) -> Self {
        self.process_lock = StoreProcessLockMode::DisabledForTests;
        self
    }
}

pub struct LocalVaultExclusiveLease {
    _main_store: StoreProcessLock,
    _vault_bootstrap_store: StoreProcessLock,
    vault_bootstrap_store_path: PathBuf,
}

impl LocalVaultExclusiveLease {
    pub fn acquire(
        main_store_path: &std::path::Path,
        vault_bootstrap_store_path: &std::path::Path,
    ) -> Result<Self, StoreError> {
        Ok(Self {
            _main_store: StoreProcessLock::acquire(
                main_store_path,
                StoreProcessLockMode::Enforced,
            )?,
            _vault_bootstrap_store: StoreProcessLock::acquire(
                vault_bootstrap_store_path,
                StoreProcessLockMode::Enforced,
            )?,
            vault_bootstrap_store_path: vault_bootstrap_store_path.to_path_buf(),
        })
    }

    pub fn open_vault_bootstrap_store(
        &self,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<SqlcipherVaultBootstrapStore, StoreError> {
        SqlcipherVaultBootstrapStore::open_existing(SqlcipherVaultBootstrapStoreConfig {
            process_lock: StoreProcessLockMode::HeldByLocalVaultLease,
            ..SqlcipherVaultBootstrapStoreConfig::new(
                &self.vault_bootstrap_store_path,
                database_key,
            )
        })
    }
}

#[derive(Debug)]
pub struct SqlcipherVaultBootstrapStore {
    _process_lock: StoreProcessLock,
    connection: Connection,
}

impl SqlcipherVaultBootstrapStore {
    pub fn create_new(config: SqlcipherVaultBootstrapStoreConfig) -> Result<Self, StoreError> {
        measure_store_call!();
        Self::open_with_mode(config, VaultBootstrapStoreOpenMode::CreateNew)
    }

    pub fn open_existing(config: SqlcipherVaultBootstrapStoreConfig) -> Result<Self, StoreError> {
        measure_store_call!();
        Self::open_with_mode(config, VaultBootstrapStoreOpenMode::Existing)
    }

    pub fn interrupted_bootstrap_requires_reset(&self) -> Result<bool, StoreError> {
        measure_store_call!();
        interrupted_bootstrap_requires_reset(&self.connection)
    }

    fn open_with_mode(
        config: SqlcipherVaultBootstrapStoreConfig,
        mode: VaultBootstrapStoreOpenMode,
    ) -> Result<Self, StoreError> {
        measure_store_call!();
        let process_lock = StoreProcessLock::acquire(&config.path, config.process_lock)?;
        let exists = config.path.is_file();
        match mode {
            VaultBootstrapStoreOpenMode::CreateNew if exists => {
                return Err(StoreError::StoreAlreadyExists);
            }
            VaultBootstrapStoreOpenMode::Existing if !exists => {
                return Err(StoreError::StoreMissing);
            }
            _ => {}
        }
        if mode == VaultBootstrapStoreOpenMode::CreateNew {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&config.path)
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::AlreadyExists {
                        StoreError::StoreAlreadyExists
                    } else {
                        StoreError::Filesystem {
                            operation: crate::StoreFilesystemOperation::CreateVaultBootstrapStore,
                            failure: crate::StoreIoFailure::from(error.kind()),
                        }
                    }
                })?;
        }
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let connection_result = (|| {
            let mut connection = Connection::open_with_flags(&config.path, flags)?;
            prepare_sqlcipher_connection(&connection, &config.database_key)?;
            configure_sqlite_busy_timeout(&connection)?;
            enable_sqlite_foreign_keys(&connection)?;
            run_vault_bootstrap_migrations(&mut connection)?;
            Ok::<_, StoreError>(connection)
        })();
        let connection = match connection_result {
            Ok(connection) => connection,
            Err(error) => {
                if mode == VaultBootstrapStoreOpenMode::CreateNew {
                    let _ = remove_sqlite_database_files(&config.path);
                }
                return Err(error);
            }
        };
        Ok(Self {
            _process_lock: process_lock,
            connection,
        })
    }

    #[cfg(test)]
    pub(crate) fn execute_batch_for_tests(&self, sql: &str) -> Result<(), StoreError> {
        measure_store_call!();
        self.connection.execute_batch(sql).map_err(StoreError::from)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VaultBootstrapStoreOpenMode {
    CreateNew,
    Existing,
}

impl VaultBootstrapAuthorityStore for SqlcipherVaultBootstrapStore {
    fn keep_recovery_published_identity_assertion(
        &mut self,
        account_subject: &str,
        assertion_bytes: Option<&[u8]>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        if required_text_is_invalid(account_subject) {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute("DELETE FROM recovery_published_identity_assertion", [])?;
        if let Some(assertion_bytes) = assertion_bytes.filter(|bytes| !bytes.is_empty()) {
            transaction.execute(
                "INSERT INTO recovery_published_identity_assertion
                   (singleton_id, account_subject, assertion_bytes)
                 VALUES (1, ?1, ?2)",
                params![account_subject, assertion_bytes],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    fn load_recovery_published_identity_assertion(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        measure_store_call!();
        Ok(self
            .connection
            .query_row(
                "SELECT assertion_bytes FROM recovery_published_identity_assertion
                 WHERE singleton_id = 1 AND account_subject = ?1",
                params![account_subject],
                |row| row.get::<_, Vec<u8>>(0),
            )
            .optional()?)
    }

    fn initialize_vault_bootstrap_profile(
        &mut self,
        profile: NewVaultBootstrapProfile,
    ) -> Result<StoredVaultBootstrapProfile, StoreError> {
        measure_store_call!();
        if required_text_is_invalid(&profile.main_store_locator) {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        if let Some(existing) = load_profile(&self.connection)? {
            if existing.main_store_locator != profile.main_store_locator
                || existing.schema_version != VAULT_BOOTSTRAP_SCHEMA_VERSION
            {
                return Err(StoreError::InvalidVaultAuthorityState {
                    cause: crate::StoreVaultAuthorityCause::Direct,
                });
            }
            return Ok(existing);
        }
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SqliteStoresVaultBootstrapStoreInitializeVaultBootstrapProfileCheckClock, prior_cause: None })?;
        self.connection.execute(
            "INSERT INTO vault_bootstrap_profile (
                singleton_id,
                schema_version,
                main_store_locator,
                lifecycle,
                committed_generation,
                pending_generation,
                main_store_applied_generation,
                created_at_unix_ms,
                updated_at_unix_ms
            ) VALUES (1, ?1, ?2, ?3, 0, NULL, NULL, ?4, ?4)",
            params![
                to_i64(VAULT_BOOTSTRAP_SCHEMA_VERSION, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreInitializeVaultBootstrapProfileWriteVaultBootstrapSchemaVersion)?,
                profile.main_store_locator,
                VaultBootstrapLifecycle::Uninitialized.as_str(),
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreInitializeVaultBootstrapProfileWriteNow)?,
            ],
        )?;
        load_profile(&self.connection)?.ok_or(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        })
    }

    fn load_vault_bootstrap_profile(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapProfile>, StoreError> {
        measure_store_call!();
        load_profile(&self.connection)
    }

    fn stage_vault_bootstrap_manifest(
        &mut self,
        manifest: NewVaultBootstrapManifest,
    ) -> Result<StoredVaultBootstrapManifest, StoreError> {
        measure_store_call!();
        validate_vault_bootstrap_manifest(&manifest)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let profile =
            load_profile(&transaction)?.ok_or(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            })?;
        if profile.schema_version != VAULT_BOOTSTRAP_SCHEMA_VERSION
            || profile.pending_generation.is_some()
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        let generation = profile
            .committed_generation
            .checked_add(1)
            .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SqliteStoresVaultBootstrapStoreStageVaultBootstrapManifestCheckCommittedGeneration, prior_cause: None })?;
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SqliteStoresVaultBootstrapStoreStageVaultBootstrapManifestCheckClock, prior_cause: None })?;
        transaction.execute(
            "INSERT INTO vault_bootstrap_manifests (
                generation,
                status,
                lifecycle,
                vault_id,
                account_subject,
                device_binding_id,
                lineage_id,
                revoked,
                created_at_unix_ms,
                committed_at_unix_ms
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL)",
            params![
                to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreStageVaultBootstrapManifestWriteGeneration)?,
                VaultBootstrapManifestStatus::Pending.as_str(),
                manifest.lifecycle.as_str(),
                manifest.vault_id,
                manifest.account_subject,
                manifest.device_binding_id,
                manifest.lineage_id,
                i64::from(manifest.revoked),
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreStageVaultBootstrapManifestWriteNow)?,
            ],
        )?;
        for wrap in manifest.wraps {
            insert_wrap(&transaction, generation, wrap, now)?;
        }
        let changed = transaction.execute(
            "UPDATE vault_bootstrap_profile
             SET pending_generation = ?1,
                 main_store_applied_generation = NULL,
                 updated_at_unix_ms = ?2
             WHERE singleton_id = 1
               AND pending_generation IS NULL
               AND committed_generation = ?3",
            params![
                to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreStageVaultBootstrapManifestWriteGenerationStep2)?,
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreStageVaultBootstrapManifestWriteNowStep2)?,
                to_i64(profile.committed_generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreStageVaultBootstrapManifestWriteProfileCommittedGeneration)?,
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        transaction.commit()?;
        load_manifest(&self.connection, generation)?.ok_or(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        })
    }

    fn load_committed_vault_bootstrap_manifest(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapManifest>, StoreError> {
        measure_store_call!();
        let Some(profile) = load_profile(&self.connection)? else {
            return Ok(None);
        };
        if profile.committed_generation == 0 {
            return Ok(None);
        }
        let manifest = load_manifest(&self.connection, profile.committed_generation)?.ok_or(
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?;
        if manifest.status != VaultBootstrapManifestStatus::Committed {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        Ok(Some(manifest))
    }

    fn load_pending_vault_bootstrap_manifest(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapManifest>, StoreError> {
        measure_store_call!();
        let Some(profile) = load_profile(&self.connection)? else {
            return Ok(None);
        };
        let Some(generation) = profile.pending_generation else {
            return Ok(None);
        };
        let manifest = load_manifest(&self.connection, generation)?.ok_or(
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?;
        if manifest.status != VaultBootstrapManifestStatus::Pending {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        Ok(Some(manifest))
    }

    fn mark_pending_vault_bootstrap_manifest_main_store_applied(
        &mut self,
        generation: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        if generation == 0 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        let changed = self.connection.execute(
            "UPDATE vault_bootstrap_profile
             SET main_store_applied_generation = ?1,
                 updated_at_unix_ms = ?2
             WHERE singleton_id = 1
               AND pending_generation = ?1
               AND main_store_applied_generation IS NULL",
            params![
                to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreMarkPendingVaultBootstrapManifestMainStoreAppliedWriteGeneration)?,
                to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SqliteStoresVaultBootstrapStoreMarkPendingVaultBootstrapManifestMainStoreAppliedCheckClock, prior_cause: None })?, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreMarkPendingVaultBootstrapManifestMainStoreAppliedWriteValue)?
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        Ok(())
    }

    fn commit_vault_bootstrap_manifest(
        &mut self,
        generation: u64,
    ) -> Result<StoredVaultBootstrapManifest, StoreError> {
        measure_store_call!();
        if generation == 0 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let profile =
            load_profile(&transaction)?.ok_or(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            })?;
        if profile.pending_generation != Some(generation) {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        let pending = load_manifest(&transaction, generation)?.ok_or(
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?;
        if pending.status != VaultBootstrapManifestStatus::Pending
            || (!matches!(
                pending.lifecycle,
                VaultBootstrapLifecycle::RecoveryPending | VaultBootstrapLifecycle::TransferPending
            ) && profile.main_store_applied_generation != Some(generation))
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SqliteStoresVaultBootstrapStoreCommitVaultBootstrapManifestCheckClock, prior_cause: None })?;
        let changed = transaction.execute(
            "UPDATE vault_bootstrap_manifests
             SET status = ?1,
                 committed_at_unix_ms = ?2
             WHERE generation = ?3
               AND status = ?4",
            params![
                VaultBootstrapManifestStatus::Committed.as_str(),
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreCommitVaultBootstrapManifestWriteNow)?,
                to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreCommitVaultBootstrapManifestWriteGeneration)?,
                VaultBootstrapManifestStatus::Pending.as_str(),
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        let changed = transaction.execute(
            "UPDATE vault_bootstrap_profile
             SET lifecycle = ?1,
                 committed_generation = ?2,
                 pending_generation = NULL,
                 main_store_applied_generation = NULL,
                 updated_at_unix_ms = ?3
             WHERE singleton_id = 1
               AND pending_generation = ?2",
            params![
                pending.lifecycle.as_str(),
                to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreCommitVaultBootstrapManifestWriteGenerationStep2)?,
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreCommitVaultBootstrapManifestWriteNowStep2)?,
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        transaction.execute(
            "DELETE FROM vault_bootstrap_manifests WHERE generation < ?1",
            params![to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreCommitVaultBootstrapManifestWriteGenerationStep3)?],
        )?;
        transaction.commit()?;
        load_manifest(&self.connection, generation)?.ok_or(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        })
    }

    fn reset_interrupted_bootstrap(&mut self) -> Result<bool, StoreError> {
        measure_store_call!();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        if !interrupted_bootstrap_requires_reset(&transaction)? {
            return Ok(false);
        }

        transaction.execute("DELETE FROM vault_root_wraps", [])?;
        transaction.execute("DELETE FROM vault_bootstrap_manifests", [])?;
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SqliteStoresVaultBootstrapStoreResetInterruptedBootstrapCheckClock, prior_cause: None })?;
        let changed = transaction.execute(
            "UPDATE vault_bootstrap_profile
             SET lifecycle = ?1,
                 committed_generation = 0,
                 pending_generation = NULL,
                 main_store_applied_generation = NULL,
                 updated_at_unix_ms = ?2
             WHERE singleton_id = 1",
            params![
                VaultBootstrapLifecycle::Uninitialized.as_str(),
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreResetInterruptedBootstrapWriteNow)?,
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        transaction.commit()?;
        Ok(true)
    }

    fn begin_vault_bootstrap_transfer(&mut self) -> Result<(), StoreError> {
        measure_store_call!();
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SqliteStoresVaultBootstrapStoreBeginVaultBootstrapTransferCheckClock, prior_cause: None })?;
        let changed = self.connection.execute(
            "UPDATE vault_bootstrap_profile
             SET lifecycle = ?1,
                 updated_at_unix_ms = ?2
             WHERE singleton_id = 1
               AND lifecycle = ?3
               AND committed_generation = 0
               AND pending_generation IS NULL",
            params![
                VaultBootstrapLifecycle::TransferPending.as_str(),
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreBeginVaultBootstrapTransferWriteNow)?,
                VaultBootstrapLifecycle::Uninitialized.as_str(),
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        Ok(())
    }

    fn discard_unapplied_vault_bootstrap_transfer(&mut self) -> Result<bool, StoreError> {
        measure_store_call!();
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let Some(profile) = load_profile(&transaction)? else {
            return Ok(false);
        };
        if profile.lifecycle != VaultBootstrapLifecycle::TransferPending
            || (profile.committed_generation == 0 && profile.pending_generation.is_none())
            || profile
                .pending_generation
                .is_some_and(|pending| profile.main_store_applied_generation == Some(pending))
        {
            return Ok(false);
        }
        transaction.execute("DELETE FROM vault_root_wraps", [])?;
        transaction.execute("DELETE FROM vault_bootstrap_manifests", [])?;
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SqliteStoresVaultBootstrapStoreDiscardUnappliedVaultBootstrapTransferCheckClock, prior_cause: None })?;
        let changed = transaction.execute(
            "UPDATE vault_bootstrap_profile
             SET committed_generation = 0,
                 pending_generation = NULL,
                 main_store_applied_generation = NULL,
                 updated_at_unix_ms = ?1
             WHERE singleton_id = 1
               AND lifecycle = ?2",
            params![
                to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreDiscardUnappliedVaultBootstrapTransferWriteNow)?,
                VaultBootstrapLifecycle::TransferPending.as_str(),
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        transaction.commit()?;
        Ok(true)
    }

    fn finalize_applied_vault_bootstrap_manifest(&mut self) -> Result<bool, StoreError> {
        measure_store_call!();
        let Some(profile) = load_profile(&self.connection)? else {
            return Ok(false);
        };
        let Some(pending) = profile
            .pending_generation
            .filter(|pending| profile.main_store_applied_generation == Some(*pending))
        else {
            return Ok(false);
        };
        self.commit_vault_bootstrap_manifest(pending)?;
        Ok(true)
    }

    fn discard_unapplied_vault_bootstrap_manifest(
        &mut self,
        generation: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let generation = to_i64(
            generation,
            crate::StoreNumericField::SqliteStoresVaultBootstrapStoreDiscardUnappliedVaultBootstrapManifestGeneration,
        )?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let released = transaction.execute(
            "UPDATE vault_bootstrap_profile
             SET pending_generation = NULL
             WHERE singleton_id = 1
               AND pending_generation = ?1
               AND main_store_applied_generation IS NULL",
            params![generation],
        )?;
        let discarded = transaction.execute(
            "DELETE FROM vault_bootstrap_manifests WHERE generation = ?1 AND status = ?2",
            params![generation, VaultBootstrapManifestStatus::Pending.as_str()],
        )?;
        if released != 1 || discarded != 1 {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        transaction.commit()?;
        Ok(())
    }
}

fn interrupted_bootstrap_requires_reset(connection: &Connection) -> Result<bool, StoreError> {
    let Some(profile) = load_profile(connection)? else {
        return Ok(false);
    };
    if profile.schema_version != VAULT_BOOTSTRAP_SCHEMA_VERSION {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    if profile.lifecycle == VaultBootstrapLifecycle::TransferPending {
        return Ok(false);
    }

    let committed = if profile.committed_generation == 0 {
        None
    } else {
        Some(
            load_manifest(connection, profile.committed_generation)?.ok_or(
                StoreError::InvalidVaultAuthorityState {
                    cause: crate::StoreVaultAuthorityCause::Direct,
                },
            )?,
        )
    };
    let pending = profile
        .pending_generation
        .map(|generation| {
            load_manifest(connection, generation)?.ok_or(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            })
        })
        .transpose()?;

    let interrupted = match (committed.as_ref(), pending.as_ref()) {
        (None, Some(pending)) => {
            pending.status == VaultBootstrapManifestStatus::Pending
                && matches!(
                    pending.lifecycle,
                    VaultBootstrapLifecycle::Onboarding | VaultBootstrapLifecycle::RecoveryPending
                )
        }
        (Some(committed), None) => {
            committed.status == VaultBootstrapManifestStatus::Committed
                && matches!(
                    committed.lifecycle,
                    VaultBootstrapLifecycle::Onboarding | VaultBootstrapLifecycle::RecoveryPending
                )
        }
        (Some(committed), Some(pending)) => {
            committed.status == VaultBootstrapManifestStatus::Committed
                && pending.status == VaultBootstrapManifestStatus::Pending
                && matches!(
                    committed.lifecycle,
                    VaultBootstrapLifecycle::Onboarding | VaultBootstrapLifecycle::RecoveryPending
                )
                && (matches!(
                    pending.lifecycle,
                    VaultBootstrapLifecycle::Onboarding | VaultBootstrapLifecycle::RecoveryPending
                ) || profile.main_store_applied_generation != Some(pending.generation))
        }
        (None, None) => false,
    };
    if interrupted {
        return Ok(true);
    }
    if committed
        .as_ref()
        .is_some_and(|manifest| matches!(manifest.lifecycle, VaultBootstrapLifecycle::Onboarded))
        || pending.as_ref().is_some_and(|manifest| {
            matches!(manifest.lifecycle, VaultBootstrapLifecycle::Onboarded)
        })
    {
        return Ok(false);
    }
    if profile.lifecycle != VaultBootstrapLifecycle::Uninitialized
        || profile.committed_generation != 0
        || profile.pending_generation.is_some()
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(false)
}

pub(crate) fn validate_vault_bootstrap_manifest(
    manifest: &NewVaultBootstrapManifest,
) -> Result<(), StoreError> {
    if manifest.lifecycle == VaultBootstrapLifecycle::Uninitialized
        || required_text_is_invalid(&manifest.vault_id)
        || required_text_is_invalid(&manifest.account_subject)
        || required_text_is_invalid(&manifest.device_binding_id)
        || required_text_is_invalid(&manifest.lineage_id)
        || manifest.wraps.is_empty()
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let mut provider_bindings = std::collections::BTreeSet::new();
    for wrap in &manifest.wraps {
        validate_new_vault_root_wrap(wrap)?;
        let public_metadata = RootWrapPublicMetadata::from_json(&wrap.public_metadata_json)?;
        if wrap.vault_id != manifest.vault_id
            || public_metadata.account_subject != manifest.account_subject
            || (wrap.portability_class == facets_crypto::VaultPortabilityClass::DeviceBound
                && public_metadata.device_binding_id != manifest.device_binding_id)
            || public_metadata.lineage_id != manifest.lineage_id
            || !provider_bindings
                .insert((wrap.provider_kind.as_str(), wrap.portability_class.as_str()))
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
    }
    Ok(())
}

fn insert_wrap(
    connection: &Connection,
    manifest_generation: u64,
    wrap: NewVaultRootWrap,
    now: u64,
) -> Result<(), StoreError> {
    connection.execute(
        "INSERT INTO vault_root_wraps (
            manifest_generation,
            wrap_id,
            vault_id,
            provider_kind,
            portability_class,
            root_generation,
            wrapped_root_ciphertext,
            recovery_root_binding_mac,
            public_metadata_json,
            created_at_unix_ms,
            updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            to_i64(manifest_generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreInsertWrapWriteManifestGeneration)?,
            wrap.wrap_id,
            wrap.vault_id,
            wrap.provider_kind.as_str(),
            wrap.portability_class.as_str(),
            to_i64(wrap.root_generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreInsertWrapWriteWrapRootGeneration)?,
            wrap.wrapped_root.expose_bytes(),
            wrap.recovery_root_binding_mac,
            wrap.public_metadata_json,
            to_i64(now, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreInsertWrapWriteNow)?,
        ],
    )?;
    Ok(())
}

fn load_profile(
    connection: &Connection,
) -> Result<Option<StoredVaultBootstrapProfile>, StoreError> {
    connection
        .query_row(
            "SELECT
                schema_version,
                main_store_locator,
                lifecycle,
                committed_generation,
                pending_generation,
                main_store_applied_generation,
                created_at_unix_ms,
                updated_at_unix_ms
             FROM vault_bootstrap_profile
             WHERE singleton_id = 1",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, Option<i64>>(4)?,
                    row.get::<_, Option<i64>>(5)?,
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()?
        .map(|raw| {
            let profile = StoredVaultBootstrapProfile {
                schema_version: u64::try_from(raw.0).map_err(
                    |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                        cause: crate::StoreVaultAuthorityCause::Direct,
                    },
                )?,
                main_store_locator: raw.1,
                lifecycle: VaultBootstrapLifecycle::from_str(&raw.2)?,
                committed_generation: u64::try_from(raw.3).map_err(
                    |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                        cause: crate::StoreVaultAuthorityCause::Direct,
                    },
                )?,
                pending_generation: raw.4.map(u64::try_from).transpose().map_err(
                    |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                        cause: crate::StoreVaultAuthorityCause::Direct,
                    },
                )?,
                main_store_applied_generation: raw.5.map(u64::try_from).transpose().map_err(
                    |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                        cause: crate::StoreVaultAuthorityCause::Direct,
                    },
                )?,
                created_at_unix_ms: u64::try_from(raw.6).map_err(
                    |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                        cause: crate::StoreVaultAuthorityCause::Direct,
                    },
                )?,
                updated_at_unix_ms: u64::try_from(raw.7).map_err(
                    |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                        cause: crate::StoreVaultAuthorityCause::Direct,
                    },
                )?,
            };
            if profile.schema_version != VAULT_BOOTSTRAP_SCHEMA_VERSION
                || required_text_is_invalid(&profile.main_store_locator)
                || profile.pending_generation.is_some_and(|pending| {
                    pending == 0
                        || (pending != profile.committed_generation.saturating_add(1)
                            && !(profile.committed_generation == 0
                                && profile.lifecycle == VaultBootstrapLifecycle::Uninitialized))
                })
                || profile
                    .main_store_applied_generation
                    .is_some_and(|applied| Some(applied) != profile.pending_generation)
                || (profile.committed_generation == 0
                    && !matches!(
                        profile.lifecycle,
                        VaultBootstrapLifecycle::Uninitialized
                            | VaultBootstrapLifecycle::TransferPending
                    ))
                || (profile.committed_generation > 0
                    && profile.lifecycle == VaultBootstrapLifecycle::Uninitialized)
            {
                return Err(StoreError::InvalidVaultAuthorityState {
                    cause: crate::StoreVaultAuthorityCause::Direct,
                });
            }
            if profile.committed_generation > 0
                && manifest_status(connection, profile.committed_generation)?
                    != Some(VaultBootstrapManifestStatus::Committed)
            {
                return Err(StoreError::InvalidVaultAuthorityState {
                    cause: crate::StoreVaultAuthorityCause::Direct,
                });
            }
            if let Some(pending_generation) = profile.pending_generation {
                if manifest_status(connection, pending_generation)?
                    != Some(VaultBootstrapManifestStatus::Pending)
                {
                    return Err(StoreError::InvalidVaultAuthorityState {
                        cause: crate::StoreVaultAuthorityCause::Direct,
                    });
                }
            }
            Ok(profile)
        })
        .transpose()
}

fn manifest_status(
    connection: &Connection,
    generation: u64,
) -> Result<Option<VaultBootstrapManifestStatus>, StoreError> {
    connection
        .query_row(
            "SELECT status
             FROM vault_bootstrap_manifests
             WHERE generation = ?1",
            params![to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreManifestStatusWriteGeneration)?],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .map(|status| VaultBootstrapManifestStatus::from_str(&status))
        .transpose()
}

fn load_manifest(
    connection: &Connection,
    generation: u64,
) -> Result<Option<StoredVaultBootstrapManifest>, StoreError> {
    let raw = connection
        .query_row(
            "SELECT
                generation,
                status,
                lifecycle,
                vault_id,
                account_subject,
                device_binding_id,
                lineage_id,
                revoked,
                created_at_unix_ms,
                committed_at_unix_ms
             FROM vault_bootstrap_manifests
             WHERE generation = ?1",
            params![to_i64(generation, crate::StoreNumericField::SqliteStoresVaultBootstrapStoreLoadManifestWriteGeneration)?],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, i64>(7)?,
                    row.get::<_, i64>(8)?,
                    row.get::<_, Option<i64>>(9)?,
                ))
            },
        )
        .optional()?;
    let Some(raw) = raw else {
        return Ok(None);
    };
    let generation = u64::try_from(raw.0).map_err(|std::num::TryFromIntError { .. }| {
        StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        }
    })?;
    let wraps = load_wraps(connection, generation)?;
    if wraps.is_empty() {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let manifest = StoredVaultBootstrapManifest {
        generation,
        status: VaultBootstrapManifestStatus::from_str(&raw.1)?,
        lifecycle: VaultBootstrapLifecycle::from_str(&raw.2)?,
        vault_id: raw.3,
        account_subject: raw.4,
        device_binding_id: raw.5,
        lineage_id: raw.6,
        revoked: match raw.7 {
            0 => false,
            1 => true,
            _ => {
                return Err(StoreError::InvalidVaultAuthorityState {
                    cause: crate::StoreVaultAuthorityCause::Direct,
                })
            }
        },
        wraps,
        created_at_unix_ms: u64::try_from(raw.8).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
        committed_at_unix_ms: raw.9.map(u64::try_from).transpose().map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
    };
    if manifest.generation == 0
        || manifest.lifecycle == VaultBootstrapLifecycle::Uninitialized
        || required_text_is_invalid(&manifest.vault_id)
        || required_text_is_invalid(&manifest.account_subject)
        || required_text_is_invalid(&manifest.device_binding_id)
        || required_text_is_invalid(&manifest.lineage_id)
        || (manifest.status == VaultBootstrapManifestStatus::Committed
            && manifest.committed_at_unix_ms.is_none())
        || (manifest.status == VaultBootstrapManifestStatus::Pending
            && manifest.committed_at_unix_ms.is_some())
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let mut provider_bindings = std::collections::BTreeSet::new();
    for wrap in &manifest.wraps {
        let public_metadata = RootWrapPublicMetadata::from_json(&wrap.public_metadata_json)?;
        if wrap.vault_id != manifest.vault_id
            || public_metadata.account_subject != manifest.account_subject
            || (wrap.portability_class == facets_crypto::VaultPortabilityClass::DeviceBound
                && public_metadata.device_binding_id != manifest.device_binding_id)
            || public_metadata.lineage_id != manifest.lineage_id
            || !provider_bindings
                .insert((wrap.provider_kind.as_str(), wrap.portability_class.as_str()))
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
    }
    Ok(Some(manifest))
}

fn load_wraps(
    connection: &Connection,
    manifest_generation: u64,
) -> Result<Vec<StoredVaultRootWrap>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT
            vault_id,
            wrap_id,
            provider_kind,
            portability_class,
            root_generation,
            wrapped_root_ciphertext,
            recovery_root_binding_mac,
            public_metadata_json,
            created_at_unix_ms,
            updated_at_unix_ms
         FROM vault_root_wraps
         WHERE manifest_generation = ?1
         ORDER BY provider_kind ASC, root_generation DESC, wrap_id ASC",
    )?;
    let rows = statement.query_map(
        params![to_i64(
            manifest_generation,
            crate::StoreNumericField::SqliteStoresVaultBootstrapStoreLoadWrapsWriteManifestGeneration
        )?],
        |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, Vec<u8>>(5)?,
                row.get::<_, Option<Vec<u8>>>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, i64>(8)?,
                row.get::<_, i64>(9)?,
            ))
        },
    )?;
    rows.map(|row| stored_wrap(row?)).collect()
}

fn stored_wrap(
    raw: (
        String,
        String,
        String,
        String,
        i64,
        Vec<u8>,
        Option<Vec<u8>>,
        String,
        i64,
        i64,
    ),
) -> Result<StoredVaultRootWrap, StoreError> {
    let provider_kind = raw.2.parse::<VaultProviderKind>().map_err(
        |facets_crypto::VaultProviderFailure { .. }| StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        },
    )?;
    let portability_class = raw.3.parse::<VaultPortabilityClass>().map_err(
        |facets_crypto::VaultProviderFailure { .. }| StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        },
    )?;
    let public_metadata = RootWrapPublicMetadata::from_json(&raw.7)?;
    let wrap = NewVaultRootWrap {
        vault_id: raw.0,
        wrap_id: raw.1,
        provider_kind,
        portability_class,
        root_generation: u64::try_from(raw.4).map_err(|std::num::TryFromIntError { .. }| {
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            }
        })?,
        wrapped_root: WrappedLocalRoot::from_bytes(raw.5).map_err(
            |facets_crypto::VaultProviderFailure { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
        recovery_root_binding_mac: raw.6,
        public_metadata_json: public_metadata.to_json()?,
    };
    validate_new_vault_root_wrap(&wrap)?;
    Ok(StoredVaultRootWrap {
        vault_id: wrap.vault_id,
        wrap_id: wrap.wrap_id,
        provider_kind: wrap.provider_kind,
        portability_class: wrap.portability_class,
        root_generation: wrap.root_generation,
        wrapped_root: wrap.wrapped_root,
        recovery_root_binding_mac: wrap.recovery_root_binding_mac,
        public_metadata_json: wrap.public_metadata_json,
        created_at_unix_ms: u64::try_from(raw.8).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
        updated_at_unix_ms: u64::try_from(raw.9).map_err(
            |std::num::TryFromIntError { .. }| StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{database_key, vault_bootstrap_manifest};

    fn corrupt_root_wrap_public_metadata(store: &SqlcipherVaultBootstrapStore) {
        store
            .execute_batch_for_tests(
                "UPDATE vault_root_wraps
                 SET public_metadata_json = '{}'
                 WHERE manifest_generation = 1;",
            )
            .expect("wrap context should tamper");
    }

    #[test]
    fn committed_manifest_load_rejects_a_tampered_root_wrap_context() {
        let temp_dir = tempfile::tempdir().expect("temp dir should be created");
        let path = temp_dir.path().join("bootstrap-tampered-wrap.sqlcipher");
        let mut store =
            SqlcipherVaultBootstrapStore::create_new(SqlcipherVaultBootstrapStoreConfig::new(
                &path,
                database_key("bootstrap-tampered-wrap-key"),
            ))
            .expect("bootstrap store should open");
        store
            .initialize_vault_bootstrap_profile(NewVaultBootstrapProfile {
                main_store_locator: "facets-local-store.sqlcipher".to_string(),
            })
            .expect("bootstrap profile should initialize");
        store
            .stage_vault_bootstrap_manifest(vault_bootstrap_manifest(
                1,
                VaultBootstrapLifecycle::Onboarded,
            ))
            .expect("manifest should stage");
        store
            .mark_pending_vault_bootstrap_manifest_main_store_applied(1)
            .expect("main-store application should mark");
        store
            .commit_vault_bootstrap_manifest(1)
            .expect("manifest should commit");
        store
            .load_committed_vault_bootstrap_manifest()
            .expect("the untampered manifest should load");

        corrupt_root_wrap_public_metadata(&store);
        assert!(matches!(
            store.load_committed_vault_bootstrap_manifest(),
            Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::RootWrapMetadataDecode(
                    serde_json::error::Category::Data
                )
            })
        ));
    }
}
