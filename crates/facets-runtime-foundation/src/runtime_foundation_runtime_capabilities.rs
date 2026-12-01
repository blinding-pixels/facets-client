#[path = "runtime_capabilities/relay_access_contracts.rs"]
mod relay_access_contracts;
#[path = "runtime_capabilities/sync_progress_reporting_access.rs"]
mod sync_progress_reporting_access;
pub use sync_progress_reporting_access::{
    RuntimeReceivedSpaceUpdates, RuntimeRemoteChangePresentation,
    RuntimeSyncProgressReportingAccess,
};

#[path = "runtime_capabilities/space_access.rs"]
mod space_access;
pub use space_access::{RuntimeSpaceAccess, RuntimeSpaceAuthorityGuard};

pub use relay_access_contracts::RuntimeRemoteAccountAuthority;

pub use relay_access_contracts::RuntimeFileCloudSessionFence;
pub use relay_access_contracts::RuntimeLocalOpaquePublicationAccess;
pub use relay_access_contracts::RuntimeRelayAccess;

#[path = "runtime_capabilities/sync_progress_courier_access.rs"]
mod sync_progress_courier_access;
pub use sync_progress_courier_access::*;

#[path = "runtime_capabilities/mls_application_commit_access.rs"]
mod mls_application_commit_access;
pub use mls_application_commit_access::*;

#[path = "runtime_capabilities/space_authority_change_delivery.rs"]
pub mod space_authority_change_delivery;
pub use space_authority_change_delivery::SpaceAuthorityChangeDelivery;

#[path = "runtime_capabilities/space_access_event.rs"]
pub mod space_access_event;
pub use space_access_event::{
    RuntimeSpaceAccessTransition, SpaceAccessEvent, SpaceAccessEventDispatch,
};

pub trait RuntimeUnixClockAccess {
    fn now_unix_ms(&self) -> Option<u64>;
    fn handle(&self) -> crate::runtime_foundation::runtime_unix_clock::RuntimeUnixClockHandle;
}

pub trait RuntimeDerivedStreamAccess {
    fn enroll_derived_sync_stream(
        &self,
        space_id: &facets_sync::SpaceId,
        derived_stream_id: &str,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        crate::RuntimeStoreAccessError,
    >;
    fn list_local_surface_bindings(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key_prefix: &str,
    ) -> Result<Vec<facets_store::StoredSurfaceBinding>, crate::RuntimeStoreAccessError>;
}

pub trait RuntimeHostLocalRoot {
    fn with_host_local_root<T>(
        &self,
        operation: impl FnOnce(&facets_crypto::LocalRootSecret) -> T,
    ) -> Result<T, crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable>;
}

pub trait RuntimeAccountRecordSealing {
    fn open_own_account_record(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        revision: u64,
        sealed: &[u8],
    ) -> Result<
        Result<facets_crypto::Zeroizing<Vec<u8>>, facets_crypto::AccountSealedRecordError>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    >;
    fn seal_own_account_record(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        revision: u64,
        plaintext: &[u8],
    ) -> Result<
        Result<Vec<u8>, facets_crypto::AccountSealedRecordError>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    >;
    fn own_account_record_locator(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
    ) -> Result<
        Option<String>,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    >;
    fn own_account_record_client_mutation_id(
        &self,
        kind: facets_crypto::AccountSealedRecordKind,
        expected_revision: u64,
        plaintext: &[u8],
    ) -> Result<
        String,
        crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    >;
}

pub trait RuntimeInvitedParticipantDerivation {
    fn invited_participant_id(&self, member_registration_token: &[u8]) -> Option<String>;
}

pub trait RuntimeProviderAvailability {
    fn provider_available_or_lock_state<'a>(
        &self,
        state: std::sync::MutexGuard<
            'a,
            crate::runtime_foundation::command_status::LocalRuntimeState,
        >,
    ) -> Result<
        std::sync::MutexGuard<'a, crate::runtime_foundation::command_status::LocalRuntimeState>,
        (
            crate::runtime_foundation::command_status::LocalRuntimeState,
            crate::SyncGateRefusal,
        ),
    >;
}

pub trait RuntimeYdocMaintenanceAccess {
    fn maintain_local_ydoc_history_after_save(&self, saved: &facets_store::StoredOpaqueUpdate);
}

pub trait RuntimeHostHandoff {
    fn host_handoff(&self) -> Option<crate::NativeHostHandoffLease<'_>>;
    fn host_handoff_authority_is_live(&self) -> bool;
}

pub trait RuntimeReplayDiagnosticsAccess {
    fn diagnose_replay_store_result<T, E: Clone + Into<crate::RuntimeStoreAccessError>>(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        result: Result<T, E>,
        context: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<T, E>;
}

pub trait RuntimeAccountBootstrapRead {
    fn query_account_bootstrap(
        &self,
    ) -> Result<Option<crate::RuntimeAccountBootstrapSnapshot>, crate::RuntimeStoreAccessError>;
    fn query_account_bootstrap_record(
        &self,
    ) -> Result<
        Option<facets_store::StoredLocalAccountBootstrapRecord>,
        crate::RuntimeStoreAccessError,
    >;
    fn read_stable_bootstrap_manifest(
        &self,
    ) -> Result<Option<facets_store::StoredVaultBootstrapManifest>, crate::RuntimeStoreAccessError>;
    fn require_recovery_phrase_record(
        &self,
    ) -> Result<
        facets_store::StoredLocalAccountBootstrapRecord,
        crate::runtime_foundation::command_status::RuntimeCommandReport,
    >;
}

pub trait RuntimeDeviceAuthorityAccess {
    fn load_local_certified_device_authority_for_participant(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        participant_id: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<
        crate::runtime_foundation::local_authority_contracts::LocalCertifiedDeviceAuthority,
        crate::RuntimeStoreAccessError,
    >;

    fn current_local_device_id_for_state(
        &self,
        account_subject: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<String, crate::RuntimeStoreAccessError>;
    fn load_local_device_authority_signer(
        &self,
        account_subject: &str,
        device_binding_id: &str,
        scope_id: &facets_sync::ScopeId,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<(Vec<u8>, facets_crypto::OpenMlsDeviceSigningKeyPair), crate::RuntimeStoreAccessError>;
}
