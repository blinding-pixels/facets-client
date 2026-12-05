pub trait AccountRuntimeHost:
    crate::runtime_capabilities::RuntimeProviderAvailability
    + crate::runtime_capabilities::RuntimeOwnDeviceSignOutAccess
    + crate::runtime_capabilities::RuntimeAccountRecordSealing
    + Sync
{
    fn own_identity_assertion_bytes(
        &self,
        account_subject: &str,
    ) -> Result<
        Vec<u8>,
        facets_runtime_foundation::RuntimeIdentityAssertionPublicationError<
            facets_sync::RelayClientError,
        >,
    >;
    fn apply_bootstrap_unlock_outcome(
        &self,
        outcome: crate::SecurityUnlockOutcome,
        state_before: crate::runtime_foundation::command_status::LocalRuntimeState,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<(), crate::runtime_foundation::command_status::RuntimeCommandReport>;
    fn open_local_shell_for_completed_onboarding(
        &self,
    ) -> crate::runtime_foundation::command_status::RuntimeCommandReport;
    fn verify_link_countersignature(
        &self,
        pending: &facets_store::PendingLinkCountersignature,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass>;
    fn vault_unlock_with_platform_unlock_derivation(
        &self,
        derivation: facets_crypto::PlatformUnlockDerivation,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> crate::runtime_foundation::command_status::RuntimeCommandReport;
    fn background_enqueue_account_recovery_notification(
        &self,
        notification_id: String,
    ) -> Result<(), crate::BackgroundDenial>;
    fn ensure_cloud_session_request_fence_current(
        &self,
        fence: &facets_runtime_foundation::cloud_session::types::RuntimeCloudSessionRequestFence,
    ) -> Result<(), crate::RuntimeCloudSessionError>;
    fn configured_cloud_relay_config_with_fence(
        &self,
    ) -> impl std::future::Future<
        Output = Result<
            facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
            facets_runtime_foundation::RuntimeCloudRelayConfigError,
        >,
    > + Send;
    fn configured_account_recovery_relay_config(
        &self,
    ) -> Result<Option<facets_sync::RelayClientConfig>, facets_sync::RelayClientError>;
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError>;
    fn account_verify_recovery_phrase_with_committed_wrap(
        &self,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        words: facets_crypto::RecoveryPhraseWords,
    ) -> Result<(), facets_runtime_foundation::SecurityFailure>;
    fn account_recovery_phrase_public_key(
        &self,
        words: &facets_crypto::RecoveryPhraseWords,
    ) -> Result<
        [u8; facets_crypto::RECOVERY_PHRASE_PUBLIC_KEY_BYTES],
        facets_crypto::VaultProviderFailure,
    >;
    fn set_bootstrap_context(
        &self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<(), facets_runtime_foundation::SecurityFailure>;
    fn current_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, facets_runtime_foundation::SecurityFailure>;
    fn provision_vault_with_id(
        &self,
        store: &crate::LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        vault_id: String,
        context: facets_crypto::VaultProviderContext,
        main_store_access: &facets_runtime_foundation::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<crate::SecurityUnlockOutcome, facets_runtime_foundation::SecurityFailure>;
}
