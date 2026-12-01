use crate::LocalRuntimeStore;
use facets_crypto::SqlcipherDatabaseKey;
use facets_store::{SqlcipherLocalStoreOpener, StoreError};
use std::{
    cell::Cell,
    ops::{Deref, DerefMut},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
};

static NEXT_MAIN_STORE_GATE_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static ACTIVE_TRANSITION_GATE: Cell<Option<u64>> = const { Cell::new(None) };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainStoreAccessError {
    #[allow(
        dead_code,
        reason = "constructed only in release builds; debug and test builds panic instead"
    )]
    Locked,
    Missing,
    SchemaRebaselineRequired,
    SchemaMigrationManifestInvalid,
    SchemaMigrationHistoryInvalid {
        cause: facets_store::StoreSchemaHistoryCause,
    },
    SchemaMigrationVersionTooNew,
    Unavailable,
    Poisoned,
    NotInstalled,
    OpenFailed(StoreError),
    PublishPoisoned,
    PublishNotInstalled,
    TransitionAlreadyUnlocked,
    TransitionAlreadyActive,
    TransitionPoisoned,
    TransitionOpenerMissing,
    TransitionGateBusy,
    TransitionNotActive,
}

impl MainStoreAccessError {
    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Locked => crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_LOCKED,
            Self::Missing => crate::RuntimeDiagnosticErrorClass::STORE_MISSING,
            Self::SchemaRebaselineRequired => crate::RuntimeDiagnosticErrorClass::SCHEMA_REBASELINE_REQUIRED,
            Self::SchemaMigrationManifestInvalid => crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_MANIFEST_INVALID,
            Self::SchemaMigrationHistoryInvalid { cause } => crate::runtime_sync_store_error_class(&StoreError::SchemaMigrationHistoryInvalid { cause: *cause }),
            Self::SchemaMigrationVersionTooNew => crate::RuntimeDiagnosticErrorClass::SCHEMA_MIGRATION_VERSION_TOO_NEW,
            Self::Unavailable => crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            Self::Poisoned => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_POISONED,
            Self::NotInstalled => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_NOT_INSTALLED,
            Self::PublishPoisoned => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_PUBLISH_POISONED,
            Self::PublishNotInstalled => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_PUBLISH_NOT_INSTALLED,
            Self::TransitionAlreadyUnlocked => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_TRANSITION_ALREADY_UNLOCKED,
            Self::TransitionAlreadyActive => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_TRANSITION_ALREADY_ACTIVE,
            Self::TransitionPoisoned => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_TRANSITION_POISONED,
            Self::TransitionOpenerMissing => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_TRANSITION_OPENER_MISSING,
            Self::TransitionGateBusy => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_TRANSITION_GATE_BUSY,
            Self::TransitionNotActive => crate::RuntimeDiagnosticErrorClass::MAIN_STORE_TRANSITION_NOT_ACTIVE,
            Self::OpenFailed(error @ (StoreError::StoreUnavailable { .. } | StoreError::EncryptionUnavailable { .. } | StoreError::InvalidClerkKeyHistoryState { .. } | StoreError::InvalidVaultAuthorityState { .. })) => crate::runtime_sync_store_error_class(error),
            Self::OpenFailed(error) => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
        }
    }

    pub fn diagnostic(&self) -> crate::RuntimeOperationErrorDiagnostic {
        let retryable = crate::RuntimeStoreAccessError::from(self.clone()).diagnostic_retryable();
        crate::RuntimeOperationErrorDiagnostic::local_for_operation(
            "main-store-access",
            crate::RuntimeDiagnosticStage::LOCAL_STORE,
            self.diagnostic_class(),
            retryable,
        )
    }
}

impl From<MainStoreAccessError> for crate::RuntimeStoreAccessError {
    fn from(error: MainStoreAccessError) -> Self {
        match error {
            MainStoreAccessError::Locked => Self::LocalStoreNotOpen {
                state: crate::runtime_foundation::command_status::LocalRuntimeState::Locked,
            },
            MainStoreAccessError::Unavailable
            | MainStoreAccessError::Poisoned
            | MainStoreAccessError::NotInstalled
            | MainStoreAccessError::OpenFailed(_)
            | MainStoreAccessError::PublishPoisoned
            | MainStoreAccessError::PublishNotInstalled
            | MainStoreAccessError::TransitionAlreadyUnlocked
            | MainStoreAccessError::TransitionAlreadyActive
            | MainStoreAccessError::TransitionPoisoned
            | MainStoreAccessError::TransitionOpenerMissing
            | MainStoreAccessError::TransitionGateBusy
            | MainStoreAccessError::TransitionNotActive => {
                Self::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            }
            MainStoreAccessError::Missing => Self::Store(facets_store::StoreError::StoreMissing),
            MainStoreAccessError::SchemaRebaselineRequired => {
                Self::Store(facets_store::StoreError::SchemaRebaselineRequired)
            }
            MainStoreAccessError::SchemaMigrationManifestInvalid => {
                Self::Store(facets_store::StoreError::SchemaMigrationManifestInvalid)
            }
            MainStoreAccessError::SchemaMigrationHistoryInvalid { cause } => {
                Self::Store(facets_store::StoreError::SchemaMigrationHistoryInvalid { cause })
            }
            MainStoreAccessError::SchemaMigrationVersionTooNew => {
                Self::Store(facets_store::StoreError::SchemaMigrationVersionTooNew)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainStoreOpenMode {
    Existing,
    CreateNew,
    ExistingReadOnlyWithoutSchema,
}

pub struct MainStoreHandle {
    gate_id: u64,
    unlocked: AtomicBool,
    store: Mutex<Option<Box<dyn LocalRuntimeStore>>>,
    opener: Option<SqlcipherLocalStoreOpener>,
    #[cfg(any(test, feature = "test-support"))]
    install_count: AtomicU64,
}

pub struct MainStoreGuard<'a> {
    guard: MainStoreGuardKind<'a>,
    _store_access: Option<crate::runtime_authority::StoreAccessTicket>,
}

enum MainStoreGuardKind<'a> {
    Installed(MutexGuard<'a, Option<Box<dyn LocalRuntimeStore>>>),
    #[cfg(any(test, feature = "test-support"))]
    Fixture(Box<dyn LocalRuntimeStore>),
}

pub struct MainStoreTransitionAccess {
    store: Arc<MainStoreHandle>,
    active: Cell<bool>,
    created_new: Cell<bool>,
}

impl MainStoreHandle {
    pub fn new(store: Box<dyn LocalRuntimeStore>) -> Arc<Self> {
        Self::with_state(Some(store), None)
    }

    pub fn new_reopenable(
        store: Box<dyn LocalRuntimeStore>,
        opener: SqlcipherLocalStoreOpener,
    ) -> Arc<Self> {
        Self::with_state(Some(store), Some(opener))
    }

    pub fn deferred(opener: SqlcipherLocalStoreOpener) -> Arc<Self> {
        Self::with_state(None, Some(opener))
    }

    fn with_state(
        store: Option<Box<dyn LocalRuntimeStore>>,
        opener: Option<SqlcipherLocalStoreOpener>,
    ) -> Arc<Self> {
        Arc::new(Self {
            gate_id: NEXT_MAIN_STORE_GATE_ID.fetch_add(1, Ordering::Relaxed),
            unlocked: AtomicBool::new(false),
            store: Mutex::new(store),
            opener,
            #[cfg(any(test, feature = "test-support"))]
            install_count: AtomicU64::new(0),
        })
    }

    pub fn main_store_handle_lock(&self) -> Result<MainStoreGuard<'_>, MainStoreAccessError> {
        let ticket =
            crate::runtime_authority::LocalBridgeDispatchAuthority::enter_current_store_access(
                self,
            )?;
        if !self.access_authorized() {
            #[cfg(any(test, debug_assertions))]
            panic!("main-store access attempted while runtime is locked");
            #[cfg(not(any(test, debug_assertions)))]
            return Err(MainStoreAccessError::Locked);
        }
        let mut guard = self.lock_inner()?;
        guard._store_access = ticket;
        Ok(guard)
    }

    pub fn main_store_handle_lock_or_record_failure(
        &self,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<MainStoreGuard<'_>, MainStoreAccessError> {
        self.main_store_handle_lock().map_err(|error| {
            diagnostics.record_runtime_operation_error(error.diagnostic());
            error
        })
    }

    pub fn main_store_handle_lock_or_record_unavailable(
        &self,
        diagnostics: &crate::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    ) -> Result<MainStoreGuard<'_>, StoreError> {
        self.main_store_handle_lock().map_err(|error| {
            diagnostics.record_runtime_operation_error(error.diagnostic());
            StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn try_lock(
        &self,
    ) -> Result<MainStoreGuard<'_>, std::sync::TryLockError<MainStoreGuard<'_>>> {
        if !self.access_authorized() {
            panic!("main-store access attempted while runtime is locked");
        }
        match self.store.try_lock() {
            Ok(guard) if guard.is_some() => Ok(MainStoreGuard {
                guard: MainStoreGuardKind::Installed(guard),
                _store_access: None,
            }),
            Ok(_) => Err(std::sync::TryLockError::WouldBlock),
            Err(std::sync::TryLockError::WouldBlock) => Err(std::sync::TryLockError::WouldBlock),
            Err(std::sync::TryLockError::Poisoned(error)) => Err(
                std::sync::TryLockError::Poisoned(std::sync::PoisonError::new(MainStoreGuard {
                    guard: MainStoreGuardKind::Installed(error.into_inner()),
                    _store_access: None,
                })),
            ),
        }
    }

    fn lock_inner(&self) -> Result<MainStoreGuard<'_>, MainStoreAccessError> {
        let guard = self.store.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            MainStoreAccessError::Poisoned
        })?;
        if guard.is_none() {
            return Err(MainStoreAccessError::NotInstalled);
        }
        Ok(MainStoreGuard {
            guard: MainStoreGuardKind::Installed(guard),
            _store_access: None,
        })
    }

    fn access_authorized(&self) -> bool {
        self.unlocked.load(Ordering::Acquire)
            || ACTIVE_TRANSITION_GATE.with(|active| active.get() == Some(self.gate_id))
    }

    fn publish_unlocked(&self) -> Result<(), MainStoreAccessError> {
        if self
            .store
            .lock()
            .map_err(|poisoned| {
                drop(poisoned.into_inner());
                MainStoreAccessError::PublishPoisoned
            })?
            .is_none()
        {
            return Err(MainStoreAccessError::PublishNotInstalled);
        }
        self.unlocked.store(true, Ordering::Release);
        Ok(())
    }

    pub fn close(&self) {
        self.unlocked.store(false, Ordering::Release);
        let mut store = self
            .store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        store.take();
        self.store.clear_poison();
    }

    pub fn is_unlocked(&self) -> bool {
        self.unlocked.load(Ordering::Acquire)
    }

    #[cfg(any(test, feature = "test-support"))]
    #[allow(
        dead_code,
        reason = "only cfg(test) fixtures call this; unused under test-support alone"
    )]
    pub fn lock_for_test_fixture(
        &self,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<MainStoreGuard<'_>, MainStoreAccessError> {
        let guard = self
            .store
            .lock()
            .map_err(|std::sync::PoisonError { .. }| MainStoreAccessError::Unavailable)?;
        if guard.is_some() {
            return Ok(MainStoreGuard {
                guard: MainStoreGuardKind::Installed(guard),
                _store_access: None,
            });
        }
        drop(guard);
        let opener = self
            .opener
            .as_ref()
            .ok_or(MainStoreAccessError::Unavailable)?;
        let store = opener
            .open_existing(database_key)
            .map_err(map_store_open_error)?;
        Ok(MainStoreGuard {
            guard: MainStoreGuardKind::Fixture(Box::new(store)),
            _store_access: None,
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn try_lock_release_behavior_for_test(
        &self,
    ) -> Result<MainStoreGuard<'_>, MainStoreAccessError> {
        if !self.access_authorized() {
            return Err(MainStoreAccessError::Locked);
        }
        self.lock_inner()
    }

    #[cfg(feature = "test-support")]
    pub fn replace_for_test_fixture(&self, store: impl LocalRuntimeStore + 'static) {
        *self
            .store
            .lock()
            .expect("main store fixture slot should lock") = Some(Box::new(store));
    }
}

impl MainStoreTransitionAccess {
    pub fn for_locked_transition(store: &Arc<MainStoreHandle>) -> Self {
        Self {
            store: Arc::clone(store),
            active: Cell::new(false),
            created_new: Cell::new(false),
        }
    }

    pub fn activate_after_root_unwrap(
        &self,
        mode: MainStoreOpenMode,
        database_key: SqlcipherDatabaseKey,
    ) -> Result<(), MainStoreAccessError> {
        if self.store.is_unlocked() {
            return Err(MainStoreAccessError::TransitionAlreadyUnlocked);
        }
        if self.active.replace(true) {
            return Err(MainStoreAccessError::TransitionAlreadyActive);
        }
        {
            let mut installed = self.store.store.lock().map_err(|poisoned| {
                drop(poisoned.into_inner());
                MainStoreAccessError::TransitionPoisoned
            })?;
            if installed.is_none() {
                let opener = self
                    .store
                    .opener
                    .as_ref()
                    .ok_or(MainStoreAccessError::TransitionOpenerMissing)?;
                let opened = match mode {
                    MainStoreOpenMode::Existing => opener.open_existing(database_key),
                    MainStoreOpenMode::CreateNew => opener.create_new(database_key),
                    MainStoreOpenMode::ExistingReadOnlyWithoutSchema => {
                        opener.open_existing_read_only_without_schema(database_key)
                    }
                }
                .map_err(map_store_open_error)?;
                *installed = Some(Box::new(opened));
                self.created_new.set(mode == MainStoreOpenMode::CreateNew);
                #[cfg(any(test, feature = "test-support"))]
                self.store.install_count.fetch_add(1, Ordering::Relaxed);
            }
        }
        let gate_id = self.store.gate_id;
        let installed_gate = ACTIVE_TRANSITION_GATE.with(|active| {
            if active.get().is_some() {
                false
            } else {
                active.set(Some(gate_id));
                true
            }
        });
        if !installed_gate {
            self.deactivate();
            return Err(MainStoreAccessError::TransitionGateBusy);
        }
        Ok(())
    }

    pub fn publish_unlocked(&self) -> Result<(), MainStoreAccessError> {
        if !self.active.get() {
            return Err(MainStoreAccessError::TransitionNotActive);
        }
        self.store.publish_unlocked()?;
        self.deactivate();
        Ok(())
    }

    pub fn deactivate(&self) {
        if !self.active.replace(false) {
            return;
        }
        let gate_id = self.store.gate_id;
        ACTIVE_TRANSITION_GATE.with(|active| {
            if active.get() == Some(gate_id) {
                active.set(None);
            }
        });
        if !self.store.is_unlocked() {
            self.store.close();
            if self.created_new.replace(false) {
                if let Some(opener) = &self.store.opener {
                    let _ = opener.discard_created_store_after_failed_transition();
                }
            }
        } else {
            self.created_new.set(false);
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
impl MainStoreHandle {
    pub fn connection_installed_for_test(&self) -> bool {
        self.store
            .lock()
            .map(|store| store.is_some())
            .unwrap_or(false)
    }

    pub fn install_count_for_test(&self) -> u64 {
        self.install_count.load(Ordering::Relaxed)
    }

    pub fn retain_test_fixture_lifetime_guard(&self, guard: impl Send + Sync + 'static) {
        self.opener
            .as_ref()
            .expect("persisted SQLCipher fixture must have an opener")
            .retain_test_fixture_lifetime_guard(guard);
    }
}

impl Drop for MainStoreTransitionAccess {
    fn drop(&mut self) {
        self.deactivate();
    }
}

impl Deref for MainStoreGuard<'_> {
    type Target = Box<dyn LocalRuntimeStore>;

    fn deref(&self) -> &Self::Target {
        match &self.guard {
            MainStoreGuardKind::Installed(guard) => {
                guard.as_ref().expect("installed main-store guard")
            }
            #[cfg(any(test, feature = "test-support"))]
            MainStoreGuardKind::Fixture(store) => store,
        }
    }
}

impl DerefMut for MainStoreGuard<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match &mut self.guard {
            MainStoreGuardKind::Installed(guard) => {
                guard.as_mut().expect("installed main-store guard")
            }
            #[cfg(any(test, feature = "test-support"))]
            MainStoreGuardKind::Fixture(store) => store,
        }
    }
}

fn map_store_open_error(error: StoreError) -> MainStoreAccessError {
    match error {
        StoreError::StoreMissing => MainStoreAccessError::Missing,
        StoreError::SchemaRebaselineRequired => MainStoreAccessError::SchemaRebaselineRequired,
        StoreError::SchemaMigrationManifestInvalid => {
            MainStoreAccessError::SchemaMigrationManifestInvalid
        }
        StoreError::SchemaMigrationHistoryInvalid { cause } => {
            MainStoreAccessError::SchemaMigrationHistoryInvalid { cause }
        }
        StoreError::SchemaMigrationVersionTooNew => {
            MainStoreAccessError::SchemaMigrationVersionTooNew
        }
        error => MainStoreAccessError::OpenFailed(error),
    }
}
