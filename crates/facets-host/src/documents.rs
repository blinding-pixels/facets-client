use crate::{present_local_change, CommandHost, PickedFileKind};
use facets_ipc::{
    export_document_under_host_handoff, import_markdown_under_host_handoff, AppRuntimeSurfaceDto,
};

pub fn facets_documents_list_project_documents(
    host: &impl CommandHost,
    request: facets_ipc::QueryProjectDocumentsRequestDto,
) -> facets_ipc::QueryProjectDocumentsResponseDto {
    facets_ipc::list_project_documents(host.runtime(), request)
}

pub fn facets_documents_create_project_document(
    host: &impl CommandHost,
    request: facets_ipc::QueryProjectDocumentsRequestDto,
) -> facets_ipc::CreateProjectDocumentResponseDto {
    let response = facets_ipc::create_project_document(host.runtime(), request);
    present_local_change(
        host,
        [AppRuntimeSurfaceDto::Spaces],
        facets_dispatch::local_created_document_sync_wake(host.runtime(), &response),
    );
    response
}

pub fn facets_documents_get_project_document(
    host: &impl CommandHost,
    request: facets_ipc::QueryProjectDocumentRequestDto,
) -> facets_ipc::QueryProjectDocumentResponseDto {
    facets_ipc::get_project_document(host.runtime(), request)
}

pub fn facets_documents_save_document_update(
    host: &impl CommandHost,
    request: facets_ipc::SaveDocumentUpdateRequestDto,
) -> facets_ipc::DocumentMutationResultDto {
    let response = facets_ipc::save_document_update(host.runtime(), request);
    finish_document_mutation(host, &response, AppRuntimeSurfaceDto::Documents);
    response
}

pub fn facets_documents_delete_project_document(
    host: &impl CommandHost,
    request: facets_ipc::DeleteProjectDocumentRequestDto,
) -> facets_ipc::DocumentMutationResultDto {
    let response = facets_ipc::delete_project_document(host.runtime(), request);
    finish_document_mutation(host, &response, AppRuntimeSurfaceDto::Spaces);
    response
}

fn finish_document_mutation(
    host: &impl CommandHost,
    response: &facets_ipc::DocumentMutationResultDto,
    surface: AppRuntimeSurfaceDto,
) {
    present_local_change(
        host,
        [surface],
        facets_dispatch::local_document_mutation_sync_wake(host.runtime(), response),
    );
}

pub fn facets_documents_query_file_embeds(
    host: &impl CommandHost,
    request: facets_ipc::QueryFileEmbedsRequestDto,
) -> facets_ipc::QueryFileEmbedsResponseDto {
    let space_id = request.space_id.clone();
    let file_ids = request.file_ids.clone();
    let response = facets_ipc::query_file_embeds(host.runtime(), request);
    if response.unavailable_reason.is_none() {
        let fetcher = host.clone();
        host.spawn_background(move || {
            fetcher
                .runtime()
                .files()
                .fetch_open_document_embed_previews(&space_id, &file_ids);
        });
    }
    response
}

pub fn facets_documents_embed_file(
    host: &impl CommandHost,
    request: facets_ipc::EmbedFileRequestDto,
) -> facets_ipc::EmbedFileResponseDto {
    let response = facets_ipc::embed_file(host.runtime(), request);
    crate::files::finish_file_mutation(host);
    response
}

pub fn facets_documents_embed_native_files(
    host: &impl CommandHost,
    request: facets_ipc::EmbedNativeFilesRequestDto,
) -> facets_ipc::EmbedNativeFilesResponseDto {
    let response = facets_ipc::embed_native_files(host.runtime(), request, |source| {
        host.native_file_sources(source)
    });
    crate::files::finish_file_mutation(host);
    response
}

pub async fn facets_documents_import_markdown_from_native_file(
    host: &impl CommandHost,
) -> facets_ipc::ImportDocumentMarkdownResponseDto {
    import_markdown_under_host_handoff(host.runtime(), |handoff| {
        Box::pin(host.pick_file(handoff, PickedFileKind::Markdown))
    })
    .await
}

pub async fn facets_documents_export_to_native_file(
    host: &impl CommandHost,
    request: facets_ipc::ExportDocumentRequestDto,
) -> facets_ipc::ExportDocumentResponseDto {
    let kind = match request.content {
        facets_ipc::ExportDocumentContentDto::Markdown { .. } => PickedFileKind::Markdown,
        facets_ipc::ExportDocumentContentDto::Pdf => PickedFileKind::Pdf,
        facets_ipc::ExportDocumentContentDto::Word { .. } => PickedFileKind::Word,
    };
    export_document_under_host_handoff(
        host.runtime(),
        request,
        |handoff, suggested_file_name| {
            Box::pin(host.choose_save_destination(handoff, kind, suggested_file_name))
        },
        |handoff, destination| Box::pin(host.print_document_pdf(handoff, destination)),
    )
    .await
}
