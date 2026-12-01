use super::mapping::{
    public_client_mutation_id_is_safe, public_identifier_is_safe, surface_unavailable_reason,
};
use super::{
    EmbedFileRequestDto, EmbedFileResponseDto, EmbedFileSourceDto, EmbedNativeFilesRequestDto,
    EmbedNativeFilesResponseDto, EmbedNativeFilesSourceDto, FacetsRuntime, FileEmbedDto,
    FilesUnavailableReasonDto, QueryFileEmbedsRequestDto, QueryFileEmbedsResponseDto,
};
use crate::ProjectDocumentScopeDto;
use facets_runtime::{CreateProjectFileSource, EmbedFileInDocumentRequest, EmbedFileSource};

pub fn query_file_embeds(
    runtime: &FacetsRuntime,
    request: QueryFileEmbedsRequestDto,
) -> QueryFileEmbedsResponseDto {
    if !public_identifier_is_safe(&request.space_id)
        || !request
            .file_ids
            .iter()
            .all(|file_id| public_identifier_is_safe(file_id))
    {
        return QueryFileEmbedsResponseDto {
            embeds: Vec::new(),
            unavailable_reason: Some(FilesUnavailableReasonDto::Unavailable),
        };
    }
    match runtime
        .files()
        .query_file_embeds(&request.space_id, &request.file_ids)
    {
        Ok(embeds) => QueryFileEmbedsResponseDto {
            embeds: embeds.into_iter().map(FileEmbedDto::from).collect(),
            unavailable_reason: None,
        },
        Err(error) => QueryFileEmbedsResponseDto {
            embeds: Vec::new(),
            unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
        },
    }
}

pub fn embed_file(runtime: &FacetsRuntime, request: EmbedFileRequestDto) -> EmbedFileResponseDto {
    let source = match request.source {
        EmbedFileSourceDto::ExistingFile { file_id } => EmbedFileSource::ExistingFile { file_id },
        EmbedFileSourceDto::PastedFile { file_name, bytes } => {
            match base64::Engine::decode(&base64::engine::general_purpose::STANDARD, bytes) {
                Ok(plaintext_bytes) => {
                    EmbedFileSource::NewFile(CreateProjectFileSource::PlaintextBytes {
                        display_name: file_name,
                        plaintext_bytes,
                    })
                }
                Err(error) => {
                    runtime
                        .runtime_diagnostics_recorder()
                        .record_runtime_local_failure(
                            "local-bridge-dispatch",
                            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                            facets_runtime::Base64FailureSite::IpcPastedFileBase64.class(&error),
                            false,
                        );
                    return embed_unavailable();
                }
            }
        }
    };
    embed(
        runtime,
        request.scope,
        request.client_mutation_id,
        request.document_title,
        source,
    )
}

pub fn embed_native_files(
    runtime: &FacetsRuntime,
    request: EmbedNativeFilesRequestDto,
    resolve_files: impl FnOnce(EmbedNativeFilesSourceDto) -> Vec<CreateProjectFileSource>,
) -> EmbedNativeFilesResponseDto {
    if !embed_scope_is_safe(&request.scope, &request.client_mutation_id) {
        return EmbedNativeFilesResponseDto {
            results: vec![embed_unavailable()],
        };
    }
    let files = resolve_files(request.source);
    if files.is_empty() {
        return EmbedNativeFilesResponseDto {
            results: vec![embed_unavailable()],
        };
    }
    EmbedNativeFilesResponseDto {
        results: files
            .into_iter()
            .enumerate()
            .map(|(index, file)| {
                embed(
                    runtime,
                    request.scope.clone(),
                    format!("{}-{index}", request.client_mutation_id),
                    request.document_title.clone(),
                    EmbedFileSource::NewFile(file),
                )
            })
            .collect(),
    }
}

fn embed_scope_is_safe(scope: &ProjectDocumentScopeDto, client_mutation_id: &str) -> bool {
    public_identifier_is_safe(&scope.space_id)
        && public_identifier_is_safe(&scope.source_project_id)
        && public_identifier_is_safe(&scope.document_id)
        && public_client_mutation_id_is_safe(client_mutation_id)
}

fn embed_unavailable() -> EmbedFileResponseDto {
    EmbedFileResponseDto {
        embed: None,
        unavailable_reason: Some(FilesUnavailableReasonDto::Unavailable),
    }
}

fn embed(
    runtime: &FacetsRuntime,
    scope: ProjectDocumentScopeDto,
    client_mutation_id: String,
    document_title: String,
    source: EmbedFileSource,
) -> EmbedFileResponseDto {
    if !embed_scope_is_safe(&scope, &client_mutation_id) {
        return embed_unavailable();
    }
    match runtime
        .files()
        .embed_file_in_document(EmbedFileInDocumentRequest {
            space_id: scope.space_id,
            project_id: scope.source_project_id,
            document_id: scope.document_id,
            document_title,
            client_mutation_id,
            source,
        }) {
        Ok(summary) => EmbedFileResponseDto {
            embed: Some(summary.into()),
            unavailable_reason: None,
        },
        Err(error) => EmbedFileResponseDto {
            embed: None,
            unavailable_reason: Some(surface_unavailable_reason(error.public_class())),
        },
    }
}
