use crate::backup::{BackupRuntimeHost, RuntimeBackup};
use crate::FacetsRuntime;

impl FacetsRuntime {
    pub fn backup(&self) -> RuntimeBackup<'_, Self> {
        RuntimeBackup::new(
            self.authority.gate(),
            &self.store,
            &self.diagnostics,
            &self.vault_bootstrap_store,
            self,
        )
    }
}

impl BackupRuntimeHost for FacetsRuntime {
    fn backup_normalized_restore_phrase<W: AsRef<str>>(
        &self,
        words: &[(usize, W)],
    ) -> Result<facets_crypto::RecoveryPhraseWords, facets_crypto::VaultProviderFailure> {
        facets_runtime_account::normalized_restore_phrase(words)
    }
    fn backup_verify_recovery_phrase_with_committed_wrap(
        &self,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        words: facets_crypto::RecoveryPhraseWords,
    ) -> Result<(), crate::SecurityFailure> {
        facets_runtime_security_engine::verify_recovery_phrase_with_committed_wrap(
            &self.security,
            bootstrap_store,
            words,
        )
    }

    type BackupObjectBrokerClient = BackupObjectBrokerTransport;
    fn backup_object_broker_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<Self::BackupObjectBrokerClient, crate::FilesRuntimeError> {
        crate::files::ObjectBrokerClient::new(config)
            .map(|client| BackupObjectBrokerTransport { client })
    }
    fn backup_provider_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure> {
        self.security.current_context()
    }
    fn backup_ciphertext_source(
        file: std::fs::File,
        size_bytes: u64,
    ) -> Arc<dyn ObjectEdgeByteSource> {
        Arc::new(
            crate::files::object_edge_transport::FileObjectEdgeByteSource::new(file, size_bytes),
        )
    }
    fn backup_unique_session_suffix() -> String {
        crate::files::unique_session_suffix()
    }
    fn backup_list_file_manifest_rows(
        &self,
    ) -> Result<Vec<facets_store::StoredFileManifestRow>, crate::FilesRuntimeError> {
        self.files.list_file_manifest_rows()
    }
    fn backup_restore_staging_root(&self) -> std::path::PathBuf {
        self.files.backup_restore_staging_root()
    }
    fn backup_load_restored_file_id(
        &self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
    ) -> Result<Option<String>, crate::FilesRuntimeError> {
        self.files.load_restored_file_id(space_id, restore_identity)
    }
    fn backup_record_restored_file_id(
        &self,
        space_id: &facets_sync::SpaceId,
        restore_identity: &str,
        file_id: String,
    ) -> Result<(), crate::FilesRuntimeError> {
        self.files
            .record_restored_file_id(space_id, restore_identity, file_id)
    }
    fn backup_source_project_id_from_binding(
        &self,
        scope_id: &facets_sync::ScopeId,
        binding: &facets_store::StoredSurfaceBinding,
    ) -> Option<String> {
        crate::spaces::projection_snapshots::source_project_id_from_binding(scope_id, binding)
    }

    fn append_idempotent_local_opaque_update(
        &self,
        update: facets_store::NewOpaqueUpdate,
        client_mutation_id: &str,
    ) -> Result<facets_store::IdempotentOpaqueUpdateAppend, crate::RuntimeStoreAccessError> {
        self.mls()
            .append_idempotent_local_opaque_update(update, client_mutation_id)
    }
    fn author_project_document_lane_update(
        &self,
        space_id: &facets_sync::SpaceId,
        update: facets_store::NewOpaqueUpdate,
        client_mutation_id: &str,
    ) -> Result<crate::project_documents::DocumentLaneAuthorship, crate::DocumentLaneAuthorshipError>
    {
        self.project_documents()
            .author_project_document_lane_update(space_id, update, client_mutation_id)
    }
    fn create_project(
        &self,
        request: crate::CreateProjectRequest,
    ) -> crate::spaces::CreateProjectResult {
        self.spaces().create_project(request)
    }
    fn create_project_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        source_project_id: &str,
        binding_key: &str,
        display_id: &str,
    ) -> Result<facets_store::StoredSurfaceBinding, crate::RuntimeStoreAccessError> {
        self.spaces().create_project_surface_binding(
            space_id,
            source_project_id,
            binding_key,
            display_id,
        )
    }
    fn create_space(&self, request: crate::CreateSpaceRequest) -> crate::CreateSpaceResult {
        self.spaces().create_space(request)
    }
    fn load_local_backup_signing_authority(
        &self,
        account_subject: &str,
        device_id: &str,
        device_binding_id: &str,
        state: crate::runtime_foundation::command_status::LocalRuntimeState,
    ) -> Result<
        crate::mls::device_authority::LocalBackupSigningAuthority,
        crate::RuntimeStoreAccessError,
    > {
        self.mls().load_local_backup_signing_authority(
            account_subject,
            device_id,
            device_binding_id,
            state,
        )
    }

    fn restore_file(
        &self,
        request: crate::files::RestoreFileRequest,
    ) -> Result<crate::files::FileManifestSummary, crate::FilesRuntimeError> {
        self.files().restore_file(request)
    }
    fn load_local_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key: &str,
    ) -> Result<Option<facets_store::StoredSurfaceBinding>, crate::RuntimeStoreAccessError> {
        self.load_local_surface_binding(space_id, binding_key)
    }
    fn write_file_plaintext_to_writer(
        &self,
        file_id: &str,
        writer: &mut dyn std::io::Write,
    ) -> Result<facets_store::StoredFileManifestRow, crate::FilesRuntimeError> {
        self.files().write_file_plaintext_to_writer(file_id, writer)
    }
}

use facets_runtime_foundation::{
    runtime_foundation::files_contracts::ObjectEdgeByteSource, FilesRuntimeError,
};
use facets_sync::relay::transport::{
    object_broker::FileRevisionUploadPart, object_broker::UploadEdgeCapabilityResponse,
    vault_backups::*,
};
use std::{io::Write, sync::Arc};

pub struct BackupObjectBrokerTransport {
    client: crate::files::ObjectBrokerClient,
}
impl facets_runtime_backup::BackupObjectBrokerPort for BackupObjectBrokerTransport {
    fn available_data_backups(
        &self,
        below_generation: Option<u64>,
    ) -> Result<DataBackupGenerationsResponse, FilesRuntimeError> {
        self.client.available_data_backups(below_generation)
    }
    fn begin_data_backup_upload(
        &self,
        request: BeginDataBackupUploadRequest,
    ) -> Result<BeginDataBackupUploadResponse, FilesRuntimeError> {
        self.client.begin_data_backup_upload(request)
    }
    fn data_backup_upload_status(
        &self,
        request: DataBackupUploadStatusRequest,
    ) -> Result<DataBackupUploadStatusResponse, FilesRuntimeError> {
        self.client.data_backup_upload_status(request)
    }
    fn extend_data_backup_upload_session(
        &self,
        request: ExtendDataBackupUploadRequest,
    ) -> Result<DataBackupUploadExtension, FilesRuntimeError> {
        self.client.extend_data_backup_upload_session(request)
    }
    fn issue_data_backup_upload_grant(
        &self,
        request: IssueDataBackupUploadGrantRequest,
    ) -> Result<UploadEdgeCapabilityResponse, FilesRuntimeError> {
        self.client.issue_data_backup_upload_grant(request)
    }
    fn upload_data_backup_part(
        &self,
        backup_id: &str,
        upload_session_id: &str,
        part: &FileRevisionUploadPart,
        capability: &UploadEdgeCapabilityResponse,
        source: Arc<dyn ObjectEdgeByteSource>,
    ) -> Result<(), FilesRuntimeError> {
        self.client
            .upload_data_backup_part(backup_id, upload_session_id, part, capability, source)
    }
    fn complete_data_backup_upload(
        &self,
        request: CompleteDataBackupUploadRequest,
    ) -> Result<DataBackupManifest, FilesRuntimeError> {
        self.client.complete_data_backup_upload(request)
    }
    fn download_data_backup_to_writer(
        &self,
        manifest: &DataBackupManifest,
        writer: &mut dyn Write,
    ) -> Result<(), FilesRuntimeError> {
        self.client.download_data_backup_to_writer(manifest, writer)
    }
}
