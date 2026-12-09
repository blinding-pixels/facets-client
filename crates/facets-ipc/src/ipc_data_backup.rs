use crate::DataBackupUnavailableReasonDto;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DataBackupCloudStateDto {
    NotCheckedYet,
    NeverBackedUp,
    Current,
    Unavailable,
}

impl DataBackupCloudStateDto {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotCheckedYet => "not-checked-yet",
            Self::NeverBackedUp => "never-backed-up",
            Self::Current => "current",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DataBackupCloudStatusDto {
    pub state: DataBackupCloudStateDto,
    pub backup_generation: Option<u64>,
    pub artifact_size_bytes: Option<u64>,
    pub artifact_created_at_unix_ms: Option<u64>,
    pub last_backed_up_at_unix_ms: Option<u64>,
    pub checked_at_unix_ms: Option<u64>,
    pub unavailable_stage: Option<String>,
    pub unavailable_reason: Option<DataBackupUnavailableReasonDto>,
    #[serde(skip)]
    #[cfg_attr(feature = "specta-types", specta(skip))]
    pub diagnostic_reason: Option<String>,
}

pub fn query_cloud_data_backup_status(
    runtime: &facets_runtime::FacetsRuntime,
) -> DataBackupCloudStatusDto {
    let status = |state| DataBackupCloudStatusDto {
        state,
        backup_generation: None,
        artifact_size_bytes: None,
        artifact_created_at_unix_ms: None,
        last_backed_up_at_unix_ms: None,
        checked_at_unix_ms: None,
        unavailable_stage: None,
        unavailable_reason: None,
        diagnostic_reason: None,
    };
    match runtime.backup().stored_cloud_data_backup_status() {
        Ok(None) => status(DataBackupCloudStateDto::NotCheckedYet),
        Ok(Some(observed)) => {
            let newest = observed.newest;
            DataBackupCloudStatusDto {
                backup_generation: newest.map(|newest| newest.backup_generation),
                artifact_size_bytes: newest.map(|newest| newest.artifact_size_bytes),
                artifact_created_at_unix_ms: newest
                    .map(|newest| newest.artifact_created_at_unix_ms),
                last_backed_up_at_unix_ms: newest.map(|newest| newest.artifact_created_at_unix_ms),
                checked_at_unix_ms: Some(observed.checked_at_unix_ms),
                ..status(match newest {
                    Some(_) => DataBackupCloudStateDto::Current,
                    None => DataBackupCloudStateDto::NeverBackedUp,
                })
            }
        }
        Err(error) => DataBackupCloudStatusDto {
            unavailable_stage: Some("local-store".to_string()),
            unavailable_reason: Some(
                facets_runtime::DataBackupFailureReason::data_backup_failure_from_store_error(
                    &error,
                )
                .into(),
            ),
            diagnostic_reason: Some(error.reason().to_string()),
            ..status(DataBackupCloudStateDto::Unavailable)
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DataBackupCloudCreateStateDto {
    Completed,
    Unavailable,
}

impl DataBackupCloudCreateStateDto {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DataBackupCloudCreateResponseDto {
    pub status: DataBackupCloudCreateStateDto,
    pub backup: Option<crate::DataBackupCloudStatusDto>,
    pub unavailable_stage: Option<String>,
    pub unavailable_reason: Option<DataBackupUnavailableReasonDto>,
    #[serde(skip)]
    #[cfg_attr(feature = "specta-types", specta(skip))]
    pub diagnostic_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DataBackupLocalFileStatusDto {
    Written,
    Cancelled,
    Unavailable,
}

impl DataBackupLocalFileStatusDto {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Written => "written",
            Self::Cancelled => "cancelled",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DataBackupLocalFileResponseDto {
    pub status: DataBackupLocalFileStatusDto,
    pub artifact_size_bytes: Option<u64>,
    pub unavailable_reason: Option<DataBackupUnavailableReasonDto>,
    #[serde(skip)]
    #[cfg_attr(feature = "specta-types", specta(skip))]
    pub diagnostic_reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum DataBackupRestoreStatusDto {
    Restored,
    Cancelled,
    Unavailable,
}

impl DataBackupRestoreStatusDto {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Restored => "restored",
            Self::Cancelled => "cancelled",
            Self::Unavailable => "unavailable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DataBackupRestoreResponseDto {
    pub status: DataBackupRestoreStatusDto,
    pub restored_backup_generation: Option<u64>,
    pub restored_backup_created_at_unix_ms: Option<u64>,
    pub refused_backup_generations: Vec<DataBackupRefusedGenerationDto>,
    pub restored_space_count: Option<u64>,
    pub restored_project_count: Option<u64>,
    pub restored_document_count: Option<u64>,
    pub restored_file_count: Option<u64>,
    pub unavailable_stage: Option<String>,
    pub unavailable_reason: Option<DataBackupUnavailableReasonDto>,
    #[serde(skip)]
    #[cfg_attr(feature = "specta-types", specta(skip))]
    pub diagnostic_reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DataBackupRefusedGenerationDto {
    pub backup_generation: u64,
    pub stage: String,
    pub reason: DataBackupUnavailableReasonDto,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[cfg_attr(feature = "specta-types", derive(specta::Type))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RestoreCloudDataBackupRequestDto {
    pub confirmed_backup_generation: Option<u64>,
}

pub fn cancelled_restore_response() -> DataBackupRestoreResponseDto {
    DataBackupRestoreResponseDto {
        status: DataBackupRestoreStatusDto::Cancelled,
        restored_backup_generation: None,
        restored_backup_created_at_unix_ms: None,
        refused_backup_generations: Vec::new(),
        restored_space_count: None,
        restored_project_count: None,
        restored_document_count: None,
        restored_file_count: None,
        unavailable_stage: None,
        unavailable_reason: None,
        diagnostic_reason: None,
    }
}

pub fn unavailable_restore_response(
    stage: &'static str,
    reason: &'static str,
) -> DataBackupRestoreResponseDto {
    DataBackupRestoreResponseDto {
        status: DataBackupRestoreStatusDto::Unavailable,
        restored_backup_generation: None,
        restored_backup_created_at_unix_ms: None,
        refused_backup_generations: Vec::new(),
        restored_space_count: None,
        restored_project_count: None,
        restored_document_count: None,
        restored_file_count: None,
        unavailable_stage: Some(stage.to_string()),
        unavailable_reason: Some(
            facets_runtime::DataBackupFailureReason::from_authority_reason(reason).into(),
        ),
        diagnostic_reason: Some(reason.to_string()),
    }
}

pub fn restored_cloud_response(
    restore: facets_runtime::DataBackupCloudRestore,
) -> DataBackupRestoreResponseDto {
    DataBackupRestoreResponseDto {
        restored_backup_generation: Some(restore.restored.backup_generation),
        restored_backup_created_at_unix_ms: Some(restore.restored.artifact_created_at_unix_ms),
        refused_backup_generations: restore
            .refused
            .into_iter()
            .map(|refused| DataBackupRefusedGenerationDto {
                backup_generation: refused.backup_generation,
                stage: refused.stage.as_str().to_string(),
                reason: refused.reason.into(),
            })
            .collect(),
        ..restored_response(restore.summary)
    }
}

pub fn restored_response(
    summary: facets_runtime::DataBackupRestoreSummary,
) -> DataBackupRestoreResponseDto {
    DataBackupRestoreResponseDto {
        status: DataBackupRestoreStatusDto::Restored,
        restored_backup_generation: None,
        restored_backup_created_at_unix_ms: None,
        refused_backup_generations: Vec::new(),
        restored_space_count: Some(summary.spaces.len() as u64),
        restored_project_count: Some(summary.project_count),
        restored_document_count: Some(summary.document_count),
        restored_file_count: Some(summary.file_count),
        unavailable_stage: None,
        unavailable_reason: None,
        diagnostic_reason: None,
    }
}

pub fn backup_clock_reason(error: facets_clock_entropy::PositiveUnixTimeError) -> &'static str {
    match error {
        facets_clock_entropy::PositiveUnixTimeError::BeforeUnixEpoch => {
            "backup-clock-before-unix-epoch"
        }
        facets_clock_entropy::PositiveUnixTimeError::NumericRange => "backup-clock-numeric-range",
        facets_clock_entropy::PositiveUnixTimeError::NotPositive => "backup-clock-not-positive",
    }
}
