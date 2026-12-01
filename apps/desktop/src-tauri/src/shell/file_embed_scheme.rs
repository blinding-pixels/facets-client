use tauri::http::{header, Response, StatusCode};
use tauri::{Manager, Runtime};

pub(crate) const FILE_EMBED_SCHEME: &str = "facets-file";

pub(crate) fn register_file_embed_scheme<R: Runtime>(
    builder: tauri::Builder<R>,
) -> tauri::Builder<R> {
    builder.register_asynchronous_uri_scheme_protocol(
        FILE_EMBED_SCHEME,
        |context, request, responder| {
            let app = context.app_handle().clone();
            let target = file_embed_target(request.uri());
            tauri::async_runtime::spawn_blocking(move || {
                let runtime = app.state::<facets_runtime::FacetsRuntime>();
                let response = runtime
                    .host_handoff()
                    .and_then(|handoff| {
                        let (space_id, file_id, rendition) = target?;
                        let embed = runtime.files().read_file_embed_bytes(
                            &space_id.into(),
                            &file_id,
                            rendition,
                        );
                        let embed = match embed {
                            Ok(embed) => embed,
                            Err(error) => {
                                runtime
                                    .runtime_diagnostics_recorder()
                                    .record_runtime_local_failure(
                                        "desktop-embed-read",
                                        facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                                        error.diagnostic_class(),
                                        false,
                                    );
                                return None;
                            }
                        };
                        file_embed_response_under_host_handoff(
                            &runtime.runtime_diagnostics_recorder(),
                            &handoff,
                            embed,
                        )
                    })
                    .unwrap_or_else(not_found);
                responder.respond(response);
            });
        },
    )
}

pub(crate) fn file_embed_response_under_host_handoff(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    handoff: &facets_runtime::NativeHostHandoffLease<'_>,
    mut embed: facets_runtime::FileEmbedBytes,
) -> Option<Response<Vec<u8>>> {
    if !handoff.still_live() {
        return None;
    }
    match Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, embed.content_type)
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CACHE_CONTROL, "no-store")
        .body(std::mem::take(&mut *embed.bytes))
    {
        Ok(response) => Some(response),
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "desktop-embed-response",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                if error.is::<tauri::http::header::InvalidHeaderValue>() {
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_EMBED_RESPONSE_HEADER_VALUE
                } else {
                    facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_EMBED_RESPONSE_UNRECOGNIZED
                },
                false,
            );
            None
        }
    }
}

fn file_embed_target(
    uri: &tauri::http::Uri,
) -> Option<(String, String, facets_runtime::FileEmbedRendition)> {
    let host = uri.host()?;
    let mut segments = uri
        .path()
        .split('/')
        .filter(|segment| !segment.is_empty())
        .map(str::to_string);
    let space_id = if host == format!("{FILE_EMBED_SCHEME}.localhost") {
        segments.next()?
    } else {
        host.to_string()
    };
    let file_id = segments.next()?;
    let rendition = match segments.next()?.as_str() {
        "preview" => facets_runtime::FileEmbedRendition::Preview,
        "original" => facets_runtime::FileEmbedRendition::Original,
        _ => return None,
    };
    if segments.next().is_some() {
        return None;
    }
    Some((space_id, file_id, rendition))
}

fn not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header("X-Content-Type-Options", "nosniff")
        .header(header::CACHE_CONTROL, "no-store")
        .body(Vec::new())
        .unwrap_or_default()
}
