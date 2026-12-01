use crate::runtime_capabilities::{RuntimeProviderAvailability, RuntimeSpaceAccess};

pub trait BackgroundRuntimeHost:
    RuntimeSpaceAccess + RuntimeProviderAvailability + crate::runtime_capabilities::RuntimeHostHandoff
{
    fn background_provider_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure>;
    fn background_grant_from_stored(
        &self,
        grant: facets_store::StoredSpaceGrantRecord,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::SecurityFailure,
    >;

    fn install_pending_notification_withdrawal(
        &self,
        withdraw: std::sync::Arc<dyn Fn() + Send + Sync>,
    );
}
