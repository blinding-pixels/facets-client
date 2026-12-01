use crate::validation::required_text_is_invalid;
use crate::{
    validate_new_vault_account_binding, validate_new_vault_device_binding,
    validate_new_vault_metadata, validate_new_vault_session_checkpoint, NewVaultAuthorityBootstrap,
    StoreError,
};

pub(crate) fn validate_new_vault_authority_bootstrap(
    bootstrap: &NewVaultAuthorityBootstrap,
) -> Result<(), StoreError> {
    validate_new_vault_metadata(&bootstrap.metadata)?;
    validate_new_vault_account_binding(&bootstrap.account_binding)?;
    validate_new_vault_device_binding(&bootstrap.device_binding)?;
    validate_new_vault_session_checkpoint(&bootstrap.session_checkpoint)?;

    let vault_id = &bootstrap.metadata.vault_id;
    if bootstrap.bootstrap_manifest_generation == 0
        || required_text_is_invalid(&bootstrap.bootstrap_lineage_id)
        || bootstrap.account_binding.vault_id != *vault_id
        || bootstrap.device_binding.vault_id != *vault_id
        || bootstrap.session_checkpoint.vault_id != *vault_id
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }

    Ok(())
}
