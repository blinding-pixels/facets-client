use crate::StoreError;
use crate::{
    NewVaultBootstrapManifest, NewVaultBootstrapProfile, StoredVaultBootstrapManifest,
    StoredVaultBootstrapProfile,
};

pub trait VaultBootstrapAuthorityStore: Send {
    fn initialize_vault_bootstrap_profile(
        &mut self,
        profile: NewVaultBootstrapProfile,
    ) -> Result<StoredVaultBootstrapProfile, StoreError>;

    fn load_vault_bootstrap_profile(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapProfile>, StoreError>;

    fn stage_vault_bootstrap_manifest(
        &mut self,
        manifest: NewVaultBootstrapManifest,
    ) -> Result<StoredVaultBootstrapManifest, StoreError>;

    fn load_committed_vault_bootstrap_manifest(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapManifest>, StoreError>;

    fn load_pending_vault_bootstrap_manifest(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapManifest>, StoreError>;

    fn mark_pending_vault_bootstrap_manifest_main_store_applied(
        &mut self,
        generation: u64,
    ) -> Result<(), StoreError>;

    fn commit_vault_bootstrap_manifest(
        &mut self,
        generation: u64,
    ) -> Result<StoredVaultBootstrapManifest, StoreError>;

    fn reset_interrupted_bootstrap(&mut self) -> Result<bool, StoreError>;

    fn begin_vault_bootstrap_transfer(&mut self) -> Result<(), StoreError>;

    fn discard_unapplied_vault_bootstrap_transfer(&mut self) -> Result<bool, StoreError>;

    fn finalize_applied_vault_bootstrap_manifest(&mut self) -> Result<bool, StoreError>;

    fn discard_unapplied_vault_bootstrap_manifest(
        &mut self,
        generation: u64,
    ) -> Result<(), StoreError>;

    fn keep_recovery_published_identity_assertion(
        &mut self,
        account_subject: &str,
        assertion_bytes: Option<&[u8]>,
    ) -> Result<(), StoreError>;

    fn load_recovery_published_identity_assertion(
        &mut self,
        account_subject: &str,
    ) -> Result<Option<Vec<u8>>, StoreError>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct UnavailableVaultBootstrapAuthorityStore;

impl VaultBootstrapAuthorityStore for UnavailableVaultBootstrapAuthorityStore {
    fn initialize_vault_bootstrap_profile(
        &mut self,
        _profile: NewVaultBootstrapProfile,
    ) -> Result<StoredVaultBootstrapProfile, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn load_vault_bootstrap_profile(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapProfile>, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn stage_vault_bootstrap_manifest(
        &mut self,
        _manifest: NewVaultBootstrapManifest,
    ) -> Result<StoredVaultBootstrapManifest, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn load_committed_vault_bootstrap_manifest(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapManifest>, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn load_pending_vault_bootstrap_manifest(
        &mut self,
    ) -> Result<Option<StoredVaultBootstrapManifest>, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn mark_pending_vault_bootstrap_manifest_main_store_applied(
        &mut self,
        _generation: u64,
    ) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn commit_vault_bootstrap_manifest(
        &mut self,
        _generation: u64,
    ) -> Result<StoredVaultBootstrapManifest, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn reset_interrupted_bootstrap(&mut self) -> Result<bool, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn begin_vault_bootstrap_transfer(&mut self) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn discard_unapplied_vault_bootstrap_transfer(&mut self) -> Result<bool, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn finalize_applied_vault_bootstrap_manifest(&mut self) -> Result<bool, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn discard_unapplied_vault_bootstrap_manifest(
        &mut self,
        _generation: u64,
    ) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn keep_recovery_published_identity_assertion(
        &mut self,
        _account_subject: &str,
        _assertion_bytes: Option<&[u8]>,
    ) -> Result<(), StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }

    fn load_recovery_published_identity_assertion(
        &mut self,
        _account_subject: &str,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        Err(StoreError::StoreUnavailable {
            cause: crate::StoreUnavailableCause::Direct,
            prior_cause: None,
        })
    }
}
