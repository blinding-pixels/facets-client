use crate::VaultRecoveryAuthorityReplacement;
use crate::{NewLocalAccountBootstrapRecord, NewSpaceGrantRecord, StoreError};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait MainStoreBootstrapTransitionStore: Send {
    fn save_account_bootstrap_manifest_transition(
        &mut self,
        vault_id: &str,
        expected_manifest_generation: u64,
        next_manifest_generation: u64,
        account_record: NewLocalAccountBootstrapRecord,
        expected_account_record: Option<&crate::StoredLocalAccountBootstrapRecord>,
    ) -> Result<(), StoreError>;

    fn save_recovered_unlock_key_bootstrap(
        &mut self,
        vault_id: &str,
        expected_manifest_generation: u64,
        next_manifest_generation: u64,
        paused_space_grants: Vec<NewSpaceGrantRecord>,
        account_record: NewLocalAccountBootstrapRecord,
        expected_account_record: Option<&crate::StoredLocalAccountBootstrapRecord>,
        authority_replacement: Option<VaultRecoveryAuthorityReplacement>,
    ) -> Result<(), StoreError>;
}
}
