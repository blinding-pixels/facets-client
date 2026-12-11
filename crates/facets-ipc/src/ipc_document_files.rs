use crate::{
    DocumentFileStatusDto as Status, DocumentFileUnavailableReasonDto as Reason,
    ExportDocumentAttachmentDto, ExportDocumentContentDto, ExportDocumentRenditionDto,
    ExportDocumentRequestDto, ExportDocumentResponseDto, ImportDocumentMarkdownResponseDto,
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

pub type NativePdfPrint<'a> =
    std::pin::Pin<Box<dyn std::future::Future<Output = bool> + Send + 'a>>;

pub async fn export_document_under_host_handoff<'h>(
    runtime: &'h facets_runtime::FacetsRuntime,
    request: ExportDocumentRequestDto,
    choose_destination: impl for<'a> FnOnce(
        &'a facets_runtime::NativeHostHandoffLease<'h>,
        String,
    ) -> NativePathChoice<'a>,
    print_pdf: impl for<'a> FnOnce(
        &'a facets_runtime::NativeHostHandoffLease<'h>,
        std::path::PathBuf,
    ) -> NativePdfPrint<'a>,
) -> ExportDocumentResponseDto {
    let Some(handoff) = runtime.host_handoff() else {
        return export_response(Status::Unavailable, Some(Reason::AuthorityUnavailable));
    };
    let extensions = request.content.file_extensions();
    let suggested_file_name = export_file_name(&request.suggested_file_stem, extensions[0]);
    let Some(mut destination) = choose_destination(&handoff, suggested_file_name).await else {
        return export_response(Status::Cancelled, None);
    };
    if destination.extension().is_none() {
        destination.set_extension(extensions[0]);
    }
    if !has_extension(&destination, extensions) {
        return export_response(Status::Denied, Some(Reason::UnsupportedFileType));
    }
    if !handoff.still_live() {
        return export_response(Status::Unavailable, Some(Reason::AuthorityUnavailable));
    }
    match request.content {
        ExportDocumentContentDto::Pdf => {
            let printed = print_pdf(&handoff, destination.clone()).await;
            if printed && handoff.still_live() {
                return export_response(Status::Written, None);
            }
            let _ = std::fs::remove_file(&destination);
            if handoff.still_live() {
                export_response(Status::Unavailable, Some(Reason::PrintFailed))
            } else {
                export_response(Status::Unavailable, Some(Reason::AuthorityUnavailable))
            }
        }
        ExportDocumentContentDto::Markdown {
            markdown,
            attachments_folder_placeholder,
        } => facets_sync::run_blocking_in_place(|| {
            write_markdown_export(
                runtime,
                &handoff,
                MarkdownExport {
                    markdown: zeroize::Zeroizing::new(markdown),
                    placeholder: attachments_folder_placeholder,
                    attachments: request.attachments,
                },
                destination,
            )
        }),
        ExportDocumentContentDto::Word { blocks } => facets_sync::run_blocking_in_place(|| {
            write_word_export(runtime, &handoff, &blocks, request.attachments, destination)
        }),
    }
}

impl ExportDocumentContentDto {
    fn file_extensions(&self) -> &'static [&'static str] {
        match self {
            Self::Markdown { .. } => MARKDOWN_EXTENSIONS,
            Self::Pdf => &["pdf"],
            Self::Word { .. } => &["docx"],
        }
    }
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
) -> ExportDocumentResponseDto {
    ExportDocumentResponseDto {
        status,
        unavailable_reason,
    }
}

struct MarkdownExport {
    markdown: zeroize::Zeroizing<String>,
    placeholder: String,
    attachments: Vec<ExportDocumentAttachmentDto>,
}

fn write_markdown_export(
    runtime: &facets_runtime::FacetsRuntime,
    handoff: &facets_runtime::NativeHostHandoffLease<'_>,
    export: MarkdownExport,
    native_destination_path: std::path::PathBuf,
) -> ExportDocumentResponseDto {
    if !handoff.still_live() {
        return export_response(Status::Unavailable, Some(Reason::AuthorityUnavailable));
    }
    let folder_name = markdown_attachments_folder_name(&native_destination_path);
    let markdown = if export.placeholder.is_empty() {
        export.markdown
    } else {
        zeroize::Zeroizing::new(export.markdown.replace(
            &format!("<{}/", export.placeholder),
            &format!("<{}/", facets_runtime::encode_uri_component(&folder_name)),
        ))
    };
    let attachments_folder = native_destination_path
        .parent()
        .map(|parent| parent.join(&folder_name));
    let written = write_export_to_native_path(
        &runtime.runtime_diagnostics_recorder(),
        (
            "desktop-markdown-write",
            facets_runtime::IoFailureSite::DesktopMarkdownWrite,
        ),
        &native_destination_path,
        markdown.as_bytes(),
    );
    if written.status != Status::Written || export.attachments.is_empty() {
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
    for attachment in export.attachments {
        if sanitize_export_component(&attachment.file_name) != attachment.file_name
            || attachment.file_name.is_empty()
        {
            complete = false;
            continue;
        }
        let staged = folder.join(format!(".{}.facets-export", attachment.file_name));
        let produced = std::fs::File::create(&staged)
            .is_ok_and(|mut file| write_attachment(runtime, &attachment, &mut file));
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

fn write_attachment(
    runtime: &facets_runtime::FacetsRuntime,
    attachment: &ExportDocumentAttachmentDto,
    writer: &mut dyn std::io::Write,
) -> bool {
    match attachment.rendition {
        ExportDocumentRenditionDto::Original => runtime
            .files()
            .write_file_embed_original_to_writer(&attachment.space_id, &attachment.file_id, writer)
            .is_ok(),
        ExportDocumentRenditionDto::Preview => runtime
            .files()
            .read_file_embed_bytes(
                &attachment.space_id,
                &attachment.file_id,
                facets_runtime::FileEmbedRendition::Preview,
            )
            .is_ok_and(|embed| writer.write_all(&embed.bytes).is_ok()),
    }
}

fn write_word_export(
    runtime: &facets_runtime::FacetsRuntime,
    handoff: &facets_runtime::NativeHostHandoffLease<'_>,
    blocks: &[crate::ExportDocumentBlockDto],
    attachments: Vec<ExportDocumentAttachmentDto>,
    native_destination_path: std::path::PathBuf,
) -> ExportDocumentResponseDto {
    let diagnostics = runtime.runtime_diagnostics_recorder();
    let record = |class| {
        diagnostics.record_runtime_local_failure(
            "desktop-word-write",
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            class,
            false,
        );
    };
    let mut complete = true;
    let mut images = std::collections::HashMap::new();
    for attachment in attachments {
        let rendition = match attachment.rendition {
            ExportDocumentRenditionDto::Original => facets_runtime::FileEmbedRendition::Original,
            ExportDocumentRenditionDto::Preview => facets_runtime::FileEmbedRendition::Preview,
        };
        let embed = match runtime.files().read_file_embed_bytes(
            &attachment.space_id,
            &attachment.file_id,
            rendition,
        ) {
            Ok(embed) => embed,
            Err(error) => {
                record(error.diagnostic_class());
                complete = false;
                continue;
            }
        };
        match crate::word_document::WordImage::read(embed.bytes) {
            Ok(image) => {
                images.insert(attachment.file_id, image);
            }
            Err(error) => {
                drop(error);
                record(facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_WORD_IMAGE_DECODE);
                complete = false;
            }
        }
    }
    if !handoff.still_live() {
        return export_response(Status::Unavailable, Some(Reason::AuthorityUnavailable));
    }
    let document = match crate::word_document::word_document(blocks, &images) {
        Ok(document) => document,
        Err(error) => {
            drop(error);
            record(facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_WORD_PACKAGE_WRITE);
            return export_response(Status::Unavailable, Some(Reason::WriteFailed));
        }
    };
    let written = write_export_to_native_path(
        &runtime.runtime_diagnostics_recorder(),
        (
            "desktop-word-write",
            facets_runtime::IoFailureSite::DesktopWordWrite,
        ),
        &native_destination_path,
        &document,
    );
    if written.status == Status::Written && !complete {
        export_response(Status::Written, Some(Reason::AttachmentsIncomplete))
    } else {
        written
    }
}

fn markdown_attachments_folder_name(markdown_path: &std::path::Path) -> String {
    let stem = markdown_path
        .file_stem()
        .map(|stem| stem.to_string_lossy())
        .unwrap_or_default();
    let base = format!("{} files", sanitize_export_component(&stem));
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

fn sanitize_export_component(value: &str) -> String {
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
    if !has_extension(&native_path, MARKDOWN_EXTENSIONS) {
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

fn write_export_to_native_path(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    (operation, site): (&'static str, facets_runtime::IoFailureSite),
    native_path: &std::path::Path,
    bytes: &[u8],
) -> ExportDocumentResponseDto {
    match std::fs::write(native_path, bytes) {
        Ok(()) => export_response(Status::Written, None),
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                operation,
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                site.class(error.kind()),
                false,
            );
            export_response(Status::Unavailable, Some(Reason::WriteFailed))
        }
    }
}

const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown"];

fn has_extension(path: &std::path::Path, extensions: &[&str]) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extensions
                .iter()
                .any(|allowed| extension.eq_ignore_ascii_case(allowed))
        })
}

fn export_file_name(stem: &str, extension: &str) -> String {
    let stem = sanitize_export_component(stem);
    let stem = if stem.is_empty() {
        "Facets document".to_string()
    } else {
        stem
    };
    format!("{stem}.{extension}")
}

#[cfg(test)]
#[path = "ipc_document_files_tests.rs"]
mod tests;
