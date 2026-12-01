use facets_store::{
    FileAuthorityState, FileMaterializationState, FilePreviewFacts, FileRevisionRendition,
    FileUploadJobState, NewFileAuthorityRecord, NewFileEncryptionFrame, NewFileIngestBundle,
    NewFileManifestRow, NewFileMetadata, NewFileProjectAssociation, NewFileUploadJob, StoreError,
    StoredFileManifestRow,
};

use facets_crypto::Zeroize;
use std::{
    collections::BTreeSet,
    io::{Read, Seek, Write},
};

use super::file_preview_renditions::{
    plan_file_renditions, rendition_source_kind, PlannedFileRenditions, RENDITION_SOURCE_MAX_BYTES,
    SIGNATURE_PROBE_BYTES,
};
use super::tree_manifest_projection::ReceivedFileContentFacts;
use super::{
    estimated_encrypted_file_size, file_fits_cloud_revision_limit, pad_plaintext_frame,
    FILE_ENCRYPTION_FRAME_NONCE_BYTES, FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES,
};
use crate::{
    CreateProjectFileRequest, CreateProjectFileSource, CreateSpaceFileRequest,
    FileAuthorityContext, FileDownloadMaterializationRequest, FileManifestSummary,
    FilesAuthorityError, FilesRuntimeError, MaterializedFileHandle, RestoreFileRequest,
    MAX_CLOUD_FILE_REVISION_BYTES, MAX_ENCRYPTED_FILE_FRAME_BYTES,
};

use super::FilesRuntime;

pub(crate) struct FileIngestAuthority<'a> {
    pub(crate) commit: &'a mut dyn FnMut() -> Result<FileAuthorityContext, FilesRuntimeError>,
    pub(crate) store_access:
        &'a dyn Fn() -> Result<crate::runtime_authority::StoreAccessTicket, FilesRuntimeError>,
}

pub(super) struct PreparedFailedFileIngestAbandon {
    file_id: String,
    space_id: facets_sync::SpaceId,
}

impl FilesRuntime {
    pub(crate) fn create_project_file(
        &self,
        request: CreateProjectFileRequest,
        context: &FileAuthorityContext,
        commit_authority: FileIngestAuthority<'_>,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        if request.project_id.trim().is_empty() {
            self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_PROJECT_ID_EMPTY,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }));
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        self.store
            .files_store_handle_lock()?
            .require_host_project_in_space(&request.space_id, &request.project_id)?;
        let picked = PickedFileInput::from_request_source(request.source, &self.store)?;
        self.create_file_in_space(
            request.space_id,
            Some(request.project_id.clone()),
            Some(request.project_id),
            request.declared_media_type,
            picked,
            None,
            None,
            context,
            commit_authority,
        )
    }

    pub(crate) fn create_document_embed_file(
        &self,
        request: CreateProjectFileRequest,
        document_folder_node_id: String,
        client_mutation_id: &str,
        context: &FileAuthorityContext,
        commit_authority: FileIngestAuthority<'_>,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let picked = PickedFileInput::from_request_source(request.source, &self.store)?;
        let seed = facets_crypto::file_storage_path_segment_sha256_hex(&format!(
            "document-embed:{}:{client_mutation_id}",
            request.space_id
        ));
        self.create_file_in_space(
            request.space_id,
            Some(request.project_id.clone()),
            Some(request.project_id),
            request.declared_media_type,
            picked,
            Some(RestoredFileIdentity {
                revision_id: format!("rev-{}", &seed[..32]),
                upload_job_id: format!("upload-{}", &seed[32..]),
            }),
            Some(document_folder_node_id),
            context,
            commit_authority,
        )
    }

    pub(crate) fn create_space_file(
        &self,
        request: CreateSpaceFileRequest,
        context: &FileAuthorityContext,
        commit_authority: FileIngestAuthority<'_>,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let picked = PickedFileInput::from_request_source(request.source, &self.store)?;
        self.create_file_in_space(
            request.space_id,
            None,
            None,
            request.declared_media_type,
            picked,
            None,
            None,
            context,
            commit_authority,
        )
    }

    pub(crate) fn restore_file(
        &self,
        request: RestoreFileRequest,
        context: &FileAuthorityContext,
        commit_authority: FileIngestAuthority<'_>,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        let picked =
            PickedFileInput::from_path(request.staged_path, request.display_name, &self.store)?;
        let identity = RestoredFileIdentity {
            revision_id: request.revision_id,
            upload_job_id: request.upload_job_id,
        };
        self.create_file_in_space(
            request.space_id,
            request.project_id.clone(),
            request.project_id,
            request.declared_media_type,
            picked,
            Some(identity),
            None,
            context,
            commit_authority,
        )
    }

    fn create_file_in_space(
        &self,
        space_id: facets_sync::SpaceId,
        origin_project_id: Option<String>,
        initial_project_association_id: Option<String>,
        declared_media_type: Option<String>,
        mut picked: PickedFileInput,
        restored_identity: Option<RestoredFileIdentity>,
        tree_parent_node_id: Option<String>,
        context: &FileAuthorityContext,
        commit_authority: FileIngestAuthority<'_>,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        ensure_context_matches_space(context, &space_id)?;
        context.require_publish()?;
        let root_folder = self.load_space_file_root_folder(&space_id)?;

        if picked.size_bytes == 0 {
            self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_SOURCE_EMPTY,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }));
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        let display_name = normalize_display_name(&picked.display_name);
        let extension_hint = extension_hint_from_display_name(&display_name);
        let plaintext_size_bytes = picked.size_bytes;
        let (revision_id, upload_job_id) = match restored_identity {
            Some(identity) => {
                if let Some(existing) =
                    self.list_file_manifest_rows()?
                        .into_iter()
                        .find(|manifest| {
                            manifest.space_id == space_id
                                && manifest.revision_id == identity.revision_id
                                && manifest.delete_authority_account_id
                                    == context.binding().account_id
                        })
                {
                    let diagnostic = if existing.space_id != space_id {
                        Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_SPACE_ID)
                    } else if existing.origin_project_id != origin_project_id {
                        Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_ORIGIN_PROJECT_ID)
                    } else if existing.revision_id != identity.revision_id {
                        Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_REVISION_ID)
                    } else if existing.display_name != display_name {
                        Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_DISPLAY_NAME)
                    } else if existing.declared_media_type != declared_media_type {
                        Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_MEDIA_TYPE)
                    } else if existing.plaintext_size_bytes != plaintext_size_bytes {
                        Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_RESTORED_BINDING_PLAINTEXT_SIZE)
                    } else {
                        None
                    };
                    if let Some(diagnostic) = diagnostic {
                        self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,diagnostic,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::Direct }));
                        return Err(FilesRuntimeError::Store(StoreError::InvalidEnvelope {
                            cause: facets_store::StoreEnvelopeCause::Direct,
                        }));
                    }
                    return self
                        .file_manifest_summary(&existing.file_id, context)?
                        .ok_or(FilesRuntimeError::MissingFileMetadata(
                        crate::RuntimeDiagnosticErrorClass::FILES_METADATA_CREATE_FILE_IN_SPACE_1,
                    ));
                }
                (identity.revision_id, identity.upload_job_id)
            }
            None => (
                format!("rev-{}", super::unique_session_suffix()),
                format!("upload-{}", super::unique_session_suffix()),
            ),
        };
        let renditions = picked.plan_renditions(&self.pdf_preview_renders, &self.store)?;
        let content_facts = ReceivedFileContentFacts::from_facts(renditions.facts)?;
        let content_key = facets_crypto::FileContentKey::generate();
        let key_commitment = content_key.commitment(&space_id, &revision_id).to_hex();
        let store_access = commit_authority.store_access;
        let encryption_frames_staging_id = facets_store::file_ingest_staging_id(&format!(
            "{}{}",
            super::unique_session_suffix(),
            super::unique_session_suffix()
        ))?;
        let staged_and_committed = (|| {
            let encrypted = self.encrypt_file_frames(
                FileRevisionRendition::Original,
                &revision_id,
                &context.grant().scope_id,
                picked,
                &content_key,
                &encryption_frames_staging_id,
                store_access,
            )?;
            let preview = renditions
                .preview
                .map(|preview| {
                    let preview_size_bytes = preview.bytes.len() as u64;
                    self.encrypt_file_frames(
                        FileRevisionRendition::Preview,
                        &revision_id,
                        &context.grant().scope_id,
                        PickedFileInput::admitted(
                            String::new(),
                            preview_size_bytes,
                            std::io::Cursor::new(preview.bytes),
                        ),
                        &content_key.derive_preview_key(),
                        &encryption_frames_staging_id,
                        store_access,
                    )
                    .map(|frames| {
                        (
                            FilePreviewFacts {
                                pixel_width: preview.pixel_width,
                                pixel_height: preview.pixel_height,
                                plaintext_size_bytes: preview_size_bytes,
                                ciphertext_sha256: frames.ciphertext_sha256.clone(),
                                relay_file_id: format!(
                                    "{}{}",
                                    super::unique_session_suffix(),
                                    super::unique_session_suffix()
                                ),
                                relay_revision_id: format!(
                                    "rev-{}",
                                    super::unique_session_suffix()
                                ),
                            },
                            frames,
                        )
                    })
                })
                .transpose()?;
            let encrypted_under = context;
            let committed_context = (commit_authority.commit)()?;
            let context = &committed_context;
            ensure_context_matches_space(context, &space_id)?;
            if context.binding().account_id != encrypted_under.binding().account_id
                || context.grant().scope_id != encrypted_under.grant().scope_id
            {
                return Err(FilesRuntimeError::Authority(
                    FilesAuthorityError::SpaceGrantMismatch,
                ));
            }
            let file_id =
                facets_crypto::content_addressed_file_id(&facets_crypto::FileContentIdentity {
                    space_id: &space_id,
                    revision_id: &revision_id,
                    uploader_account_id: &context.binding().account_id,
                    key_commitment_sha256: &key_commitment,
                    ciphertext_sha256: &encrypted.ciphertext_sha256,
                    plaintext_size_bytes,
                    declared_media_type: declared_media_type.as_deref(),
                    extension_hint: extension_hint.as_deref(),
                    source_project_id: origin_project_id.as_deref(),
                    origin_project_id: origin_project_id.as_deref(),
                    content_facts: content_facts.as_json().as_bytes(),
                    preview: preview.as_ref().map(|(facts, _)| {
                        facets_crypto::FilePreviewIdentity {
                            pixel_width: facts.pixel_width,
                            pixel_height: facts.pixel_height,
                            plaintext_size_bytes: facts.plaintext_size_bytes,
                            ciphertext_sha256: &facts.ciphertext_sha256,
                        }
                    }),
                });
            let manifest = NewFileManifestRow {
                file_id: file_id.clone(),
                space_id: space_id.clone(),
                source_project_id: origin_project_id.clone(),
                origin_project_id: origin_project_id.clone(),
                parent_folder_id: root_folder.folder_id,
                delete_authority_account_id: context.binding().account_id.clone(),
                scope_id: context.grant().scope_id.clone(),
                revision_id: revision_id.clone(),
                display_name: display_name.clone(),
                declared_media_type: declared_media_type.clone(),
                extension_hint: extension_hint.clone(),
                plaintext_size_bytes,
                encryption_frame_count: encrypted.frame_count,
                manifest_generation: 1,
                key_commitment,
                ciphertext_sha256: encrypted.ciphertext_sha256,
                content_facts_json: content_facts.as_json().to_string(),
                preview: preview.as_ref().map(|(facts, _)| facts.clone()),
            };
            let upload_jobs = [Some(FileRevisionRendition::Original)]
                .into_iter()
                .chain([preview.as_ref().map(|_| FileRevisionRendition::Preview)])
                .flatten()
                .map(|rendition| NewFileUploadJob {
                    job_id: match rendition {
                        FileRevisionRendition::Original => upload_job_id.clone(),
                        FileRevisionRendition::Preview => {
                            format!("upload-{}", super::unique_session_suffix())
                        }
                    },
                    file_id: file_id.clone(),
                    revision_id: revision_id.clone(),
                    rendition,
                    scope_id: context.grant().scope_id.clone(),
                    relay_upload_session_id: None,
                    relay_object_id: None,
                    retry_count: 0,
                    next_retry_after_unix_ms: None,
                    last_failure: None,
                    state: FileUploadJobState::PendingQuotaReservation,
                })
                .collect();
            self.store
                .files_store_handle_lock()?
                .create_file_ingest_bundle(NewFileIngestBundle {
                    metadata: NewFileMetadata {
                        file_id: file_id.clone(),
                        revision_id: revision_id.clone(),
                        scope_id: context.grant().scope_id.clone(),
                        declared_media_type,
                        extension_hint,
                        materialization_state: FileMaterializationState::NotMaterialized,
                        plaintext_size_bytes: Some(plaintext_size_bytes),
                        materialization_digest_sha256: None,
                        materialized_relative_path: None,
                        materialization_generation: 1,
                        stale_after_unix_ms: None,
                        revoked_at_unix_ms: None,
                    },
                    manifest,
                    content_key: facets_store::NewFileContentKey {
                        file_id: file_id.clone(),
                        space_id: space_id.clone(),
                        revision_id: revision_id.clone(),
                        content_key,
                    },
                    encryption_frames_staging_id: encryption_frames_staging_id.clone(),
                    authority: NewFileAuthorityRecord {
                        file_id: file_id.clone(),
                        revision_id: revision_id.clone(),
                        vault_id: context.binding().vault_id.clone(),
                        account_subject: context.binding().account_id.clone(),
                        device_binding_id: context.device_binding_id().to_string(),
                        space_id: context.grant().space_id.clone(),
                        scope_id: context.grant().scope_id.clone(),
                        stream_id: context.grant().stream_id.clone(),
                        accepted_epoch: context.grant().accepted_epoch,
                        authority_state: FileAuthorityState::Active,
                        cleanup_reason: None,
                    },
                    upload_jobs,
                    project_association: initial_project_association_id.map(|project_id| {
                        NewFileProjectAssociation {
                            file_id: file_id.clone(),
                            space_id: space_id.clone(),
                            project_id,
                            associated_by: context.binding().account_id.clone(),
                        }
                    }),
                    initial_tree_parent_node_id: tree_parent_node_id,
                })?;
            Ok((file_id, committed_context))
        })();
        let (file_id, context) = match staged_and_committed {
            Ok(committed) => committed,
            Err(error) => {
                if let Ok(_store_access) = store_access() {
                    let _ = self.store.files_store_handle_lock().and_then(|mut store| {
                        store.discard_staged_file_encryption_frames(&encryption_frames_staging_id)
                    });
                }
                return Err(error);
            }
        };
        self.file_manifest_summary(&file_id, &context)?.ok_or(
            FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_CREATE_FILE_IN_SPACE_2,
            ),
        )
    }

    pub(super) fn materialize_file(
        &self,
        file_id: &str,
        context: &FileAuthorityContext,
        store_access: &dyn Fn() -> Result<
            crate::runtime_authority::StoreAccessTicket,
            FilesRuntimeError,
        >,
        authority_now: super::authority::FileAuthorityNow<'_>,
    ) -> Result<FileManifestSummary, FilesRuntimeError> {
        self.ensure_file_materialized(file_id, context, store_access, authority_now)?;
        self.file_manifest_summary(file_id, context)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(
                crate::RuntimeDiagnosticErrorClass::FILES_METADATA_FILES_RUNTIME_MATERIALIZE_FILE_1,
            ))
    }

    pub(super) fn prepare_failed_file_ingest_abandon_before_provider_bytes(
        &self,
        file_id: &str,
        released_relay_upload_session_ids: &[String],
    ) -> Result<PreparedFailedFileIngestAbandon, FilesRuntimeError> {
        let manifest = self
            .load_file_manifest_row(file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_PREPARE_FAILED_FILE_INGEST_ABANDON_BEFORE_PROVIDER_BYTES_1))?;
        if !self.gate_file_ingest_abandon_if_safe(
            &manifest.file_id,
            &manifest.revision_id,
            released_relay_upload_session_ids,
        )? {
            return Err(FilesRuntimeError::RemoteObjectStoreUnavailable(crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_FILES_PLAINTEXT_INGEST_PIPELINE_PREPARE_FAILED_FILE_INGEST_ABANDON_BEFORE_PROVIDER_BYTES_1));
        }

        Ok(PreparedFailedFileIngestAbandon {
            file_id: manifest.file_id,
            space_id: manifest.space_id,
        })
    }

    pub(super) fn complete_failed_file_ingest_abandon_before_provider_bytes(
        &self,
        prepared: PreparedFailedFileIngestAbandon,
    ) -> Result<facets_sync::SpaceId, FilesRuntimeError> {
        self.delete_file_access_sessions_for_file(&prepared.file_id)?;
        self.delete_file_metadata(&prepared.file_id)?;
        self.delete_file_journal(&prepared.file_id)?;
        self.remove_file_manifest_state_for_tombstone(&prepared.file_id)?;
        Ok(prepared.space_id)
    }

    pub(super) fn ensure_file_materialized(
        &self,
        file_id: &str,
        context: &FileAuthorityContext,
        store_access: &dyn Fn() -> Result<
            crate::runtime_authority::StoreAccessTicket,
            FilesRuntimeError,
        >,
        authority_now: super::authority::FileAuthorityNow<'_>,
    ) -> Result<MaterializedFileHandle, FilesRuntimeError> {
        if let Some(metadata) = self.load_file_metadata(file_id)? {
            if metadata.materialization_state == FileMaterializationState::Materialized {
                self.ensure_materialized_file_access_authority(file_id, context, authority_now)?;
                if let Some(relative_path) = metadata.materialized_relative_path.clone() {
                    let absolute_path = self.resolve_relative_path(&relative_path)?;
                    if absolute_path.exists() {
                        return Ok(MaterializedFileHandle {
                            file_id: metadata.file_id,
                            revision_id: metadata.revision_id,
                            absolute_path,
                            relative_path,
                            digest_sha256: metadata
                                .materialization_digest_sha256
                                .unwrap_or_default(),
                            plaintext_size_bytes: metadata.plaintext_size_bytes.unwrap_or(0),
                        });
                    }
                }
            }
        }

        let manifest =
            self.validated_file_manifest_for_plaintext_read(context, file_id, authority_now)?;
        let download_request = FileDownloadMaterializationRequest {
            file_id: manifest.file_id.clone(),
            revision_id: manifest.revision_id.clone(),
            scope_id: manifest.scope_id.clone(),
            declared_media_type: manifest.declared_media_type.clone(),
            extension_hint: manifest.extension_hint.clone(),
            plaintext_size_bytes: manifest.plaintext_size_bytes,
            stale_after_unix_ms: None,
        };
        self.materialize_file_download_streaming(
            download_request,
            context,
            store_access,
            authority_now,
            |writer| self.decrypt_local_file_frames_to_writer(&manifest, writer),
        )
    }

    fn encrypt_file_frames(
        &self,
        rendition: FileRevisionRendition,
        revision_id: &str,
        scope_id: &facets_sync::ScopeId,
        mut picked: PickedFileInput,
        content_key: &facets_crypto::FileContentKey,
        staging_id: &str,
        store_access: &dyn Fn() -> Result<
            crate::runtime_authority::StoreAccessTicket,
            FilesRuntimeError,
        >,
    ) -> Result<StagedRevisionFrames, FilesRuntimeError> {
        let file_plaintext_size_bytes = picked.size_bytes;
        let cipher = facets_crypto::FileFrameCipher::new(content_key)
            .map_err(|facets_crypto::FileFrameCryptoError| { self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHER_CREATE,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::EncryptionUnavailable { cause: facets_store::StoreEncryptionUnavailableCause::FileCipherCreate })); FilesRuntimeError::Store(StoreError::EncryptionUnavailable { cause: facets_store::StoreEncryptionUnavailableCause::FileCipherCreate }) })?;
        let mut ciphertext_hasher = facets_crypto::FileContentHasher::new();
        let mut used_nonces = BTreeSet::new();
        let mut frame_index = 0_u64;
        let mut observed_plaintext_size_bytes = 0_u64;
        let mut observed_encrypted_size_bytes = 0_u64;

        while let Some(mut plaintext_frame) = picked.read_next_plaintext_frame()? {
            let plaintext_frame_len = plaintext_frame.len() as u64;
            observed_plaintext_size_bytes = observed_plaintext_size_bytes.checked_add(plaintext_frame_len).ok_or_else(|| { plaintext_frame.zeroize(); self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_PLAINTEXT_SIZE_OVERFLOW,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct })); FilesRuntimeError::Store(StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }) }).and_then(|observed| { if observed <= file_plaintext_size_bytes { Ok(observed) } else { plaintext_frame.zeroize(); self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_PLAINTEXT_EXCEEDS_DECLARED_SIZE,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct })); Err(FilesRuntimeError::Store(StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct })) } })?;
            let is_final_frame = plaintext_frame.len() < FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES;
            let padded_plaintext_size_bytes = pad_plaintext_frame(
                file_plaintext_size_bytes,
                is_final_frame,
                &mut plaintext_frame,
            )
            .ok_or_else(|| { self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_PADDING_UNAVAILABLE,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct })); FilesRuntimeError::Store(StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }) })?;
            let nonce_bytes =
                draw_unique_frame_nonce(&mut used_nonces, facets_crypto::fill_file_frame_nonce).map_err(|error| { self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_NONCE_DRAW_EXHAUSTED,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::EncryptionUnavailable { cause: facets_store::StoreEncryptionUnavailableCause::FileNonceDrawExhausted })); error })?;
            let aad = encryption_frame_aad(
                rendition,
                revision_id,
                scope_id,
                frame_index,
                file_plaintext_size_bytes,
                plaintext_frame_len,
                padded_plaintext_size_bytes as u64,
            );
            let encrypted_bytes = cipher
                .encrypt(&nonce_bytes, plaintext_frame.as_ref(), aad.as_ref())
                .map_err(|facets_crypto::FileFrameCryptoError| { self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHER_ENCRYPT,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::EncryptionUnavailable { cause: facets_store::StoreEncryptionUnavailableCause::FileCipherEncrypt })); FilesRuntimeError::Store(StoreError::EncryptionUnavailable { cause: facets_store::StoreEncryptionUnavailableCause::FileCipherEncrypt }) })?;
            plaintext_frame.zeroize();
            if encrypted_bytes.is_empty() {
                self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHERTEXT_EMPTY,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::EncryptionUnavailable { cause: facets_store::StoreEncryptionUnavailableCause::FileCiphertextEmpty }));
                return Err(FilesRuntimeError::Store(
                    StoreError::EncryptionUnavailable {
                        cause: facets_store::StoreEncryptionUnavailableCause::FileCiphertextEmpty,
                    },
                ));
            }
            let mut ciphertext_bytes =
                Vec::with_capacity(nonce_bytes.len() + encrypted_bytes.len());
            ciphertext_bytes.extend_from_slice(&nonce_bytes);
            ciphertext_bytes.extend_from_slice(&encrypted_bytes);
            if ciphertext_bytes.len() > MAX_ENCRYPTED_FILE_FRAME_BYTES {
                self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_RECORD_LIMIT,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }));
                return Err(FilesRuntimeError::Store(
                    StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    },
                ));
            }
            let ciphertext_size_bytes = u64::try_from(ciphertext_bytes.len()).map_err(|error: std::num::TryFromIntError| { let _ = error; self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_RECORD_SIZE_RANGE,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct })); FilesRuntimeError::Store(StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }) })?;
            observed_encrypted_size_bytes = observed_encrypted_size_bytes
                .checked_add(ciphertext_size_bytes)
                .ok_or_else(|| { self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CIPHERTEXT_TOTAL_SIZE_OVERFLOW,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct })); FilesRuntimeError::Store(StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }) })?;
            ciphertext_hasher.update(&ciphertext_bytes);
            let _store_access = store_access()?;
            self.store
                .files_store_handle_lock()?
                .stage_file_encryption_frame(NewFileEncryptionFrame {
                    file_id: staging_id.to_string(),
                    revision_id: revision_id.to_string(),
                    rendition,
                    frame_index,
                    ciphertext_bytes,
                })?;
            frame_index += 1;
        }

        let diagnostic = if frame_index == 0 {
            Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_FRAME_COUNT_EMPTY)
        } else if observed_plaintext_size_bytes != file_plaintext_size_bytes {
            Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_FINAL_PLAINTEXT_SIZE_MISMATCH)
        } else if estimated_encrypted_file_size(file_plaintext_size_bytes)
            != Some(observed_encrypted_size_bytes)
        {
            Some(crate::RuntimeDiagnosticErrorClass::FILES_INGEST_FINAL_CIPHERTEXT_SIZE_MISMATCH)
        } else {
            None
        };
        if let Some(diagnostic) = diagnostic {
            self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,diagnostic,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }));
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        Ok(StagedRevisionFrames {
            frame_count: frame_index,
            ciphertext_sha256: ciphertext_hasher.finalize_hex(),
        })
    }

    fn decrypt_local_file_frames_to_writer(
        &self,
        manifest: &StoredFileManifestRow,
        writer: &mut dyn Write,
    ) -> Result<(), FilesRuntimeError> {
        let content_key = self
            .load_file_content_key(&manifest.file_id, &manifest.revision_id)?
            .ok_or_else(|| { self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_CONTENT_KEY_MISSING,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidKeyingState)); FilesRuntimeError::Store(StoreError::InvalidKeyingState) })?;
        let mut load_failure = None;
        super::file_content_decrypt::decrypt_file_frames_to_writer(
            &content_key,
            FileRevisionRendition::Original,
            &manifest.revision_id,
            &manifest.scope_id,
            manifest.plaintext_size_bytes,
            writer,
            |layout| {
                let frame = self
                    .load_file_encryption_frame(
                        &manifest.file_id,
                        &manifest.revision_id,
                        FileRevisionRendition::Original,
                        layout.frame_index,
                    )
                    .map_err(|error| {
                        let diagnostic = error.diagnostic_class();
                        load_failure = Some(error);
                        super::file_content_decrypt::FileFrameDecryptFailure::Invalid(diagnostic)
                    })?
                    .ok_or(super::file_content_decrypt::FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_2))?;
                let diagnostic = if frame.file_id != manifest.file_id {Some(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_3_FILE_ID)} else if frame.revision_id != manifest.revision_id {Some(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_3_REVISION_ID)} else if frame.frame_index != layout.frame_index {Some(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_FILES_PLAINTEXT_INGEST_PIPELINE_DECRYPT_LOCAL_FILE_FRAMES_TO_WRITER_INVALID_3_FRAME_INDEX)} else {None}; if let Some(diagnostic) = diagnostic { return Err(super::file_content_decrypt::FileFrameDecryptFailure::Invalid(diagnostic)); }
                Ok(frame.ciphertext_bytes)
            },
        )
        .map_err(|failure| match failure {
            super::file_content_decrypt::FileFrameDecryptFailure::Invalid(diagnostic) => {
 self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_FRAME_LOCAL_ORIGINAL_DECRYPT_FAILED,diagnostic);
                load_failure.take().unwrap_or(FilesRuntimeError::Store(
                    StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct },
                ))
            }
            super::file_content_decrypt::FileFrameDecryptFailure::Write(kind) => {
                FilesRuntimeError::io("write-materialization-stage", kind,crate::IoFailureSite::FilesIoFilesPlaintextIngestPipelineDecryptLocalFileFramesToWriterFailure1)
            }
        })
    }

    pub(super) fn write_file_plaintext_to_writer(
        &self,
        context: &FileAuthorityContext,
        file_id: &str,
        writer: &mut dyn Write,
        authority_now: super::authority::FileAuthorityNow<'_>,
    ) -> Result<StoredFileManifestRow, FilesRuntimeError> {
        let manifest =
            self.validated_file_manifest_for_plaintext_read(context, file_id, authority_now)?;
        self.decrypt_local_file_frames_to_writer(&manifest, writer)?;
        Ok(manifest)
    }

    fn validated_file_manifest_for_plaintext_read(
        &self,
        context: &FileAuthorityContext,
        file_id: &str,
        authority_now: super::authority::FileAuthorityNow<'_>,
    ) -> Result<StoredFileManifestRow, FilesRuntimeError> {
        let manifest = self
            .load_file_manifest_row(file_id)?
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_VALIDATED_FILE_MANIFEST_FOR_PLAINTEXT_READ_1))?;
        ensure_context_matches_manifest(context, &manifest)?;
        self.ensure_file_materialization_authority_for_revision(
            &manifest.file_id,
            &manifest.revision_id,
            context,
            authority_now,
        )?;
        if super::file_encryption_frame_count(manifest.plaintext_size_bytes)
            != Some(manifest.encryption_frame_count)
        {
            self.store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_STORED_FRAME_COUNT_MISMATCH,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }));
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        Ok(manifest)
    }
}

fn ensure_context_matches_space(
    context: &FileAuthorityContext,
    space_id: &facets_sync::SpaceId,
) -> Result<(), FilesRuntimeError> {
    if context.grant().space_id != *space_id {
        return Err(FilesAuthorityError::SpaceGrantMismatch.into());
    }
    Ok(())
}

fn ensure_context_matches_manifest(
    context: &FileAuthorityContext,
    manifest: &facets_store::StoredFileManifestRow,
) -> Result<(), FilesRuntimeError> {
    ensure_context_matches_space(context, &manifest.space_id)?;
    if context.grant().scope_id != manifest.scope_id {
        return Err(FilesAuthorityError::SpaceGrantMismatch.into());
    }
    Ok(())
}

struct StagedRevisionFrames {
    frame_count: u64,
    ciphertext_sha256: String,
}

trait PickedFileRead: Read + Seek {}

impl<T: Read + Seek> PickedFileRead for T {}

struct PickedFileInput {
    display_name: String,
    size_bytes: u64,
    reader: Box<dyn PickedFileRead>,
}

struct RestoredFileIdentity {
    revision_id: String,
    upload_job_id: String,
}

impl PickedFileInput {
    fn from_path(
        path: std::path::PathBuf,
        display_name: String,
        store: &super::FilesStoreHandle,
    ) -> Result<Self, FilesRuntimeError> {
        let file = std::fs::File::open(&path).map_err(|error| {
            FilesRuntimeError::io(
                "open-picked-file",
                error.kind(),
                crate::IoFailureSite::FilesIoFilesPlaintextIngestPipelineFromPathFailure1,
            )
        })?;
        let metadata = file.metadata().map_err(|error| {
            FilesRuntimeError::io(
                "read-picked-file-metadata",
                error.kind(),
                crate::IoFailureSite::FilesIoFilesPlaintextIngestPipelineFromPathFailure2,
            )
        })?;
        if !metadata.is_file() {
            store.record_failure(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::FILES_INGEST_PICKED_SOURCE_NOT_REGULAR,crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&StoreError::InvalidFileMaterializationState { cause: facets_store::StoreFileMaterializationCause::Direct }));
            return Err(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ));
        }
        reject_plaintext_size_over_cloud_limit(metadata.len())?;
        Ok(Self::admitted(display_name, metadata.len(), file))
    }

    fn admitted(display_name: String, size_bytes: u64, reader: impl Read + Seek + 'static) -> Self {
        Self {
            display_name,
            size_bytes,
            reader: Box::new(reader),
        }
    }

    fn from_request_source(
        source: CreateProjectFileSource,
        store: &super::FilesStoreHandle,
    ) -> Result<Self, FilesRuntimeError> {
        match source {
            CreateProjectFileSource::NativePickedPath(path) => {
                let display_name = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| "Untitled file".to_string());
                Self::from_path(path, display_name, store)
            }
            CreateProjectFileSource::PlaintextBytes {
                display_name,
                plaintext_bytes,
            } => {
                reject_plaintext_size_over_cloud_limit(plaintext_bytes.len() as u64)?;
                Ok(Self::admitted(
                    display_name,
                    plaintext_bytes.len() as u64,
                    std::io::Cursor::new(plaintext_bytes),
                ))
            }
        }
    }

    fn plan_renditions(
        &mut self,
        pdf_renders: &super::file_preview_renditions::PdfPreviewRenders,
        store: &super::FilesStoreHandle,
    ) -> Result<PlannedFileRenditions, FilesRuntimeError> {
        let mut probe = facets_crypto::Zeroizing::new(Vec::with_capacity(SIGNATURE_PROBE_BYTES));
        (&mut self.reader)
            .take(SIGNATURE_PROBE_BYTES as u64)
            .read_to_end(&mut probe)
            .map_err(|error| {
                FilesRuntimeError::io(
                    "read-picked-file-frame",
                    error.kind(),
                    crate::IoFailureSite::FilesIoFilesPlaintextIngestPipelinePlanRenditionsFailure1,
                )
            })?;
        let kind = rendition_source_kind(&probe);
        self.rewind_picked_file()?;
        let source = (self.size_bytes <= RENDITION_SOURCE_MAX_BYTES).then_some(&mut *self.reader);
        let planned = plan_file_renditions(&kind, source, self.size_bytes, pdf_renders, store);
        self.rewind_picked_file()?;
        Ok(planned)
    }

    fn rewind_picked_file(&mut self) -> Result<(), FilesRuntimeError> {
        self.reader.rewind().map_err(|error| {
            FilesRuntimeError::io(
                "read-picked-file-frame",
                error.kind(),
                crate::IoFailureSite::FilesIoFilesPlaintextIngestPipelineRewindPickedFileFailure1,
            )
        })
    }

    fn read_next_plaintext_frame(&mut self) -> Result<Option<Vec<u8>>, FilesRuntimeError> {
        let mut buffer = vec![0_u8; FILE_ENCRYPTION_FRAME_PLAINTEXT_BYTES];
        let mut bytes_read = 0;
        while bytes_read < buffer.len() {
            let read = self
                .reader
                .read(&mut buffer[bytes_read..])
                .map_err(|error| {
                    FilesRuntimeError::io(
                        "read-picked-file-frame",
                        error.kind(),crate::IoFailureSite::FilesIoFilesPlaintextIngestPipelineReadNextPlaintextFrameFailure1)
                })?;
            if read == 0 {
                break;
            }
            bytes_read += read;
        }
        if bytes_read == 0 {
            return Ok(None);
        }
        buffer.truncate(bytes_read);
        Ok(Some(buffer))
    }
}

fn reject_plaintext_size_over_cloud_limit(size_bytes: u64) -> Result<(), FilesRuntimeError> {
    if size_bytes > 0 && !file_fits_cloud_revision_limit(size_bytes) {
        return Err(FilesRuntimeError::FileTooLarge {
            size_bytes: usize::try_from(size_bytes).unwrap_or(usize::MAX),
            limit_bytes: MAX_CLOUD_FILE_REVISION_BYTES,
        });
    }
    Ok(())
}

pub(crate) fn encryption_frame_aad(
    rendition: FileRevisionRendition,
    revision_id: &str,
    scope_id: &facets_sync::ScopeId,
    frame_index: u64,
    file_plaintext_size_bytes: u64,
    plaintext_size_bytes: u64,
    padded_plaintext_size_bytes: u64,
) -> Vec<u8> {
    let domain = match rendition {
        FileRevisionRendition::Original => "facets-file-encryption-frame-v3",
        FileRevisionRendition::Preview => "facets-file-preview-frame-v1",
    };
    format!(
        "{domain}\0{revision_id}\0{scope_id}\0{frame_index}\0{file_plaintext_size_bytes}\0{plaintext_size_bytes}\0{padded_plaintext_size_bytes}"
    )
    .into_bytes()
}

const FRAME_NONCE_DRAW_ATTEMPTS: usize = 16;

fn draw_unique_frame_nonce<F>(
    used_nonces: &mut BTreeSet<[u8; FILE_ENCRYPTION_FRAME_NONCE_BYTES]>,
    mut fill_nonce: F,
) -> Result<[u8; FILE_ENCRYPTION_FRAME_NONCE_BYTES], FilesRuntimeError>
where
    F: FnMut(&mut [u8; FILE_ENCRYPTION_FRAME_NONCE_BYTES]),
{
    for _ in 0..FRAME_NONCE_DRAW_ATTEMPTS {
        let mut nonce = [0_u8; FILE_ENCRYPTION_FRAME_NONCE_BYTES];
        fill_nonce(&mut nonce);
        if used_nonces.insert(nonce) {
            return Ok(nonce);
        }
    }
    Err(FilesRuntimeError::Store(
        StoreError::EncryptionUnavailable {
            cause: facets_store::StoreEncryptionUnavailableCause::FileNonceDrawExhausted,
        },
    ))
}

fn normalize_display_name(value: &str) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "Untitled file".to_string()
    } else {
        trimmed.to_string()
    }
}

fn extension_hint_from_display_name(value: &str) -> Option<String> {
    let (_, extension) = value.rsplit_once('.')?;
    let trimmed = extension.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(trimmed.to_ascii_lowercase())
}
