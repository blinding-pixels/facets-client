use crate::{FilesRuntimeError, RemoteFileMaterializationStage, MAX_ENCRYPTED_FILE_FRAME_BYTES};
pub(super) use facets_sync::relay::transport::object_broker::{
    AbortFileRevisionUploadRequest, BeginFileRevisionUploadRequest,
    BeginFileRevisionUploadResponse, CompleteFileRevisionUploadRequest, DeleteFileRevisionRequest,
    ExtendFileRevisionUploadRequest, FileEncryptionFrameDownloadRequest,
    FileEncryptionFrameDownloadResponse, FileRevisionAvailabilityResponse,
    FileRevisionUploadExtension, FileRevisionUploadStatusRequest, FileRevisionUploadStatusResponse,
    IssueFileRevisionUploadGrantRequest, QuotaReservationRequest, UploadEdgeCapabilityResponse,
};
pub use facets_sync::relay::transport::object_broker::{
    FileRevisionUploadPart, FileRevisionUploadState,
};
pub use facets_sync::relay::transport::vault_backups::{
    BeginDataBackupUploadRequest, CompleteDataBackupUploadRequest, DataBackupManifest,
    DataBackupUploadStatusRequest, IssueDataBackupUploadGrantRequest,
};
pub(super) use facets_sync::relay::transport::vault_backups::{
    BeginDataBackupUploadResponse, DataBackupDownloadRequest, DataBackupDownloadResponse,
    DataBackupGenerationsResponse, DataBackupUploadExtension, DataBackupUploadStatusResponse,
    ExtendDataBackupUploadRequest,
};
use facets_sync::BlockingRelayHttp as Client;
use facets_sync::RelayClientConfig;
use reqwest::blocking::{RequestBuilder, Response};
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    sync::Arc,
    time::Duration,
};

pub use crate::files::object_edge_transport::ObjectEdgeByteSource as RevisionCiphertextSource;
pub(super) use crate::files::object_edge_transport::{
    ObjectEdgeSourceError, ObjectEdgeTransferObserver,
};

pub(crate) enum FileRevisionUploadSessionLookup {
    Known(FileRevisionUploadStatusResponse),
    Missing,
}

pub(crate) enum FileRevisionUploadBegin {
    Begun(BeginFileRevisionUploadResponse),
    AccountUploadSlotsFull,
}

use super::FilesStoreHandle;

const PROVIDER_TRANSFER_TIMEOUT: Duration = Duration::from_secs(5 * 60);

#[derive(Clone)]
pub struct ObjectBrokerClient {
    http: ObjectBrokerBlockingHttp,
    config: RelayClientConfig,
    base_url: String,
    edge_origin: String,
}

#[derive(Clone)]
struct ObjectBrokerBlockingHttp(Client);

impl ObjectBrokerBlockingHttp {
    fn build(timeout: Duration) -> Result<Self, reqwest::Error> {
        facets_sync::run_blocking_in_place(|| {
            facets_sync::RelayDestination::object_storage_within(timeout).connect_blocking()
        })
        .map(Self)
    }

    fn run<T>(&self, operation: impl FnOnce(&Client) -> T) -> T {
        facets_sync::run_blocking_in_place(|| operation(&self.0))
    }
}

pub(crate) struct StoredRevisionCiphertextSource {
    store: FilesStoreHandle,
    file_id: String,
    revision_id: String,
    rendition: facets_store::FileRevisionRendition,
    ciphertext_size_bytes: u64,
    upload_transfer: Arc<super::file_upload_scheduler::FileUploadTransfer>,
}

impl StoredRevisionCiphertextSource {
    pub(crate) fn new(
        store: FilesStoreHandle,
        file_id: String,
        revision_id: String,
        rendition: facets_store::FileRevisionRendition,
        ciphertext_size_bytes: u64,
        upload_transfer: Arc<super::file_upload_scheduler::FileUploadTransfer>,
    ) -> Self {
        Self {
            store,
            upload_transfer,
            file_id,
            revision_id,
            rendition,
            ciphertext_size_bytes,
        }
    }
}

impl RevisionCiphertextSource for StoredRevisionCiphertextSource {
    fn size_bytes(&self) -> u64 {
        self.ciphertext_size_bytes
    }

    fn read_range(
        &self,
        ciphertext_offset_bytes: u64,
        length_bytes: u64,
    ) -> Result<Vec<u8>, ObjectEdgeSourceError> {
        let _store_ticket = self
            .upload_transfer
            .enter_store_access()
            .ok_or_else(|| { self.store.record_failure(crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_STORED_SOURCE_CONTEXT,crate::RuntimeDiagnosticErrorClass::FILES_UPLOAD_STOP_STORED_SOURCE_STORE_GENERATION_CLOSED); ObjectEdgeSourceError::TransferStopped })?;
        self.store
            .files_store_handle_lock()
            .map_err(|source_error| {
                let _source_error = source_error;
                ObjectEdgeSourceError::LockUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_EDGE_OBJECT_BROKER_TRANSPORT_STORED_REVISION_CIPHERTEXT_SOURCE_OBJECT_EDGE_BYTE_SOURCE_READ_RANGE_LOCK_UNAVAILABLE_1)
            })?
            .read_file_revision_ciphertext_range(
                &self.file_id,
                &self.revision_id,
                self.rendition,
                ciphertext_offset_bytes,
                length_bytes,
            )
            .map_err(|error| {
                ObjectEdgeSourceError::Store(
                    { self.store.diagnostics().record_store_error_causes(crate::RuntimeDiagnosticStage::FILE_UPLOAD_DRAIN, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                )
            })
    }
}

impl ObjectBrokerClient {
    pub fn new(config: RelayClientConfig) -> Result<Self, FilesRuntimeError> {
        let base_url = normalize_base_url(&config.base_url, config.allow_insecure_http)?;
        let edge_origin = crate::files::object_edge_transport::normalize_edge_origin(
            config
                .object_edge_origin
                .as_deref()
                .ok_or(FilesRuntimeError::ProviderCleanup {
                    outcome: facets_store::ProviderCleanupOutcome::ProviderConfiguration,
                    retry_after_ms: None,
                diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_PROVIDER_CLEANUP_OBJECT_BROKER_TRANSPORT_NEW_OBJECT_BROKER_CLIENT_1_PROVIDER_CONFIGURATION,
})?,
            config.allow_insecure_http,
        )
        .map_err(|error| FilesRuntimeError::ObjectBroker {
            diagnostic: error.files_broker_edge_origin_diagnostic_class(),
        })?;
        let http = ObjectBrokerBlockingHttp::build(config.timeout)
            .map_err(|error| object_broker_transport_error(&error,facets_runtime_foundation::HttpFailureSite::FilesBrokerNewObjectBrokerClientClientBuild))?;
        Ok(Self {
            http,
            config,
            base_url,
            edge_origin,
        })
    }

    pub(crate) fn begin_file_revision_upload(
        &self,
        request: BeginFileRevisionUploadRequest,
    ) -> Result<FileRevisionUploadBegin, FilesRuntimeError> {
        self.http.run(|client| {
            let response = self.space_signed_post(
                client,
                &request.scope_id,
                "/v1/files/revisions/upload-begin",
                &request,
            )?;
            if response.status().as_u16() == 429 {
                return Ok(FileRevisionUploadBegin::AccountUploadSlotsFull);
            }
            self.read_response(response)
                .map(FileRevisionUploadBegin::Begun)
        })
    }

    pub(crate) fn abort_file_revision_upload(
        &self,
        scope_id: &facets_sync::ScopeId,
        request: AbortFileRevisionUploadRequest,
    ) -> Result<(), FilesRuntimeError> {
        self.space_post_without_response(scope_id, "/v1/files/revisions/upload-abort", &request)
    }

    pub fn available_data_backups(
        &self,
        below_generation: Option<u64>,
    ) -> Result<DataBackupGenerationsResponse, FilesRuntimeError> {
        match below_generation {
            Some(below_generation) => self.get_json(&format!(
                "{}/v1/data-backups/generations?belowGeneration={below_generation}",
                self.base_url
            )),
            None => self.get_json(&format!("{}/v1/data-backups/generations", self.base_url)),
        }
    }

    pub fn begin_data_backup_upload(
        &self,
        request: BeginDataBackupUploadRequest,
    ) -> Result<BeginDataBackupUploadResponse, FilesRuntimeError> {
        self.post_json("/v1/data-backups/upload-begin", &request)
    }

    pub fn data_backup_upload_status(
        &self,
        request: DataBackupUploadStatusRequest,
    ) -> Result<DataBackupUploadStatusResponse, FilesRuntimeError> {
        self.post_json("/v1/data-backups/upload-status", &request)
    }

    pub fn issue_data_backup_upload_grant(
        &self,
        request: IssueDataBackupUploadGrantRequest,
    ) -> Result<UploadEdgeCapabilityResponse, FilesRuntimeError> {
        self.post_json("/v1/data-backups/upload-grant", &request)
    }

    pub fn extend_data_backup_upload_session(
        &self,
        request: ExtendDataBackupUploadRequest,
    ) -> Result<DataBackupUploadExtension, FilesRuntimeError> {
        self.post_json("/v1/data-backups/upload-extend", &request)
    }

    pub fn upload_data_backup_part(
        &self,
        backup_id: &str,
        upload_session_id: &str,
        part: &FileRevisionUploadPart,
        capability: &UploadEdgeCapabilityResponse,
        source: Arc<dyn RevisionCiphertextSource>,
    ) -> Result<(), FilesRuntimeError> {
        self.upload_object_part(backup_id, upload_session_id, part, capability, source, None)
    }

    pub fn complete_data_backup_upload(
        &self,
        request: CompleteDataBackupUploadRequest,
    ) -> Result<DataBackupManifest, FilesRuntimeError> {
        self.post_json("/v1/data-backups/upload-complete", &request)
    }

    pub fn download_data_backup_to_writer(
        &self,
        manifest: &DataBackupManifest,
        writer: &mut dyn Write,
    ) -> Result<(), FilesRuntimeError> {
        let capability: DataBackupDownloadResponse = self.post_json(
            "/v1/data-backups/download",
            &DataBackupDownloadRequest {
                expected: manifest.clone(),
            },
        )?;
        self.http
            .run(|client| {
                crate::files::object_edge_transport::download_bound_range_to_writer_through_edge(
                    client,
                    &self.edge_origin,
                    self.config.allow_insecure_http,
                    crate::files::object_edge_transport::ObjectEdgeDownloadBinding {
                        resource_id: &manifest.backup_id,
                        object_size_bytes: manifest.artifact_size_bytes,
                        range_start_bytes: 0,
                        range_length_bytes: manifest.artifact_size_bytes,
                        max_length_bytes: manifest.artifact_size_bytes,
                        expected_ciphertext_sha256: Some(&manifest.artifact_sha256),
                        timeout: PROVIDER_TRANSFER_TIMEOUT,
                    },
                    &capability,
                    writer,
                )
            })
            .map_err(|error| {
                match error {
            crate::files::object_edge_transport::ObjectEdgeDownloadError::ProviderConfiguration(
                cause,
            ) => FilesRuntimeError::ProviderCleanup {
                outcome: facets_store::ProviderCleanupOutcome::ProviderConfiguration,
                retry_after_ms: None,
            diagnostic: cause.diagnostic_class(),
},
            crate::files::object_edge_transport::ObjectEdgeDownloadError::InvalidBinding(diagnostic) => ciphertext_integrity_error(diagnostic),
            crate::files::object_edge_transport::ObjectEdgeDownloadError::NumericRange(diagnostic) => ciphertext_integrity_error(diagnostic),
            crate::files::object_edge_transport::ObjectEdgeDownloadError::IntegrityMismatch(diagnostic) => ciphertext_integrity_error(diagnostic),
            error @ (crate::files::object_edge_transport::ObjectEdgeDownloadError::Transport(_)
            | crate::files::object_edge_transport::ObjectEdgeDownloadError::Io {
                ..
            }
            | crate::files::object_edge_transport::ObjectEdgeDownloadError::Rejected(_, _)) => {
                FilesRuntimeError::ObjectEdge {
                    diagnostic: error.diagnostic_class(),
                    http_status: error.rejected_status(),
                }
            }
        }
            })
    }

    pub(crate) fn file_revision_upload_status(
        &self,
        scope_id: &facets_sync::ScopeId,
        request: FileRevisionUploadStatusRequest,
    ) -> Result<FileRevisionUploadSessionLookup, FilesRuntimeError> {
        self.http.run(|client| {
            let response = self.space_signed_post(
                client,
                scope_id,
                "/v1/files/revisions/upload-status",
                &request,
            )?;
            if response.status().is_success() {
                return self
                    .read_response(response)
                    .map(FileRevisionUploadSessionLookup::Known);
            }
            let (status, error) = read_relay_error_reply(response, self.config.payload_limits)?;
            if error
                .relay_error()
                .is_some_and(|error| error.code == facets_sync::RelayErrorCode::NotFound)
            {
                return Ok(FileRevisionUploadSessionLookup::Missing);
            }
            Err(files_error_from_relay_reply(status, error))
        })
    }

    pub(crate) fn extend_file_revision_upload_session(
        &self,
        scope_id: &facets_sync::ScopeId,
        request: ExtendFileRevisionUploadRequest,
    ) -> Result<FileRevisionUploadExtension, FilesRuntimeError> {
        self.space_post_json(scope_id, "/v1/files/revisions/upload-extend", &request)
    }

    pub(crate) fn issue_file_revision_upload_grant(
        &self,
        scope_id: &facets_sync::ScopeId,
        request: IssueFileRevisionUploadGrantRequest,
    ) -> Result<UploadEdgeCapabilityResponse, FilesRuntimeError> {
        self.space_post_json(scope_id, "/v1/files/revisions/upload-grant", &request)
    }

    pub(crate) fn upload_file_revision_part(
        &self,
        object_id: &str,
        session_id: &str,
        part: &FileRevisionUploadPart,
        capability: &UploadEdgeCapabilityResponse,
        source: Arc<dyn RevisionCiphertextSource>,
        transfer_observer: ObjectEdgeTransferObserver,
    ) -> Result<(), FilesRuntimeError> {
        self.upload_object_part(
            object_id,
            session_id,
            part,
            capability,
            source,
            Some(transfer_observer),
        )
    }

    fn upload_object_part(
        &self,
        resource_id: &str,
        upload_session_id: &str,
        part: &FileRevisionUploadPart,
        capability: &UploadEdgeCapabilityResponse,
        source: Arc<dyn RevisionCiphertextSource>,
        transfer_observer: Option<ObjectEdgeTransferObserver>,
    ) -> Result<(), FilesRuntimeError> {
        match self.http.run(|client| {
            crate::files::object_edge_transport::upload_bound_bytes_through_edge(
                client,
                &self.edge_origin,
                self.config.allow_insecure_http,
                crate::files::object_edge_transport::ObjectEdgeUploadBinding {
                    resource_id,
                    upload_session_id,
                    part_number: part.part_number,
                    source_offset_bytes: part.ciphertext_offset_bytes,
                    stored_size_bytes: part.stored_size_bytes,
                },
                capability,
                source,
                transfer_observer,
            )
        }) {
            Ok(()) => Ok(()),
            Err(crate::files::object_edge_transport::ObjectEdgeUploadError::Source(
                ObjectEdgeSourceError::TransferStopped,
            )) => Err(FilesRuntimeError::Authority(
                crate::FilesAuthorityError::RuntimeUnavailable(
                    crate::SyncGateRefusal::FileUploadCancelled,
                ),
            )),
            Err(crate::files::object_edge_transport::ObjectEdgeUploadError::InvalidBinding(
                diagnostic,
            )) => Err(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(
                diagnostic,
            )),
            Err(
                crate::files::object_edge_transport::ObjectEdgeUploadError::ProviderConfiguration(
                    cause,
                ),
            ) => Err(FilesRuntimeError::ProviderCleanup {
                outcome: facets_store::ProviderCleanupOutcome::ProviderConfiguration,
                retry_after_ms: None,
                diagnostic: cause.diagnostic_class(),
            }),
            Err(error @ crate::files::object_edge_transport::ObjectEdgeUploadError::Source(_))
            | Err(
                error @ crate::files::object_edge_transport::ObjectEdgeUploadError::Transport(_),
            )
            | Err(
                error @ crate::files::object_edge_transport::ObjectEdgeUploadError::Rejected(_, _),
            ) => Err(FilesRuntimeError::ObjectEdge {
                diagnostic: error.diagnostic_class(),
                http_status: error.rejected_status(),
            }),
        }
    }

    pub(crate) fn complete_file_revision_upload(
        &self,
        scope_id: &facets_sync::ScopeId,
        request: CompleteFileRevisionUploadRequest,
    ) -> Result<FileRevisionAvailabilityResponse, FilesRuntimeError> {
        self.space_post_json(scope_id, "/v1/files/revisions/upload-complete", &request)
    }

    pub(crate) fn issue_file_encryption_frame_download(
        &self,
        request: FileEncryptionFrameDownloadRequest,
    ) -> Result<FileEncryptionFrameDownloadResponse, FilesRuntimeError> {
        self.space_post_json(
            &request.scope_id.clone(),
            "/v1/files/revisions/frame-download",
            &request,
        )
    }

    pub(crate) fn download_file_encryption_frame(
        &self,
        capability: &FileEncryptionFrameDownloadResponse,
    ) -> Result<Vec<u8>, FilesRuntimeError> {
        let edge =
            facets_sync::relay::transport::object_broker::ObjectDownloadEdgeCapabilityResponse {
                resource_id: capability.object_id.clone(),
                lease_id: capability.lease_id.clone(),
                expires_at_epoch_seconds: capability.expires_at_epoch_seconds,
                edge_url: capability.edge_url.clone(),
                edge_grant: capability.edge_grant.clone(),
                object_size_bytes: capability.object_size_bytes,
                range_start_bytes: capability.range_start_bytes,
                range_length_bytes: capability.range_length_bytes,
                expected_ciphertext_sha256: None,
            };
        self.http
            .run(|client| {
                crate::files::object_edge_transport::download_bound_range_through_edge(
                    client,
                    &self.edge_origin,
                    self.config.allow_insecure_http,
                    crate::files::object_edge_transport::ObjectEdgeDownloadBinding {
                        resource_id: &capability.object_id,
                        object_size_bytes: capability.object_size_bytes,
                        range_start_bytes: capability.range_start_bytes,
                        range_length_bytes: capability.range_length_bytes,
                        max_length_bytes: MAX_ENCRYPTED_FILE_FRAME_BYTES as u64,
                        expected_ciphertext_sha256: None,
                        timeout: PROVIDER_TRANSFER_TIMEOUT,
                    },
                    &edge,
                )
            })
            .map_err(|error| {
                match error {
            crate::files::object_edge_transport::ObjectEdgeDownloadError::ProviderConfiguration(
                cause,
            ) => FilesRuntimeError::ProviderCleanup {
                outcome: facets_store::ProviderCleanupOutcome::ProviderConfiguration,
                retry_after_ms: None,
            diagnostic: cause.diagnostic_class(),
},
            crate::files::object_edge_transport::ObjectEdgeDownloadError::InvalidBinding(diagnostic) => ciphertext_integrity_error(diagnostic),
            crate::files::object_edge_transport::ObjectEdgeDownloadError::NumericRange(diagnostic) => ciphertext_integrity_error(diagnostic),
            crate::files::object_edge_transport::ObjectEdgeDownloadError::IntegrityMismatch(diagnostic) => ciphertext_integrity_error(diagnostic),
            error @ (crate::files::object_edge_transport::ObjectEdgeDownloadError::Transport(_)
            | crate::files::object_edge_transport::ObjectEdgeDownloadError::Io {
                ..
            }
            | crate::files::object_edge_transport::ObjectEdgeDownloadError::Rejected(_, _)) => {
                FilesRuntimeError::ObjectEdge {
                    diagnostic: error.diagnostic_class(),
                    http_status: error.rejected_status(),
                }
            }
        }
            })
    }

    pub(crate) fn delete_file_revision(
        &self,
        request: DeleteFileRevisionRequest,
    ) -> Result<
        facets_sync::relay::transport::object_broker::DeleteFileRevisionResponse,
        FilesRuntimeError,
    > {
        self.space_post_json(
            &request.scope_id.clone(),
            "/v1/files/revisions/delete",
            &request,
        )
    }

    pub(crate) fn create_file_share(
        &self,
        request: &facets_sync::relay::transport::file_share_links::CreateFileShareRequest,
    ) -> Result<facets_sync::relay::transport::file_share_links::CreatedFileShare, FilesRuntimeError>
    {
        self.space_post_json(
            &request.scope_id,
            facets_sync::relay::transport::file_share_links::FILE_SHARE_CREATE_ROUTE,
            request,
        )
    }

    pub(crate) fn list_file_shares(
        &self,
        request: &facets_sync::relay::transport::file_share_links::ListFileSharesRequest,
    ) -> Result<facets_sync::relay::transport::file_share_links::FileShareList, FilesRuntimeError>
    {
        self.space_post_json(
            &request.scope_id,
            facets_sync::relay::transport::file_share_links::FILE_SHARE_LIST_ROUTE,
            request,
        )
    }

    pub(crate) fn revoke_file_share(
        &self,
        request: &facets_sync::relay::transport::file_share_links::RevokeFileShareRequest,
    ) -> Result<(), FilesRuntimeError> {
        self.space_post_without_response(
            &request.scope_id,
            facets_sync::relay::transport::file_share_links::FILE_SHARE_REVOKE_ROUTE,
            request,
        )
    }

    pub(crate) fn revoke_file_shares(
        &self,
        request: &facets_sync::relay::transport::file_share_links::RevokeFileSharesRequest,
    ) -> Result<(), FilesRuntimeError> {
        self.space_post_without_response(
            &request.scope_id,
            facets_sync::relay::transport::file_share_links::FILE_SHARE_REVOKE_FILE_ROUTE,
            request,
        )
    }

    pub(crate) fn complete_file_revision_delete(
        &self,
        request: &DeleteFileRevisionRequest,
    ) -> Result<(), FilesRuntimeError> {
        self.space_post_without_response(
            &request.scope_id,
            "/v1/files/revisions/delete/complete",
            request,
        )
    }

    pub(crate) fn pending_revision_deletes(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Result<
        Vec<facets_sync::relay::transport::object_broker::PendingFileRevisionDelete>,
        FilesRuntimeError,
    > {
        self.space_post_json(
            scope_id,
            "/v1/files/revisions/deletions",
            &facets_sync::relay::transport::object_broker::PendingFileRevisionDeletesRequest {
                scope_id: scope_id.clone(),
            },
        )
    }

    pub(crate) fn complete_backup_delete(
        &self,
        account_id: &str,
        tombstone_id: &str,
    ) -> Result<(), FilesRuntimeError> {
        self.post_without_response(
            "/v1/vault-backups/delete/complete",
            &facets_sync::relay::transport::vault_backups::VaultBackupDeleteCompletionRequest {
                facets_account_id: account_id.into(),
                tombstone_id: tombstone_id.into(),
                client_mutation_id: format!("delete-{tombstone_id}"),
            },
        )
    }

    pub(crate) fn cleanup_endpoint(&self) -> String {
        format!("{}/b2/cleanup", self.edge_origin.trim_end_matches('/'))
    }

    pub(crate) fn cleanup(
        &self,
        edge_url: &str,
        request: &facets_store::SignedProviderCleanupRequest,
    ) -> super::object_edge_transport::ProviderCleanupResponse {
        self.http.run(|client| {
            super::object_edge_transport::cleanup_through_edge(
                client,
                &self.edge_origin,
                self.config.allow_insecure_http,
                edge_url,
                request,
            )
        })
    }

    fn get_json<R: for<'de> Deserialize<'de>>(&self, url: &str) -> Result<R, FilesRuntimeError> {
        self.http.run(|client| {
            let response = client
                .exchange(self.authorized(client.get(url)))
                .map_err(|error| {
                    object_broker_transport_error(
                        &error,
                        facets_runtime_foundation::HttpFailureSite::FilesBrokerGetJsonRequestSend,
                    )
                })?;
            self.read_response(response)
        })
    }

    fn post_json<T, R>(&self, path: &str, request: &T) -> Result<R, FilesRuntimeError>
    where
        T: Serialize,
        R: for<'de> Deserialize<'de>,
    {
        self.http.run(|client| {
            let response = client
                .exchange(
                    self.authorized(client.post(format!("{}{}", self.base_url, path)))
                        .json(request),
                )
                .map_err(|error| {
                    object_broker_transport_error(
                        &error,
                        facets_runtime_foundation::HttpFailureSite::FilesBrokerPostJsonRequestSend,
                    )
                })?;
            self.read_response(response)
        })
    }

    fn space_post_json<T, R>(
        &self,
        scope_id: &facets_sync::ScopeId,
        path: &str,
        request: &T,
    ) -> Result<R, FilesRuntimeError>
    where
        T: Serialize,
        R: for<'de> Deserialize<'de>,
    {
        self.http.run(|client| {
            let response = self.space_signed_post(client, scope_id, path, request)?;
            self.read_response(response)
        })
    }

    fn space_post_without_response<T: Serialize>(
        &self,
        scope_id: &facets_sync::ScopeId,
        path: &str,
        request: &T,
    ) -> Result<(), FilesRuntimeError> {
        self.http.run(|client| {
            let response = self.space_signed_post(client, scope_id, path, request)?;
            status_to_result(response, self.config.payload_limits).map(|_| ())
        })
    }

    fn space_signed_post<T: Serialize>(
        &self,
        client: &Client,
        scope_id: &facets_sync::ScopeId,
        path: &str,
        request: &T,
    ) -> Result<Response, FilesRuntimeError> {
        let body = serde_json::to_vec(request).map_err(|error| {
            object_broker_json_error(
                error,
                crate::JsonFailureSite::FilesBrokerSpaceSignedPostRequest,
            )
        })?;
        let url = format!("{}{}", self.base_url, path);
        let signed_path = reqwest::Url::parse(&url)
            .map_err(|error| {
                let _ = error;
                FilesRuntimeError::ObjectBroker {
                    diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_BROKER_SIGNED_URL_PARSE,
                }
            })?
            .path()
            .to_string();
        let signed = self
            .config
            .space_request_signer
            .as_ref()
            .ok_or(FilesRuntimeError::ObjectBroker {
                diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_BROKER_SIGNER_MISSING,
            })?
            .sign_space_request(scope_id.as_str(), None, "POST", &signed_path, &body)
            .map_err(|error| object_broker_sync_error(error,facets_runtime_foundation::RelayClientFailureSite::FilesBrokerSpaceRequestSignature))?;
        let mut request = client
            .post(url)
            .header(reqwest::header::CONTENT_TYPE, "application/json");
        for (name, value) in facets_sync::space_request_headers(&signed, false) {
            request = request.header(name, value);
        }
        client.exchange(request.body(body)).map_err(|error| {
            object_broker_transport_error(
                &error,
                facets_runtime_foundation::HttpFailureSite::FilesBrokerSpaceSignedPostRequestSend,
            )
        })
    }

    fn read_response<R: for<'de> Deserialize<'de>>(
        &self,
        response: Response,
    ) -> Result<R, FilesRuntimeError> {
        let mut response = status_to_result(response, self.config.payload_limits)?;
        let mut body = Vec::new();
        response
            .by_ref()
            .take((self.config.payload_limits.max_response_bytes as u64).saturating_add(1))
            .read_to_end(&mut body)
            .map_err(|error| FilesRuntimeError::Io {
                operation: "object-broker-response-read",
                kind: error.kind(),
                diagnostic:
                    crate::IoFailureSite::FilesIoObjectBrokerTransportReadResponseDirectFailure1
                        .class(error.kind()),
            })?;
        facets_sync::validate_response_limit(body.len(), self.config.payload_limits).map_err(
            |error| {
                object_broker_sync_error(
                    error,
                    facets_runtime_foundation::RelayClientFailureSite::FilesBrokerResponseLimit,
                )
            },
        )?;
        serde_json::from_slice(&body).map_err(|error| {
            object_broker_json_error(
                error,
                crate::JsonFailureSite::FilesBrokerReadResponseResponse,
            )
        })
    }

    fn post_without_response<T: Serialize>(
        &self,
        path: &str,
        request: &T,
    ) -> Result<(), FilesRuntimeError> {
        self.http.run(|client| {
            let response = client
                .exchange(
                    self.authorized(client.post(format!("{}{}", self.base_url, path)))
                        .json(request),
                )
                .map_err(|error| object_broker_transport_error(&error,facets_runtime_foundation::HttpFailureSite::FilesBrokerPostWithoutResponseRequestSend))?;
            status_to_result(response, self.config.payload_limits).map(|_| ())
        })
    }

    fn authorized(&self, request: RequestBuilder) -> RequestBuilder {
        let request = match self.config.bearer_token.as_deref() {
            Some(token) if !token.is_empty() => request.bearer_auth(token),
            _ => request,
        };
        match self.config.control_plane_headers.as_ref() {
            Some(headers) => request
                .header(
                    facets_sync::RELAY_ACCOUNT_ID_HEADER,
                    headers.facets_account_id.as_str(),
                )
                .header(
                    facets_sync::RELAY_DEVICE_ID_HEADER,
                    headers.device_id.as_str(),
                )
                .header(
                    facets_sync::RELAY_ACCOUNT_PUBLIC_KEY_HEADER,
                    headers.account_public_key.as_str(),
                ),
            None => request,
        }
    }
}

fn status_to_result(
    response: Response,
    limits: facets_sync::RelayPayloadLimits,
) -> Result<Response, FilesRuntimeError> {
    if response.status().is_success() {
        return Ok(response);
    }
    let (status, error) = read_relay_error_reply(response, limits)?;
    Err(files_error_from_relay_reply(status, error))
}

fn read_relay_error_reply(
    response: Response,
    limits: facets_sync::RelayPayloadLimits,
) -> Result<(u16, facets_sync::RelayClientError), FilesRuntimeError> {
    let status = response.status().as_u16();
    let mut body = Vec::new();
    response
        .take((limits.max_response_bytes as u64).saturating_add(1))
        .read_to_end(&mut body)
        .map_err(|error| FilesRuntimeError::Io {
            operation: "object-broker-error-response-read",
            kind: error.kind(),
            diagnostic:
                crate::IoFailureSite::FilesIoObjectBrokerTransportReadRelayErrorReplyDirectFailure1
                    .class(error.kind()),
        })?;
    facets_sync::validate_response_limit(body.len(), limits).map_err(|error| {
        object_broker_sync_error(
            error,
            facets_runtime_foundation::RelayClientFailureSite::FilesBrokerErrorResponseLimit,
        )
    })?;
    Ok((
        status,
        facets_sync::relay_error_from_status_body(status, Some(&body)),
    ))
}

fn files_error_from_relay_reply(
    status: u16,
    error: facets_sync::RelayClientError,
) -> FilesRuntimeError {
    match error.public_parent() {
        facets_sync::RelayClientError::Relay { error, .. } => match error.code {
            facets_sync::RelayErrorCode::QuotaDenied => FilesRuntimeError::QuotaDenied,
            facets_sync::RelayErrorCode::StaleQuotaReservation => {
                FilesRuntimeError::StaleQuotaReservation
            }
            facets_sync::RelayErrorCode::RateLimited => FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_BROKER_REPLY_RATE_LIMITED),
            facets_sync::RelayErrorCode::TemporarilyUnavailable => FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_BROKER_REPLY_TEMPORARILY_UNAVAILABLE),
            facets_sync::RelayErrorCode::NotFound => FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_BROKER_REPLY_NOT_FOUND),
            facets_sync::RelayErrorCode::ObjectUnavailable => FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_BROKER_REPLY_OBJECT_UNAVAILABLE),
            code => FilesRuntimeError::RelayDenied(code),
        },
        error if status == 429 || (500..=599).contains(&status) => {
            FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::files_remote_broker_retry_status_diagnostic_class(error.diagnostic_class()))
        }
        parent => { let _ = parent; object_broker_sync_error(error,facets_runtime_foundation::RelayClientFailureSite::FilesBrokerErrorResponseDecode) },
    }
}

fn normalize_base_url(value: &str, allow_insecure_http: bool) -> Result<String, FilesRuntimeError> {
    facets_sync::validate_configured_base_url(value, allow_insecure_http).map_err(|error| {
        match error {
            facets_sync::ConfiguredBaseUrlError::Parse(_) => FilesRuntimeError::ObjectBroker {
                diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_BROKER_BASE_URL_PARSE,
            },
            facets_sync::ConfiguredBaseUrlError::Scheme
            | facets_sync::ConfiguredBaseUrlError::Username
            | facets_sync::ConfiguredBaseUrlError::Password
            | facets_sync::ConfiguredBaseUrlError::CannotBeABase
            | facets_sync::ConfiguredBaseUrlError::Query
            | facets_sync::ConfiguredBaseUrlError::Fragment
            | facets_sync::ConfiguredBaseUrlError::CrLf => FilesRuntimeError::ObjectBroker {
                diagnostic: crate::RuntimeDiagnosticErrorClass::FILES_BROKER_BASE_URL_POLICY,
            },
        }
    })?;
    Ok(value.trim().trim_end_matches('/').to_string())
}

fn object_broker_transport_error(
    error: &reqwest::Error,
    site: facets_runtime_foundation::HttpFailureSite,
) -> FilesRuntimeError {
    let failure = facets_runtime_foundation::HttpFailure::from(error);
    FilesRuntimeError::ObjectBroker {
        diagnostic: site.class(failure),
    }
}

fn object_broker_json_error(
    error: serde_json::Error,
    site: crate::JsonFailureSite,
) -> FilesRuntimeError {
    let classification = error.classify();
    FilesRuntimeError::ObjectBroker {
        diagnostic: site.class(classification),
    }
}

pub(crate) fn object_broker_sync_error(
    error: facets_sync::RelayClientError,
    site: facets_runtime_foundation::RelayClientFailureSite,
) -> FilesRuntimeError {
    let failure = error.diagnostic_class();
    FilesRuntimeError::ObjectBroker {
        diagnostic: site.class(failure),
    }
}

fn ciphertext_integrity_error(diagnostic: crate::RuntimeDiagnosticErrorClass) -> FilesRuntimeError {
    FilesRuntimeError::RemoteMaterializationUnavailable {
        stage: RemoteFileMaterializationStage::CiphertextIntegrity,
        diagnostic,
    }
}
