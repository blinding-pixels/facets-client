use super::{
    estimated_encrypted_file_size,
    file_content_decrypt::{
        decrypt_file_frames_to_writer, file_frame_layouts, FileFrameDecryptFailure, FileFrameLayout,
    },
    object_broker_transport::{
        FileEncryptionFrameDownloadRequest, FileEncryptionFrameDownloadResponse, ObjectBrokerClient,
    },
};
use crate::{
    FileAuthorityContext, FileDownloadMaterializationRequest, FilesRuntime, FilesRuntimeError,
    MaterializedFileHandle, RemoteFileMaterializationStage, RuntimeCloudSessionFenceVerifier,
};
use facets_store::StoredFileManifestRow;

impl FilesRuntime {
    pub(super) fn materialize_file_with_broker(
        &self,
        manifest: StoredFileManifestRow,
        context: &FileAuthorityContext,
        client: &ObjectBrokerClient,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        store_access: &dyn Fn() -> Result<
            crate::runtime_authority::StoreAccessTicket,
            FilesRuntimeError,
        >,
        authority_now: super::authority::FileAuthorityNow<'_>,
    ) -> Result<MaterializedFileHandle, FilesRuntimeError> {
        validated_frame_layouts(&manifest)?;
        let materialization_request = FileDownloadMaterializationRequest {
            file_id: manifest.file_id.clone(),
            revision_id: manifest.revision_id.clone(),
            scope_id: manifest.scope_id.clone(),
            declared_media_type: manifest.declared_media_type.clone(),
            extension_hint: manifest.extension_hint.clone(),
            plaintext_size_bytes: manifest.plaintext_size_bytes,
            stale_after_unix_ms: None,
        };
        self.materialize_file_download_streaming(
            materialization_request,
            context,
            store_access,
            authority_now,
            |writer| {
                self.stream_remote_original_to_writer(
                    &manifest,
                    client,
                    cloud_session_verifier,
                    writer,
                )
            },
        )
    }

    pub(super) fn stream_remote_original_to_writer(
        &self,
        manifest: &StoredFileManifestRow,
        client: &ObjectBrokerClient,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
        writer: &mut dyn std::io::Write,
    ) -> Result<(), FilesRuntimeError> {
        validated_frame_layouts(manifest)?;
        let bound_object_id = manifest.revision_object_id.clone().ok_or_else(|| {
            remote_materialization_unavailable(RemoteFileMaterializationStage::ObjectBinding,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_STREAM_REMOTE_ORIGINAL_TO_WRITER_OBJECT_BINDING_1)
        })?;
        let content_key = self
            .load_file_content_key(&manifest.file_id, &manifest.revision_id)?
            .ok_or_else(|| {
                remote_materialization_unavailable(RemoteFileMaterializationStage::ContentKeyUnavailable,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_STREAM_REMOTE_ORIGINAL_TO_WRITER_CONTENT_KEY_UNAVAILABLE_1)
            })?;
        let mut fetch_failure = None;
        let mut ciphertext_hasher = facets_crypto::FileContentHasher::new();
        decrypt_file_frames_to_writer(
            &content_key,
            facets_store::FileRevisionRendition::Original,
            &manifest.revision_id,
            &manifest.scope_id,
            manifest.plaintext_size_bytes,
            writer,
            |layout| {
                let fetched = download_frame_record(
                    self,
                    client,
                    manifest,
                    &RenditionFrameSource {
                        rendition: facets_store::FileRevisionRendition::Original,
                        plaintext_size_bytes: manifest.plaintext_size_bytes,
                        bound_object_id: Some(&bound_object_id),
                    },
                    layout,
                    cloud_session_verifier,
                );
                fetched
                    .inspect(|record| ciphertext_hasher.update(record))
                    .map_err(|error| {
                        let diagnostic = error.diagnostic_class();
                        fetch_failure = Some(error);
                        FileFrameDecryptFailure::Invalid(diagnostic)
                    })
            },
        )
        .map_err(|failure| match failure {
            FileFrameDecryptFailure::Invalid(diagnostic) => fetch_failure.take().unwrap_or_else(|| {
                remote_materialization_unavailable(RemoteFileMaterializationStage::FrameDecrypt,diagnostic)
            }),
            FileFrameDecryptFailure::Write(kind) => {
                FilesRuntimeError::io("write-materialization-stage", kind,crate::IoFailureSite::FilesIoRemoteMaterializationStreamRemoteOriginalToWriterFailure1)
            }
        })?;
        if ciphertext_hasher.finalize_hex() != manifest.ciphertext_sha256 {
            return Err(remote_materialization_unavailable(RemoteFileMaterializationStage::CiphertextBinding,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_STREAM_REMOTE_ORIGINAL_TO_WRITER_CIPHERTEXT_BINDING_1));
        }
        Ok(())
    }

    pub(super) fn download_preview_frames_with_broker(
        &self,
        client: &ObjectBrokerClient,
        manifest: &StoredFileManifestRow,
        cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
    ) -> Result<(), FilesRuntimeError> {
        let rendition = facets_store::FileRevisionRendition::Preview;
        let preview = manifest
            .preview
            .as_ref()
            .filter(|preview| {
                preview.plaintext_size_bytes <= facets_store::FILE_PREVIEW_MAX_PLAINTEXT_BYTES
            })
            .ok_or(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_REMOTE_MATERIALIZATION_DOWNLOAD_PREVIEW_FRAMES_WITH_BROKER_CONTRACT_1))?;
        let source = RenditionFrameSource {
            rendition,
            plaintext_size_bytes: preview.plaintext_size_bytes,
            bound_object_id: manifest.preview_relay_object_id.as_deref(),
        };
        let layouts = file_frame_layouts(preview.plaintext_size_bytes)
            .map_err(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract)?;
        let mut ciphertext_hasher = facets_crypto::FileContentHasher::new();
        let mut frames = Vec::with_capacity(layouts.len());
        for layout in &layouts {
            let record = download_frame_record(
                self,
                client,
                manifest,
                &source,
                layout,
                cloud_session_verifier,
            )?;
            ciphertext_hasher.update(&record);
            frames.push(facets_store::NewFileEncryptionFrame {
                file_id: manifest.file_id.clone(),
                revision_id: manifest.revision_id.clone(),
                rendition,
                frame_index: layout.frame_index,
                ciphertext_bytes: record,
            });
        }
        if ciphertext_hasher.finalize_hex() != preview.ciphertext_sha256 {
            return Err(remote_materialization_unavailable(RemoteFileMaterializationStage::CiphertextBinding,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_PREVIEW_FRAMES_WITH_BROKER_CIPHERTEXT_BINDING_1));
        }
        self.store
            .files_store_handle_lock()?
            .replace_file_encryption_frames(
                &manifest.file_id,
                &manifest.revision_id,
                rendition,
                frames,
            )?;
        Ok(())
    }
}

fn validated_frame_layouts(
    manifest: &StoredFileManifestRow,
) -> Result<Vec<FileFrameLayout>, FilesRuntimeError> {
    let layouts = file_frame_layouts(manifest.plaintext_size_bytes)
        .map_err(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract)?;
    if manifest.encryption_frame_count != layouts.len() as u64 {
        return Err(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_REMOTE_MATERIALIZATION_VALIDATED_FRAME_LAYOUTS_CONTRACT_1));
    }
    Ok(layouts)
}

struct RenditionFrameSource<'a> {
    rendition: facets_store::FileRevisionRendition,
    plaintext_size_bytes: u64,
    bound_object_id: Option<&'a str>,
}

fn download_frame_record(
    files: &FilesRuntime,
    client: &ObjectBrokerClient,
    manifest: &StoredFileManifestRow,
    source: &RenditionFrameSource<'_>,
    layout: &FileFrameLayout,
    cloud_session_verifier: Option<&RuntimeCloudSessionFenceVerifier<'_>>,
) -> Result<Vec<u8>, FilesRuntimeError> {
    let (relay_file_id, relay_revision_id) = manifest
        .relay_revision_address(source.rendition)
        .ok_or(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_CONTRACT_1))?;
    let capability = client
        .issue_file_encryption_frame_download(FileEncryptionFrameDownloadRequest {
            file_id: relay_file_id.to_string(),
            file_revision_id: relay_revision_id.to_string(),
            frame_index: u32::try_from(layout.frame_index).map_err(|error: std::num::TryFromIntError| { let _ = error; remote_materialization_unavailable(RemoteFileMaterializationStage::DownloadCapability,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_DOWNLOAD_CAPABILITY_1) })?,
            scope_id: manifest.scope_id.clone(),
        })
        .map_err(|error| { files.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_DOWNLOAD_CAPABILITY_2,error.diagnostic_class()); remote_materialization_unavailable(RemoteFileMaterializationStage::DownloadCapability,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_DOWNLOAD_CAPABILITY_2) })?;
    files.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
    validate_frame_download_capability(
        &capability,
        (relay_file_id, relay_revision_id),
        source.plaintext_size_bytes,
        layout,
    )?;
    if source
        .bound_object_id
        .is_some_and(|bound| capability.object_id != bound)
    {
        return Err(remote_materialization_unavailable(RemoteFileMaterializationStage::ObjectBinding,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_OBJECT_BINDING_1));
    }
    let record = client.download_file_encryption_frame(&capability)?;
    files.ensure_file_cloud_session_fence_current(cloud_session_verifier)?;
    if record.len() as u64 != layout.record_size_bytes {
        return Err(remote_materialization_unavailable(RemoteFileMaterializationStage::CiphertextIntegrity,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_DOWNLOAD_FRAME_RECORD_CIPHERTEXT_INTEGRITY_1));
    }
    Ok(record)
}

fn validate_frame_download_capability(
    capability: &FileEncryptionFrameDownloadResponse,
    (relay_file_id, relay_revision_id): (&str, &str),
    rendition_plaintext_size_bytes: u64,
    layout: &FileFrameLayout,
) -> Result<(), FilesRuntimeError> {
    let expected_object_size = estimated_encrypted_file_size(rendition_plaintext_size_bytes)
        .ok_or_else(|| remote_materialization_unavailable(RemoteFileMaterializationStage::DownloadCapability,crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_EXPECTED_OBJECT_SIZE_1))?;
    let diagnostic = if capability.file_id != relay_file_id {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_FILE_ID_INVALID_1)
    } else if capability.file_revision_id != relay_revision_id {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_FILE_REVISION_ID_INVALID_1)
    } else if capability.object_id.is_empty() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_OBJECT_ID_INVALID_1)
    } else if capability.lease_id.is_empty() {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_LEASE_ID_INVALID_1)
    } else if u64::from(capability.frame_index) != layout.frame_index {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_FRAME_INDEX_INVALID_1)
    } else if capability.range_start_bytes != layout.record_offset_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_RANGE_START_BYTES_INVALID_1)
    } else if capability.range_length_bytes != layout.record_size_bytes {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_RANGE_LENGTH_BYTES_INVALID_1)
    } else if capability.object_size_bytes != expected_object_size {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_OBJECT_SIZE_BYTES_INVALID_1)
    } else if capability
        .range_start_bytes
        .checked_add(capability.range_length_bytes)
        .is_none_or(|end| end > capability.object_size_bytes)
    {
        Some(crate::RuntimeDiagnosticErrorClass::FILES_MATERIALIZATION_REMOTE_MATERIALIZATION_VALIDATE_FRAME_DOWNLOAD_CAPABILITY_RANGE_START_BYTES_INVALID_2)
    } else {
        None
    };
    if let Some(diagnostic) = diagnostic {
        return Err(remote_materialization_unavailable(
            RemoteFileMaterializationStage::DownloadCapability,
            diagnostic,
        ));
    }
    Ok(())
}

fn remote_materialization_unavailable(
    stage: RemoteFileMaterializationStage,
    diagnostic: crate::RuntimeDiagnosticErrorClass,
) -> FilesRuntimeError {
    FilesRuntimeError::RemoteMaterializationUnavailable { stage, diagnostic }
}
