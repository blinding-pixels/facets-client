use crate::runtime_capabilities::{
    RuntimeAccountBootstrapRead, RuntimeHostLocalRoot, RuntimeRelayAccess, RuntimeSpaceAccess,
};

pub trait BackupRuntimeHost:
    crate::runtime_capabilities::RuntimeYdocMaintenanceAccess
    + RuntimeSpaceAccess
    + RuntimeHostLocalRoot
    + RuntimeRelayAccess
    + RuntimeAccountBootstrapRead
    + crate::runtime_capabilities::RuntimeFileCloudSessionFence
    + crate::runtime_capabilities::RuntimeReceivedSpaceUpdates
{
    fn backup_normalized_restore_phrase<W: AsRef<str>>(
        &self,
        words: &[(usize, W)],
    ) -> Result<facets_crypto::RecoveryPhraseWords, facets_crypto::VaultProviderFailure>;
    fn backup_verify_recovery_phrase_with_committed_wrap(
        &self,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        words: facets_crypto::RecoveryPhraseWords,
    ) -> Result<(), crate::SecurityFailure>;

    type BackupObjectBrokerClient: super::BackupObjectBrokerPort;
    fn backup_object_broker_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<Self::BackupObjectBrokerClient, crate::FilesRuntimeError>;
    fn backup_provider_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure>;
    fn backup_ciphertext_source(
        file: std::fs::File,
        size_bytes: u64,
    ) -> std::sync::Arc<dyn crate::ObjectEdgeByteSource>;
    fn backup_unique_session_suffix() -> String;
    fn backup_list_file_manifest_rows(
        &self,
    ) -> Result<Vec<facets_store::StoredFileManifestRow>, crate::FilesRuntimeError>;
    fn backup_restore_staging_root(&self) -> std::path::PathBuf;
    fn backup_load_restored_file_id(
        &self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
    ) -> Result<Option<String>, crate::FilesRuntimeError>;
    fn backup_record_restored_file_id(
        &self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
        file_id: String,
    ) -> Result<(), crate::FilesRuntimeError>;
    fn backup_source_project_id_from_binding(
        &self,
        scope_id: &facets_sync::ScopeId,
        binding: &facets_store::StoredSurfaceBinding,
    ) -> Option<String>;

    fn append_idempotent_local_opaque_update(
        &self,
        update: facets_store::NewOpaqueUpdate,
        client_mutation_id: &str,
    ) -> Result<facets_store::IdempotentOpaqueUpdateAppend, crate::RuntimeStoreAccessError>;
    fn author_project_document_lane_update(
        &self,
        space_id: &facets_sync::SpaceId,
        update: facets_store::NewOpaqueUpdate,
        client_mutation_id: &str,
    ) -> Result<crate::DocumentLaneAuthorship, crate::DocumentLaneAuthorshipError>;
    fn create_project(&self, request: crate::CreateProjectRequest) -> crate::CreateProjectResult;
    fn create_project_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        source_project_id: &str,
        binding_key: &str,
        display_id: &str,
    ) -> Result<facets_store::StoredSurfaceBinding, crate::RuntimeStoreAccessError>;
    fn create_space(&self, request: crate::CreateSpaceRequest) -> crate::CreateSpaceResult;
    fn load_local_backup_signing_authority(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<crate::LocalBackupSigningAuthority, crate::RuntimeStoreAccessError>;
    fn restore_file(
        &self,
        request: crate::RestoreFileRequest,
    ) -> Result<crate::FileManifestSummary, crate::FilesRuntimeError>;
    fn load_local_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key: &str,
    ) -> Result<Option<facets_store::StoredSurfaceBinding>, crate::RuntimeStoreAccessError>;
    fn write_file_plaintext_to_writer(
        &self,
        file_id: &str,
        writer: &mut dyn std::io::Write,
    ) -> Result<facets_store::StoredFileManifestRow, crate::FilesRuntimeError>;
}
