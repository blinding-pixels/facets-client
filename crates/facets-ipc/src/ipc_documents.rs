use facets_sync::SpaceId;
use std::sync::atomic::{AtomicU64, Ordering};

use base64::{engine::general_purpose::STANDARD as BASE64_STANDARD, Engine};
use facets_clock_entropy::positive_unix_time_ms;
use facets_runtime::{FacetsRuntime, RuntimeStoreAccessError};
use facets_store::{NewOpaqueUpdate, StoreError, StoredSurfaceBinding};
use serde::{Deserialize, Serialize};

use crate::{unix_ms_to_iso, SpaceRefusalReasonDto};

static NEXT_DOCUMENT_BINDING_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryProjectDocumentsRequestDto {
    pub space_id: SpaceId,
    pub source_project_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ProjectDocumentScopeDto {
    pub space_id: SpaceId,
    pub source_project_id: String,
    pub document_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryProjectDocumentRequestDto {
    #[serde(flatten)]
    pub scope: ProjectDocumentScopeDto,
    pub known_version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ProjectDocumentSummaryDto {
    pub space_id: SpaceId,
    pub source_project_id: String,
    pub document_id: String,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub grant_epoch: u64,
    pub updated_at: Option<String>,
    pub arriving: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryProjectDocumentsResponseDto {
    pub documents: Vec<ProjectDocumentSummaryDto>,
    pub active_document_id: Option<String>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateProjectDocumentResponseDto {
    pub document: Option<ProjectDocumentSummaryDto>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    #[serde(skip_serializing)]
    pub diagnostic_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ActiveProjectDocumentDto {
    #[serde(flatten)]
    pub summary: ProjectDocumentSummaryDto,
    pub snapshot_encoding: DocumentSnapshotEncodingDto,
    #[serde(serialize_with = "serialize_json_ydoc_state")]
    #[cfg_attr(
        feature = "specta-types",
        specta(type = Option<crate::YdocStateBytes>)
    )]
    pub state: Option<Vec<u8>>,
    pub writer_client_id: u64,
    pub version: Option<String>,
    pub character_limit: u32,
}

pub fn encode_project_document_frame(
    mut response: QueryProjectDocumentResponseDto,
) -> Result<Vec<u8>, std::io::Error> {
    let state = response
        .document
        .as_mut()
        .and_then(|document| document.state.take())
        .unwrap_or_default();
    let metadata = serde_json::to_vec(&response).map_err(std::io::Error::other)?;
    let metadata_length =
        u32::try_from(metadata.len()).map_err(|std::num::TryFromIntError { .. }| {
            std::io::Error::other("project document metadata exceeds frame header")
        })?;
    let mut frame = Vec::with_capacity(4 + metadata.len() + state.len());
    frame.extend_from_slice(&metadata_length.to_le_bytes());
    frame.extend_from_slice(&metadata);
    frame.extend_from_slice(&state);
    Ok(frame)
}

pub(crate) fn serialize_json_ydoc_state<S: serde::Serializer>(
    state: &Option<Vec<u8>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    match state {
        Some(state) => serializer.serialize_some(&BASE64_STANDARD.encode(state)),
        None => serializer.serialize_none(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DocumentSnapshotEncodingDto {
    #[serde(rename = "y-update-v1")]
    YUpdateV1,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueryProjectDocumentResponseDto {
    pub document: Option<ActiveProjectDocumentDto>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
    #[serde(skip_serializing)]
    pub diagnostic_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SaveDocumentUpdateRequestDto {
    #[serde(flatten)]
    pub scope: ProjectDocumentScopeDto,
    pub client_mutation_id: String,
    pub snapshot_encoding: DocumentSnapshotEncodingDto,
    pub update: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeleteProjectDocumentRequestDto {
    #[serde(flatten)]
    pub scope: ProjectDocumentScopeDto,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DocumentCommandStatusDto {
    Applied,
    Replayed,
    Denied,
    Unavailable,
}

impl DocumentCommandStatusDto {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Applied => "applied",
            Self::Replayed => "replayed",
            Self::Denied => "denied",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DocumentMutationResultDto {
    pub space_id: SpaceId,
    pub source_project_id: String,
    pub document_id: String,
    pub stream_id: Option<String>,
    pub accepted_epoch: Option<u64>,
    pub grant_epoch: Option<u64>,
    pub status: DocumentCommandStatusDto,
    pub version: Option<String>,
    pub updated_at: Option<String>,
    pub unavailable_reason: Option<SpaceRefusalReasonDto>,
}

pub fn list_project_documents(
    runtime: &FacetsRuntime,
    request: QueryProjectDocumentsRequestDto,
) -> QueryProjectDocumentsResponseDto {
    let read_grant = match runtime.current_local_space_read_grant(&request.space_id) {
        Ok(authority) => authority,
        Err(error) => {
            return QueryProjectDocumentsResponseDto {
                documents: Vec::new(),
                active_document_id: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
            };
        }
    };
    let authority = &read_grant.grant;
    if read_grant.access_kind == facets_runtime::LocalSpaceReadAccessKind::ActiveMember {
        if let Err(error) = runtime
            .spaces()
            .ensure_project_document_baseline_ready(&request.space_id)
        {
            return QueryProjectDocumentsResponseDto {
                documents: Vec::new(),
                active_document_id: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
            };
        }
    }
    let bindings = match list_project_document_bindings(
        runtime,
        &request.space_id,
        &request.source_project_id,
    ) {
        Ok(bindings) => bindings,
        Err(error) => {
            return QueryProjectDocumentsResponseDto {
                documents: Vec::new(),
                active_document_id: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
            };
        }
    };
    let arriving = match runtime
        .project_documents()
        .arriving_join_document_ids(&request.space_id)
    {
        Ok(arriving) => arriving,
        Err(error) => {
            return QueryProjectDocumentsResponseDto {
                documents: Vec::new(),
                active_document_id: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
            };
        }
    };

    let mut documents_with_activity = Vec::with_capacity(bindings.len());
    for binding in &bindings {
        let latest_update_at = match runtime.load_latest_local_opaque_update(
            &request.space_id,
            &binding.scope_id,
            &binding.stream_id,
        ) {
            Ok(update) => update.map(|stored| stored.stored_at_unix_ms),
            Err(error) => {
                return QueryProjectDocumentsResponseDto {
                    documents: Vec::new(),
                    active_document_id: None,
                    unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
                };
            }
        };
        let updated_at_unix_ms = latest_update_at.unwrap_or(binding.updated_at_unix_ms);
        documents_with_activity.push((
            project_document_summary(
                binding,
                &request.space_id,
                &request.source_project_id,
                authority.accepted_epoch,
                authority.grant_epoch,
                Some(unix_ms_to_iso(updated_at_unix_ms)),
                arriving.contains(&binding.stream_id),
            ),
            updated_at_unix_ms,
            latest_update_at.is_some(),
        ));
    }

    let active_document_id = documents_with_activity
        .iter()
        .filter(|(document, _, _)| !document.arriving)
        .max_by_key(|(_, updated_at_unix_ms, has_updates)| (*updated_at_unix_ms, *has_updates))
        .map(|(document, _, _)| document.document_id.clone());
    let documents = documents_with_activity
        .into_iter()
        .map(|(document, _, _)| document)
        .collect::<Vec<_>>();

    QueryProjectDocumentsResponseDto {
        documents,
        active_document_id,
        unavailable_reason: None,
    }
}

pub fn create_project_document(
    runtime: &FacetsRuntime,
    request: QueryProjectDocumentsRequestDto,
) -> CreateProjectDocumentResponseDto {
    match create_project_document_binding(runtime, &request.space_id, &request.source_project_id) {
        Ok(binding) => match runtime.current_local_surface_grant(&request.space_id) {
            Ok(authority) => CreateProjectDocumentResponseDto {
                document: Some(project_document_summary(
                    &binding,
                    &request.space_id,
                    &request.source_project_id,
                    authority.accepted_epoch,
                    authority.grant_epoch,
                    Some(unix_ms_to_iso(binding.updated_at_unix_ms)),
                    false,
                )),
                unavailable_reason: None,
                diagnostic_reason: None,
            },
            Err(error) => CreateProjectDocumentResponseDto {
                document: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
                diagnostic_reason: Some(document_access_diagnostic_reason(
                    "refresh-authority",
                    &error,
                )),
            },
        },
        Err(error) => CreateProjectDocumentResponseDto {
            document: None,
            unavailable_reason: Some(documents_refusal_reason(runtime, &error.source)),
            diagnostic_reason: Some(document_access_diagnostic_reason(
                error.stage,
                &error.source,
            )),
        },
    }
}

pub fn get_project_document(
    runtime: &FacetsRuntime,
    QueryProjectDocumentRequestDto {
        scope,
        known_version,
    }: QueryProjectDocumentRequestDto,
) -> QueryProjectDocumentResponseDto {
    let read_grant = match runtime.current_local_space_read_grant(&scope.space_id) {
        Ok(authority) => authority,
        Err(error) => {
            return QueryProjectDocumentResponseDto {
                document: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
                diagnostic_reason: Some(document_access_diagnostic_reason(
                    "authorize-scope",
                    &error,
                )),
            };
        }
    };
    let authority = &read_grant.grant;
    let binding = match resolve_project_document_binding(
        runtime,
        &scope.space_id,
        &scope.source_project_id,
        &scope.document_id,
    ) {
        Ok(Some(binding)) => binding,
        Ok(None) => {
            return QueryProjectDocumentResponseDto {
                document: None,
                unavailable_reason: Some(SpaceRefusalReasonDto::DocumentNotFound),
                diagnostic_reason: Some("resolve-binding.document-not-found".to_string()),
            };
        }
        Err(error) => {
            return QueryProjectDocumentResponseDto {
                document: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
                diagnostic_reason: Some(document_access_diagnostic_reason(
                    "resolve-binding",
                    &error,
                )),
            };
        }
    };
    if read_grant.access_kind == facets_runtime::LocalSpaceReadAccessKind::ActiveMember {
        if let Err(error) = runtime
            .spaces()
            .ensure_project_document_baseline_ready(&scope.space_id)
        {
            return QueryProjectDocumentResponseDto {
                document: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
                diagnostic_reason: Some(document_access_diagnostic_reason(
                    "baseline-readiness",
                    &error,
                )),
            };
        }
    }

    let composed = match runtime.load_local_composed_ydoc_state(
        &scope.space_id,
        &binding.scope_id,
        &binding.stream_id,
        known_version.as_deref(),
    ) {
        Ok(composed) => composed,
        Err(error) => {
            return QueryProjectDocumentResponseDto {
                document: None,
                unavailable_reason: Some(documents_refusal_reason(runtime, &error)),
                diagnostic_reason: Some(document_access_diagnostic_reason("load-updates", &error)),
            };
        }
    };

    let summary = ProjectDocumentSummaryDto {
        updated_at: composed
            .latest_stored_at_unix_ms
            .map(unix_ms_to_iso)
            .or_else(|| Some(unix_ms_to_iso(binding.updated_at_unix_ms))),
        ..project_document_summary(
            &binding,
            &scope.space_id,
            &scope.source_project_id,
            authority.accepted_epoch,
            authority.grant_epoch,
            Some(unix_ms_to_iso(binding.updated_at_unix_ms)),
            false,
        )
    };

    QueryProjectDocumentResponseDto {
        document: Some(ActiveProjectDocumentDto {
            summary,
            snapshot_encoding: DocumentSnapshotEncodingDto::YUpdateV1,
            state: composed.state,
            writer_client_id: composed.writer_client_id,
            version: composed
                .latest_sequence
                .map(|sequence| sequence.to_string()),
            character_limit: facets_sync::DOCUMENT_CHARACTER_LIMIT,
        }),
        unavailable_reason: None,
        diagnostic_reason: None,
    }
}

pub fn save_document_update(
    runtime: &FacetsRuntime,
    request: SaveDocumentUpdateRequestDto,
) -> DocumentMutationResultDto {
    let SaveDocumentUpdateRequestDto {
        scope,
        client_mutation_id,
        snapshot_encoding: _,
        update,
    } = request;
    match BASE64_STANDARD.decode(update) {
        Ok(update_bytes) => {
            save_document_update_bytes(runtime, scope, client_mutation_id, update_bytes)
        }
        Err(error) => {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "local-bridge-dispatch",
                    facets_runtime::RuntimeDiagnosticStage::DOCUMENT_LANE_AUTHORSHIP,
                    facets_runtime::Base64FailureSite::IpcDocumentUpdateBase64.class(&error),
                    false,
                );
            unavailable_mutation_result(scope, None, None, SpaceRefusalReasonDto::Unavailable)
        }
    }
}

pub fn save_document_update_bytes(
    runtime: &FacetsRuntime,
    scope: ProjectDocumentScopeDto,
    client_mutation_id: String,
    update_bytes: Vec<u8>,
) -> DocumentMutationResultDto {
    let authority = match runtime.current_local_surface_grant(&scope.space_id) {
        Ok(authority) => authority,
        Err(error) => return refused_mutation_result(runtime, scope, None, None, &error),
    };

    let binding = match resolve_project_document_binding(
        runtime,
        &scope.space_id,
        &scope.source_project_id,
        &scope.document_id,
    ) {
        Ok(Some(binding)) => binding,
        Ok(None) => {
            return denied_mutation_result(
                scope,
                Some(&authority),
                SpaceRefusalReasonDto::DocumentNotFound,
            );
        }
        Err(error) => {
            return refused_mutation_result(runtime, scope, None, Some(&authority), &error)
        }
    };

    match runtime
        .project_documents()
        .author_project_document_lane_update(
            &scope.space_id,
            NewOpaqueUpdate {
                scope_id: binding.scope_id.clone(),
                stream_id: binding.stream_id.clone(),
                expected_after_sequence: None,
                update_bytes,
                origin_id: None,
            },
            &client_mutation_id,
        ) {
        Ok(authorship) => {
            runtime.spawn_eager_document_lane_publish_attempt(authorship.outbox.first());
            let stored = authorship.append;
            DocumentMutationResultDto {
                space_id: scope.space_id,
                source_project_id: scope.source_project_id,
                document_id: binding.display_id,
                stream_id: Some(binding.stream_id),
                accepted_epoch: Some(authority.accepted_epoch),
                grant_epoch: Some(authority.grant_epoch),
                status: match stored.status {
                    facets_store::OpaqueUpdateAppendStatus::Applied => {
                        DocumentCommandStatusDto::Applied
                    }
                    facets_store::OpaqueUpdateAppendStatus::Replayed => {
                        DocumentCommandStatusDto::Replayed
                    }
                },
                version: Some(stored.update.sequence.to_string()),
                updated_at: Some(unix_ms_to_iso(stored.update.stored_at_unix_ms)),
                unavailable_reason: None,
            }
        }
        Err(facets_runtime::DocumentLaneAuthorshipError::Authorship(error)) => {
            refused_mutation_result(runtime, scope, None, Some(&authority), &error)
        }
    }
}

fn denied_mutation_result(
    scope: ProjectDocumentScopeDto,
    authority: Option<&facets_runtime::SpaceSyncGrant>,
    reason: SpaceRefusalReasonDto,
) -> DocumentMutationResultDto {
    DocumentMutationResultDto {
        space_id: scope.space_id,
        source_project_id: scope.source_project_id,
        document_id: scope.document_id,
        stream_id: None,
        accepted_epoch: authority.map(|authority| authority.accepted_epoch),
        grant_epoch: authority.map(|authority| authority.grant_epoch),
        status: DocumentCommandStatusDto::Denied,
        version: None,
        updated_at: None,
        unavailable_reason: Some(reason),
    }
}

pub fn delete_project_document(
    runtime: &FacetsRuntime,
    request: DeleteProjectDocumentRequestDto,
) -> DocumentMutationResultDto {
    let scope = request.scope;
    let Ok(client_mutation_id) =
        facets_crypto::ClientMutationId::parse(&request.client_mutation_id)
    else {
        return unavailable_mutation_result(scope, None, None, SpaceRefusalReasonDto::Unavailable);
    };
    let authority = match runtime.current_local_surface_grant(&scope.space_id) {
        Ok(authority) => authority,
        Err(error) => return refused_mutation_result(runtime, scope, None, None, &error),
    };
    let binding = match resolve_project_document_binding(
        runtime,
        &scope.space_id,
        &scope.source_project_id,
        &scope.document_id,
    ) {
        Ok(Some(binding)) => binding,
        Ok(None) => {
            let binding_key = project_document_binding_key(
                &facets_sync::ScopeId::for_space(&scope.space_id),
                &scope.source_project_id,
                &scope.document_id,
            );
            match runtime
                .load_deleted_local_surface_stream_by_binding_key(&scope.space_id, &binding_key)
            {
                Ok(Some(deleted)) if deleted.display_id == scope.document_id => {
                    return DocumentMutationResultDto {
                        space_id: scope.space_id,
                        source_project_id: scope.source_project_id,
                        document_id: scope.document_id,
                        stream_id: Some(deleted.stream_id),
                        accepted_epoch: Some(authority.accepted_epoch),
                        grant_epoch: Some(authority.grant_epoch),
                        status: DocumentCommandStatusDto::Applied,
                        version: None,
                        updated_at: None,
                        unavailable_reason: None,
                    };
                }
                Ok(_) => {}
                Err(error) => {
                    return refused_mutation_result(runtime, scope, None, Some(&authority), &error)
                }
            }
            match runtime.load_pending_removal_local_surface_binding(&scope.space_id, &binding_key)
            {
                Ok(Some(pending)) if pending.display_id == scope.document_id => pending,
                Ok(_) => {
                    return unavailable_mutation_result(
                        scope,
                        None,
                        Some(&authority),
                        SpaceRefusalReasonDto::DocumentNotFound,
                    )
                }
                Err(error) => {
                    return refused_mutation_result(runtime, scope, None, Some(&authority), &error)
                }
            }
        }
        Err(error) => {
            return refused_mutation_result(runtime, scope, None, Some(&authority), &error)
        }
    };

    match runtime.spaces().delete_project_surface_binding(
        &scope.space_id,
        &scope.source_project_id,
        binding.clone(),
        &client_mutation_id,
    ) {
        Ok(()) => DocumentMutationResultDto {
            space_id: scope.space_id,
            source_project_id: scope.source_project_id,
            document_id: scope.document_id,
            stream_id: Some(binding.stream_id),
            accepted_epoch: Some(authority.accepted_epoch),
            grant_epoch: Some(authority.grant_epoch),
            status: DocumentCommandStatusDto::Applied,
            version: None,
            updated_at: None,
            unavailable_reason: None,
        },
        Err(error) => {
            refused_mutation_result(runtime, scope, Some(&binding), Some(&authority), &error)
        }
    }
}

fn refused_mutation_result(
    runtime: &facets_runtime::FacetsRuntime,
    scope: ProjectDocumentScopeDto,
    binding: Option<&StoredSurfaceBinding>,
    authority: Option<&facets_runtime::SpaceSyncGrant>,
    error: &RuntimeStoreAccessError,
) -> DocumentMutationResultDto {
    match crate::errors::space_authority_refusal(runtime, error) {
        crate::errors::SpaceAuthorityRefusal::Denied(reason) => {
            denied_mutation_result(scope, authority, reason)
        }
        crate::errors::SpaceAuthorityRefusal::Unavailable(reason) => {
            unavailable_mutation_result(scope, binding, authority, reason)
        }
    }
}

fn unavailable_mutation_result(
    scope: ProjectDocumentScopeDto,
    binding: Option<&StoredSurfaceBinding>,
    authority: Option<&facets_runtime::SpaceSyncGrant>,
    reason: SpaceRefusalReasonDto,
) -> DocumentMutationResultDto {
    DocumentMutationResultDto {
        space_id: scope.space_id,
        source_project_id: scope.source_project_id,
        document_id: scope.document_id,
        stream_id: binding.map(|binding| binding.stream_id.clone()),
        accepted_epoch: authority.map(|authority| authority.accepted_epoch),
        grant_epoch: authority.map(|authority| authority.grant_epoch),
        status: DocumentCommandStatusDto::Unavailable,
        version: None,
        updated_at: None,
        unavailable_reason: Some(reason),
    }
}

fn list_project_document_bindings(
    runtime: &FacetsRuntime,
    space_id: &facets_sync::SpaceId,
    source_project_id: &str,
) -> Result<Vec<StoredSurfaceBinding>, RuntimeStoreAccessError> {
    let scope_id = &facets_sync::ScopeId::for_space(space_id);
    let _ = runtime.current_local_space_read_grant(space_id)?;
    let binding_key_prefix = project_document_binding_key_prefix(scope_id, source_project_id);
    runtime.list_local_surface_bindings(space_id, &binding_key_prefix)
}

fn resolve_project_document_binding(
    runtime: &FacetsRuntime,
    space_id: &facets_sync::SpaceId,
    source_project_id: &str,
    document_id: &str,
) -> Result<Option<StoredSurfaceBinding>, RuntimeStoreAccessError> {
    let scope_id = &facets_sync::ScopeId::for_space(space_id);
    let _ = runtime.current_local_space_read_grant(space_id)?;
    runtime.load_local_surface_binding(
        space_id,
        &project_document_binding_key(scope_id, source_project_id, document_id),
    )
}

fn create_project_document_binding(
    runtime: &FacetsRuntime,
    space_id: &facets_sync::SpaceId,
    source_project_id: &str,
) -> Result<StoredSurfaceBinding, DocumentCreateBindingError> {
    let scope_id = &facets_sync::ScopeId::for_space(space_id);
    let _ = runtime
        .current_local_surface_grant(space_id)
        .map_err(|source| DocumentCreateBindingError {
            stage: "authorize-scope",
            source,
        })?;
    let binding_key_prefix = project_document_binding_key_prefix(scope_id, source_project_id);
    let _ = runtime
        .list_local_surface_bindings(space_id, &binding_key_prefix)
        .map_err(|source| DocumentCreateBindingError {
            stage: "list-bindings",
            source,
        })?;
    let minted_suffix = next_document_binding_suffix().ok_or(DocumentCreateBindingError {
        stage: "mint-document-id",
        source: RuntimeStoreAccessError::Store(StoreError::NumericRange {
            field:
                facets_store::StoreNumericField::IpcDocumentsCreateProjectDocumentBindingCheckRange,
            prior_cause: None,
        }),
    })?;
    let document_id = format!("document-{minted_suffix}");
    runtime
        .spaces()
        .create_project_surface_binding(
            space_id,
            source_project_id,
            &project_document_binding_key(scope_id, source_project_id, &document_id),
            &document_id,
        )
        .map_err(|source| DocumentCreateBindingError {
            stage: "commit-binding",
            source,
        })
}

#[derive(Debug)]
struct DocumentCreateBindingError {
    stage: &'static str,
    source: RuntimeStoreAccessError,
}

fn document_access_diagnostic_reason(
    stage: &'static str,
    error: &RuntimeStoreAccessError,
) -> String {
    format!("{stage}.{}", error.reason())
}

fn project_document_binding_key_prefix(
    scope_id: &facets_sync::ScopeId,
    source_project_id: &str,
) -> String {
    format!("project-document:{scope_id}:{source_project_id}:")
}

fn project_document_binding_key(
    scope_id: &facets_sync::ScopeId,
    source_project_id: &str,
    document_id: &str,
) -> String {
    format!("project-document:{scope_id}:{source_project_id}:{document_id}")
}

fn project_document_summary(
    binding: &StoredSurfaceBinding,
    space_id: &facets_sync::SpaceId,
    source_project_id: &str,
    accepted_epoch: u64,
    grant_epoch: u64,
    updated_at: Option<String>,
    arriving: bool,
) -> ProjectDocumentSummaryDto {
    ProjectDocumentSummaryDto {
        space_id: space_id.clone(),
        source_project_id: source_project_id.to_string(),
        document_id: binding.display_id.clone(),
        stream_id: binding.stream_id.clone(),
        accepted_epoch,
        grant_epoch,
        updated_at,
        arriving,
    }
}

fn next_document_binding_suffix() -> Option<String> {
    let millis = positive_unix_time_ms()?;
    let nonce = NEXT_DOCUMENT_BINDING_ID.fetch_add(1, Ordering::Relaxed);
    Some(format!("{millis}-{nonce}"))
}

fn documents_refusal_reason(
    runtime: &facets_runtime::FacetsRuntime,
    error: &RuntimeStoreAccessError,
) -> SpaceRefusalReasonDto {
    crate::errors::space_authority_refusal(runtime, error).reason()
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ExportDocumentRequestDto {
    pub suggested_file_stem: String,
    pub content: ExportDocumentContentDto,
    pub attachments: Vec<ExportDocumentAttachmentDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(
    tag = "format",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ExportDocumentContentDto {
    Markdown {
        markdown: String,
        attachments_folder_placeholder: String,
    },
    Pdf,
    Word {
        blocks: Vec<ExportDocumentBlockDto>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ExportDocumentAttachmentDto {
    pub space_id: facets_sync::SpaceId,
    pub file_id: String,
    pub file_name: String,
    pub rendition: ExportDocumentRenditionDto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ExportDocumentRenditionDto {
    Original,
    Preview,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ExportDocumentBlockDto {
    pub kind: ExportDocumentBlockKindDto,
    pub quote_depth: u8,
    pub list: Option<ExportDocumentListPlaceDto>,
    pub runs: Vec<ExportDocumentRunDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ExportDocumentBlockKindDto {
    Paragraph,
    Heading {
        level: u8,
    },
    Code,
    File {
        file_id: String,
        label: String,
        image: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ExportDocumentListPlaceDto {
    pub list: u32,
    pub level: u8,
    pub ordered: bool,
    pub start: u32,
    pub marker: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ExportDocumentRunDto {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ImportDocumentMarkdownResponseDto {
    pub status: DocumentFileStatusDto,
    pub markdown: Option<String>,
    pub unavailable_reason: Option<crate::DocumentFileUnavailableReasonDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ExportDocumentResponseDto {
    pub status: DocumentFileStatusDto,
    pub unavailable_reason: Option<crate::DocumentFileUnavailableReasonDto>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DocumentFileStatusDto {
    Selected,
    Written,
    Cancelled,
    Denied,
    Unavailable,
}
