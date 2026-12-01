use facets_crypto::{
    PlatformUnlockDerivation, PlatformUnlockKeyCreation, PlatformUnlockMaterialSource,
    PlatformUnlockPeer, PlatformUnlockProviderConfig, PlatformUnlockSecret,
    PlatformUnlockVaultProvider, VaultDenialCategory, VaultProviderFailure,
};
use std::sync::{Arc, Mutex, PoisonError};

#[derive(Default)]
pub struct RuntimePlatformUnlockStaging {
    staged: Arc<RuntimePlatformUnlockStagedMaterial>,
}

#[derive(Default)]
struct RuntimePlatformUnlockStagedMaterial {
    created_key: Mutex<Option<PlatformUnlockKeyCreation>>,
    unwrap: Mutex<Option<PlatformUnlockDerivation>>,
}

struct StagingEviction<'a>(&'a RuntimePlatformUnlockStaging);

impl Drop for StagingEviction<'_> {
    fn drop(&mut self) {
        self.0.evict();
    }
}

impl RuntimePlatformUnlockStaging {
    pub fn with_unwrap<T>(
        &self,
        derivation: PlatformUnlockDerivation,
        action: impl FnOnce() -> T,
    ) -> Result<T, VaultProviderFailure> {
        *self.staged.unwrap.lock().map_err(|poisoned| {
            staging_unavailable(
                poisoned,
                facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStageUnwrapPoisoned,
            )
        })? = Some(derivation);
        let _eviction = StagingEviction(self);
        Ok(action())
    }

    pub(crate) fn with_created_key<T>(
        &self,
        created_key: PlatformUnlockKeyCreation,
        action: impl FnOnce() -> T,
    ) -> Result<T, VaultProviderFailure> {
        *self.staged.created_key.lock().map_err(|poisoned| {
            staging_unavailable(
                poisoned,
                facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStageCreatedKeyPoisoned,
            )
        })? = Some(created_key);
        let _eviction = StagingEviction(self);
        Ok(action())
    }

    fn evict(&self) {
        drop(
            self.staged
                .unwrap
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
        drop(
            self.staged
                .created_key
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .take(),
        );
    }

    pub fn vault_provider(&self) -> PlatformUnlockVaultProvider<Self> {
        PlatformUnlockVaultProvider::new(
            PlatformUnlockProviderConfig::new(Arc::from(""), Arc::from("")),
            Self {
                staged: Arc::clone(&self.staged),
            },
        )
    }
}

fn staging_unavailable<T>(
    poisoned: PoisonError<T>,
    diagnostic: facets_crypto::VaultProviderDiagnosticClass,
) -> VaultProviderFailure {
    drop(poisoned.into_inner());
    VaultProviderFailure::new(VaultDenialCategory::ProviderUnavailable, diagnostic)
}

impl PlatformUnlockMaterialSource for RuntimePlatformUnlockStaging {
    fn created_platform_unlock_key(
        &self,
    ) -> Result<PlatformUnlockKeyCreation, VaultProviderFailure> {
        self.staged
            .created_key
            .lock()
            .map_err(|poisoned| staging_unavailable(poisoned, facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockTakeCreatedKeyPoisoned))?
            .take()
            .ok_or_else(|| {
                VaultProviderFailure::new(
                    VaultDenialCategory::PlatformUnlockRequired,
                    facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockKeyRequired,
                )
            })
    }

    fn platform_unlock_secret(
        &self,
        peer: &PlatformUnlockPeer,
    ) -> Result<PlatformUnlockSecret, VaultProviderFailure> {
        let mut staged = self.staged.unwrap.lock().map_err(|poisoned| {
            staging_unavailable(
                poisoned,
                facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockTakeUnwrapPoisoned,
            )
        })?;
        match staged.take() {
            Some(derivation) if derivation.peer() == peer => Ok(derivation.into_secret()),
            Some(_) => Err(VaultProviderFailure::new(
                VaultDenialCategory::PlatformUnlockRequired,
                facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStagedPeerMismatch,
            )),
            None => Err(VaultProviderFailure::new(
                VaultDenialCategory::PlatformUnlockRequired,
                facets_crypto::VaultProviderDiagnosticClass::PlatformUnlockStagedDerivationMissing,
            )),
        }
    }
}
