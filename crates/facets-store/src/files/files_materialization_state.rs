use crate::validation::required_text_is_invalid;
use crate::{
    validate_scope_id, FileJournalStage, FileMaterializationState, FileOperationKind,
    NewFileMaterializationJournal, NewFileMetadata, StoreError, StoredFileMaterializationJournal,
    StoredFileMetadata,
};

const MAX_OPAQUE_FILE_IDENTIFIER_BYTES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRecoveryDisposition {
    Resume,
    Purge,
    KeepMaterialized,
    ResetMetadata,
}

fn file_journal_can_resume(stage: FileJournalStage) -> bool {
    matches!(
        stage,
        FileJournalStage::Requested
            | FileJournalStage::LeaseAcquired
            | FileJournalStage::FetchingCiphertext
            | FileJournalStage::Verifying
    )
}

pub fn recovery_disposition(
    metadata: Option<&StoredFileMetadata>,
    journal: &StoredFileMaterializationJournal,
    staged_exists: bool,
    materialized_exists: bool,
) -> FileRecoveryDisposition {
    if journal.stage == FileJournalStage::Materialized {
        return if materialized_exists {
            FileRecoveryDisposition::KeepMaterialized
        } else {
            FileRecoveryDisposition::ResetMetadata
        };
    }

    if journal.stage == FileJournalStage::Evicting {
        return FileRecoveryDisposition::Purge;
    }

    if staged_exists {
        return FileRecoveryDisposition::Purge;
    }

    if file_journal_can_resume(journal.stage) {
        return FileRecoveryDisposition::Resume;
    }

    if materialized_exists
        && metadata.is_some_and(|stored| {
            stored.materialization_state == FileMaterializationState::Materialized
        })
    {
        return FileRecoveryDisposition::KeepMaterialized;
    }

    FileRecoveryDisposition::Purge
}

pub(crate) fn validate_file_id(file_id: &str) -> Result<(), StoreError> {
    validate_opaque_file_identifier(file_id, StoreError::EmptyFileId)
}

pub(crate) fn validate_revision_id(revision_id: &str) -> Result<(), StoreError> {
    validate_opaque_file_identifier(revision_id, StoreError::EmptyRevisionId)
}

fn validate_opaque_file_identifier(value: &str, empty: StoreError) -> Result<(), StoreError> {
    if value.trim().is_empty() {
        return Err(empty);
    }
    if !opaque_file_identifier_is_valid(value) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }

    Ok(())
}

fn opaque_file_identifier_is_valid(value: &str) -> bool {
    value.len() <= MAX_OPAQUE_FILE_IDENTIFIER_BYTES
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(crate) fn validate_file_metadata(metadata: &NewFileMetadata) -> Result<(), StoreError> {
    validate_file_id(&metadata.file_id)?;
    validate_revision_id(&metadata.revision_id)?;
    validate_scope_id(&metadata.scope_id)?;
    validate_file_materialization_state(metadata.materialization_state)?;
    validate_optional_relative_path(metadata.materialized_relative_path.as_deref())?;
    validate_optional_sha256_hex(metadata.materialization_digest_sha256.as_deref())?;
    if metadata.materialization_generation == 0 {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if metadata.materialized_relative_path.is_some()
        != matches!(
            metadata.materialization_state,
            FileMaterializationState::Materialized
                | FileMaterializationState::EvictionPending
                | FileMaterializationState::Revoked
        )
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if metadata.materialized_relative_path.is_some()
        != metadata.materialization_digest_sha256.is_some()
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if metadata.plaintext_size_bytes == Some(0) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn validate_stored_file_metadata(
    metadata: &StoredFileMetadata,
) -> Result<(), StoreError> {
    validate_file_metadata(&NewFileMetadata {
        file_id: metadata.file_id.clone(),
        revision_id: metadata.revision_id.clone(),
        scope_id: metadata.scope_id.clone(),
        declared_media_type: metadata.declared_media_type.clone(),
        extension_hint: metadata.extension_hint.clone(),
        materialization_state: metadata.materialization_state,
        plaintext_size_bytes: metadata.plaintext_size_bytes,
        materialization_digest_sha256: metadata.materialization_digest_sha256.clone(),
        materialized_relative_path: metadata.materialized_relative_path.clone(),
        materialization_generation: metadata.materialization_generation,
        stale_after_unix_ms: metadata.stale_after_unix_ms,
        revoked_at_unix_ms: metadata.revoked_at_unix_ms,
    })
}

pub(crate) fn validate_file_journal(
    journal: &NewFileMaterializationJournal,
    previous: Option<&StoredFileMaterializationJournal>,
) -> Result<(), StoreError> {
    validate_file_id(&journal.file_id)?;
    if required_text_is_invalid(&journal.attempt_id) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    validate_revision_id(&journal.revision_id)?;
    validate_scope_id(&journal.scope_id)?;
    validate_file_journal_stage(journal.operation_kind, journal.stage)?;
    validate_optional_relative_path(journal.staged_relative_path.as_deref())?;
    validate_optional_relative_path(journal.materialized_relative_path.as_deref())?;
    if journal.plaintext_size_bytes == Some(0) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    if let Some(previous) = previous {
        if previous.file_id != journal.file_id
            || previous.attempt_id != journal.attempt_id
            || previous.revision_id != journal.revision_id
            || previous.scope_id != journal.scope_id
            || previous.operation_kind != journal.operation_kind
            || !file_journal_transition_allowed(previous.stage, journal.stage)
        {
            return Err(StoreError::InvalidFileMaterializationState {
                cause: crate::StoreFileMaterializationCause::Direct,
            });
        }
    }
    Ok(())
}

pub(crate) fn validate_stored_file_journal(
    journal: &StoredFileMaterializationJournal,
) -> Result<(), StoreError> {
    validate_file_journal(
        &NewFileMaterializationJournal {
            file_id: journal.file_id.clone(),
            attempt_id: journal.attempt_id.clone(),
            revision_id: journal.revision_id.clone(),
            scope_id: journal.scope_id.clone(),
            operation_kind: journal.operation_kind,
            stage: journal.stage,
            staged_relative_path: journal.staged_relative_path.clone(),
            materialized_relative_path: journal.materialized_relative_path.clone(),
            plaintext_size_bytes: journal.plaintext_size_bytes,
            failure_reason: journal.failure_reason.clone(),
        },
        None,
    )
}

pub(crate) fn validate_file_materialization_state(
    state: FileMaterializationState,
) -> Result<(), StoreError> {
    match state {
        FileMaterializationState::NotMaterialized
        | FileMaterializationState::Materialized
        | FileMaterializationState::EvictionPending
        | FileMaterializationState::Revoked => Ok(()),
    }
}

pub(crate) fn validate_file_journal_stage(
    operation_kind: FileOperationKind,
    stage: FileJournalStage,
) -> Result<(), StoreError> {
    if !file_stage_matches_operation(operation_kind, stage) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn file_stage_matches_operation(
    operation_kind: FileOperationKind,
    stage: FileJournalStage,
) -> bool {
    match operation_kind {
        FileOperationKind::Download => matches!(
            stage,
            FileJournalStage::Requested
                | FileJournalStage::LeaseAcquired
                | FileJournalStage::FetchingCiphertext
                | FileJournalStage::Verifying
                | FileJournalStage::Materializing
                | FileJournalStage::Materialized
                | FileJournalStage::Evicting
                | FileJournalStage::Failed
        ),
    }
}

pub(crate) fn file_journal_transition_allowed(
    previous: FileJournalStage,
    next: FileJournalStage,
) -> bool {
    use FileJournalStage as Stage;

    matches!(
        (previous, next),
        (Stage::Requested, Stage::LeaseAcquired)
            | (Stage::LeaseAcquired, Stage::FetchingCiphertext)
            | (Stage::FetchingCiphertext, Stage::Verifying)
            | (Stage::Verifying, Stage::Materializing)
            | (Stage::Materializing, Stage::Materialized)
            | (Stage::Materialized, Stage::Evicting)
            | (_, Stage::Failed)
    )
}

fn validate_optional_sha256_hex(value: Option<&str>) -> Result<(), StoreError> {
    if value.is_some_and(|value| facets_crypto::Sha256Hex::parse(value).is_err()) {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}

fn validate_optional_relative_path(value: Option<&str>) -> Result<(), StoreError> {
    let Some(value) = value else {
        return Ok(());
    };
    if required_text_is_invalid(value)
        || value.starts_with('/')
        || value
            .split('/')
            .any(|segment| segment == ".." || segment.is_empty())
    {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }
    Ok(())
}
