use crate::PersistedRuntimeBootstrapConfig;
use facets_crypto::Zeroizing;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuntimeBootstrapSecretSlot {
    VaultBootstrapStore,
    BackgroundOpenKey,
    PushRegistration,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeBootstrapSecretPortFailure {
    pub diagnostic: crate::RuntimeDiagnosticErrorClass,
    pub operation: crate::RuntimeDiagnosticErrorClass,
}

pub trait RuntimeBootstrapSecretPort {
    fn load(
        &self,
        slot: RuntimeBootstrapSecretSlot,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, RuntimeBootstrapSecretPortFailure>;

    fn add_if_absent(
        &self,
        slot: RuntimeBootstrapSecretSlot,
        secret: Zeroizing<Vec<u8>>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, RuntimeBootstrapSecretPortFailure>;

    fn delete(
        &self,
        slot: RuntimeBootstrapSecretSlot,
    ) -> Result<(), RuntimeBootstrapSecretPortFailure>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PersistedRuntimeBootstrapError {
    StorePairInconsistent,
    StorePairChangedAfterSecret,
    BootstrapSecretMissing,
    MintedBootstrapSecretMissing,
    BootstrapSecretEmpty,
    BootstrapSecretMismatch,
    LocalVaultOpenable,
    BootstrapSecretUnavailable {
        diagnostic: crate::RuntimeDiagnosticErrorClass,
        operation: Option<crate::RuntimeDiagnosticErrorClass>,
    },
    StoreOpenFailed {
        error: facets_store::StoreError,
        diagnostic: Option<(
            crate::RuntimeDiagnosticErrorClass,
            crate::RuntimeDiagnosticErrorClass,
        )>,
    },
    ProviderContextUnavailable(crate::RuntimeDiagnosticErrorClass),
}

impl PersistedRuntimeBootstrapError {
    pub(crate) fn store_open_failed_with_diagnostic(
        error: facets_store::StoreError,
        operation: crate::RuntimeDiagnosticErrorClass,
        cause: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self::StoreOpenFailed {
            error,
            diagnostic: Some((operation, cause)),
        }
    }
    pub fn record_local_cause(&self, diagnostics: &crate::RuntimeDiagnosticsRecorder) {
        if let Self::StoreOpenFailed {
            diagnostic: Some((operation, cause)),
            ..
        } = self
        {
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::LOCAL_STORE,
                *operation,
                *cause,
                false,
            );
        }
    }
    pub fn operation(&self) -> Option<crate::RuntimeDiagnosticErrorClass> {
        match self {
            Self::BootstrapSecretUnavailable { operation, .. } => *operation,
            Self::StoreOpenFailed {
                diagnostic: Some((operation, _)),
                ..
            } => Some(*operation),
            Self::StorePairInconsistent
            | Self::StorePairChangedAfterSecret
            | Self::BootstrapSecretMissing
            | Self::MintedBootstrapSecretMissing
            | Self::BootstrapSecretEmpty
            | Self::BootstrapSecretMismatch
            | Self::LocalVaultOpenable
            | Self::StoreOpenFailed {
                diagnostic: None, ..
            }
            | Self::ProviderContextUnavailable(_) => None,
        }
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::StorePairInconsistent => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_STORE_PAIR_INCONSISTENT,
            Self::StorePairChangedAfterSecret => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_STORE_PAIR_CHANGED_AFTER_SECRET,
            Self::MintedBootstrapSecretMissing => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_MINTED_SECRET_MISSING,
            Self::BootstrapSecretEmpty => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_SECRET_EMPTY,
            Self::BootstrapSecretMissing => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_BOOTSTRAP_SECRET_MISSING,
            Self::BootstrapSecretMismatch => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_BOOTSTRAP_SECRET_MISMATCH,
            Self::LocalVaultOpenable => crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_LOCAL_VAULT_OPENABLE,
            Self::BootstrapSecretUnavailable { diagnostic: cause, .. } | Self::ProviderContextUnavailable(cause) => *cause,
            Self::StoreOpenFailed { diagnostic: Some((_, cause)), .. } => *cause,
            Self::StoreOpenFailed { error: error @ (facets_store::StoreError::StoreUnavailable { .. } | facets_store::StoreError::EncryptionUnavailable { .. } | facets_store::StoreError::SchemaMigrationHistoryInvalid { .. } | facets_store::StoreError::InvalidClerkKeyHistoryState { .. } | facets_store::StoreError::InvalidVaultAuthorityState { .. }), diagnostic: None } => crate::diagnostics::runtime_sync_store_error_class(error),
            Self::StoreOpenFailed { error, diagnostic: None } => crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(error),
        }
    }

    pub fn local_vault_kept_on_this_device(&self) -> bool {
        matches!(
            self,
            Self::BootstrapSecretMissing
                | Self::MintedBootstrapSecretMissing
                | Self::BootstrapSecretEmpty
                | Self::StorePairChangedAfterSecret
                | Self::BootstrapSecretMismatch
                | Self::StorePairInconsistent
        )
    }

    pub fn reason(&self) -> &'static str {
        match self {
            Self::StorePairInconsistent | Self::StorePairChangedAfterSecret => {
                "local-store-pair-inconsistent"
            }
            Self::BootstrapSecretMissing
            | Self::MintedBootstrapSecretMissing
            | Self::BootstrapSecretEmpty => "local-store-keychain-secret-missing",
            Self::BootstrapSecretMismatch => "local-store-keychain-secret-mismatch",
            Self::LocalVaultOpenable => "local-vault-openable",
            Self::BootstrapSecretUnavailable { diagnostic, .. }
                if diagnostic.keychain_locked_until_device_unlock() =>
            {
                "local-store-device-locked"
            }
            Self::BootstrapSecretUnavailable { .. } => "local-store-keychain-unavailable",
            Self::StoreOpenFailed { .. } | Self::ProviderContextUnavailable(_) => {
                "local-store-open-failed"
            }
        }
    }
}

impl From<facets_store::StoreError> for PersistedRuntimeBootstrapError {
    fn from(error: facets_store::StoreError) -> Self {
        Self::StoreOpenFailed {
            error,
            diagnostic: None,
        }
    }
}

impl From<RuntimeBootstrapSecretPortFailure> for PersistedRuntimeBootstrapError {
    fn from(failure: RuntimeBootstrapSecretPortFailure) -> Self {
        Self::BootstrapSecretUnavailable {
            diagnostic: failure.diagnostic,
            operation: Some(failure.operation),
        }
    }
}

fn stores_unpaired(store_path: &Path, vault_bootstrap_store_path: &Path) -> bool {
    store_path.exists() && !vault_bootstrap_store_path.exists()
}

pub(crate) fn resolve_vault_bootstrap_secret(
    port: &dyn RuntimeBootstrapSecretPort,
    store_path: &Path,
    vault_bootstrap_store_path: &Path,
) -> Result<Zeroizing<String>, PersistedRuntimeBootstrapError> {
    if stores_unpaired(store_path, vault_bootstrap_store_path) {
        return Err(PersistedRuntimeBootstrapError::StorePairInconsistent);
    }
    for (parent, site) in [
        (
            store_path.parent(),
            crate::IoFailureSite::BootstrapMainStoreParentCreate,
        ),
        (
            vault_bootstrap_store_path.parent(),
            crate::IoFailureSite::BootstrapVaultParentCreate,
        ),
    ]
    .into_iter()
    .filter_map(|(parent, site)| parent.map(|parent| (parent, site)))
    {
        std::fs::create_dir_all(parent).map_err(|error| {
            PersistedRuntimeBootstrapError::BootstrapSecretUnavailable {
                diagnostic: site.class(error.kind()),
                operation: None,
            }
        })?;
    }
    let secret = match load_canonical(port)? {
        Some(secret) => secret,
        None if vault_bootstrap_store_path.exists() => {
            return Err(PersistedRuntimeBootstrapError::BootstrapSecretMissing)
        }
        None => mint_canonical(port)?,
    };
    if stores_unpaired(store_path, vault_bootstrap_store_path) {
        return Err(PersistedRuntimeBootstrapError::StorePairChangedAfterSecret);
    }
    Ok(secret)
}

fn load_canonical(
    port: &dyn RuntimeBootstrapSecretPort,
) -> Result<Option<Zeroizing<String>>, PersistedRuntimeBootstrapError> {
    port.load(RuntimeBootstrapSecretSlot::VaultBootstrapStore)?
        .map(canonical_passphrase)
        .transpose()
}

fn mint_canonical(
    port: &dyn RuntimeBootstrapSecretPort,
) -> Result<Zeroizing<String>, PersistedRuntimeBootstrapError> {
    let minted = facets_crypto::generate_sqlcipher_bootstrap_passphrase();
    match port.add_if_absent(
        RuntimeBootstrapSecretSlot::VaultBootstrapStore,
        Zeroizing::new(minted.as_bytes().to_vec()),
    )? {
        Some(stored) => canonical_passphrase(stored),
        None => load_canonical(port)?
            .ok_or(PersistedRuntimeBootstrapError::MintedBootstrapSecretMissing),
    }
}

fn canonical_passphrase(
    secret: Zeroizing<Vec<u8>>,
) -> Result<Zeroizing<String>, PersistedRuntimeBootstrapError> {
    match std::str::from_utf8(&secret) {
        Ok(text) if !text.trim().is_empty() => Ok(Zeroizing::new(text.to_owned())),
        Ok(_) => Err(PersistedRuntimeBootstrapError::BootstrapSecretEmpty),
        Err(error) => Err(PersistedRuntimeBootstrapError::BootstrapSecretUnavailable {
            diagnostic: crate::RuntimeDiagnosticErrorClass::security_bootstrap_passphrase_utf8_diagnostic_class(error),
            operation: None,
        }),
    }
}

impl crate::FacetsRuntime {
    pub fn set_aside_kept_local_vault(
        config: PersistedRuntimeBootstrapConfig,
        kept_vaults_root: &Path,
    ) -> Result<std::path::PathBuf, PersistedRuntimeBootstrapError> {
        let port = config.bootstrap_secret_port.as_ref();
        let lease = facets_store::LocalVaultExclusiveLease::acquire(
            &config.store_path,
            &config.vault_bootstrap_store_path,
        )?;
        let refusal = kept_vault_refusal(
            port,
            &lease,
            &config.store_path,
            &config.vault_bootstrap_store_path,
        );
        if !refusal.local_vault_kept_on_this_device() {
            return Err(refusal);
        }
        port.delete(RuntimeBootstrapSecretSlot::BackgroundOpenKey)?;
        let destination = move_local_vault_aside(&config, kept_vaults_root)?;
        drop(lease);
        Ok(destination)
    }

    pub fn request_start_over(&self) -> crate::RuntimeCommandReport {
        let state = self.authority().state();
        let unavailable = |reason| crate::RuntimeCommandReport::unavailable(state, reason);
        match self.account().query_device_retirement() {
            Ok(Some(_)) => {}
            Ok(None) if state == crate::LocalRuntimeState::Locked => {
                return unavailable(crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_LOCKED)
            }
            Ok(None) => {
                return unavailable(
                    crate::RuntimeDiagnosticErrorClass::START_OVER_DEVICE_NOT_RETIRED,
                )
            }
            Err(report) => return report,
        }
        let Some(vault) = &self.local_vault else {
            return unavailable(crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE);
        };
        match vault.request_start_over() {
            Ok(()) => crate::RuntimeCommandReport::applied(state),
            Err(error) => {
                error.record_local_cause(&self.runtime_diagnostics_recorder());
                unavailable(error.diagnostic_class())
            }
        }
    }

    pub fn begin_kept_local_vault_transfer(
        config: PersistedRuntimeBootstrapConfig,
        kept_vaults_root: &Path,
    ) -> Result<(), PersistedRuntimeBootstrapError> {
        let port = config.bootstrap_secret_port.as_ref();
        let main_store_locator = config
            .store_path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.trim().is_empty())
            .ok_or(facets_store::StoreError::InvalidVaultAuthorityState {
                cause: facets_store::StoreVaultAuthorityCause::Direct,
            })?
            .to_string();
        let lease = facets_store::LocalVaultExclusiveLease::acquire(
            &config.store_path,
            &config.vault_bootstrap_store_path,
        )?;
        let refusal = kept_vault_refusal(
            port,
            &lease,
            &config.store_path,
            &config.vault_bootstrap_store_path,
        );
        if !refusal.local_vault_kept_on_this_device() {
            return Err(refusal);
        }
        if !config.store_path.exists() {
            return Err(PersistedRuntimeBootstrapError::StorePairInconsistent);
        }
        let kept_bootstrap =
            kept_vault_destination(&config.local_vault(), kept_vaults_root)?.join("vault");
        std::fs::create_dir_all(&kept_bootstrap).map_err(|error| {
            crate::PersistedRuntimeBootstrapError::store_open_failed_with_diagnostic(
                facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
                crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_TRANSFER_DIRECTORY_CREATE,
                crate::IoFailureSite::SecurityVaultRecoveryIo.class(error.kind()),
            )
        })?;
        for sidecar in ["", "-wal", "-shm", "-journal"] {
            let source = std::path::PathBuf::from(format!(
                "{}{sidecar}",
                config.vault_bootstrap_store_path.display()
            ));
            if source.exists() {
                std::fs::rename(
                    &source,
                    kept_bootstrap.join(source.file_name().ok_or(
                        facets_store::StoreError::InvalidVaultAuthorityState {
                            cause: facets_store::StoreVaultAuthorityCause::Direct,
                        },
                    )?),
                )
                .map_err(|error| crate::PersistedRuntimeBootstrapError::store_open_failed_with_diagnostic(facets_store::StoreError::StoreUnavailable { cause: facets_store::StoreUnavailableCause::Direct, prior_cause: None }, crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_TRANSFER_BOOTSTRAP_SIDECAR_MOVE, crate::IoFailureSite::SecurityVaultRecoveryIo.class(error.kind())))?;
            }
        }
        let secret = match load_canonical(port)? {
            Some(secret) => secret,
            None => mint_canonical(port)?,
        };
        let staging = std::path::PathBuf::from(format!(
            "{}.transfer",
            config.vault_bootstrap_store_path.display()
        ));
        for sidecar in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{sidecar}", staging.display()));
        }
        {
            let mut staged = facets_store::SqlcipherVaultBootstrapStore::create_new(
                facets_store::SqlcipherVaultBootstrapStoreConfig::new(
                    staging.clone(),
                    facets_crypto::SqlcipherDatabaseKey::from_passphrase(secret.to_string()),
                ),
            )?;
            facets_store::VaultBootstrapAuthorityStore::initialize_vault_bootstrap_profile(
                &mut staged,
                facets_store::NewVaultBootstrapProfile { main_store_locator },
            )?;
            facets_store::VaultBootstrapAuthorityStore::begin_vault_bootstrap_transfer(
                &mut staged,
            )?;
        }
        std::fs::rename(&staging, &config.vault_bootstrap_store_path).map_err(|error| {
            crate::PersistedRuntimeBootstrapError::store_open_failed_with_diagnostic(
                facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
                crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_TRANSFER_STAGING_INSTALL,
                crate::IoFailureSite::SecurityVaultRecoveryIo.class(error.kind()),
            )
        })?;
        drop(lease);
        Ok(())
    }
}

const VAULT_SIDECARS: [&str; 4] = ["-wal", "-shm", "-journal", ""];

#[derive(Debug, Clone)]
pub(crate) struct LocalVault {
    store_path: std::path::PathBuf,
    vault_bootstrap_store_path: std::path::PathBuf,
}

impl LocalVault {
    fn identity_file(&self) -> Option<&Path> {
        [&self.vault_bootstrap_store_path, &self.store_path]
            .into_iter()
            .find(|path| path.exists())
            .map(std::path::PathBuf::as_path)
    }

    fn header_salt(&self) -> Result<Option<String>, PersistedRuntimeBootstrapError> {
        let Some(identity) = self.identity_file() else {
            return Ok(None);
        };
        let mut header = [0_u8; 16];
        std::io::Read::read_exact(
            &mut std::fs::File::open(identity).map_err(vault_io(
                crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_OPEN,
            ))?,
            &mut header,
        )
        .map_err(vault_io(
            crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_KEPT_VAULT_HEADER_READ,
        ))?;
        Ok(Some(
            header.iter().map(|byte| format!("{byte:02x}")).collect(),
        ))
    }

    fn start_over_request(&self) -> std::path::PathBuf {
        suffixed(&self.store_path, ".start-over")
    }

    pub(crate) fn request_start_over(&self) -> Result<(), PersistedRuntimeBootstrapError> {
        let salt = self.header_salt()?.ok_or_else(vault_unavailable)?;
        let request = self.start_over_request();
        let staged = suffixed(&request, ".tmp");
        std::fs::write(&staged, salt)
            .and_then(|()| std::fs::rename(&staged, &request))
            .map_err(vault_io(
                crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_START_OVER_REQUEST_WRITE,
            ))
    }
}

impl PersistedRuntimeBootstrapConfig {
    pub(crate) fn local_vault(&self) -> LocalVault {
        LocalVault {
            store_path: self.store_path.clone(),
            vault_bootstrap_store_path: self.vault_bootstrap_store_path.clone(),
        }
    }

    pub fn kept_vaults_root(&self) -> Option<std::path::PathBuf> {
        self.vault_bootstrap_store_path
            .parent()
            .and_then(Path::parent)
            .map(|app_data| app_data.join("kept-vaults"))
    }
}

fn suffixed(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut suffixed = path.as_os_str().to_os_string();
    suffixed.push(suffix);
    suffixed.into()
}

fn vault_io(
    class: crate::RuntimeDiagnosticErrorClass,
) -> impl FnOnce(std::io::Error) -> PersistedRuntimeBootstrapError {
    move |error| {
        PersistedRuntimeBootstrapError::store_open_failed_with_diagnostic(
            facets_store::StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            },
            class,
            crate::IoFailureSite::SecurityVaultRecoveryIo.class(error.kind()),
        )
    }
}

fn vault_unavailable() -> PersistedRuntimeBootstrapError {
    facets_store::StoreError::StoreUnavailable {
        cause: facets_store::StoreUnavailableCause::Direct,
        prior_cause: None,
    }
    .into()
}

pub(crate) fn finish_requested_start_over(
    config: &PersistedRuntimeBootstrapConfig,
) -> Result<(), PersistedRuntimeBootstrapError> {
    let vault = config.local_vault();
    let request = vault.start_over_request();
    let named = match std::fs::read_to_string(&request) {
        Ok(named) => named,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(vault_io(
                crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_START_OVER_REQUEST_READ,
            )(error))
        }
    };
    if vault.header_salt()?.as_deref() == Some(named.trim()) {
        let kept_vaults_root = config.kept_vaults_root().ok_or_else(vault_unavailable)?;
        let lease = facets_store::LocalVaultExclusiveLease::acquire(
            &config.store_path,
            &config.vault_bootstrap_store_path,
        )?;
        config
            .bootstrap_secret_port
            .delete(RuntimeBootstrapSecretSlot::BackgroundOpenKey)?;
        move_local_vault_aside(config, &kept_vaults_root)?;
        drop(lease);
    }
    std::fs::remove_file(&request).map_err(vault_io(
        crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_START_OVER_REQUEST_REMOVE,
    ))
}

fn move_local_vault_aside(
    config: &PersistedRuntimeBootstrapConfig,
    kept_vaults_root: &Path,
) -> Result<std::path::PathBuf, PersistedRuntimeBootstrapError> {
    let destination = kept_vault_destination(&config.local_vault(), kept_vaults_root)?;
    let kept_vault = destination.join("vault");
    std::fs::create_dir_all(&kept_vault).map_err(vault_io(
        crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_SET_ASIDE_DIRECTORY_CREATE,
    ))?;
    let kept_files = destination.join("files");
    if config.files_root.exists() && !kept_files.exists() {
        std::fs::rename(&config.files_root, &kept_files).map_err(vault_io(
            crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_SET_ASIDE_FILES_MOVE,
        ))?;
    }
    for store in [&config.store_path, &config.vault_bootstrap_store_path] {
        for sidecar in VAULT_SIDECARS {
            let source = suffixed(store, sidecar);
            let Some(name) = source.file_name().filter(|_| source.exists()) else {
                continue;
            };
            std::fs::rename(&source, kept_vault.join(name)).map_err(vault_io(
                crate::RuntimeDiagnosticErrorClass::SECURITY_BOOTSTRAP_SET_ASIDE_VAULT_MOVE,
            ))?;
        }
    }
    Ok(destination)
}

fn kept_vault_destination(
    vault: &LocalVault,
    kept_vaults_root: &Path,
) -> Result<std::path::PathBuf, PersistedRuntimeBootstrapError> {
    let identity = vault
        .identity_file()
        .and_then(Path::file_name)
        .ok_or_else(vault_unavailable)?
        .to_owned();
    let salt = vault.header_salt()?.ok_or_else(vault_unavailable)?;
    (0..64)
        .map(|attempt| {
            kept_vaults_root.join(if attempt == 0 {
                format!("moved-vault-{salt}")
            } else {
                format!("moved-vault-{salt}-{attempt}")
            })
        })
        .find(|destination| !destination.join("vault").join(&identity).exists())
        .ok_or_else(vault_unavailable)
}

fn kept_vault_refusal(
    port: &dyn RuntimeBootstrapSecretPort,
    lease: &facets_store::LocalVaultExclusiveLease,
    store_path: &Path,
    vault_bootstrap_store_path: &Path,
) -> PersistedRuntimeBootstrapError {
    if !vault_bootstrap_store_path.exists() {
        return if store_path.exists() {
            PersistedRuntimeBootstrapError::StorePairInconsistent
        } else {
            PersistedRuntimeBootstrapError::LocalVaultOpenable
        };
    }
    match load_canonical(port) {
        Ok(Some(secret)) => match lease.open_vault_bootstrap_store(
            facets_crypto::SqlcipherDatabaseKey::from_passphrase(secret.as_str()),
        ) {
            Ok(_) => PersistedRuntimeBootstrapError::LocalVaultOpenable,
            Err(facets_store::StoreError::InvalidEncryptionKey) => {
                PersistedRuntimeBootstrapError::BootstrapSecretMismatch
            }
            Err(error) => error.into(),
        },
        Ok(None) => PersistedRuntimeBootstrapError::BootstrapSecretMissing,
        Err(error) => error,
    }
}

impl RuntimeBootstrapSecretSlot {
    pub fn bootstrap_secret_load_diagnostic_context(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::VaultBootstrapStore => {
                crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_SECRET_LOAD_CANONICAL
            }
            Self::BackgroundOpenKey => crate::RuntimeDiagnosticErrorClass::BACKGROUND_OPEN_KEY_LOAD,
            Self::PushRegistration => crate::RuntimeDiagnosticErrorClass::PUSH_REGISTRATION_LOAD,
        }
    }
    pub fn bootstrap_secret_add_diagnostic_context(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::VaultBootstrapStore => {
                crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_SECRET_ADD_CANONICAL
            }
            Self::BackgroundOpenKey => crate::RuntimeDiagnosticErrorClass::BACKGROUND_OPEN_KEY_ADD,
            Self::PushRegistration => crate::RuntimeDiagnosticErrorClass::PUSH_REGISTRATION_ADD,
        }
    }
    pub fn bootstrap_secret_delete_diagnostic_context(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::VaultBootstrapStore => {
                crate::RuntimeDiagnosticErrorClass::BOOTSTRAP_SECRET_DELETE_CANONICAL
            }
            Self::BackgroundOpenKey => {
                crate::RuntimeDiagnosticErrorClass::BACKGROUND_OPEN_KEY_DELETE
            }
            Self::PushRegistration => crate::RuntimeDiagnosticErrorClass::PUSH_REGISTRATION_DELETE,
        }
    }
}

const LOCAL_STORE_FILENAME: &str = concat!("facets-local-store.", "sql", "cipher");
const VAULT_BOOTSTRAP_STORE_FILENAME: &str = concat!("facets-vault-bootstrap.", "sql", "cipher");
const VAULT_BOOTSTRAP_KEYCHAIN_SERVICE: &str = "app.facets.bootstrap-store";
const VAULT_BOOTSTRAP_KEYCHAIN_ACCOUNT: &str = concat!("sql", "cipher-bootstrap-store");
const BACKGROUND_OPEN_KEYCHAIN_SERVICE: &str = "app.facets.background-open";
const BACKGROUND_OPEN_KEYCHAIN_ACCOUNT: &str = "background-open-key";
const PUSH_REGISTRATION_KEYCHAIN_SERVICE: &str = "app.facets.push-registration";
const PUSH_REGISTRATION_KEYCHAIN_ACCOUNT: &str = "push-registration";

pub fn device_vault_store_paths(app_data_dir: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let vault_dir = app_data_dir.join("vault");
    (
        vault_dir.join(LOCAL_STORE_FILENAME),
        vault_dir.join(VAULT_BOOTSTRAP_STORE_FILENAME),
    )
}

impl PersistedRuntimeBootstrapConfig {
    pub fn on_device(
        store_path: std::path::PathBuf,
        vault_bootstrap_store_path: std::path::PathBuf,
    ) -> Self {
        let secret_dir = vault_bootstrap_store_path
            .parent()
            .map(std::path::PathBuf::from)
            .unwrap_or_default();
        Self {
            store_path,
            vault_bootstrap_store_path,
            files_root: crate::default_files_root(),
            bootstrap_secret_port: Box::new(DeviceKeychainBootstrapSecretPort { secret_dir }),
            identity_assertion_source: std::sync::Arc::new(
                crate::UnavailableRuntimeIdentityAssertionSource,
            ),
            unix_clock: crate::system_runtime_unix_clock(),
        }
    }
}

struct DeviceKeychainBootstrapSecretPort {
    secret_dir: std::path::PathBuf,
}

impl DeviceKeychainBootstrapSecretPort {
    fn keychain_item(slot: RuntimeBootstrapSecretSlot) -> (&'static str, &'static str) {
        match slot {
            RuntimeBootstrapSecretSlot::VaultBootstrapStore => (
                VAULT_BOOTSTRAP_KEYCHAIN_SERVICE,
                VAULT_BOOTSTRAP_KEYCHAIN_ACCOUNT,
            ),
            RuntimeBootstrapSecretSlot::BackgroundOpenKey => (
                BACKGROUND_OPEN_KEYCHAIN_SERVICE,
                BACKGROUND_OPEN_KEYCHAIN_ACCOUNT,
            ),
            RuntimeBootstrapSecretSlot::PushRegistration => (
                PUSH_REGISTRATION_KEYCHAIN_SERVICE,
                PUSH_REGISTRATION_KEYCHAIN_ACCOUNT,
            ),
        }
    }
}

fn keychain_failure(
    operation: crate::RuntimeDiagnosticErrorClass,
    diagnostic: crate::RuntimeDiagnosticErrorClass,
) -> RuntimeBootstrapSecretPortFailure {
    RuntimeBootstrapSecretPortFailure {
        diagnostic,
        operation,
    }
}

impl RuntimeBootstrapSecretPort for DeviceKeychainBootstrapSecretPort {
    fn load(
        &self,
        slot: RuntimeBootstrapSecretSlot,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, RuntimeBootstrapSecretPortFailure> {
        let (service, account) = Self::keychain_item(slot);
        crate::platform::load_device_keychain_secret(&self.secret_dir, service, account).map_err(
            |diagnostic| {
                keychain_failure(slot.bootstrap_secret_load_diagnostic_context(), diagnostic)
            },
        )
    }

    fn add_if_absent(
        &self,
        slot: RuntimeBootstrapSecretSlot,
        secret: Zeroizing<Vec<u8>>,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, RuntimeBootstrapSecretPortFailure> {
        let (service, account) = Self::keychain_item(slot);
        crate::platform::add_device_keychain_secret_if_absent(
            &self.secret_dir,
            service,
            account,
            secret,
        )
        .map_err(|diagnostic| {
            keychain_failure(slot.bootstrap_secret_add_diagnostic_context(), diagnostic)
        })
    }

    fn delete(
        &self,
        slot: RuntimeBootstrapSecretSlot,
    ) -> Result<(), RuntimeBootstrapSecretPortFailure> {
        let (service, account) = Self::keychain_item(slot);
        crate::platform::delete_device_keychain_secret(&self.secret_dir, service, account).map_err(
            |diagnostic| {
                keychain_failure(
                    slot.bootstrap_secret_delete_diagnostic_context(),
                    diagnostic,
                )
            },
        )
    }
}
