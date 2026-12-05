#[cfg(test)]
use crate::LocalRuntimeState;
use crate::{
    AccountProviderHandle, CloudSessionRefresherHandle, FacetsRuntime,
    IdentityAssertionSourceHandle, UnavailableRuntimeCloudSessionRefresher,
    UnavailableRuntimeIdentityAssertionSource,
};
use facets_crypto::SqlcipherDatabaseKey;
#[cfg(any(test, feature = "test-support"))]
use facets_crypto::Zeroizing;
use facets_runtime_foundation::runtime_foundation::runtime_unix_clock::{
    system_runtime_unix_clock, RuntimeUnixClockHandle,
};
use facets_store::DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID;
use std::{path::PathBuf, sync::Arc};

pub(crate) struct RuntimeBootstrapConfig {
    pub(crate) main_store: MainStoreBootstrap,
    pub(crate) vault_bootstrap_store: Box<dyn facets_store::VaultBootstrapAuthorityStore>,
    pub(crate) vault_provider: Box<dyn facets_crypto::VaultWrapProvider>,
    pub(crate) account_provider: AccountProviderHandle,
    pub(crate) identity_assertion_source: IdentityAssertionSourceHandle,
    pub(crate) cloud_session_refresher: CloudSessionRefresherHandle,
    pub(crate) files_root: PathBuf,
    pub(crate) sync_outbox_claim_owner_id: String,
    pub(crate) waits:
        facets_runtime_foundation::runtime_foundation::runtime_wait_clock::RuntimeWaits,
    pub(crate) unix_clock: RuntimeUnixClockHandle,
}

pub(crate) enum MainStoreBootstrap {
    Installed {
        store: Box<dyn crate::LocalRuntimeStore>,
        opener: Option<facets_store::SqlcipherLocalStoreOpener>,
    },
    Deferred(facets_store::SqlcipherLocalStoreOpener),
}

impl MainStoreBootstrap {
    pub(crate) fn installed(store: Box<dyn crate::LocalRuntimeStore>) -> Self {
        Self::Installed {
            store,
            opener: None,
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub(crate) fn sqlcipher_fixture(store: facets_store::SqlcipherLocalUpdateStore) -> Self {
        let opener = store.lifecycle_opener();
        Self::Installed {
            store: Box::new(store),
            opener: Some(opener),
        }
    }
}

pub struct PersistedRuntimeBootstrapConfig {
    pub store_path: PathBuf,
    pub vault_bootstrap_store_path: PathBuf,
    pub files_root: PathBuf,
    pub bootstrap_secret_port: Box<dyn crate::RuntimeBootstrapSecretPort + Send + Sync>,
    pub identity_assertion_source: Arc<dyn crate::RuntimeIdentityAssertionSource>,
    pub unix_clock: RuntimeUnixClockHandle,
}

impl FacetsRuntime {
    pub(crate) fn from_bootstrap_config(config: RuntimeBootstrapConfig) -> Self {
        let sync_service_host = crate::SyncServiceHost::default();
        let (store, opener) = match config.main_store {
            MainStoreBootstrap::Installed { store, opener } => match opener {
                Some(opener) => (
                    crate::bootstrap::main_store_access::MainStoreHandle::new_reopenable(
                        store,
                        opener.clone(),
                    ),
                    Some(opener),
                ),
                None => (
                    crate::bootstrap::main_store_access::MainStoreHandle::new(store),
                    None,
                ),
            },
            MainStoreBootstrap::Deferred(opener) => (
                crate::bootstrap::main_store_access::MainStoreHandle::deferred(opener.clone()),
                Some(opener),
            ),
        };
        if let Some(opener) = opener {
            opener.set_store_work_signal(sync_service_host.store_work_signal());
        }
        let vault_bootstrap_store =
            std::sync::Arc::new(std::sync::Mutex::new(config.vault_bootstrap_store));
        let diagnostics = Arc::new(crate::RuntimeDiagnosticsRecorder::default());
        let background_kernel = crate::background::BackgroundKernel::new(
            crate::background::BackgroundStoreHandle::new(
                std::sync::Arc::clone(&store),
                Arc::clone(&diagnostics),
            ),
        );
        let files = crate::files::FilesRuntime::new(
            config.files_root,
            crate::files::FilesStoreHandle::new(
                std::sync::Arc::clone(&store),
                Arc::clone(&diagnostics),
            ),
            config.waits.clone(),
        );
        let sync = crate::sync::service_owner::SyncRuntime::new(config.sync_outbox_claim_owner_id);
        let cloud_session_authority = std::sync::Arc::new(crate::CloudSessionAuthority::new(
            config.cloud_session_refresher,
            Arc::clone(&diagnostics),
        ));
        let live_sync_session = std::sync::Arc::new(std::sync::Mutex::new(
            crate::sync::live::RuntimeLiveSyncSessionSlot::default(),
        ));
        let host_vault_material = std::sync::Arc::new(std::sync::Mutex::new(None));
        let recovery_phrase_sessions =
            facets_runtime_account::RecoveryPhraseSessionRegistry::default();
        let onboarding_sessions = facets_runtime_account::OnboardingSessionRegistry::default();
        let sync_link_callback_proof = facets_runtime_account::SyncLinkCallbackProofSlot::default();
        Self {
            authority: Arc::new(crate::RuntimeAuthorityCore::new(config.waits)),
            cloud_session_authority,
            live_sync_session,
            host_vault_material,
            recovery_phrase_sessions,
            onboarding_sessions,
            sync_link_callback_proof,
            device_link_sessions: facets_runtime_account::DeviceLinkSessions::default(),
            manual_verification_sessions:
                facets_runtime_security_engine::ManualVerificationSessionRegistry::default(),
            sync,
            courier_dispatch:
                super::courier_startup_composition::freeze_sync_courier_startup_registry(),
            space_project_structure_mutation: super::OperationGate::default(),
            operational_record_mutation: super::OperationGate::default(),
            join_bundle_sends: Default::default(),
            document_join_publication_searches: Default::default(),
            invite_orchestration: crate::runtime_authority::InviteOrchestrationState::new(),
            diagnostics,
            openmls_application_diagnostics: std::sync::Mutex::new(
                crate::mls::application_diagnostics::OpenMlsApplicationDiagnosticObserver::default(
                ),
            ),
            background_kernel,
            document_search_reindex: crate::search::DocumentSearchReindexSchedule::default(),
            security: std::sync::Arc::new(crate::SecurityEngine::new(
                config.vault_provider,
                std::sync::Arc::new(
                    super::security_engine_runtime_composition::RuntimeSecurityPolicyComposition,
                ),
            )),
            account_provider: config.account_provider,
            platform_unlock_staging: crate::RuntimePlatformUnlockStaging::default(),
            device_secret_port: None,
            local_vault: None,
            identity_assertion_source: config.identity_assertion_source,
            unix_clock: config.unix_clock,
            vault_bootstrap_store,
            store,
            files,
            profile_avatar: crate::profile_avatar::ProfileAvatarRuntime::default(),
            sync_service_host,
        }
    }

    pub fn unavailable() -> Self {
        Self::from_bootstrap_config(RuntimeBootstrapConfig {
            main_store: MainStoreBootstrap::installed(Box::new(facets_store::UnavailableStore)),
            vault_bootstrap_store: Box::new(facets_store::UnavailableVaultBootstrapAuthorityStore),
            vault_provider: Box::new(facets_crypto::UnavailableVaultProvider),
            account_provider: Arc::new(crate::UnavailableAccountVerificationProvider),
            identity_assertion_source: Arc::new(UnavailableRuntimeIdentityAssertionSource),
            cloud_session_refresher: Arc::new(UnavailableRuntimeCloudSessionRefresher),
            files_root: crate::default_files_root(),
            sync_outbox_claim_owner_id: DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID.to_string(),
            waits: Default::default(),
            unix_clock: system_runtime_unix_clock(),
        })
    }

    pub fn unavailable_at_startup(reason: &'static str) -> Self {
        let mut runtime = Self::unavailable();
        Arc::get_mut(&mut runtime.authority)
            .expect("new unavailable runtime authority is uniquely owned")
            .set_startup_unavailable_reason(reason);
        runtime
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_unavailable_with_store(
        store: facets_store::SqlcipherLocalUpdateStore,
    ) -> Self {
        let vault_bootstrap_store = test_vault_bootstrap_store_for_main(&store);
        Self::from_bootstrap_config(RuntimeBootstrapConfig {
            main_store: MainStoreBootstrap::sqlcipher_fixture(store),
            vault_bootstrap_store,
            vault_provider: Box::new(facets_crypto::UnavailableVaultProvider),
            account_provider: Arc::new(crate::UnavailableAccountVerificationProvider),
            identity_assertion_source: Arc::new(UnavailableRuntimeIdentityAssertionSource),
            cloud_session_refresher: Arc::new(UnavailableRuntimeCloudSessionRefresher),
            files_root: crate::default_files_root(),
            sync_outbox_claim_owner_id: DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID.to_string(),
            waits: Default::default(),
            unix_clock: system_runtime_unix_clock(),
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_locked_with_store_and_provider<P>(
        store: facets_store::SqlcipherLocalUpdateStore,
        vault_provider: P,
    ) -> Self
    where
        P: facets_crypto::VaultWrapProvider + 'static,
    {
        let vault_bootstrap_store = test_vault_bootstrap_store_for_main(&store);
        Self::from_bootstrap_config(RuntimeBootstrapConfig {
            main_store: MainStoreBootstrap::sqlcipher_fixture(store),
            vault_bootstrap_store,
            vault_provider: Box::new(vault_provider),
            account_provider: Arc::new(crate::MockAccountVerificationProvider::default()),
            identity_assertion_source: Arc::new(UnavailableRuntimeIdentityAssertionSource),
            cloud_session_refresher: Arc::new(UnavailableRuntimeCloudSessionRefresher),
            files_root: crate::default_files_root(),
            sync_outbox_claim_owner_id: DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID.to_string(),
            waits: Default::default(),
            unix_clock: system_runtime_unix_clock(),
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_locked_with_store_provider_and_account_provider<P, A>(
        store: facets_store::SqlcipherLocalUpdateStore,
        vault_provider: P,
        account_provider: A,
    ) -> Self
    where
        P: facets_crypto::VaultWrapProvider + 'static,
        A: crate::AccountVerificationProvider + 'static,
    {
        let vault_bootstrap_store = test_vault_bootstrap_store_for_main(&store);
        Self::from_bootstrap_config(RuntimeBootstrapConfig {
            main_store: MainStoreBootstrap::sqlcipher_fixture(store),
            vault_bootstrap_store,
            vault_provider: Box::new(vault_provider),
            account_provider: Arc::new(account_provider),
            identity_assertion_source: Arc::new(UnavailableRuntimeIdentityAssertionSource),
            cloud_session_refresher: Arc::new(UnavailableRuntimeCloudSessionRefresher),
            files_root: crate::default_files_root(),
            sync_outbox_claim_owner_id: DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID.to_string(),
            waits: Default::default(),
            unix_clock: system_runtime_unix_clock(),
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_locked_with_store_provider_account_provider_and_identity_assertion_source<
        P,
        A,
        I,
    >(
        store: facets_store::SqlcipherLocalUpdateStore,
        vault_provider: P,
        account_provider: A,
        identity_assertion_source: I,
    ) -> Self
    where
        P: facets_crypto::VaultWrapProvider + 'static,
        A: crate::AccountVerificationProvider + 'static,
        I: crate::RuntimeIdentityAssertionSource + 'static,
    {
        Self::test_fixture_locked_with_store_providers_identity_assertion_source_and_cloud_session_refresher(
            store,
            vault_provider,
            account_provider,
            identity_assertion_source,
            Arc::new(UnavailableRuntimeCloudSessionRefresher),
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_locked_with_store_providers_identity_assertion_source_and_cloud_session_refresher<
        P,
        A,
        I,
    >(
        store: facets_store::SqlcipherLocalUpdateStore,
        vault_provider: P,
        account_provider: A,
        identity_assertion_source: I,
        cloud_session_refresher: CloudSessionRefresherHandle,
    ) -> Self
    where
        P: facets_crypto::VaultWrapProvider + 'static,
        A: crate::AccountVerificationProvider + 'static,
        I: crate::RuntimeIdentityAssertionSource + 'static,
    {
        let vault_bootstrap_store = test_vault_bootstrap_store_for_main(&store);
        Self::from_bootstrap_config(RuntimeBootstrapConfig {
            main_store: MainStoreBootstrap::sqlcipher_fixture(store),
            vault_bootstrap_store,
            vault_provider: Box::new(vault_provider),
            account_provider: Arc::new(account_provider),
            identity_assertion_source: Arc::new(identity_assertion_source),
            cloud_session_refresher,
            files_root: crate::default_files_root(),
            sync_outbox_claim_owner_id: DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID.to_string(),
            waits: Default::default(),
            unix_clock: system_runtime_unix_clock(),
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_locked_with_persisted_store_and_provider<P>(
        path: impl Into<PathBuf>,
        vault_provider: P,
    ) -> Result<Self, crate::PersistedRuntimeBootstrapError>
    where
        P: facets_crypto::VaultWrapProvider + 'static,
    {
        let path = path.into();
        Self::locked_with_persisted_store_and_vault_provider(
            PersistedRuntimeBootstrapConfig {
                vault_bootstrap_store_path: test_bootstrap_store_path_for_main(&path),
                files_root: path.with_extension("files"),
                bootstrap_secret_port: Box::new(TestBootstrapSecretPort),
                store_path: path,
                identity_assertion_source: Arc::new(UnavailableRuntimeIdentityAssertionSource),
                unix_clock: system_runtime_unix_clock(),
            },
            Arc::new(crate::MockAccountVerificationProvider::default()),
            Arc::new(UnavailableRuntimeCloudSessionRefresher),
            Box::new(vault_provider),
        )
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_locked_with_persisted_store_provider_and_account_provider<P, A>(
        path: impl Into<PathBuf>,
        vault_provider: P,
        account_provider: A,
    ) -> Result<Self, crate::PersistedRuntimeBootstrapError>
    where
        P: facets_crypto::VaultWrapProvider + 'static,
        A: crate::AccountVerificationProvider + 'static,
    {
        let path = path.into();
        Self::locked_with_persisted_store_and_vault_provider(
            PersistedRuntimeBootstrapConfig {
                vault_bootstrap_store_path: test_bootstrap_store_path_for_main(&path),
                files_root: path.with_extension("files"),
                bootstrap_secret_port: Box::new(TestBootstrapSecretPort),
                store_path: path,
                identity_assertion_source: Arc::new(UnavailableRuntimeIdentityAssertionSource),
                unix_clock: system_runtime_unix_clock(),
            },
            Arc::new(account_provider),
            Arc::new(UnavailableRuntimeCloudSessionRefresher),
            Box::new(vault_provider),
        )
    }

    pub fn locked_with_persisted_store(
        config: PersistedRuntimeBootstrapConfig,
    ) -> Result<Self, crate::PersistedRuntimeBootstrapError> {
        let staging = crate::RuntimePlatformUnlockStaging::default();
        let vault_provider = Box::new(staging.vault_provider());
        let mut runtime = Self::locked_with_persisted_store_and_vault_provider(
            config,
            Arc::new(crate::RuntimeAccountVerificationProvider::default()),
            Arc::new(crate::cloud_session::RuntimeRelayCloudSessionRefresher),
            vault_provider,
        )?;
        runtime.platform_unlock_staging = staging;
        runtime
            .restore_bootstrap_provider_context()
            .map_err(|reason| {
                crate::PersistedRuntimeBootstrapError::ProviderContextUnavailable(reason)
            })?;
        Ok(runtime)
    }

    fn locked_with_persisted_store_and_vault_provider(
        config: PersistedRuntimeBootstrapConfig,
        account_provider: AccountProviderHandle,
        cloud_session_refresher: CloudSessionRefresherHandle,
        vault_provider: Box<dyn facets_crypto::VaultWrapProvider>,
    ) -> Result<Self, crate::PersistedRuntimeBootstrapError> {
        let start_over =
            crate::bootstrap::vault_bootstrap_secret::finish_requested_start_over(&config).err();
        let local_vault = config.local_vault();
        let mut bootstrap_secret =
            crate::bootstrap::vault_bootstrap_secret::resolve_vault_bootstrap_secret(
                config.bootstrap_secret_port.as_ref(),
                &config.store_path,
                &config.vault_bootstrap_store_path,
            )?;
        let main_store_exists = config.store_path.exists();
        let bootstrap_store_exists = config.vault_bootstrap_store_path.exists();
        let main_store_locator = config
            .store_path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.trim().is_empty())
            .ok_or(facets_store::StoreError::InvalidVaultAuthorityState {
                cause: facets_store::StoreVaultAuthorityCause::Direct,
            })?
            .to_string();
        let bootstrap_config = facets_store::SqlcipherVaultBootstrapStoreConfig::new(
            config.vault_bootstrap_store_path.clone(),
            SqlcipherDatabaseKey::from_passphrase(std::mem::take(&mut *bootstrap_secret)),
        );
        let mut vault_bootstrap_store = if bootstrap_store_exists {
            facets_store::SqlcipherVaultBootstrapStore::open_existing(bootstrap_config).map_err(
                |error| match error {
                    facets_store::StoreError::InvalidEncryptionKey => {
                        crate::PersistedRuntimeBootstrapError::BootstrapSecretMismatch
                    }
                    error => error.into(),
                },
            )?
        } else {
            facets_store::SqlcipherVaultBootstrapStore::create_new(bootstrap_config)?
        };
        crate::files::FilesRuntime::remove_plaintext_residue_at_startup(&config.files_root);
        facets_store::VaultBootstrapAuthorityStore::initialize_vault_bootstrap_profile(
            &mut vault_bootstrap_store,
            facets_store::NewVaultBootstrapProfile { main_store_locator },
        )?;
        let interrupted_bootstrap = vault_bootstrap_store.interrupted_bootstrap_requires_reset()?;
        if interrupted_bootstrap {
            facets_store::remove_sqlite_database_files(&config.store_path)
                .map_err(|error| crate::PersistedRuntimeBootstrapError::store_open_failed_with_diagnostic(facets_store::StoreError::StoreUnavailable { cause: facets_store::StoreUnavailableCause::Direct, prior_cause: None }, crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_INTERRUPTED_DATABASE_REMOVE, crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error)))?;
            if !facets_store::VaultBootstrapAuthorityStore::reset_interrupted_bootstrap(
                &mut vault_bootstrap_store,
            )? {
                return Err(facets_store::StoreError::InvalidVaultAuthorityState {
                    cause: facets_store::StoreVaultAuthorityCause::Direct,
                }
                .into());
            }
        }
        facets_store::VaultBootstrapAuthorityStore::discard_unapplied_vault_bootstrap_transfer(
            &mut vault_bootstrap_store,
        )?;
        facets_store::VaultBootstrapAuthorityStore::finalize_applied_vault_bootstrap_manifest(
            &mut vault_bootstrap_store,
        )?;
        let profile = facets_store::VaultBootstrapAuthorityStore::load_vault_bootstrap_profile(
            &mut vault_bootstrap_store,
        )?
        .ok_or(facets_store::StoreError::InvalidVaultAuthorityState {
            cause: facets_store::StoreVaultAuthorityCause::Direct,
        })?;
        if (main_store_exists
            && !interrupted_bootstrap
            && profile.lifecycle == facets_store::VaultBootstrapLifecycle::Uninitialized)
            || (!main_store_exists
                && profile.lifecycle == facets_store::VaultBootstrapLifecycle::TransferPending)
        {
            return Err(facets_store::StoreError::InvalidVaultAuthorityState {
                cause: facets_store::StoreVaultAuthorityCause::Direct,
            }
            .into());
        }
        let opener = facets_store::SqlcipherLocalStoreOpener::new(config.store_path);
        let mut runtime = Self::from_bootstrap_config(RuntimeBootstrapConfig {
            main_store: MainStoreBootstrap::Deferred(opener),
            vault_bootstrap_store: Box::new(vault_bootstrap_store),
            vault_provider,
            account_provider,
            identity_assertion_source: config.identity_assertion_source,
            cloud_session_refresher,
            files_root: config.files_root,
            sync_outbox_claim_owner_id: DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID.to_string(),
            waits: Default::default(),
            unix_clock: config.unix_clock,
        });
        runtime.device_secret_port = Some(Arc::from(config.bootstrap_secret_port));
        runtime.local_vault = Some(local_vault);
        if let Some(error) = start_over {
            error.record_local_cause(&runtime.runtime_diagnostics_recorder());
        }
        Ok(runtime)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_locked_with_store_provider_account_provider_and_files_root<P, A>(
        store: facets_store::SqlcipherLocalUpdateStore,
        vault_provider: P,
        account_provider: A,
        files_root: impl Into<PathBuf>,
    ) -> Self
    where
        P: facets_crypto::VaultWrapProvider + 'static,
        A: crate::AccountVerificationProvider + 'static,
    {
        let vault_bootstrap_store = test_vault_bootstrap_store_for_main(&store);
        Self::from_bootstrap_config(RuntimeBootstrapConfig {
            main_store: MainStoreBootstrap::sqlcipher_fixture(store),
            vault_bootstrap_store,
            vault_provider: Box::new(vault_provider),
            account_provider: Arc::new(account_provider),
            identity_assertion_source: Arc::new(UnavailableRuntimeIdentityAssertionSource),
            cloud_session_refresher: Arc::new(UnavailableRuntimeCloudSessionRefresher),
            files_root: files_root.into(),
            sync_outbox_claim_owner_id: DEFAULT_SYNC_OUTBOX_CLAIM_OWNER_ID.to_string(),
            waits: Default::default(),
            unix_clock: system_runtime_unix_clock(),
        })
    }

    pub fn main_store_is_open(&self) -> bool {
        self.store.is_unlocked()
    }
}

#[cfg(any(test, feature = "test-support"))]
const TEST_VAULT_BOOTSTRAP_STORE_PASSPHRASE: &str =
    "facets-runtime persisted authority test key-bootstrap";

#[cfg(any(test, feature = "test-support"))]
pub(crate) struct TestBootstrapSecretPort;

#[cfg(any(test, feature = "test-support"))]
impl crate::RuntimeBootstrapSecretPort for TestBootstrapSecretPort {
    fn load(
        &self,
        slot: crate::RuntimeBootstrapSecretSlot,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, crate::RuntimeBootstrapSecretPortFailure> {
        Ok(
            (slot == crate::RuntimeBootstrapSecretSlot::VaultBootstrapStore)
                .then(|| Zeroizing::new(TEST_VAULT_BOOTSTRAP_STORE_PASSPHRASE.as_bytes().to_vec())),
        )
    }

    fn add_if_absent(
        &self,
        _slot: crate::RuntimeBootstrapSecretSlot,
        _secret: Zeroizing<Vec<u8>>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, crate::RuntimeBootstrapSecretPortFailure> {
        Ok(None)
    }

    fn delete(
        &self,
        _slot: crate::RuntimeBootstrapSecretSlot,
    ) -> Result<(), crate::RuntimeBootstrapSecretPortFailure> {
        Ok(())
    }
}

#[cfg(any(test, feature = "test-support"))]
pub(crate) fn test_vault_bootstrap_store_for_main(
    main_store: &facets_store::SqlcipherLocalUpdateStore,
) -> Box<dyn facets_store::VaultBootstrapAuthorityStore> {
    let main_path = main_store.database_path_for_testing();
    let bootstrap_path = test_bootstrap_store_path_for_main(main_path);
    let bootstrap_config = facets_store::SqlcipherVaultBootstrapStoreConfig::new(
        &bootstrap_path,
        SqlcipherDatabaseKey::from_passphrase(TEST_VAULT_BOOTSTRAP_STORE_PASSPHRASE),
    )
    .without_process_lock_for_tests();
    let mut store = if bootstrap_path.is_file() {
        facets_store::SqlcipherVaultBootstrapStore::open_existing(bootstrap_config)
    } else {
        facets_store::SqlcipherVaultBootstrapStore::create_new(bootstrap_config)
    }
    .expect("SQLCipher bootstrap test store should open or initialize");
    facets_store::VaultBootstrapAuthorityStore::initialize_vault_bootstrap_profile(
        &mut store,
        facets_store::NewVaultBootstrapProfile {
            main_store_locator: main_path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("SQLCipher test store should have a UTF-8 filename")
                .to_string(),
        },
    )
    .expect("SQLCipher bootstrap test profile should initialize");
    Box::new(store)
}

#[cfg(any(test, feature = "test-support"))]
fn test_bootstrap_store_path_for_main(main_path: &std::path::Path) -> PathBuf {
    let mut file_name = main_path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_else(|| "facets-runtime-test-main".into());
    file_name.push(".bootstrap.sqlcipher");
    main_path.with_file_name(file_name)
}

#[cfg(test)]
#[path = "config/tests"]
mod tests {
    use super::*;

    #[path = "vault_bootstrap_secret.rs"]
    mod vault_bootstrap_secret;
    use facets_crypto::PlatformUnlockVaultProvider;

    fn persisted_onboarding_provider(
        seed_byte: u8,
    ) -> (
        PlatformUnlockVaultProvider<crate::ScriptedPlatformUnlockKey>,
        crate::ScriptedPlatformUnlockKey,
    ) {
        let source = crate::ScriptedPlatformUnlockKey::new(seed_byte);
        let provider = source.vault_provider();
        (provider, source)
    }

    fn leave_interrupted_onboarding(db_path: &std::path::Path, seed_byte: u8) {
        let (provider, source) = persisted_onboarding_provider(seed_byte);
        let runtime =
            FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(db_path, provider)
                .expect("persisted runtime should open");
        assert_eq!(
            runtime.account().begin_local_account_bootstrap().status,
            crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied
        );
        assert_eq!(
            runtime
                .account()
                .complete_local_account_unlock_key_binding_with_created_key(source.created_key())
                .status,
            crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied
        );
        assert!(runtime.store.connection_installed_for_test());
        assert!(runtime
            .store
            .main_store_handle_lock()
            .expect("unlocked main store should open")
            .load_any_local_account_bootstrap_record()
            .expect("account bootstrap record should load")
            .is_some());
    }

    fn assert_clean_first_run(runtime: &FacetsRuntime, db_path: &std::path::Path) {
        assert_eq!(runtime.authority.state(), LocalRuntimeState::Locked);
        assert!(runtime
            .account()
            .query_account_bootstrap()
            .expect("the account bootstrap record should be readable")
            .is_none());
        assert!(
            !db_path.exists(),
            "discarding interrupted onboarding must remove the partial main store"
        );
        let profile = runtime
            .vault_bootstrap_store
            .lock()
            .expect("bootstrap store should lock")
            .load_vault_bootstrap_profile()
            .expect("bootstrap profile should load")
            .expect("bootstrap profile should exist");
        assert_eq!(
            profile.lifecycle,
            facets_store::VaultBootstrapLifecycle::Uninitialized
        );
        assert_eq!(profile.committed_generation, 0);
        assert_eq!(profile.pending_generation, None);
    }

    fn sqlite_sidecar_path(path: &std::path::Path, suffix: &str) -> PathBuf {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        PathBuf::from(name)
    }

    #[test]
    fn persisted_runtime_start_does_not_create_or_open_the_main_store() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let db_path = temp_dir.path().join("facets-runtime-bootstrap.sqlcipher");

        let runtime = FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
            &db_path,
            facets_crypto::TestVaultProvider::default(),
        )
        .expect("persisted runtime bootstrap should initialize");
        assert!(
            !runtime.store.connection_installed_for_test(),
            "locked startup must own no main-store connection"
        );
        assert_eq!(runtime.store.install_count_for_test(), 0);
        drop(runtime);

        let reopened = FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
            &db_path,
            facets_crypto::TestVaultProvider::default(),
        )
        .expect("persisted runtime bootstrap should initialize again");
        drop(reopened);

        assert!(
            !db_path.exists(),
            "locked process start must not create or open the main store"
        );
    }

    #[test]
    fn persisted_runtime_rejects_unpaired_main_and_bootstrap_store_files() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let main_path = temp_dir.path().join("facets-main.sqlcipher");
        let bootstrap_path = test_bootstrap_store_path_for_main(&main_path);
        std::fs::write(&main_path, b"existing-main-store").expect("main store marker should write");
        assert!(
            FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
                &main_path,
                facets_crypto::TestVaultProvider::default(),
            )
            .is_err()
        );

        std::fs::remove_file(&main_path).expect("main store marker should remove");
        std::fs::write(&bootstrap_path, b"existing-bootstrap-store")
            .expect("bootstrap store marker should write");
        assert!(
            FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
                &main_path,
                facets_crypto::TestVaultProvider::default(),
            )
            .is_err()
        );
        assert!(
            !main_path.exists(),
            "bootstrap-without-main must not create an empty main store"
        );
    }

    #[test]
    fn persisted_interrupted_onboarding_is_discarded_and_restarts_as_first_run() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let db_path = temp_dir
            .path()
            .join("facets-interrupted-onboarding.sqlcipher");
        leave_interrupted_onboarding(&db_path, 73);

        let (reopened_provider, _) = persisted_onboarding_provider(73);
        let reopened = FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
            &db_path,
            reopened_provider,
        )
        .expect("interrupted onboarding should reset to first run");
        assert_clean_first_run(&reopened, &db_path);
    }

    #[test]
    fn interrupted_onboarding_cleanup_retries_after_file_deletion_failure() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let db_path = temp_dir
            .path()
            .join("facets-interrupted-cleanup-retry.sqlcipher");
        leave_interrupted_onboarding(&db_path, 74);

        let wal_path = sqlite_sidecar_path(&db_path, "-wal");
        assert!(
            !wal_path.exists(),
            "closed fixture should not retain an actual WAL"
        );
        std::fs::create_dir(&wal_path).expect("directory should force WAL deletion failure");
        let (first_retry_provider, _) = persisted_onboarding_provider(74);
        let error = match FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
            &db_path,
            first_retry_provider,
        ) {
            Ok(_) => panic!("failed cleanup must keep startup unavailable"),
            Err(error) => error,
        };
        assert!(matches!(error, crate::PersistedRuntimeBootstrapError::StoreOpenFailed { error: facets_store::StoreError::StoreUnavailable { .. }, diagnostic: Some((crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_INTERRUPTED_DATABASE_REMOVE, _)) }));
        assert!(
            !db_path.exists(),
            "cleanup may remove the base before encountering a failing sidecar"
        );

        std::fs::remove_dir(&wal_path).expect("failing sidecar fixture should remove");
        let (second_retry_provider, _) = persisted_onboarding_provider(74);
        let reopened = FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
            &db_path,
            second_retry_provider,
        )
        .expect("restart should retry cleanup before resetting bootstrap authority");
        assert_clean_first_run(&reopened, &db_path);
    }

    #[test]
    fn pre_root_onboarding_session_dies_with_process_and_restarts_cleanly() {
        let temp_dir = tempfile::tempdir().expect("temp dir should create");
        let db_path = temp_dir.path().join("facets-pre-root-session.sqlcipher");
        let runtime = FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
            &db_path,
            facets_crypto::TestVaultProvider::default(),
        )
        .expect("persisted runtime should open");
        let profile = crate::RuntimeProfileRegistrationIntent {
            first_name: "Process".to_string(),
            last_name: "Local".to_string(),
            email: Some("process-local@example.com".to_string()),
            profile_picture_ref: Some("profile-test://process-local".to_string()),
        };

        assert_eq!(
            runtime
                .account()
                .begin_local_account_bootstrap_with_profile(Some(&profile))
                .status,
            crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied
        );
        let live_session = runtime
            .account()
            .query_account_bootstrap_record()
            .expect("the account bootstrap record should be readable")
            .expect("live process should expose its onboarding session");
        assert_eq!(
            live_session.profile_email.as_deref(),
            Some("process-local@example.com")
        );
        assert!(
            !db_path.exists(),
            "pre-root onboarding must not create the main store"
        );
        drop(runtime);

        let reopened = FacetsRuntime::test_fixture_locked_with_persisted_store_and_provider(
            &db_path,
            facets_crypto::TestVaultProvider::default(),
        )
        .expect("runtime should restart without the process-local session");
        assert_eq!(reopened.authority.state(), LocalRuntimeState::Locked);
        assert!(
            reopened
                .account()
                .query_account_bootstrap_record()
                .expect("the account bootstrap record should be readable")
                .is_none(),
            "a pre-root onboarding session must not survive process restart"
        );
        assert!(
            !db_path.exists(),
            "restart of pre-root onboarding must leave the main store absent"
        );
        let bootstrap_profile = reopened
            .vault_bootstrap_store
            .lock()
            .expect("bootstrap store should lock")
            .load_vault_bootstrap_profile()
            .expect("bootstrap profile should load")
            .expect("bootstrap profile should exist");
        assert_eq!(
            bootstrap_profile.lifecycle,
            facets_store::VaultBootstrapLifecycle::Uninitialized
        );
        assert_eq!(bootstrap_profile.committed_generation, 0);
        assert_eq!(bootstrap_profile.pending_generation, None);
        assert_eq!(
            reopened.account().begin_local_account_bootstrap().status,
            crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied,
            "startup must return to a clean first-run state"
        );
    }
}
