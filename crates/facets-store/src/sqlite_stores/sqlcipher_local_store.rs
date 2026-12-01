use facets_crypto::SqlcipherDatabaseKey;
use fs2::FileExt;
#[cfg(feature = "test-support")]
use rusqlite::params;
use rusqlite::{Connection, OpenFlags};
#[cfg(any(test, feature = "test-support"))]
use std::sync::Mutex;
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use crate::{
    assert_sqlcipher_key_works, enable_sqlite_foreign_keys, preflight_main_store_migrations,
    prepare_sqlcipher_connection, run_main_store_migrations, StoreError,
};

pub struct SqlcipherStoreConfig {
    pub path: PathBuf,
    pub database_key: SqlcipherDatabaseKey,
    process_lock: StoreProcessLockMode,
}

impl SqlcipherStoreConfig {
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

#[derive(Debug)]
pub struct SqlcipherLocalUpdateStore {
    _process_lock: StoreProcessLock,
    opener: SqlcipherLocalStoreOpener,
    pub(crate) connection: Connection,
    pub(crate) document_character_counts: crate::sync::DocumentCharacterCounts,
    #[cfg(feature = "test-support")]
    pub(crate) test_fixture_trust_pin_reads_unavailable: bool,
    #[cfg(feature = "test-support")]
    pub(crate) test_fixture_trust_pin_writes_unavailable: bool,
}

#[derive(Clone)]
pub struct SqlcipherLocalStoreOpener {
    inner: Arc<SqlcipherLocalStoreOpenerInner>,
}

struct SqlcipherLocalStoreOpenerInner {
    path: PathBuf,
    process_lock: StoreProcessLockMode,
    work_signal: crate::sync::StoreWorkSignalSlot,
    #[cfg(any(test, feature = "test-support"))]
    test_fixture_lifetime_guard: Mutex<Option<TestFixtureLifetimeGuard>>,
}

#[cfg(any(test, feature = "test-support"))]
struct TestFixtureLifetimeGuard {
    _guard: Box<dyn Send + Sync>,
}

#[cfg(any(test, feature = "test-support"))]
impl std::fmt::Debug for TestFixtureLifetimeGuard {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("TestFixtureLifetimeGuard")
    }
}

impl std::fmt::Debug for SqlcipherLocalStoreOpener {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SqlcipherLocalStoreOpener")
            .field("path", &self.inner.path)
            .field("process_lock", &self.inner.process_lock)
            .finish()
    }
}

impl SqlcipherLocalStoreOpener {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self::with_process_lock(path.into(), StoreProcessLockMode::Enforced)
    }

    fn with_process_lock(path: PathBuf, process_lock: StoreProcessLockMode) -> Self {
        Self {
            inner: Arc::new(SqlcipherLocalStoreOpenerInner {
                path,
                process_lock,
                work_signal: crate::sync::StoreWorkSignalSlot::default(),
                #[cfg(any(test, feature = "test-support"))]
                test_fixture_lifetime_guard: Mutex::new(None),
            }),
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn without_process_lock_for_tests(path: impl Into<PathBuf>) -> Self {
        Self::with_process_lock(path.into(), StoreProcessLockMode::DisabledForTests)
    }

    pub fn path(&self) -> &Path {
        &self.inner.path
    }

    pub fn set_store_work_signal(&self, signal: crate::StoreWorkSignal) {
        self.inner.work_signal.set(signal);
    }

    pub fn exists(&self) -> bool {
        self.inner.path.is_file()
    }

    pub fn open_existing(
        &self,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<SqlcipherLocalUpdateStore, StoreError> {
        measure_store_call!();
        self.open_with_mode(SqlcipherStoreOpenMode::Existing, database_key)
    }

    pub fn create_new(
        &self,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<SqlcipherLocalUpdateStore, StoreError> {
        measure_store_call!();
        self.open_with_mode(SqlcipherStoreOpenMode::CreateNew, database_key)
    }

    pub fn discard_created_store_after_failed_transition(&self) -> Result<(), StoreError> {
        measure_store_call!();
        let _process_lock = StoreProcessLock::acquire(&self.inner.path, self.inner.process_lock)?;
        remove_sqlite_database_files(&self.inner.path)
    }

    pub fn open_existing_read_only_without_schema(
        &self,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<SqlcipherLocalUpdateStore, StoreError> {
        measure_store_call!();
        self.open_with_mode(
            SqlcipherStoreOpenMode::ExistingReadOnlyWithoutSchema,
            database_key,
        )
    }

    fn open_or_create(
        &self,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<SqlcipherLocalUpdateStore, StoreError> {
        measure_store_call!();
        self.open_with_mode(SqlcipherStoreOpenMode::OpenOrCreate, database_key)
    }

    fn open_with_mode(
        &self,
        mode: SqlcipherStoreOpenMode,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<SqlcipherLocalUpdateStore, StoreError> {
        measure_store_call!();
        let exists = self.inner.path.is_file();
        match mode {
            SqlcipherStoreOpenMode::Existing
            | SqlcipherStoreOpenMode::ExistingReadOnlyWithoutSchema
                if !exists =>
            {
                return Err(StoreError::StoreMissing);
            }
            SqlcipherStoreOpenMode::CreateNew if exists => {
                return Err(StoreError::StoreAlreadyExists);
            }
            _ => {}
        }
        if exists && mode != SqlcipherStoreOpenMode::ExistingReadOnlyWithoutSchema {
            preflight_existing_main_store(&self.inner.path, &database_key)?;
        }
        let process_lock = StoreProcessLock::acquire(&self.inner.path, self.inner.process_lock)?;
        let created_here = mode == SqlcipherStoreOpenMode::CreateNew;
        if created_here {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&self.inner.path)
                .map_err(|error| {
                    if error.kind() == std::io::ErrorKind::AlreadyExists {
                        StoreError::StoreAlreadyExists
                    } else {
                        StoreError::Filesystem {
                            operation: crate::StoreFilesystemOperation::CreateMainStore,
                            failure: crate::StoreIoFailure::from(error.kind()),
                        }
                    }
                })?;
        }

        let flags = match mode {
            SqlcipherStoreOpenMode::ExistingReadOnlyWithoutSchema => {
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX
            }
            SqlcipherStoreOpenMode::Existing => {
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX
            }
            SqlcipherStoreOpenMode::CreateNew => {
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX
            }
            SqlcipherStoreOpenMode::OpenOrCreate => {
                OpenFlags::SQLITE_OPEN_READ_WRITE
                    | OpenFlags::SQLITE_OPEN_CREATE
                    | OpenFlags::SQLITE_OPEN_NO_MUTEX
            }
        };
        let connection_result = (|| {
            let mut connection = Connection::open_with_flags(&self.inner.path, flags)?;
            prepare_sqlcipher_connection(&connection, &database_key)?;
            configure_sqlite_busy_timeout(&connection)?;
            enable_sqlite_foreign_keys(&connection)?;
            if mode != SqlcipherStoreOpenMode::ExistingReadOnlyWithoutSchema {
                run_main_store_migrations(&mut connection)?;
                crate::sync::install_store_work_signal(
                    &connection,
                    self.inner.work_signal.clone(),
                )?;
            }
            Ok::<_, StoreError>(connection)
        })();
        let connection = match connection_result {
            Ok(connection) => connection,
            Err(error) => {
                if created_here {
                    let _ = remove_sqlite_database_files(&self.inner.path);
                }
                return Err(error);
            }
        };
        Ok(SqlcipherLocalUpdateStore {
            _process_lock: process_lock,
            opener: self.clone(),
            connection,
            document_character_counts: crate::sync::DocumentCharacterCounts::default(),
            #[cfg(feature = "test-support")]
            test_fixture_trust_pin_reads_unavailable: false,
            #[cfg(feature = "test-support")]
            test_fixture_trust_pin_writes_unavailable: false,
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn retain_test_fixture_lifetime_guard(&self, guard: impl Send + Sync + 'static) {
        *self
            .inner
            .test_fixture_lifetime_guard
            .lock()
            .unwrap_or_else(|poison| poison.into_inner()) = Some(TestFixtureLifetimeGuard {
            _guard: Box::new(guard),
        });
    }
}

fn preflight_existing_main_store(
    path: &Path,
    database_key: &SqlcipherDatabaseKey,
) -> Result<(), StoreError> {
    match inspect_existing_main_store_unchanged(path, database_key) {
        Err(
            StoreError::Sqlite(..)
            | StoreError::Validation(_)
            | StoreError::Serialization(_)
            | StoreError::Filesystem { .. }
            | StoreError::TimeFormat
            | StoreError::InvariantViolation(_),
        ) if sqlite_sidecar_path(path, "-journal").exists() => Ok(()),
        result => result,
    }
}

fn inspect_existing_main_store_unchanged(
    path: &Path,
    database_key: &SqlcipherDatabaseKey,
) -> Result<(), StoreError> {
    let uri = immutable_sqlite_uri(path);
    let connection = Connection::open_with_flags(
        Path::new(&uri),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI,
    )?;
    prepare_sqlcipher_connection(&connection, database_key)?;
    preflight_main_store_migrations(&connection)
}

fn immutable_sqlite_uri(path: &Path) -> String {
    let path = path.to_string_lossy();
    let encoded = path
        .replace('%', "%25")
        .replace(' ', "%20")
        .replace('#', "%23")
        .replace('?', "%3F");
    format!("file:{encoded}?immutable=1")
}

fn sqlite_sidecar_path(database_path: &Path, suffix: &str) -> PathBuf {
    let mut name = database_path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

pub fn remove_sqlite_database_files(database_path: &Path) -> Result<(), StoreError> {
    for path in [
        database_path.to_path_buf(),
        sqlite_sidecar_path(database_path, "-wal"),
        sqlite_sidecar_path(database_path, "-shm"),
        sqlite_sidecar_path(database_path, "-journal"),
    ] {
        match std::fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(StoreError::Filesystem {
                    operation: crate::StoreFilesystemOperation::RemoveDatabaseFile,
                    failure: crate::StoreIoFailure::from(error.kind()),
                })
            }
        }
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SqlcipherStoreOpenMode {
    Existing,
    CreateNew,
    OpenOrCreate,
    ExistingReadOnlyWithoutSchema,
}

impl SqlcipherLocalUpdateStore {
    pub fn open(config: SqlcipherStoreConfig) -> Result<Self, StoreError> {
        measure_store_call!();
        let SqlcipherStoreConfig {
            path,
            database_key,
            process_lock,
        } = config;
        SqlcipherLocalStoreOpener::with_process_lock(path, process_lock)
            .open_or_create(database_key)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn with_test_fixture_lifetime_guard(self, guard: impl Send + Sync + 'static) -> Self {
        self.opener.retain_test_fixture_lifetime_guard(guard);
        self
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn database_path_for_testing(&self) -> &std::path::Path {
        self.opener.path()
    }

    pub fn lifecycle_opener(&self) -> SqlcipherLocalStoreOpener {
        self.opener.clone()
    }

    pub fn rekey(&mut self, new_database_key: SqlcipherDatabaseKey) -> Result<(), StoreError> {
        measure_store_call!();
        crate::validate_database_key(&new_database_key)?;
        self.connection
            .pragma_update(None, "rekey", new_database_key.expose_passphrase())?;
        assert_sqlcipher_key_works(&self.connection)?;
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn openmls_key_package_state_count_for_testing(&self) -> Result<u64, StoreError> {
        measure_store_call!();
        self.connection
            .query_row(
                "SELECT COUNT(*) FROM local_openmls_key_package_state",
                [],
                |row| row.get::<_, u64>(0),
            )
            .map_err(StoreError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn sync_outbox_diagnostics_for_testing(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Vec<String>, StoreError> {
        measure_store_call!();
        let mut statement = self.connection.prepare(
            "SELECT id, epoch, lane_sequence, envelope_kind, status, attempt_count,
                    next_retry_unix_ms, published_at_unix_ms,
                    COALESCE(native_logical_kind, envelope_kind)
             FROM sync_outbox
             WHERE COALESCE(native_logical_stream_id, stream_id) = ?2 AND scope_id = ?1
             ORDER BY id ASC",
        )?;
        let rows = statement.query_map(params![scope_id.as_str(), stream_id], |row| {
            Ok(format!(
                "id={} epoch={} lane_sequence={} kind={} status={} attempts={} next_retry={:?} published={} logical_kind={}",
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<i64>>(7)?.is_some(),
                row.get::<_, String>(8)?,
            ))
        })?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(StoreError::from)
    }

    #[cfg(feature = "test-support")]
    pub fn commit_native_receive_frontier_for_testing(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        epoch: u64,
        author_device_id: &str,
        lane_sequence: u64,
        relay_sequence: u64,
        body_identity: &str,
    ) -> Result<crate::NativeReceiveCommitOutcome, StoreError> {
        measure_store_call!();
        let transaction = self.connection.transaction()?;
        let outcome = crate::commit_native_receive_frontier_in_transaction(
            &transaction,
            scope_id,
            lane_id,
            epoch,
            author_device_id,
            lane_sequence,
            relay_sequence,
            body_identity,
        )?;
        transaction.commit()?;
        Ok(outcome)
    }

    #[cfg(feature = "test-support")]
    pub fn make_file_authority_unreadable_for_testing(&mut self) -> Result<(), StoreError> {
        measure_store_call!();
        self.connection.execute_batch(
            "ALTER TABLE file_authority_state RENAME COLUMN authority_state TO unreadable_authority_state",
        )?;
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn set_file_tree_snapshot_sync_outbox_insert_failure_for_testing(
        &mut self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        enabled: bool,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        self.connection.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS facets_test_file_tree_snapshot_sync_outbox_insert_failure (
              scope_id TEXT NOT NULL,
              stream_id TEXT NOT NULL,
              PRIMARY KEY (scope_id, stream_id)
            );
            CREATE TRIGGER IF NOT EXISTS facets_test_file_tree_snapshot_sync_outbox_insert_failure
            BEFORE INSERT ON sync_outbox
            WHEN COALESCE(NEW.native_logical_kind, NEW.envelope_kind) = 'snapshot'
              AND EXISTS (
                SELECT 1
                FROM facets_test_file_tree_snapshot_sync_outbox_insert_failure AS failure
                WHERE failure.scope_id = NEW.scope_id
                  AND failure.stream_id
                      = COALESCE(NEW.native_logical_stream_id, NEW.stream_id)
              )
            BEGIN
              SELECT RAISE(ABORT, 'facets test file-tree snapshot outbox insert failure');
            END;
            "#,
        )?;
        if enabled {
            self.connection.execute(
                "INSERT OR IGNORE INTO facets_test_file_tree_snapshot_sync_outbox_insert_failure
                   (scope_id, stream_id)
                 VALUES (?1, ?2)",
                params![scope_id.as_str(), stream_id],
            )?;
        } else {
            self.connection.execute(
                "DELETE FROM facets_test_file_tree_snapshot_sync_outbox_insert_failure
                 WHERE scope_id = ?1 AND stream_id = ?2",
                params![scope_id.as_str(), stream_id],
            )?;
        }
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn fail_account_authority_binding_public_key_save_for_testing(
        &mut self,
        account_subject: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        self.configure_account_authority_write_failure_for_testing(account_subject, true, false)
    }

    #[cfg(feature = "test-support")]
    pub fn fail_account_authority_generation_bump_for_testing(
        &mut self,
        account_subject: &str,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        self.configure_account_authority_write_failure_for_testing(account_subject, false, true)
    }

    #[cfg(feature = "test-support")]
    fn configure_account_authority_write_failure_for_testing(
        &mut self,
        account_subject: &str,
        fail_binding_save: bool,
        fail_generation_bump: bool,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        self.connection.execute_batch(
            r#"
            CREATE TEMP TABLE IF NOT EXISTS facets_test_account_authority_write_failure (
              account_subject TEXT PRIMARY KEY,
              fail_binding_save INTEGER NOT NULL,
              fail_generation_bump INTEGER NOT NULL
            );
            CREATE TEMP TRIGGER IF NOT EXISTS facets_test_fail_account_authority_insert
            BEFORE INSERT ON local_account_authority_generation
            WHEN EXISTS (
              SELECT 1
              FROM facets_test_account_authority_write_failure AS failure
              WHERE failure.account_subject = NEW.account_subject
                AND (
                  (failure.fail_binding_save = 1 AND NEW.account_binding_public_key IS NOT NULL)
                  OR (failure.fail_generation_bump = 1 AND NEW.authority_generation > 1)
                )
            )
            BEGIN
              SELECT RAISE(ABORT, 'facets test account-authority write failure');
            END;
            CREATE TEMP TRIGGER IF NOT EXISTS facets_test_fail_account_authority_update
            BEFORE UPDATE ON local_account_authority_generation
            WHEN EXISTS (
              SELECT 1
              FROM facets_test_account_authority_write_failure AS failure
              WHERE failure.account_subject = NEW.account_subject
                AND (
                  (failure.fail_binding_save = 1
                    AND NEW.account_binding_public_key IS NOT OLD.account_binding_public_key)
                  OR (failure.fail_generation_bump = 1
                    AND NEW.authority_generation > OLD.authority_generation)
                )
            )
            BEGIN
              SELECT RAISE(ABORT, 'facets test account-authority write failure');
            END;
            "#,
        )?;
        self.connection.execute(
            "INSERT INTO facets_test_account_authority_write_failure
               (account_subject, fail_binding_save, fail_generation_bump)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(account_subject) DO UPDATE SET
               fail_binding_save = excluded.fail_binding_save,
               fail_generation_bump = excluded.fail_generation_bump",
            params![
                account_subject,
                i64::from(fail_binding_save),
                i64::from(fail_generation_bump),
            ],
        )?;
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn tamper_invite_authority_record_for_testing(
        &mut self,
        invite_id: &str,
        space_id: Option<&facets_sync::SpaceId>,
        canonical_payload_hash: Option<&str>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let changed = self.connection.execute(
            "UPDATE invite_authority
             SET space_id = COALESCE(?2, space_id),
                 canonical_payload_hash = COALESCE(?3, canonical_payload_hash)
             WHERE invite_id = ?1",
            params![
                invite_id,
                space_id.map(facets_sync::SpaceId::as_str),
                canonical_payload_hash
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            });
        }
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn tamper_invite_authority_expiry_for_testing(
        &mut self,
        invite_id: &str,
        expires_at_unix_ms: u64,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let changed = self.connection.execute(
            "UPDATE invite_authority
             SET expires_at_unix_ms = ?2
             WHERE invite_id = ?1",
            params![invite_id, expires_at_unix_ms],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            });
        }
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn tamper_device_admission_approval_record_for_testing(
        &mut self,
        approval_id: &str,
        space_id: Option<&facets_sync::SpaceId>,
        canonical_payload_hash: Option<&str>,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let changed = self.connection.execute(
            "UPDATE device_admission_approval
             SET space_id = COALESCE(?2, space_id),
                 canonical_payload_hash = COALESCE(?3, canonical_payload_hash)
             WHERE approval_id = ?1",
            params![
                approval_id,
                space_id.map(facets_sync::SpaceId::as_str),
                canonical_payload_hash
            ],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            });
        }
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn tamper_device_admission_approval_state_for_testing(
        &mut self,
        approval_id: &str,
        admission_state: crate::AdmissionState,
    ) -> Result<(), StoreError> {
        measure_store_call!();
        let changed = self.connection.execute(
            "UPDATE device_admission_approval
             SET admission_state = ?2
             WHERE approval_id = ?1",
            params![approval_id, admission_state.as_str()],
        )?;
        if changed != 1 {
            return Err(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            });
        }
        Ok(())
    }
}

pub(super) fn configure_sqlite_busy_timeout(connection: &Connection) -> Result<(), StoreError> {
    connection.busy_timeout(Duration::from_secs(5))?;
    Ok(())
}

#[derive(Debug)]
pub(super) struct StoreProcessLock {
    file: Option<File>,
}

impl StoreProcessLock {
    pub(super) fn acquire(
        database_path: &Path,
        mode: StoreProcessLockMode,
    ) -> Result<Self, StoreError> {
        if matches!(
            mode,
            StoreProcessLockMode::DisabledForTests | StoreProcessLockMode::HeldByLocalVaultLease
        ) {
            return Ok(Self { file: None });
        }

        let canonical_database_path = canonical_store_lock_target(database_path)?;
        let lock_path = store_process_lock_path(&canonical_database_path);
        if let Some(parent) = lock_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent).map_err(|error| StoreError::Filesystem {
                operation: crate::StoreFilesystemOperation::OpenStoreLock,
                failure: crate::StoreIoFailure::from(error.kind()),
            })?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|error| StoreError::Filesystem {
                operation: crate::StoreFilesystemOperation::AcquireStoreLock,
                failure: crate::StoreIoFailure::from(error.kind()),
            })?;
        file.try_lock_exclusive()
            .map_err(|error| StoreError::StoreUnavailable {
                cause: crate::StoreUnavailableCause::ProcessLock(crate::StoreIoFailure::from(
                    error.kind(),
                )),
                prior_cause: None,
            })?;
        Ok(Self { file: Some(file) })
    }
}

impl Drop for StoreProcessLock {
    fn drop(&mut self) {
        if let Some(file) = &self.file {
            let _ = file.unlock();
        }
    }
}

fn store_process_lock_path(database_path: &Path) -> PathBuf {
    let mut lock_path = database_path.as_os_str().to_os_string();
    lock_path.push(".lock");
    PathBuf::from(lock_path)
}

fn canonical_store_lock_target(database_path: &Path) -> Result<PathBuf, StoreError> {
    if database_path.exists() {
        return std::fs::canonicalize(database_path).map_err(|error| StoreError::Filesystem {
            operation: crate::StoreFilesystemOperation::CanonicalizeStore,
            failure: crate::StoreIoFailure::from(error.kind()),
        });
    }

    let file_name = database_path.file_name().ok_or({
        StoreError::Validation(crate::StoreValidationFailure::LocalStorePathMustIncludeAFileName)
    })?;
    let parent = database_path
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent).map_err(|error| StoreError::Filesystem {
        operation: crate::StoreFilesystemOperation::CreateStoreParent,
        failure: crate::StoreIoFailure::from(error.kind()),
    })?;
    let canonical_parent =
        std::fs::canonicalize(parent).map_err(|error| StoreError::Filesystem {
            operation: crate::StoreFilesystemOperation::CanonicalizeStoreParent,
            failure: crate::StoreIoFailure::from(error.kind()),
        })?;
    Ok(canonical_parent.join(file_name))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StoreProcessLockMode {
    Enforced,
    HeldByLocalVaultLease,
    DisabledForTests,
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    fn opener(path: &Path) -> SqlcipherLocalStoreOpener {
        SqlcipherLocalStoreOpener::without_process_lock_for_tests(path)
    }

    fn key(passphrase: &str) -> SqlcipherDatabaseKey {
        SqlcipherDatabaseKey::from_passphrase(passphrase)
    }

    #[test]
    fn database_file_removal_includes_all_sqlite_sidecars_and_is_retryable() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let path = temp_dir.path().join("cleanup.sqlcipher");
        let sidecar = |suffix: &str| {
            let mut name = path.as_os_str().to_os_string();
            name.push(suffix);
            PathBuf::from(name)
        };
        let files = [
            path.clone(),
            sidecar("-wal"),
            sidecar("-shm"),
            sidecar("-journal"),
        ];
        for file in &files {
            std::fs::write(file, b"fixture").expect("cleanup fixture should write");
        }

        remove_sqlite_database_files(&path).expect("database family should be removed");
        assert!(
            files.iter().all(|file| !file.exists()),
            "the database and every SQLite sidecar must share one cleanup lifecycle"
        );
        remove_sqlite_database_files(&path).expect("missing files should make cleanup retryable");
    }

    #[test]
    fn existing_open_never_creates_a_missing_store() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let path = temp_dir.path().join("missing.sqlcipher");

        assert_eq!(
            opener(&path).open_existing(key("missing-key")).unwrap_err(),
            StoreError::StoreMissing
        );
        assert!(!path.exists(), "existing-only open must not create a file");
    }

    #[test]
    fn create_new_refuses_to_replace_an_existing_store() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let path = temp_dir.path().join("existing.sqlcipher");
        let opener = opener(&path);
        drop(
            opener
                .create_new(key("existing-key"))
                .expect("first creation should succeed"),
        );

        assert_eq!(
            opener.create_new(key("existing-key")).unwrap_err(),
            StoreError::StoreAlreadyExists
        );
    }

    #[test]
    fn read_only_open_skips_schema_execution_and_leaves_bytes_unchanged() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let path = temp_dir.path().join("read-only.sqlcipher");
        let database_key = SqlcipherDatabaseKey::from_passphrase("read-only-key");
        let connection = Connection::open(&path).expect("raw SQLCipher file should open");
        prepare_sqlcipher_connection(&connection, &database_key)
            .expect("raw SQLCipher key should apply");
        connection
            .execute_batch("CREATE TABLE precheck_marker (value TEXT NOT NULL);")
            .expect("marker schema should create");
        drop(connection);
        let bytes_before = std::fs::read(&path).expect("fixture bytes should read");

        let store = opener(&path)
            .open_existing_read_only_without_schema(key("read-only-key"))
            .expect("read-only precheck open should succeed without the Facets schema");
        drop(store);

        assert_eq!(
            std::fs::read(&path).expect("fixture bytes should still read"),
            bytes_before,
            "read-only precheck must not execute schema or mutate the database"
        );
    }

    #[test]
    fn wrong_key_and_corrupt_schema_fail_closed() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let wrong_key_path = temp_dir.path().join("wrong-key.sqlcipher");
        drop(
            opener(&wrong_key_path)
                .create_new(key("correct-key"))
                .expect("fixture should create"),
        );
        assert!(
            opener(&wrong_key_path)
                .open_existing(key("wrong-key"))
                .is_err(),
            "an existing store must not open with the wrong key"
        );

        let corrupt_schema_path = temp_dir.path().join("corrupt-schema.sqlcipher");
        let database_key = SqlcipherDatabaseKey::from_passphrase("schema-key");
        let connection =
            Connection::open(&corrupt_schema_path).expect("raw SQLCipher file should open");
        prepare_sqlcipher_connection(&connection, &database_key)
            .expect("raw SQLCipher key should apply");
        connection
            .execute_batch("CREATE TABLE sync_outbox (unexpected TEXT);")
            .expect("conflicting schema should create");
        drop(connection);
        assert!(
            opener(&corrupt_schema_path)
                .open_existing(key("schema-key"))
                .is_err(),
            "an incompatible schema must fail closed"
        );
    }
}
