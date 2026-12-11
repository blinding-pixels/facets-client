use crate::CommandHost;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub const DOCUMENT_EDITOR_COMMANDS: [&str; 17] = [
    "facets_diagnostics_record_web_event",
    "facets_backend_status",
    "facets_background_status",
    "facets_relay_status",
    "facets_account_query_status",
    "facets_documents_get_project_document",
    "facets_documents_save_document_update",
    "facets_documents_query_file_embeds",
    "facets_documents_embed_file",
    "facets_documents_embed_native_files",
    "facets_documents_import_markdown_from_native_file",
    "facets_documents_export_to_native_file",
    "facets_files_prepare_delete",
    "facets_files_delete_permanently",
    "facets_files_open_externally",
    "facets_files_export",
    "facets_files_materialize",
];

#[derive(Deserialize)]
struct Envelope<Request> {
    #[serde(alias = "event")]
    request: Request,
}

fn recorded<Value>(
    host: &impl CommandHost,
    result: Result<Value, serde_json::Error>,
    class: facets_runtime::RuntimeDiagnosticErrorClass,
    site: facets_runtime::JsonFailureSite,
) -> Option<Value> {
    match result {
        Ok(value) => Some(value),
        Err(error) => {
            host.runtime()
                .runtime_diagnostics_recorder()
                .record_runtime_local_cause(
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    class,
                    site.class(error.classify()),
                    false,
                );
            None
        }
    }
}

fn decode<Request: DeserializeOwned>(host: &impl CommandHost, json: &str) -> Option<Request> {
    recorded(
        host,
        serde_json::from_str::<Envelope<Request>>(json).map(|envelope| envelope.request),
        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_DOCUMENT_EDITOR_REQUEST_INVALID,
        facets_runtime::JsonFailureSite::NativeDocumentEditorRequestDecodeJson,
    )
}

fn encode(host: &impl CommandHost, response: impl Serialize) -> Option<String> {
    recorded(
        host,
        serde_json::to_string(&response),
        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_DOCUMENT_EDITOR_RESPONSE_SERIALIZATION,
        facets_runtime::JsonFailureSite::NativeDocumentEditorResponseEncodeJson,
    )
}

pub fn document_editor_event(
    host: &impl CommandHost,
    event: facets_ipc::AppRuntimeUpdatedEventDto,
) -> Option<String> {
    recorded(
        host,
        serde_json::to_string(&facets_ipc::AppRuntimeUpdatedEventDto {
            surfaces: None,
            ..event
        }),
        facets_runtime::RuntimeDiagnosticErrorClass::NATIVE_DOCUMENT_EDITOR_RESPONSE_SERIALIZATION,
        facets_runtime::JsonFailureSite::NativeDocumentEditorEventEncodeJson,
    )
}

pub async fn document_editor_send(
    host: &impl CommandHost,
    command: &str,
    request_json: &str,
) -> Option<String> {
    match command {
        "facets_diagnostics_record_web_event" => {
            crate::diagnostics::record_web_event(
                host.diagnostics_folder().as_deref(),
                host.runtime(),
                decode(host, request_json)?,
            );
            encode(host, ())
        }
        "facets_backend_status" => encode(host, crate::facets_backend_status(host)),
        "facets_background_status" => encode(host, crate::facets_background_status(host)),
        "facets_relay_status" => encode(host, crate::facets_relay_status(host)),
        "facets_account_query_status" => encode(host, crate::facets_account_query_status(host)),
        "facets_documents_get_project_document" => encode(
            host,
            crate::facets_documents_get_project_document(host, decode(host, request_json)?),
        ),
        "facets_documents_save_document_update" => encode(
            host,
            crate::facets_documents_save_document_update(host, decode(host, request_json)?),
        ),
        "facets_documents_query_file_embeds" => encode(
            host,
            crate::facets_documents_query_file_embeds(host, decode(host, request_json)?),
        ),
        "facets_documents_embed_file" => encode(
            host,
            crate::facets_documents_embed_file(host, decode(host, request_json)?),
        ),
        "facets_documents_embed_native_files" => encode(
            host,
            crate::facets_documents_embed_native_files(host, decode(host, request_json)?),
        ),
        "facets_documents_import_markdown_from_native_file" => encode(
            host,
            crate::facets_documents_import_markdown_from_native_file(host).await,
        ),
        "facets_documents_export_to_native_file" => encode(
            host,
            crate::facets_documents_export_to_native_file(host, decode(host, request_json)?).await,
        ),
        "facets_files_prepare_delete" => encode(
            host,
            crate::facets_files_prepare_delete(host, decode(host, request_json)?),
        ),
        "facets_files_delete_permanently" => encode(
            host,
            crate::facets_files_delete_permanently(host, decode(host, request_json)?),
        ),
        "facets_files_open_externally" => encode(
            host,
            crate::facets_files_open_externally(host, decode(host, request_json)?),
        ),
        "facets_files_export" => encode(
            host,
            crate::facets_files_export(host, decode(host, request_json)?),
        ),
        "facets_files_materialize" => encode(
            host,
            crate::facets_files_materialize(host, decode(host, request_json)?),
        ),
        _ => None,
    }
}
