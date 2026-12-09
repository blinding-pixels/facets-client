use crate::runtime_authority::{AuthorityChecksRuntimeHost, RuntimeAuthorityChecks};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub fn runtime_authority(&self) -> RuntimeAuthorityChecks<'_, Self> {
        RuntimeAuthorityChecks::new(
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            &self.vault_bootstrap_store,
            self,
        )
    }
}

impl AuthorityChecksRuntimeHost for FacetsRuntime {
    fn authority_checks_provider_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure> {
        self.security.current_context()
    }
    fn authority_checks_normalized_restore_phrase<W: AsRef<str>>(
        &self,
        words: &[(usize, W)],
    ) -> Result<facets_crypto::RecoveryPhraseWords, facets_crypto::VaultProviderFailure> {
        facets_runtime_account::normalized_restore_phrase(words)
    }
    fn authority_checks_recovery_bootstrap(
        &self,
        store: &crate::LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        provider: &facets_crypto::RecoveryPhraseVaultProvider,
        access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<(), crate::SecurityFailure> {
        self.security
            .validate_recovery_bootstrap(store, bootstrap_store, provider, access)
    }
    fn authority_checks_space_grant_from_stored(
        &self,
        stored: facets_store::StoredSpaceGrantRecord,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::SecurityFailure,
    > {
        facets_runtime_security_engine::runtime_grant_from_stored(stored)
    }
    fn authority_checks_keying_epoch_alignment(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), facets_store::StoreError> {
        crate::validate_persisted_sync_keying_epoch_alignment(
            store,
            scope_id,
            stream_id,
            accepted_epoch,
        )
    }

    fn ensure_active_space_capability(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeSyncStartError> {
        self.ensure_active_space_capability(scope_id, stream_id, accepted_epoch)
    }
    fn restore_bootstrap_provider_context(&self) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.restore_bootstrap_provider_context()
    }
    fn background_enqueue_product_notification(
        &self,
        notification_id: String,
        space_id: Option<facets_sync::SpaceId>,
        route_path: Option<String>,
        title: String,
        body: String,
        invite_details: Option<crate::background::InviteHomeNotificationDetails>,
    ) -> Result<(), crate::BackgroundDenial> {
        self.background().background_enqueue_product_notification(
            notification_id,
            space_id,
            route_path,
            title,
            body,
            invite_details,
        )
    }
    fn authority_checks_member_presentation(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &facets_runtime_foundation::RuntimeAccountBinding,
        member: &facets_store::StoredSpaceMemberAuthorityRecord,
    ) -> Result<
        facets_runtime_foundation::runtime_foundation::member_presentation_contracts::MemberPresentation,
        facets_store::StoreError,
    >{
        crate::identity::member_presentation::member_presentation(store, binding, member)
    }
}
