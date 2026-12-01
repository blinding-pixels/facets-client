use std::{
    collections::{BTreeMap, VecDeque},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU8, Ordering},
        Arc, Mutex, Weak,
    },
};

use super::{
    paths::{file_stem, normalize_extension, resolve_relative_path_under_root},
    FileTransferCompletion, FileTransferCompletionKind, FilesRuntimeError, FilesStoreHandle,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileUploadChange {
    Progress,
    State,
}

pub type FileUploadObserver = Arc<dyn Fn(FileUploadChange) + Send + Sync>;

pub struct FilesRuntime {
    root: PathBuf,
    pub(super) store: FilesStoreHandle,
    transfer_gates: Mutex<BTreeMap<String, Weak<FileTransferGate>>>,
    transfer_completions: Mutex<VecDeque<FileTransferCompletion>>,
    upload_state_observer: Mutex<Option<FileUploadObserver>>,
    pub(super) upload_scheduler: super::file_upload_scheduler::FileUploadScheduler,
    pub(super) materialization_attempts: Mutex<BTreeMap<String, String>>,
    pub(super) pdf_preview_renders: super::file_preview_renditions::PdfPreviewRenders,
}

impl FilesRuntime {
    pub fn new(
        root: impl Into<PathBuf>,
        store: FilesStoreHandle,
        waits: facets_runtime_foundation::runtime_foundation::runtime_wait_clock::RuntimeWaits,
    ) -> Self {
        Self {
            root: root.into(),
            store,
            transfer_gates: Mutex::new(BTreeMap::new()),
            transfer_completions: Mutex::new(VecDeque::new()),
            upload_state_observer: Mutex::new(None),
            upload_scheduler: super::file_upload_scheduler::FileUploadScheduler::default(),
            materialization_attempts: Mutex::new(BTreeMap::new()),
            pdf_preview_renders: super::file_preview_renditions::PdfPreviewRenders::new(waits),
        }
    }

    pub(super) fn set_upload_state_observer(&self, observer: FileUploadObserver) {
        *self
            .upload_state_observer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(observer);
    }

    pub(super) fn clear_upload_state_observer(&self) {
        self.upload_state_observer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take();
    }

    pub(super) fn upload_state_observer(&self) -> Option<FileUploadObserver> {
        self.upload_state_observer
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub(super) fn notify_upload_state_changed(&self) {
        if let Some(observer) = self.upload_state_observer() {
            observer(FileUploadChange::State);
        }
    }

    pub(crate) fn file_transfer_gate(
        &self,
        file_id: &str,
    ) -> Result<Arc<FileTransferGate>, FilesRuntimeError> {
        let mut gates =
            self.transfer_gates
                .lock()
                .map_err(|std::sync::PoisonError { .. }| {
                    facets_store::StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    }
                })?;
        gates.retain(|_, gate| gate.strong_count() > 0);
        if let Some(gate) = gates.get(file_id).and_then(Weak::upgrade) {
            return Ok(gate);
        }
        let gate = Arc::new(FileTransferGate::default());
        gates.insert(file_id.to_string(), Arc::downgrade(&gate));
        Ok(gate)
    }

    pub(super) fn record_transfer_completion(
        &self,
        file_id: String,
        display_name: String,
        kind: FileTransferCompletionKind,
    ) {
        let mut completions = self
            .transfer_completions
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        completions.push_back(FileTransferCompletion {
            file_id,
            display_name,
            kind,
        });
    }

    pub(super) fn drain_transfer_completions(&self) -> Vec<FileTransferCompletion> {
        self.transfer_completions
            .lock()
            .map(|mut completions| completions.drain(..).collect())
            .unwrap_or_default()
    }

    pub fn backup_restore_staging_root(&self) -> PathBuf {
        self.root.join("backup-restore-staging")
    }

    pub(crate) fn remove_backup_restore_staging_residue(&self) -> Result<(), FilesRuntimeError> {
        remove_directory_if_present(
            &self.backup_restore_staging_root(),
            "remove-backup-restore-staging",
        )
    }

    pub fn remove_plaintext_residue_at_startup(root: &Path) {
        for directory in ["staging", "materialized", "backup-restore-staging"] {
            let directory = root.join(directory);
            remove_every_removable_entry(&directory);
            let _ = std::fs::remove_dir(&directory);
        }
    }

    pub(crate) fn ensure_root_directories(&self) -> Result<(), FilesRuntimeError> {
        std::fs::create_dir_all(&self.root).map_err(|error| {
            FilesRuntimeError::io(
                "create-files-root-dir",
                error.kind(),
                crate::IoFailureSite::FilesIoFilesRuntimeStateEnsureRootDirectoriesFailure1,
            )
        })?;
        for (directory, site) in [
            (
                "staging",
                crate::IoFailureSite::FilesIoRootStagingDirectoryCreate,
            ),
            (
                "materialized",
                crate::IoFailureSite::FilesIoRootMaterializedDirectoryCreate,
            ),
        ] {
            crate::platform::ensure_private_directory(&self.root.join(directory)).map_err(
                |error| FilesRuntimeError::io("create-files-root-dir", error.kind(), site),
            )?;
        }
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_staging_relative_path(
        &self,
        file_id: &str,
        revision_id: &str,
        extension_hint: Option<&str>,
        attempt_id: &str,
    ) -> String {
        self.staging_relative_path(file_id, revision_id, extension_hint, attempt_id)
    }

    pub(crate) fn staging_relative_path(
        &self,
        file_id: &str,
        revision_id: &str,
        extension_hint: Option<&str>,
        attempt_id: &str,
    ) -> String {
        format!(
            "staging/{}/{}-{}.part",
            facets_crypto::file_storage_path_segment_sha256_hex(file_id),
            facets_crypto::file_storage_path_segment_sha256_hex(attempt_id),
            file_stem(
                &facets_crypto::file_storage_path_segment_sha256_hex(revision_id),
                extension_hint.unwrap_or("bin")
            )
        )
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_materialized_relative_path(
        &self,
        file_id: &str,
        generation: u64,
        extension_hint: Option<&str>,
    ) -> String {
        self.materialized_relative_path(file_id, generation, extension_hint)
    }

    pub(crate) fn materialized_relative_path(
        &self,
        file_id: &str,
        generation: u64,
        extension_hint: Option<&str>,
    ) -> String {
        format!(
            "materialized/{}/generation-{:016x}.{}",
            facets_crypto::file_storage_path_segment_sha256_hex(file_id),
            generation,
            normalize_extension(extension_hint)
        )
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_resolve_relative_path(
        &self,
        relative_path: &str,
    ) -> Result<PathBuf, FilesRuntimeError> {
        self.resolve_relative_path(relative_path)
    }

    pub(crate) fn resolve_relative_path(
        &self,
        relative_path: &str,
    ) -> Result<PathBuf, FilesRuntimeError> {
        resolve_relative_path_under_root(&self.root, relative_path)
    }
}

fn remove_every_removable_entry(directory: &Path) {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|file_type| file_type.is_dir()) {
            remove_every_removable_entry(&path);
            let _ = std::fs::remove_dir(&path);
        } else {
            let _ = std::fs::remove_file(&path);
        }
    }
}

fn remove_directory_if_present(
    directory: &Path,
    operation: &'static str,
) -> Result<(), FilesRuntimeError> {
    match std::fs::remove_dir_all(directory) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(FilesRuntimeError::io(
            operation,
            error.kind(),
            crate::IoFailureSite::FilesIoFilesRuntimeStateRemoveDirectoryIfPresentFailure1,
        )),
    }
}

#[derive(Default)]
pub(crate) struct FileTransferGate {
    pub(super) operation: facets_runtime_foundation::bootstrap::operation_gate::OperationGate,
    upload_terminal_state: AtomicU8,
}

const UPLOAD_ACTIVE: u8 = 0;
const UPLOAD_CANCEL_REQUESTED: u8 = 1;
const UPLOAD_COMPLETION_CLAIMED: u8 = 2;

impl FileTransferGate {
    pub(super) fn request_upload_cancel(&self) -> bool {
        self.upload_terminal_state
            .compare_exchange(
                UPLOAD_ACTIVE,
                UPLOAD_CANCEL_REQUESTED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map_or_else(|state| state == UPLOAD_CANCEL_REQUESTED, |_| true)
    }

    pub(super) fn upload_cancel_requested(&self) -> bool {
        self.upload_terminal_state.load(Ordering::Acquire) == UPLOAD_CANCEL_REQUESTED
    }

    pub(super) fn claim_upload_completion(&self) -> bool {
        self.upload_terminal_state
            .compare_exchange(
                UPLOAD_ACTIVE,
                UPLOAD_COMPLETION_CLAIMED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
    }
}
