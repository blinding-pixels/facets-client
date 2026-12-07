use crate::files::{FilesRuntimeHost, RuntimeFiles};
use facets_store::StoreError;

use super::{report_files_failure, FilesRuntimeError};
use crate::{
    CreateProjectFileRequest, CreateProjectFileSource, FileEmbedAvailability, FileEmbedBytes,
    FileEmbedDisplay, FileEmbedOpenAction, FileEmbedRendition, FileEmbedSummary,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentFileUsage {
    pub project_id: String,
    pub document_id: String,
    pub title: Option<String>,
}

pub struct EmbedFileInDocumentRequest {
    pub space_id: facets_sync::SpaceId,
    pub project_id: String,
    pub document_id: String,
    pub document_title: String,
    pub client_mutation_id: String,
    pub source: EmbedFileSource,
}

pub enum EmbedFileSource {
    NewFile(CreateProjectFileSource),
    ExistingFile { file_id: String },
}

impl<'a, H: FilesRuntimeHost + ?Sized> RuntimeFiles<'a, H> {
    pub fn deliver_linked_file_deletion_notices(&self) -> bool {
        let notices = match self.files.list_linked_file_deletion_notices() {
            Ok(notices) => notices,
            Err(error) => {
                report_files_failure(
                    self,
                    crate::RuntimeDiagnosticStage::PERMANENT_DELETE_PUBLICATION,
                    error.gate_failure(),
                );
                return false;
            }
        };
        let mut delivered = false;
        for notice in notices {
            match self.deliver_linked_file_deletion_notice(&notice) {
                Ok(()) => delivered = true,
                Err(error) => report_files_failure(
                    self,
                    crate::RuntimeDiagnosticStage::PERMANENT_DELETE_PUBLICATION,
                    error.gate_failure(),
                ),
            }
        }
        delivered
    }

    fn deliver_linked_file_deletion_notice(
        &self,
        notice: &facets_store::StoredLinkedFileDeletionNotice,
    ) -> Result<(), FilesRuntimeError> {
        let deleted_by = match notice.deleted_by_device_id.as_deref() {
            Some(device_id) => self.member_name_for_device(&notice.space_id, device_id)?,
            None => None,
        };
        let title = self
            .host
            .load_local_composed_ydoc_state(
                &notice.space_id,
                &notice.document_scope_id,
                &notice.document_stream_id,
            )
            .map_or_else(
                |diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::FILES_DELETION_TITLE_STATE;
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            diagnostic_discard_error
                                .diagnostic_retryable(),
                        );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&diagnostic_discard_error) },
                            diagnostic_discard_error
                                .diagnostic_retryable(),
                        );
                    None
                },
                Some,
            )
            .and_then(|composed| composed.state)
            .and_then(|state| {
                facets_store::document_file_use_in_ydoc_state(&state).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); }).map_or_else(
                    |diagnostic_discard_error| {
                        let diagnostic_discard_step =
                            crate::RuntimeDiagnosticErrorClass::FILES_DELETION_TITLE_USAGE;
                        self.diagnostics
                            .record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                        self.diagnostics
                            .record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                                    &diagnostic_discard_error,
                                ) },
                                false,
                            );
                        None
                    },
                    Some,
                )
            })
            .and_then(|usage| usage.title)
            .unwrap_or_else(|| "Untitled document".to_string());
        let document_id = notice
            .document_stream_id
            .rsplit(':')
            .next()
            .unwrap_or(&notice.document_stream_id);
        self.host
            .background_enqueue_linked_file_deleted_notification(
                notice.space_id.clone(),
                &notice.file_id,
                document_id,
                &title,
                deleted_by.as_deref(),
            )
            .map_err(|denial| {
                FilesRuntimeError::Authority(crate::FilesAuthorityError::RuntimeUnavailable(
                    crate::SyncGateRefusal::from(denial),
                ))
            })?;
        self.files.clear_linked_file_deletion_notice(notice)
    }

    fn member_name_for_device(
        &self,
        space_id: &facets_sync::SpaceId,
        device_id: &str,
    ) -> Result<Option<String>, FilesRuntimeError> {
        let Some(binding) = self
            .authority
            .lock_account_binding()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
        else {
            return Ok(None);
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::from)?;
        let Some(device) = store.load_space_device_authority_record(space_id, device_id)? else {
            return Ok(None);
        };
        let Some(member) =
            store.load_space_member_authority_record(space_id, &device.participant_id)?
        else {
            return Ok(None);
        };
        Ok(self
            .host
            .files_member_presentation(store.as_mut(), &binding, &member)
            .map_or_else(
                |diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::FILES_MEMBER_NAME;
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                                &diagnostic_discard_error,
                            ) },
                            false,
                        );
                    None
                },
                Some,
            )
            .and_then(|presentation| presentation.name))
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_documents_using_file(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
    ) -> Result<Vec<DocumentFileUsage>, FilesRuntimeError> {
        self.documents_using_file(space_id, file_id)
    }

    pub(crate) fn documents_using_file(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
    ) -> Result<Vec<DocumentFileUsage>, FilesRuntimeError> {
        let prefix = format!(
            "project-document:{}:",
            facets_sync::ScopeId::for_space(space_id)
        );
        let mut usages = Vec::new();
        for binding in self.host.list_local_surface_bindings(space_id, &prefix)? {
            let Some(project_id) = binding
                .binding_key
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(&format!(":{}", binding.display_id)))
            else {
                continue;
            };
            let composed = self.host.load_local_composed_ydoc_state(
                space_id,
                &binding.scope_id,
                &binding.stream_id,
            )?;
            let Some(state) = composed.state else {
                continue;
            };
            let used =
                facets_store::document_file_use_in_ydoc_state(&state).inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })?;
            if used.file_ids.contains(file_id) {
                usages.push(DocumentFileUsage {
                    project_id: project_id.to_string(),
                    document_id: binding.display_id.clone(),
                    title: used.title,
                });
            }
        }
        Ok(usages)
    }

    pub fn embed_file_in_document(
        &self,
        request: EmbedFileInDocumentRequest,
    ) -> Result<FileEmbedSummary, FilesRuntimeError> {
        let space_id = request.space_id.clone();
        let source = match request.source {
            EmbedFileSource::ExistingFile { file_id } => {
                return self.query_file_embeds(&space_id, &[file_id])?.pop().ok_or(
                    FilesRuntimeError::Store(StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    }),
                );
            }
            EmbedFileSource::NewFile(source) => source,
        };
        let folder_node_id = self.ensure_linked_document_folder(
            &space_id,
            &request.project_id,
            &request.document_id,
            &request.document_title,
        )?;
        let store_generation = self.authority.store_access_generation();
        let context = self
            .host
            .current_file_authority_context_for_space(&space_id)?;
        context.require_publish()?;
        self.ensure_file_tree_sync_stream_ready(&space_id)?;
        let created = self.files.create_document_embed_file(
            CreateProjectFileRequest {
                space_id: space_id.clone(),
                project_id: request.project_id,
                declared_media_type: None,
                source,
            },
            folder_node_id,
            &request.client_mutation_id,
            &context,
            crate::files::FileIngestAuthority {
                commit: &mut || {
                    let context = self
                        .host
                        .current_file_authority_context_for_space(&space_id)?;
                    context.require_publish()?;
                    Ok(context)
                },
                store_access: &|| {
                    self.authority
                        .enter_store_access_in_generation(store_generation)
                        .ok_or_else(|| {
                            crate::RuntimeStoreAccessError::LocalStoreNotOpen {
                                state: crate::runtime_foundation::command_status::LocalRuntimeState::Locked,
                            }
                            .into()
                        })
                },
            },
        )?;
        self.refresh_file_read_models_after_create(&space_id, &context);
        self.query_file_embeds(&space_id, &[created.file_id])?
            .pop()
            .ok_or(FilesRuntimeError::Store(
                StoreError::InvalidFileMaterializationState {
                    cause: facets_store::StoreFileMaterializationCause::Direct,
                },
            ))
    }

    pub fn query_file_embeds(
        &self,
        space_id: &facets_sync::SpaceId,
        file_ids: &[String],
    ) -> Result<Vec<FileEmbedSummary>, FilesRuntimeError> {
        let context = self
            .host
            .current_file_authority_context_for_space(space_id)?;
        let mut embeds = Vec::with_capacity(file_ids.len());
        for file_id in file_ids {
            let Some(manifest) = self.files.load_file_manifest_row(file_id)? else {
                let availability = match self.files.load_file_manifest_tombstone(file_id)? {
                    Some(_) => FileEmbedAvailability::Deleted,
                    None => FileEmbedAvailability::BeingAdded,
                };
                embeds.push(absent_file_embed(space_id, file_id, availability));
                continue;
            };
            if manifest.space_id != *space_id {
                embeds.push(absent_file_embed(
                    space_id,
                    file_id,
                    FileEmbedAvailability::Deleted,
                ));
                continue;
            }
            let permitted_actions = self
                .files
                .file_manifest_summary(file_id, &context)?
                .map(|summary| summary.permitted_actions)
                .unwrap_or_default();
            embeds.push(
                self.files
                    .file_embed_summary_for_manifest(&manifest, permitted_actions)?,
            );
        }
        Ok(embeds)
    }

    pub fn read_file_embed_bytes(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        rendition: FileEmbedRendition,
    ) -> Result<FileEmbedBytes, FilesRuntimeError> {
        let manifest = self
            .files
            .load_file_manifest_row(file_id)?
            .filter(|manifest| manifest.space_id == *space_id)
            .ok_or({
                FilesRuntimeError::MissingFileMetadata(
                    crate::RuntimeDiagnosticErrorClass::FILES_METADATA_READ_FILE_EMBED_BYTES_1,
                )
            })?;
        self.authorize_file_materialization(&manifest.file_id, &manifest.scope_id)?;
        self.files.file_embed_bytes(&manifest, rendition)
    }

    pub fn write_file_embed_original_to_writer(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        writer: &mut dyn std::io::Write,
    ) -> Result<(), FilesRuntimeError> {
        self.write_file_embed_original_with_relay(space_id, file_id, writer, || {
            let configured = self
                .host
                .configured_cloud_relay_config_for_sync_context()
                .map_err(|error| super::super::files_runtime_error_from_cloud_relay_config_error(error,&self.files.store,crate::RuntimeDiagnosticErrorClass::FILES_REMOTE_CONFIG_FILES_DOCUMENT_EMBED_OPERATIONS_WRITE_FILE_EMBED_ORIGINAL_TO_WRITER_1))?;
            Ok((
                configured.relay_config,
                Some(configured.cloud_session_fence),
            ))
        })
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn write_file_embed_original_to_writer_with_relay_config(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        relay_config: facets_sync::RelayClientConfig,
        writer: &mut dyn std::io::Write,
    ) -> Result<(), FilesRuntimeError> {
        self.write_file_embed_original_with_relay(space_id, file_id, writer, || {
            Ok((relay_config, None))
        })
    }

    fn write_file_embed_original_with_relay(
        &self,
        space_id: &facets_sync::SpaceId,
        file_id: &str,
        writer: &mut dyn std::io::Write,
        relay: impl FnOnce() -> Result<
            (
                facets_sync::RelayClientConfig,
                Option<crate::RuntimeCloudSessionRequestFence>,
            ),
            FilesRuntimeError,
        >,
    ) -> Result<(), FilesRuntimeError> {
        let manifest = self
            .files
            .load_file_manifest_row(file_id)?
            .filter(|manifest| manifest.space_id == *space_id)
            .ok_or(FilesRuntimeError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_WRITE_FILE_EMBED_ORIGINAL_WITH_RELAY_1))?;
        let original_local = self
            .files
            .store
            .files_store_handle_lock()?
            .file_revision_encryption_frames_exist(
                &manifest.file_id,
                &manifest.revision_id,
                facets_store::FileRevisionRendition::Original,
            )?;
        if original_local {
            return self
                .write_file_plaintext_to_writer(file_id, writer)
                .map(|_| ());
        }
        self.authorize_file_materialization(&manifest.file_id, &manifest.scope_id)?;
        let (relay_config, cloud_session_fence) = relay()?;
        self.require_remote_file_authority()?;
        let client = super::super::object_broker_transport::ObjectBrokerClient::new(relay_config)?;
        let verifier = cloud_session_fence
            .as_ref()
            .map(|fence| self.host.file_cloud_session_fence_verifier(fence));
        self.files
            .stream_remote_original_to_writer(&manifest, &client, verifier.as_ref(), writer)
    }

    pub fn fetch_open_document_embed_previews(
        &self,
        space_id: &facets_sync::SpaceId,
        file_ids: &[String],
    ) {
        let file_ids = self.space_file_ids(space_id, file_ids);
        if let Err(error) = self.fetch_embedded_file_previews(&file_ids) {
            report_files_failure(
                self,
                crate::RuntimeDiagnosticStage::FILES_TREE_PUBLICATION,
                error.gate_failure(),
            );
        }
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn fetch_open_document_embed_previews_with_relay_config(
        &self,
        space_id: &facets_sync::SpaceId,
        file_ids: &[String],
        relay_config: facets_sync::RelayClientConfig,
    ) -> Result<(), FilesRuntimeError> {
        let file_ids = self.space_file_ids(space_id, file_ids);
        self.require_remote_file_authority()?;
        let client = super::super::object_broker_transport::ObjectBrokerClient::new(relay_config)?;
        self.fetch_embedded_file_previews_with_broker(&file_ids, &client, None)
    }

    fn space_file_ids(
        &self,
        space_id: &facets_sync::SpaceId,
        file_ids: &[String],
    ) -> std::collections::BTreeSet<String> {
        file_ids
            .iter()
            .filter(|file_id| {
                self.files
                    .load_file_manifest_row(file_id)
                    .map_or_else(
                        |diagnostic_discard_error| {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::FILES_SPACE_MANIFEST;
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_error.diagnostic_class(),
                                false,
                            );
                            None
                        },
                        Some,
                    )
                    .flatten()
                    .is_some_and(|manifest| manifest.space_id == *space_id)
            })
            .cloned()
            .collect()
    }
}

fn absent_file_embed(
    space_id: &facets_sync::SpaceId,
    file_id: &str,
    availability: FileEmbedAvailability,
) -> FileEmbedSummary {
    FileEmbedSummary {
        space_id: space_id.clone(),
        file_id: file_id.to_string(),
        display_name: String::new(),
        size_bytes: 0,
        extension_hint: None,
        availability,
        original_available: false,
        open_action: FileEmbedOpenAction::Unavailable,
        display: FileEmbedDisplay::Attachment,
        permitted_actions: Vec::new(),
    }
}
