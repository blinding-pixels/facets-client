pub trait CloudSessionRuntimeHost:
    crate::runtime_capabilities::RuntimeHostLocalRoot
    + crate::runtime_capabilities::RuntimeRemoteAccountAuthority
    + Sync
{
    fn current_local_device_id_for_state(
        &self,
        account_subject: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<String, crate::RuntimeStoreAccessError>;
    fn take_lock_renewal_permit(&self) -> bool;
    fn space_request_signer(&self) -> Option<facets_sync::SharedSpaceRequestSigner>;
    fn sync_link_challenge_matches_current_authority(
        &self,
        facets_account_id: &str,
        device_id: &str,
        account_public_key: &str,
    ) -> Result<bool, crate::runtime_foundation::command_status::RuntimeCommandReport>;
    fn sign_cloud_session_refresh_request(
        &self,
    ) -> Result<crate::RuntimeCloudSessionRefreshProof, crate::RuntimeCloudSessionError>;
}
