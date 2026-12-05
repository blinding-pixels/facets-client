use crate::{
    background::BackgroundKernel,
    cloud_session::CloudSessionAuthority,
    files::FilesRuntime,
    profile_avatar::ProfileAvatarRuntime,
    runtime_authority::InviteOrchestrationState,
    sync::{live::RuntimeLiveSyncSessionSlot, service_owner::SyncRuntime},
    SecurityEngine,
};
use facets_crypto::LocalRootSecret;
use facets_runtime_account::{OnboardingSessionRegistry, RecoveryPhraseSessionRegistry};
use facets_runtime_security_engine::ManualVerificationSessionRegistry;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

pub(crate) use facets_runtime_account::AccountProviderHandle;
pub(crate) use facets_runtime_foundation::{
    CloudSessionRefresherHandle, LocalStoreHandle, VaultBootstrapStoreHandle,
};
pub(crate) use facets_runtime_identity::IdentityAssertionSourceHandle;

pub struct FacetsRuntime {
    pub(crate) authority: Arc<crate::RuntimeAuthorityCore>,
    pub(crate) cloud_session_authority: Arc<CloudSessionAuthority>,
    pub(crate) live_sync_session: Arc<Mutex<RuntimeLiveSyncSessionSlot>>,
    pub(crate) host_vault_material: Arc<Mutex<Option<LocalRootSecret>>>,
    pub(crate) recovery_phrase_sessions: RecoveryPhraseSessionRegistry,
    pub(crate) onboarding_sessions: OnboardingSessionRegistry,
    pub(crate) sync_link_callback_proof: facets_runtime_account::SyncLinkCallbackProofSlot,
    pub(crate) device_link_sessions: facets_runtime_account::DeviceLinkSessions,
    pub(crate) manual_verification_sessions: ManualVerificationSessionRegistry,
    pub(crate) sync: SyncRuntime,
    pub(crate) sync_service_host: crate::SyncServiceHost,
    pub(crate) courier_dispatch:
        crate::sync::courier_startup_registry::CourierStartupRegistry<Self>,
    pub(crate) space_project_structure_mutation: super::OperationGate,
    pub(crate) operational_record_mutation: super::OperationGate,
    pub(crate) join_bundle_sends: crate::spaces::JoinBundleSends,
    pub(crate) document_join_publication_searches:
        crate::project_documents::DocumentJoinPublicationSearches,
    pub(crate) invite_orchestration: InviteOrchestrationState,
    pub(crate) diagnostics: Arc<crate::RuntimeDiagnosticsRecorder>,
    pub(crate) openmls_application_diagnostics:
        Mutex<crate::mls::application_diagnostics::OpenMlsApplicationDiagnosticObserver>,
    pub(crate) background_kernel: BackgroundKernel,
    pub(crate) document_search_reindex: crate::search::DocumentSearchReindexSchedule,
    pub(crate) security: Arc<SecurityEngine>,
    pub(crate) account_provider: AccountProviderHandle,
    pub(crate) platform_unlock_staging: crate::RuntimePlatformUnlockStaging,
    pub(crate) device_secret_port: Option<Arc<dyn crate::RuntimeBootstrapSecretPort + Send + Sync>>,
    pub(crate) local_vault: Option<crate::bootstrap::vault_bootstrap_secret::LocalVault>,
    pub(crate) identity_assertion_source: IdentityAssertionSourceHandle,
    pub(crate) unix_clock:
        facets_runtime_foundation::runtime_foundation::runtime_unix_clock::RuntimeUnixClockHandle,
    pub(crate) vault_bootstrap_store: VaultBootstrapStoreHandle,
    pub(crate) store: LocalStoreHandle,
    pub(crate) files: FilesRuntime,
    pub(crate) profile_avatar: ProfileAvatarRuntime,
}

impl Default for FacetsRuntime {
    fn default() -> Self {
        Self::unavailable()
    }
}

pub fn default_files_root() -> PathBuf {
    default_runtime_state_root().join("file-materialization")
}

fn default_runtime_state_root() -> PathBuf {
    crate::platform::platform_runtime_state_root()
        .unwrap_or_else(|| std::env::temp_dir().join("facets-runtime"))
}

impl FacetsRuntime {
    pub fn authority(&self) -> &crate::RuntimeAuthorityCore {
        &self.authority
    }
}
