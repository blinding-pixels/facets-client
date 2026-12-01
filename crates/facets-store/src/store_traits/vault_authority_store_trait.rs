use crate::StoreError;
use crate::{
    NewSpaceGrantRecord, NewVaultAccountBinding, NewVaultAuthorityBootstrap, NewVaultDeviceBinding,
    NewVaultMetadata, NewVaultSessionCheckpoint, StoredSpaceGrantRecord, StoredVaultAccountBinding,
    StoredVaultBootstrapManifestState, StoredVaultDeviceBinding, StoredVaultMetadata,
    StoredVaultSessionCheckpoint,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait VaultAuthorityStore: Send {
    fn save_vault_authority_bootstrap(
        &mut self,
        bootstrap: NewVaultAuthorityBootstrap,
    ) -> Result<(), StoreError>;

    fn save_vault_metadata(
        &mut self,
        metadata: NewVaultMetadata,
    ) -> Result<StoredVaultMetadata, StoreError>;

    fn load_vault_metadata(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultMetadata>, StoreError>;

    fn load_any_vault_metadata(&mut self) -> Result<Option<StoredVaultMetadata>, StoreError>;

    fn save_vault_account_binding(
        &mut self,
        binding: NewVaultAccountBinding,
    ) -> Result<StoredVaultAccountBinding, StoreError>;

    fn load_vault_account_binding(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultAccountBinding>, StoreError>;

    fn save_vault_device_binding(
        &mut self,
        binding: NewVaultDeviceBinding,
    ) -> Result<StoredVaultDeviceBinding, StoreError>;

    fn load_vault_device_binding(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultDeviceBinding>, StoreError>;

    fn load_vault_bootstrap_manifest_state(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultBootstrapManifestState>, StoreError>;

    fn advance_vault_bootstrap_manifest_generation(
        &mut self,
        vault_id: &str,
        expected_generation: u64,
        next_generation: u64,
    ) -> Result<StoredVaultBootstrapManifestState, StoreError>;

    fn save_space_grant_record(
        &mut self,
        grant: NewSpaceGrantRecord,
    ) -> Result<StoredSpaceGrantRecord, StoreError>;

    fn load_space_grant_record(
        &mut self,
        vault_id: &str,
        scope_id: & facets_sync :: ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredSpaceGrantRecord>, StoreError>;

    fn load_space_grant_records(
        &mut self,
        vault_id: &str,
    ) -> Result<Vec<StoredSpaceGrantRecord>, StoreError>;

    fn save_vault_session_checkpoint(
        &mut self,
        checkpoint: NewVaultSessionCheckpoint,
    ) -> Result<StoredVaultSessionCheckpoint, StoreError>;

    fn load_vault_session_checkpoint(
        &mut self,
        vault_id: &str,
    ) -> Result<Option<StoredVaultSessionCheckpoint>, StoreError>;
}
}
