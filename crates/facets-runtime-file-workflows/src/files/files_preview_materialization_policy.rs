use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::FileAuthorityContext;
use facets_store::{FileAuthorityState, FileMaterializationState, StoreError, StoredFileMetadata};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePreviewClass {
    RasterImage,
    Pdf,
    Audio,
    Video,
    Html,
    Svg,
    Script,
    Executable,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilePreviewDisposition {
    InApp,
    ExternalOnly,
    Blocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePreviewDecision {
    pub file_id: String,
    pub revision_id: String,
    pub preview_class: FilePreviewClass,
    pub preview_disposition: FilePreviewDisposition,
    pub open_externally_allowed: bool,
    pub export_allowed: bool,
    pub quarantine_required: bool,
    pub unavailable_reason: Option<crate::RuntimeDiagnosticErrorClass>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilesPreviewPolicyError {
    LocalStoreNotOpen {
        state: LocalRuntimeState,
    },
    MissingFileMetadata(crate::RuntimeDiagnosticErrorClass),
    Unavailable(
        facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure,
    ),
    Store(StoreError, crate::RuntimeDiagnosticErrorClass),
    PathEscape,
    Io {
        operation: &'static str,
        kind: std::io::ErrorKind,
        diagnostic: crate::RuntimeDiagnosticErrorClass,
    },
}

pub(crate) struct DiagnosedFilesPreviewPolicyError {
    pub(crate) error: FilesPreviewPolicyError,
    pub(crate) diagnostic_reason: Option<crate::RuntimeDiagnosticErrorClass>,
}

impl DiagnosedFilesPreviewPolicyError {
    pub(crate) fn authority_mismatch(
        diagnostic_reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Self {
        Self {
            error: FilesPreviewPolicyError::Unavailable(
                crate::RuntimeDiagnosticErrorClass::INVALID_FILE_AUTHORITY.into(),
            ),
            diagnostic_reason: Some(diagnostic_reason),
        }
    }
}

impl<T> From<T> for DiagnosedFilesPreviewPolicyError
where
    FilesPreviewPolicyError: From<T>,
{
    fn from(error: T) -> Self {
        Self {
            error: FilesPreviewPolicyError::from(error),
            diagnostic_reason: None,
        }
    }
}

impl FilesPreviewPolicyError {
    pub fn gate_failure(
        &self,
    ) -> facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure
    {
        facets_runtime_foundation::runtime_foundation::gate_refusal_contracts::GateFilesFailure::new(
            self.diagnostic_class(),
            self.public_class(),
        )
    }

    pub(crate) fn io(
        operation: &'static str,
        kind: std::io::ErrorKind,
        site: crate::IoFailureSite,
    ) -> Self {
        Self::Io {
            operation,
            kind,
            diagnostic: site.class(kind),
        }
    }

    pub fn reason(&self) -> &'static str {
        self.public_class().as_str()
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalStoreNotOpen { state } => {
                facets_runtime_foundation::RuntimeStateFailureSite::FilesPreviewPolicyStore
                    .class(*state)
            }
            Self::MissingFileMetadata(diagnostic) => *diagnostic,
            Self::Unavailable(reason) => reason.diagnostic_class(),
            Self::Store(_, diagnostic) => *diagnostic,
            Self::PathEscape => crate::RuntimeDiagnosticErrorClass::FILE_PATH_ESCAPE,
            Self::Io { diagnostic, .. } => *diagnostic,
        }
    }

    pub fn public_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::LocalStoreNotOpen { .. } => {
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
            }
            Self::MissingFileMetadata(_) => {
                crate::RuntimeDiagnosticErrorClass::MISSING_FILE_METADATA
            }
            Self::Unavailable(reason) => reason.public_class(),
            Self::Store(StoreError::StoreUnavailable { .. }, _) => {
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            }
            Self::Store(_, _) => crate::RuntimeDiagnosticErrorClass::STORE_ERROR,
            Self::PathEscape => crate::RuntimeDiagnosticErrorClass::FILE_PATH_ESCAPE,
            Self::Io {
                operation: "read-preview-artifact",
                ..
            } => crate::RuntimeDiagnosticErrorClass::PREVIEW_ARTIFACT_READ_FAILED,
            Self::Io { .. } => crate::RuntimeDiagnosticErrorClass::PREVIEW_POLICY_IO_FAILED,
        }
    }
}

impl From<StoreError> for FilesPreviewPolicyError {
    fn from(error: StoreError) -> Self {
        let diagnostic = facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error);
        Self::Store(error, diagnostic)
    }
}

impl From<crate::RuntimeStoreAccessError> for FilesPreviewPolicyError {
    fn from(error: crate::RuntimeStoreAccessError) -> Self {
        match error {
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { state } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::RuntimeStoreAccessError::SyncGateFailed { state, .. } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::RuntimeStoreAccessError::Store(store_error) => Self::from(store_error),
        }
    }
}

impl From<crate::FilesRuntimeError> for FilesPreviewPolicyError {
    fn from(error: crate::FilesRuntimeError) -> Self {
        match error {
            crate::FilesRuntimeError::LocalStoreNotOpen { state } => {
                Self::LocalStoreNotOpen { state }
            }
            crate::FilesRuntimeError::Store(store_error) => Self::from(store_error),
            crate::FilesRuntimeError::MissingFileMetadata(file_id) => {
                Self::MissingFileMetadata(file_id)
            }
            crate::FilesRuntimeError::PathEscape => Self::PathEscape,
            crate::FilesRuntimeError::Io {
                operation,
                kind,
                diagnostic,
            } => Self::Io {
                operation,
                kind,
                diagnostic,
            },
            crate::FilesRuntimeError::FileTooLarge { .. } => {
                Self::Unavailable(crate::RuntimeDiagnosticErrorClass::FILE_TOO_LARGE.into())
            }
            crate::FilesRuntimeError::MissingRelayConfig
            | crate::FilesRuntimeError::QuotaDenied
            | crate::FilesRuntimeError::StaleQuotaReservation
            | crate::FilesRuntimeError::RelayDenied(_)
            | crate::FilesRuntimeError::ProviderCleanup { .. }
            | crate::FilesRuntimeError::RemoteObjectStoreUnavailable(_)
            | crate::FilesRuntimeError::RemoteMaterializationUnavailable { .. }
            | crate::FilesRuntimeError::ObjectEdge { .. }
            | crate::FilesRuntimeError::ObjectBroker { .. }
            | crate::FilesRuntimeError::MaterializationInProgress
            | crate::FilesRuntimeError::ShareLink(_) => Self::Unavailable(error.gate_failure()),
            error @ (crate::FilesRuntimeError::InvalidVerifiedEncryptionFrameContract(_)
            | crate::FilesRuntimeError::Authority(_)) => {
                let diagnostic = error.diagnostic_class();
                Self::Store(
                    StoreError::InvalidFileMaterializationState {
                        cause: facets_store::StoreFileMaterializationCause::Direct,
                    },
                    diagnostic,
                )
            }
        }
    }
}

use super::FilesRuntime;

impl FilesRuntime {
    pub(super) fn file_preview_decision(
        &self,
        file_id: &str,
        context: &FileAuthorityContext,
        authority_now: super::authority::FileAuthorityNow<'_>,
    ) -> Result<FilePreviewDecision, DiagnosedFilesPreviewPolicyError> {
        let metadata = self
            .load_file_metadata(file_id)?
            .ok_or(FilesPreviewPolicyError::MissingFileMetadata(crate::RuntimeDiagnosticErrorClass::FILES_METADATA_FILES_RUNTIME_FILE_PREVIEW_DECISION_1))?;
        let authority_state =
            self.file_preview_authority_state(&metadata, context, authority_now)?;
        let artifact_path = metadata
            .materialized_relative_path
            .as_deref()
            .map(|relative_path| self.resolve_relative_path(relative_path))
            .transpose()
            .map_err(FilesPreviewPolicyError::from)?;
        let artifact_exists = artifact_path
            .as_deref()
            .is_some_and(std::path::Path::exists);
        let preview_class = classify_preview_class(
            artifact_path.as_deref(),
            metadata.declared_media_type.as_deref(),
            metadata.extension_hint.as_deref(),
        )?;
        let preview_disposition = preview_disposition_for_class(preview_class);
        let unavailable_reason =
            preview_unavailable_reason(self, &metadata, authority_state, artifact_exists)?;
        let actions_available = unavailable_reason.is_none();

        Ok(FilePreviewDecision {
            file_id: metadata.file_id,
            revision_id: metadata.revision_id,
            preview_class,
            preview_disposition,
            open_externally_allowed: actions_available
                && preview_disposition != FilePreviewDisposition::Blocked,
            export_allowed: actions_available,
            quarantine_required: crate::quarantine_marking_supported(),
            unavailable_reason,
        })
    }
}

fn preview_unavailable_reason(
    runtime: &FilesRuntime,
    metadata: &StoredFileMetadata,
    authority_state: Option<FileAuthorityState>,
    artifact_exists: bool,
) -> Result<Option<crate::RuntimeDiagnosticErrorClass>, FilesPreviewPolicyError> {
    if authority_state.is_none() {
        return Ok(Some(crate::RuntimeDiagnosticErrorClass::NOT_MATERIALIZED));
    }
    if let Some(authority_state) = authority_state {
        match authority_state {
            FileAuthorityState::Active => {}
            FileAuthorityState::CleanupPending => {
                return Ok(Some(
                    crate::RuntimeDiagnosticErrorClass::MATERIALIZATION_EVICTION_PENDING,
                ))
            }
            FileAuthorityState::UnlockRequired => {
                return Ok(Some(crate::RuntimeDiagnosticErrorClass::NOT_MATERIALIZED))
            }
            FileAuthorityState::WorkspaceGrantRevoked => {
                return Ok(Some(
                    crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH,
                ))
            }
            FileAuthorityState::MemberRevoked => {
                return Ok(Some(crate::RuntimeDiagnosticErrorClass::MEMBER_REVOKED))
            }
            FileAuthorityState::DeviceRevoked => {
                return Ok(Some(crate::RuntimeDiagnosticErrorClass::DEVICE_REVOKED))
            }
            FileAuthorityState::ProviderUnavailable => {
                return Ok(Some(
                    crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE,
                ))
            }
            FileAuthorityState::RestorePendingRevalidation => {
                return Ok(Some(
                    crate::RuntimeDiagnosticErrorClass::RESTORE_PENDING_REVALIDATION,
                ));
            }
        }
    }

    Ok(match metadata.materialization_state {
        FileMaterializationState::NotMaterialized => {
            if stored_frames_available(runtime, &metadata.file_id)? {
                None
            } else {
                Some(crate::RuntimeDiagnosticErrorClass::NOT_MATERIALIZED)
            }
        }
        FileMaterializationState::EvictionPending => {
            Some(crate::RuntimeDiagnosticErrorClass::MATERIALIZATION_EVICTION_PENDING)
        }
        FileMaterializationState::Revoked => {
            Some(crate::RuntimeDiagnosticErrorClass::MATERIALIZATION_REVOKED)
        }
        FileMaterializationState::Materialized => {
            if (metadata.materialized_relative_path.is_none() || !artifact_exists)
                && !stored_frames_available(runtime, &metadata.file_id)?
            {
                Some(crate::RuntimeDiagnosticErrorClass::MATERIALIZED_ARTIFACT_MISSING)
            } else {
                None
            }
        }
    })
}

fn stored_frames_available(
    runtime: &FilesRuntime,
    file_id: &str,
) -> Result<bool, FilesPreviewPolicyError> {
    let Some(manifest) = runtime.load_file_manifest_row(file_id)? else {
        return Ok(false);
    };
    runtime
        .store
        .files_store_handle_lock()
        .map_err(|error| {
            runtime.store.diagnostics().record_store_error_causes(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                &error,
            );
            StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }
        })?
        .file_revision_encryption_frames_exist(
            file_id,
            &manifest.revision_id,
            facets_store::FileRevisionRendition::Original,
        )
        .map_err(FilesPreviewPolicyError::from)
}

fn classify_preview_class(
    artifact_path: Option<&Path>,
    declared_media_type: Option<&str>,
    extension_hint: Option<&str>,
) -> Result<FilePreviewClass, FilesPreviewPolicyError> {
    if let Some(path) = artifact_path.filter(|path| path.exists()) {
        if let Some(kind) = infer::get_from_path(path).map_err(|error| {
            FilesPreviewPolicyError::io(
                "read-preview-artifact",
                error.kind(),crate::IoFailureSite::FilesIoFilesPreviewMaterializationPolicyClassifyPreviewClassFailure1)
        })? {
            return Ok(classify_from_signature(kind.mime_type(), kind.extension()));
        }
    }

    Ok(classify_from_metadata(
        declared_media_type,
        extension_hint.unwrap_or_default(),
    ))
}

pub(super) fn classify_from_signature(mime_type: &str, extension: &str) -> FilePreviewClass {
    if is_html(mime_type, extension) {
        return FilePreviewClass::Html;
    }
    if is_svg(mime_type, extension) {
        return FilePreviewClass::Svg;
    }
    if is_script(mime_type, extension) {
        return FilePreviewClass::Script;
    }
    if is_executable(mime_type, extension) {
        return FilePreviewClass::Executable;
    }
    if is_raster_image(mime_type, extension) {
        return FilePreviewClass::RasterImage;
    }
    if mime_type == "application/pdf" || extension.eq_ignore_ascii_case("pdf") {
        return FilePreviewClass::Pdf;
    }
    if mime_type.starts_with("audio/") {
        return FilePreviewClass::Audio;
    }
    if mime_type.starts_with("video/") {
        return FilePreviewClass::Video;
    }

    FilePreviewClass::Unknown
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShareView {
    Preview,
    Original,
}

const SHARE_PDF_VIEW_MAX_BYTES: u64 = 100 * 1024 * 1024;
const SHARE_TEXT_VIEW_MAX_BYTES: u64 = 1024 * 1024;

pub(super) fn manifest_offers_share_view(manifest: &facets_store::StoredFileManifestRow) -> bool {
    match serde_json::from_str::<super::tree_manifest_projection::FileContentFactsV1>(
        &manifest.content_facts_json,
    ) {
        Ok(facts) => share_view(
            &facts,
            manifest.preview_relay_object_id.is_some(),
            manifest.declared_media_type.as_deref(),
            manifest.extension_hint.as_deref().unwrap_or_default(),
            manifest.plaintext_size_bytes,
        )
        .is_some(),
        Err(serde_json::Error { .. }) => false,
    }
}

pub(super) fn share_view(
    facts: &super::tree_manifest_projection::FileContentFactsV1,
    preview_uploaded: bool,
    declared_media_type: Option<&str>,
    extension: &str,
    plaintext_size_bytes: u64,
) -> Option<ShareView> {
    use super::tree_manifest_projection::FileContentFactsV1 as Facts;
    let mime_type = declared_media_type.unwrap_or_default();
    match facts {
        Facts::Image { .. } => preview_uploaded.then_some(ShareView::Preview),
        Facts::Pdf { .. } => {
            (plaintext_size_bytes <= SHARE_PDF_VIEW_MAX_BYTES).then_some(ShareView::Original)
        }
        Facts::Other => (plaintext_size_bytes <= SHARE_TEXT_VIEW_MAX_BYTES
            && !is_html(mime_type, extension)
            && !is_svg(mime_type, extension)
            && (mime_type.starts_with("text/")
                || matches_normalized_extension(
                    extension,
                    &[
                        "c", "cpp", "cs", "css", "csv", "go", "h", "hpp", "java", "js", "json",
                        "kt", "log", "markdown", "md", "py", "rb", "rs", "sh", "sql", "swift",
                        "toml", "ts", "tsv", "tsx", "txt", "xml", "yaml", "yml",
                    ],
                )))
        .then_some(ShareView::Original),
    }
}

pub(super) fn classify_from_metadata(
    declared_media_type: Option<&str>,
    extension_hint: &str,
) -> FilePreviewClass {
    let mime_type = declared_media_type.unwrap_or_default();
    classify_from_signature(mime_type, extension_hint)
}

pub(super) fn preview_disposition_for_class(
    classification: FilePreviewClass,
) -> FilePreviewDisposition {
    match classification {
        FilePreviewClass::RasterImage
        | FilePreviewClass::Pdf
        | FilePreviewClass::Audio
        | FilePreviewClass::Video => FilePreviewDisposition::InApp,
        FilePreviewClass::Html | FilePreviewClass::Svg | FilePreviewClass::Unknown => {
            FilePreviewDisposition::ExternalOnly
        }
        FilePreviewClass::Script | FilePreviewClass::Executable => FilePreviewDisposition::Blocked,
    }
}

fn is_html(mime_type: &str, extension: &str) -> bool {
    mime_type == "text/html" || matches_normalized_extension(extension, &["htm", "html"])
}

fn is_svg(mime_type: &str, extension: &str) -> bool {
    mime_type == "image/svg+xml" || matches_normalized_extension(extension, &["svg"])
}

fn is_script(mime_type: &str, extension: &str) -> bool {
    mime_type.starts_with("text/x-shellscript")
        || mime_type == "application/x-sh"
        || mime_type == "text/javascript"
        || mime_type == "application/javascript"
        || matches_normalized_extension(
            extension,
            &[
                "bash", "bat", "cmd", "command", "fish", "js", "mjs", "ps1", "py", "rb", "sh",
                "zsh",
            ],
        )
}

fn is_executable(mime_type: &str, extension: &str) -> bool {
    mime_type == "application/x-dosexec"
        || mime_type == "application/x-executable"
        || matches_normalized_extension(extension, &["app", "com", "dll", "exe", "msi", "so"])
}

fn is_raster_image(mime_type: &str, extension: &str) -> bool {
    mime_type.starts_with("image/") && mime_type != "image/svg+xml"
        || matches_normalized_extension(
            extension,
            &["avif", "bmp", "gif", "jpeg", "jpg", "png", "webp"],
        )
}

fn matches_normalized_extension(extension: &str, options: &[&str]) -> bool {
    let normalized = extension
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    options.iter().any(|candidate| normalized == *candidate)
}
