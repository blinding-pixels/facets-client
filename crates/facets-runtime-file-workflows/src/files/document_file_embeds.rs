use std::io::{Cursor, Write};

use facets_crypto::Zeroizing;
use facets_store::{FileRevisionRendition, StoreError, StoredFileManifestRow};

use super::file_preview_renditions::SIGNATURE_PROBE_BYTES;
use super::preview_policy::{
    classify_from_metadata, classify_from_signature, preview_disposition_for_class,
    FilePreviewClass, FilePreviewDisposition,
};
use super::tree_manifest_projection::FileContentFactsV1;
use crate::{FileAction, FilesRuntime, FilesRuntimeError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileEmbedAvailability {
    Live,
    BeingAdded,
    Deleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileEmbedOpenAction {
    ViewInApp,
    OpenInDefaultApp,
    SaveCopyOnly,
    OriginalUploading,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileEmbedLocalImage {
    Original,
    Preview,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileEmbedDisplay {
    Image {
        pixel_width: u32,
        pixel_height: u32,
        local: FileEmbedLocalImage,
    },
    Pdf {
        page_count: Option<u32>,
        preview: Option<(u32, u32)>,
    },
    Attachment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileEmbedSummary {
    pub space_id: facets_sync::SpaceId,
    pub file_id: String,
    pub display_name: String,
    pub size_bytes: u64,
    pub extension_hint: Option<String>,
    pub availability: FileEmbedAvailability,
    pub original_available: bool,
    pub open_action: FileEmbedOpenAction,
    pub display: FileEmbedDisplay,
    pub permitted_actions: Vec<FileAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileEmbedRendition {
    Preview,
    Original,
}

pub struct FileEmbedBytes {
    pub content_type: &'static str,
    pub bytes: Zeroizing<Vec<u8>>,
}

impl std::fmt::Debug for FileEmbedBytes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FileEmbedBytes")
            .field("content_type", &self.content_type)
            .field(
                "bytes",
                &format_args!("[{} bytes redacted]", self.bytes.len()),
            )
            .finish()
    }
}

struct ShownBytes {
    preview_decodes: Option<bool>,
    original_class: Option<FilePreviewClass>,
}

fn embed_display(
    facts: FileContentFactsV1,
    manifest: &StoredFileManifestRow,
    shown: &ShownBytes,
) -> FileEmbedDisplay {
    let has_preview = manifest.preview.is_some();
    match facts {
        FileContentFactsV1::Image {
            pixel_width,
            pixel_height,
            ..
        } if (has_preview && shown.preview_decodes == Some(true))
            || (!has_preview && shown.original_class == Some(FilePreviewClass::RasterImage)) =>
        {
            FileEmbedDisplay::Image {
                pixel_width,
                pixel_height,
                local: if shown.original_class.is_some() {
                    FileEmbedLocalImage::Original
                } else {
                    FileEmbedLocalImage::Preview
                },
            }
        }
        FileContentFactsV1::Pdf { page_count }
            if shown.preview_decodes != Some(false)
                && shown
                    .original_class
                    .is_none_or(|class| class == FilePreviewClass::Pdf) =>
        {
            FileEmbedDisplay::Pdf {
                page_count,
                preview: manifest
                    .preview
                    .as_ref()
                    .filter(|_| shown.preview_decodes == Some(true))
                    .map(|preview| (preview.pixel_width, preview.pixel_height)),
            }
        }
        FileContentFactsV1::Image { .. }
        | FileContentFactsV1::Pdf { .. }
        | FileContentFactsV1::Other => FileEmbedDisplay::Attachment,
    }
}

struct ProbeWriter {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for ProbeWriter {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let room = self.limit.saturating_sub(self.bytes.len());
        if room == 0 {
            return Err(std::io::Error::from(std::io::ErrorKind::WriteZero));
        }
        let taken = room.min(buffer.len());
        self.bytes.extend_from_slice(&buffer[..taken]);
        Ok(taken)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl FilesRuntime {
    pub(super) fn decrypt_local_rendition_to_writer(
        &self,
        manifest: &StoredFileManifestRow,
        rendition: FileRevisionRendition,
        writer: &mut dyn Write,
    ) -> Result<(), FilesRuntimeError> {
        let content_key = self
            .load_file_content_key(&manifest.file_id, &manifest.revision_id)?
            .ok_or(FilesRuntimeError::Store(StoreError::InvalidKeyingState))?;
        let (key, plaintext_size_bytes) = match rendition {
            FileRevisionRendition::Original => (content_key, manifest.plaintext_size_bytes),
            FileRevisionRendition::Preview => (
                content_key.derive_preview_key(),
                manifest
                    .preview
                    .as_ref()
                    .ok_or(FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_DOCUMENT_FILE_EMBEDS_DECRYPT_LOCAL_RENDITION_TO_WRITER_CONTRACT_1))?
                    .plaintext_size_bytes,
            ),
        };
        super::file_content_decrypt::decrypt_file_frames_to_writer(
            &key,
            rendition,
            &manifest.revision_id,
            &manifest.scope_id,
            plaintext_size_bytes,
            writer,
            |layout| {
                (match self.load_file_encryption_frame(
                    &manifest.file_id,
                    &manifest.revision_id,
                    rendition,
                    layout.frame_index,
                ) {
                    Ok(frame) => frame,
                    Err(error) => {
                        self.store.record_failure(crate::RuntimeDiagnosticStage::LOCAL_STORE,
                            crate::RuntimeDiagnosticErrorClass::FILES_EMBED_DECRYPT_LOCAL_RENDITION_FRAME_LOAD,
                            error.diagnostic_class(),
                        );
                        None
                    }
                })
                .map(|frame| frame.ciphertext_bytes)
                .ok_or(super::file_content_decrypt::FileFrameDecryptFailure::Invalid(crate::RuntimeDiagnosticErrorClass::FILES_FRAME_DOCUMENT_FILE_EMBEDS_DECRYPT_LOCAL_RENDITION_TO_WRITER_INVALID_1))
            },
        )
        .map_err(|failure| match failure {
            super::file_content_decrypt::FileFrameDecryptFailure::Invalid(diagnostic) => {
                FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(diagnostic)
            }
            super::file_content_decrypt::FileFrameDecryptFailure::Write(kind) => {
                FilesRuntimeError::io("decrypt-embed-rendition", kind,crate::IoFailureSite::FilesIoDocumentFileEmbedsDecryptLocalRenditionToWriterFailure1)
            }
        })
    }

    fn rendition_is_local(
        &self,
        manifest: &StoredFileManifestRow,
        rendition: FileRevisionRendition,
    ) -> Result<bool, FilesRuntimeError> {
        Ok(self
            .store
            .files_store_handle_lock()?
            .file_revision_encryption_frames_exist(
                &manifest.file_id,
                &manifest.revision_id,
                rendition,
            )?)
    }

    fn shown_bytes_check(
        &self,
        manifest: &StoredFileManifestRow,
    ) -> Result<ShownBytes, FilesRuntimeError> {
        let preview_decodes = match &manifest.preview {
            Some(preview)
                if self.rendition_is_local(manifest, FileRevisionRendition::Preview)? =>
            {
                let mut bytes = Zeroizing::new(Vec::new());
                Some(
                    self.decrypt_local_rendition_to_writer(
                        manifest,
                        FileRevisionRendition::Preview,
                        &mut *bytes,
                    )
                    .is_ok()
                        && image::ImageReader::with_format(
                            Cursor::new(&bytes[..]),
                            image::ImageFormat::Jpeg,
                        )
                        .into_dimensions()
                        .is_ok_and(|dimensions| {
                            dimensions == (preview.pixel_width, preview.pixel_height)
                        }),
                )
            }
            Some(_) => None,
            None => None,
        };
        let original_class =
            if self.rendition_is_local(manifest, FileRevisionRendition::Original)? {
                let mut probe = ProbeWriter {
                    bytes: Vec::with_capacity(SIGNATURE_PROBE_BYTES),
                    limit: SIGNATURE_PROBE_BYTES,
                };
                let _ = self.decrypt_local_rendition_to_writer(
                    manifest,
                    FileRevisionRendition::Original,
                    &mut probe,
                );
                let probe = Zeroizing::new(probe.bytes);
                Some(
                    infer::get(&probe).map_or(FilePreviewClass::Unknown, |kind| {
                        classify_from_signature(kind.mime_type(), kind.extension())
                    }),
                )
            } else {
                None
            };
        Ok(ShownBytes {
            preview_decodes,
            original_class,
        })
    }

    pub(super) fn file_embed_summary_for_manifest(
        &self,
        manifest: &StoredFileManifestRow,
        permitted_actions: Vec<FileAction>,
    ) -> Result<FileEmbedSummary, FilesRuntimeError> {
        let facts = serde_json::from_str::<FileContentFactsV1>(&manifest.content_facts_json)
            .unwrap_or(FileContentFactsV1::Other);
        let shown = self.shown_bytes_check(manifest)?;
        let display = embed_display(facts, manifest, &shown);
        let original_local = shown.original_class.is_some();
        let original_available = original_local || manifest.revision_object_id.is_some();
        let blocked = preview_disposition_for_class(shown.original_class.unwrap_or_else(|| {
            classify_from_metadata(
                manifest.declared_media_type.as_deref(),
                manifest.extension_hint.as_deref().unwrap_or_default(),
            )
        })) == FilePreviewDisposition::Blocked;
        let availability = FileEmbedAvailability::Live;
        let open_action = match (availability, display) {
            (FileEmbedAvailability::Live, _) if manifest.revision_object_id.is_none() => {
                FileEmbedOpenAction::OriginalUploading
            }
            (FileEmbedAvailability::Live, FileEmbedDisplay::Image { .. }) => {
                FileEmbedOpenAction::ViewInApp
            }
            (FileEmbedAvailability::Live, _) if blocked => FileEmbedOpenAction::SaveCopyOnly,
            (FileEmbedAvailability::Live, _) if !original_available => {
                FileEmbedOpenAction::OriginalUploading
            }
            (FileEmbedAvailability::Live, _) => FileEmbedOpenAction::OpenInDefaultApp,
            (FileEmbedAvailability::BeingAdded | FileEmbedAvailability::Deleted, _) => {
                FileEmbedOpenAction::Unavailable
            }
        };
        Ok(FileEmbedSummary {
            space_id: manifest.space_id.clone(),
            file_id: manifest.file_id.clone(),
            display_name: manifest.display_name.clone(),
            size_bytes: manifest.plaintext_size_bytes,
            extension_hint: manifest.extension_hint.clone(),
            availability,
            original_available,
            open_action,
            display,
            permitted_actions,
        })
    }

    pub(super) fn file_embed_bytes(
        &self,
        manifest: &StoredFileManifestRow,
        rendition: FileEmbedRendition,
    ) -> Result<FileEmbedBytes, FilesRuntimeError> {
        let summary = self.file_embed_summary_for_manifest(manifest, Vec::new())?;
        let source = match (summary.display, rendition) {
            (
                FileEmbedDisplay::Image {
                    local: FileEmbedLocalImage::Original,
                    ..
                },
                FileEmbedRendition::Original,
            ) => FileRevisionRendition::Original,
            (
                FileEmbedDisplay::Image { .. }
                | FileEmbedDisplay::Pdf {
                    preview: Some(_), ..
                },
                FileEmbedRendition::Preview,
            ) if manifest.preview.is_some() => FileRevisionRendition::Preview,
            _ => {
                return Err(FilesRuntimeError::Store(
                    StoreError::InvalidAuthorityState {
                        cause: facets_store::StoreSyncAuthorityCause::Direct,
                    },
                ))
            }
        };
        let plaintext_size_bytes = match source {
            FileRevisionRendition::Original => Some(manifest.plaintext_size_bytes),
            FileRevisionRendition::Preview => manifest
                .preview
                .as_ref()
                .map(|preview| preview.plaintext_size_bytes),
        };
        let mut bytes = Zeroizing::new(Vec::with_capacity(
            plaintext_size_bytes.map_or(0, |size| usize::try_from(size).unwrap_or_default()),
        ));
        self.decrypt_local_rendition_to_writer(manifest, source, &mut *bytes)?;
        let content_type = match infer::get(&bytes).map(|kind| kind.mime_type()) {
            Some("image/jpeg") => "image/jpeg",
            Some("image/png") => "image/png",
            Some("image/webp") => "image/webp",
            Some("image/gif") => "image/gif",
            _ => {
                return Err(FilesRuntimeError::Store(
                    StoreError::InvalidAuthorityState {
                        cause: facets_store::StoreSyncAuthorityCause::Direct,
                    },
                ))
            }
        };
        Ok(FileEmbedBytes {
            content_type,
            bytes,
        })
    }
}
