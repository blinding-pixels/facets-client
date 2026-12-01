use crate::{
    DocumentMarkdownFileStatusDto as Status, DocumentMarkdownUnavailableReasonDto as Reason,
    ExportDocumentMarkdownRequestDto, ExportDocumentMarkdownResponseDto,
    ImportDocumentMarkdownResponseDto,
};

pub type NativePathChoice<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = Option<std::path::PathBuf>> + Send + 'a>>;

pub async fn import_markdown_under_host_handoff<'h>(
    runtime: &'h facets_runtime::FacetsRuntime,
    pick_source: impl for<'a> FnOnce(
        &'a facets_runtime::NativeHostHandoffLease<'h>,
    ) -> NativePathChoice<'a>,
) -> ImportDocumentMarkdownResponseDto {
    let Some(handoff) = runtime.host_handoff() else {
        return import_response(
            Status::Unavailable,
            None,
            Some(Reason::AuthorityUnavailable),
        );
    };
    let Some(native_picked_path) = pick_source(&handoff).await else {
        return import_response(Status::Cancelled, None, None);
    };
    let mut imported =
        read_markdown_from_native_path(&runtime.runtime_diagnostics_recorder(), native_picked_path);
    if !handoff.still_live() {
        if let Some(markdown) = imported.markdown.as_mut() {
            zeroize::Zeroize::zeroize(markdown);
        }
        return import_response(
            Status::Unavailable,
            None,
            Some(Reason::AuthorityUnavailable),
        );
    }
    imported
}

pub async fn export_markdown_under_host_handoff<'h>(
    runtime: &'h facets_runtime::FacetsRuntime,
    request: ExportDocumentMarkdownRequestDto,
    choose_destination: impl for<'a> FnOnce(
        &'a facets_runtime::NativeHostHandoffLease<'h>,
        String,
    ) -> NativePathChoice<'a>,
) -> ExportDocumentMarkdownResponseDto {
    let Some(handoff) = runtime.host_handoff() else {
        return export_response(Status::Unavailable, Some(Reason::AuthorityUnavailable));
    };
    let suggested_file_name = sanitize_markdown_export_file_name(&request.suggested_file_name);
    let Some(native_destination_path) = choose_destination(&handoff, suggested_file_name).await
    else {
        return export_response(Status::Cancelled, None);
    };
    tokio::task::block_in_place(|| {
        write_markdown_export(runtime, &handoff, request, native_destination_path)
    })
}

fn import_response(
    status: Status,
    markdown: Option<String>,
    unavailable_reason: Option<Reason>,
) -> ImportDocumentMarkdownResponseDto {
    ImportDocumentMarkdownResponseDto {
        status,
        markdown,
        unavailable_reason,
    }
}

fn export_response(
    status: Status,
    unavailable_reason: Option<Reason>,
) -> ExportDocumentMarkdownResponseDto {
    ExportDocumentMarkdownResponseDto {
        status,
        unavailable_reason,
    }
}

fn write_markdown_export(
    runtime: &facets_runtime::FacetsRuntime,
    handoff: &facets_runtime::NativeHostHandoffLease<'_>,
    request: ExportDocumentMarkdownRequestDto,
    mut native_destination_path: std::path::PathBuf,
) -> ExportDocumentMarkdownResponseDto {
    if !handoff.still_live() {
        return export_response(Status::Unavailable, Some(Reason::AuthorityUnavailable));
    }
    if native_destination_path.extension().is_none() {
        native_destination_path.set_extension("md");
    }
    let folder_name = markdown_attachments_folder_name(&native_destination_path);
    let markdown = zeroize::Zeroizing::new(request.markdown);
    let placeholder = request.attachments_folder_placeholder;
    let markdown = if placeholder.is_empty() {
        markdown
    } else {
        zeroize::Zeroizing::new(markdown.replace(
            &format!("<{placeholder}/"),
            &format!("<{}/", facets_runtime::encode_uri_component(&folder_name)),
        ))
    };
    let attachments_folder = native_destination_path
        .parent()
        .map(|parent| parent.join(&folder_name));
    let written = write_markdown_to_native_path(
        &runtime.runtime_diagnostics_recorder(),
        native_destination_path,
        &markdown,
    );
    if written.status != Status::Written || request.attachments.is_empty() {
        return written;
    }
    let Some(folder) = attachments_folder else {
        return written;
    };
    let attachments_incomplete =
        export_response(Status::Written, Some(Reason::AttachmentsIncomplete));
    if std::fs::create_dir_all(&folder).is_err() {
        return attachments_incomplete;
    }
    let mut complete = true;
    for attachment in request.attachments {
        if sanitize_markdown_export_component(&attachment.file_name) != attachment.file_name
            || attachment.file_name.is_empty()
        {
            complete = false;
            continue;
        }
        let staged = folder.join(format!(".{}.facets-export", attachment.file_name));
        let produced = std::fs::File::create(&staged).is_ok_and(|mut file| {
            runtime
                .files()
                .write_file_embed_original_to_writer(
                    &attachment.space_id,
                    &attachment.file_id,
                    &mut file,
                )
                .is_ok()
        });
        if !produced || std::fs::rename(&staged, folder.join(&attachment.file_name)).is_err() {
            let _ = std::fs::remove_file(&staged);
            complete = false;
        }
    }
    if complete {
        written
    } else {
        attachments_incomplete
    }
}

fn markdown_attachments_folder_name(markdown_path: &std::path::Path) -> String {
    let stem = markdown_path
        .file_stem()
        .map(|stem| stem.to_string_lossy())
        .unwrap_or_default();
    let base = format!("{} files", sanitize_markdown_export_component(&stem));
    let Some(parent) = markdown_path.parent() else {
        return base;
    };
    let replaced =
        zeroize::Zeroizing::new(std::fs::read_to_string(markdown_path).unwrap_or_default());
    std::iter::once(base.clone())
        .chain((2..).map(|number| format!("{base} {number}")))
        .find(|name| {
            !parent.join(name).exists()
                || replaced.contains(&format!("<{}/", facets_runtime::encode_uri_component(name)))
        })
        .unwrap_or(base)
}

fn sanitize_markdown_export_component(value: &str) -> String {
    value
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '\0' => '-',
            character if character.is_control() => '-',
            character => character,
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .to_string()
}

fn read_markdown_from_native_path(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    native_path: std::path::PathBuf,
) -> ImportDocumentMarkdownResponseDto {
    if !has_markdown_extension(&native_path) {
        return import_response(Status::Denied, None, Some(Reason::UnsupportedFileType));
    }
    let mut bytes = Vec::new();
    let read = std::fs::File::open(native_path)
        .inspect_err(|error| {
            diagnostics.record_runtime_local_failure(
                "desktop-markdown-open",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                facets_runtime::IoFailureSite::DesktopMarkdownOpen.class(error.kind()),
                false,
            );
        })
        .and_then(|file| {
            std::io::Read::read_to_end(
                &mut std::io::Read::take(file, facets_sync::DOCUMENT_MARKDOWN_IMPORT_MAX_BYTES + 1),
                &mut bytes,
            )
            .inspect_err(|error| {
                diagnostics.record_runtime_local_failure(
                    "desktop-markdown-read",
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    facets_runtime::IoFailureSite::DesktopMarkdownRead.class(error.kind()),
                    false,
                );
            })
        });
    if read.is_ok() && bytes.len() as u64 > facets_sync::DOCUMENT_MARKDOWN_IMPORT_MAX_BYTES {
        return import_response(Status::Denied, None, Some(Reason::FileTooLarge));
    }
    let markdown = match read {
        Ok(_) => match String::from_utf8(bytes) {
            Ok(markdown) => Some(markdown),
            Err(error) => {
                diagnostics.record_runtime_local_failure(
                    "desktop-markdown-utf8",
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    if error.utf8_error().error_len().is_some() {
                        facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MARKDOWN_UTF8_INVALID
                    } else {
                        facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MARKDOWN_UTF8_TRUNCATED
                    },
                    false,
                );
                None
            }
        },
        Err(error) => {
            drop(error);
            None
        }
    };
    match markdown {
        Some(markdown) => import_response(Status::Selected, Some(markdown), None),
        None => import_response(Status::Unavailable, None, Some(Reason::ReadFailed)),
    }
}

fn write_markdown_to_native_path(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    native_path: std::path::PathBuf,
    markdown: &str,
) -> ExportDocumentMarkdownResponseDto {
    if !has_markdown_extension(&native_path) {
        return export_response(Status::Denied, Some(Reason::UnsupportedFileType));
    }
    match std::fs::write(native_path, markdown.as_bytes()) {
        Ok(()) => export_response(Status::Written, None),
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "desktop-markdown-write",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                facets_runtime::IoFailureSite::DesktopMarkdownWrite.class(error.kind()),
                false,
            );
            export_response(Status::Unavailable, Some(Reason::WriteFailed))
        }
    }
}

fn has_markdown_extension(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
        })
}

fn sanitize_markdown_export_file_name(value: &str) -> String {
    let mut sanitized = sanitize_markdown_export_component(value);
    if sanitized.is_empty() {
        sanitized = "Facets document.md".to_string();
    }
    let lower = sanitized.to_ascii_lowercase();
    if !lower.ends_with(".md") && !lower.ends_with(".markdown") {
        sanitized.push_str(".md");
    }
    sanitized
}

#[cfg(test)]
#[path = "ipc_document_markdown_files_tests.rs"]
mod tests;
