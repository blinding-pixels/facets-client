use crate::{CommandHost, PickedFileKind, RecoveryPhraseEntryPurpose};
use facets_ipc::{
    DataBackupCloudCreateResponseDto, DataBackupCloudCreateStateDto,
    DataBackupLocalFileResponseDto, DataBackupLocalFileStatusDto, DataBackupRestoreResponseDto,
    DataBackupRestoreStatusDto, DataBackupUnavailableReasonDto, HostRefusalReason,
};
use facets_runtime::{DataBackupFailureReason, TaskFailure, TaskFailureSite};

const BACKUP_AUTHORITY_UNAVAILABLE: &str = "authority-unavailable";
const SUGGESTED_BACKUP_FILE_NAME: &str = "Facets backup.facetsbackup";
const SAVE_COMMAND: &str = "facets-backup-save-to-native-file";
const RESTORE_COMMAND: &str = "facets-backup-restore-from-native-file";
pub const CLOUD_RESTORE_COMMAND: &str = "facets-backup-restore-from-cloud";

pub fn facets_backup_query_cloud_status(
    host: &impl CommandHost,
) -> facets_ipc::DataBackupCloudStatusDto {
    facets_ipc::query_cloud_data_backup_status(host.runtime())
}

pub fn facets_backup_create_cloud(
    host: &impl CommandHost,
) -> facets_ipc::DataBackupCloudCreateResponseDto {
    let created_at_unix_ms = match facets_clock_entropy::positive_unix_time_ms_result() {
        Ok(value) => value,
        Err(error) => {
            return DataBackupCloudCreateResponseDto {
                status: DataBackupCloudCreateStateDto::Unavailable,
                backup: None,
                unavailable_stage: Some("clock".to_string()),
                unavailable_reason: Some(DataBackupUnavailableReasonDto::Unavailable),
                diagnostic_reason: Some(facets_ipc::backup_clock_reason(error).to_string()),
            };
        }
    };
    match host
        .runtime()
        .backup()
        .create_cloud_data_backup(created_at_unix_ms)
    {
        Ok(_) => {
            crate::refresh_only(host, [facets_ipc::AppRuntimeSurfaceDto::AccountSettings]);
            DataBackupCloudCreateResponseDto {
                status: DataBackupCloudCreateStateDto::Completed,
                backup: Some(facets_ipc::query_cloud_data_backup_status(host.runtime())),
                unavailable_stage: None,
                unavailable_reason: None,
                diagnostic_reason: None,
            }
        }
        Err(error) => DataBackupCloudCreateResponseDto {
            status: DataBackupCloudCreateStateDto::Unavailable,
            backup: None,
            unavailable_stage: Some(error.stage().as_str().to_string()),
            unavailable_reason: Some(error.public_reason().into()),
            diagnostic_reason: Some(error.reason().to_string()),
        },
    }
}

pub fn facets_backup_restore_from_cloud(
    host: &impl CommandHost,
    request: facets_ipc::RestoreCloudDataBackupRequestDto,
) -> facets_ipc::DataBackupRestoreResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    match host
        .runtime()
        .backup()
        .restore_cloud_data_backup(request.confirmed_backup_generation)
    {
        Ok(restore) => {
            for refused in &restore.refused {
                record_backup_diagnostic(
                    host,
                    CLOUD_RESTORE_COMMAND,
                    "skipped",
                    Some(refused.stage.as_str()),
                    Some(DataBackupUnavailableReasonDto::from(refused.reason).as_str()),
                    Some(&refused.diagnostic_reason),
                    started.elapsed(),
                );
            }
            facets_ipc::restored_cloud_response(restore)
        }
        Err(error) => restore_refused(
            error.stage().as_str(),
            error.public_reason().into(),
            error.reason().to_string(),
        ),
    }
}

pub async fn facets_backup_save_to_native_file(
    host: &impl CommandHost,
) -> facets_ipc::DataBackupLocalFileResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    let response = write_backup_file(host).await;
    record_backup_diagnostic(
        host,
        SAVE_COMMAND,
        response.status.as_str(),
        None,
        response.unavailable_reason.map(HostRefusalReason::as_str),
        response.diagnostic_reason.as_deref(),
        started.elapsed(),
    );
    response
}

fn write_backup_file<'a>(
    host: &'a impl CommandHost,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = DataBackupLocalFileResponseDto> + Send + 'a>>
{
    Box::pin(async move {
        let authority_unavailable = || {
            local_file_unavailable(
                DataBackupUnavailableReasonDto::UnlockRequired,
                BACKUP_AUTHORITY_UNAVAILABLE.to_string(),
            )
        };
        let Some(handoff) = host.runtime().host_handoff() else {
            return authority_unavailable();
        };
        let destination = host
            .choose_save_destination(
                &handoff,
                PickedFileKind::Backup,
                SUGGESTED_BACKUP_FILE_NAME.to_string(),
            )
            .await;
        if !handoff.still_live() {
            return authority_unavailable();
        }
        let Some(destination) = destination else {
            return local_file_cancelled();
        };
        drop(handoff);
        let words = match host
            .enter_recovery_phrase(RecoveryPhraseEntryPurpose::BackupSave)
            .await
        {
            Ok(Some(words)) => words,
            Ok(None) => return local_file_cancelled(),
            Err(reason) => return local_file_authority_refused(reason),
        };
        host.run_blocking(
            "backup-local-save",
            TaskFailureSite::BackupLocalSaveTask,
            move |host| {
                let created_at_unix_ms = match facets_clock_entropy::positive_unix_time_ms_result()
                {
                    Ok(value) => value,
                    Err(error) => {
                        return local_file_unavailable(
                            DataBackupUnavailableReasonDto::Unavailable,
                            facets_ipc::backup_clock_reason(error).to_string(),
                        );
                    }
                };
                let request = facets_runtime::DataBackupArtifactWriteRequest::for_local_file(
                    created_at_unix_ms,
                );
                match crate::with_entered_words(words.as_ref(), |words| {
                    host.runtime()
                        .backup()
                        .write_local_data_backup_artifact_to_path(request, &destination, words)
                }) {
                    Ok(Ok(summary)) => DataBackupLocalFileResponseDto {
                        status: DataBackupLocalFileStatusDto::Written,
                        artifact_size_bytes: Some(summary.artifact_size_bytes),
                        unavailable_reason: None,
                        diagnostic_reason: None,
                    },
                    Ok(Err(error)) => local_file_unavailable(
                        error.public_reason().into(),
                        error.diagnostic_reason(),
                    ),
                    Err(reason) => local_file_authority_refused(reason),
                }
            },
        )
        .await
        .unwrap_or_else(|failure| {
            local_file_unavailable(
                DataBackupUnavailableReasonDto::Unavailable,
                worker_reason("backup-local-save", failure),
            )
        })
    })
}

pub async fn facets_backup_restore_from_native_file(
    host: &impl CommandHost,
) -> facets_ipc::DataBackupRestoreResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    let response = read_backup_file(host).await;
    record_backup_restore_diagnostic(host, RESTORE_COMMAND, &response, started.elapsed());
    response
}

fn read_backup_file<'a>(
    host: &'a impl CommandHost,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = DataBackupRestoreResponseDto> + Send + 'a>>
{
    Box::pin(async move {
        let authority_unavailable = || {
            facets_ipc::unavailable_restore_response(
                "native-file-dialog",
                BACKUP_AUTHORITY_UNAVAILABLE,
            )
        };
        let Some(handoff) = host.runtime().host_handoff() else {
            return authority_unavailable();
        };
        let source = host.pick_file(&handoff, PickedFileKind::Backup).await;
        if !handoff.still_live() {
            return authority_unavailable();
        }
        let Some(source) = source else {
            return facets_ipc::cancelled_restore_response();
        };
        drop(handoff);
        let words = match host
            .enter_recovery_phrase(RecoveryPhraseEntryPurpose::BackupRestore)
            .await
        {
            Ok(Some(words)) => words,
            Ok(None) => return facets_ipc::cancelled_restore_response(),
            Err(reason) => {
                return facets_ipc::unavailable_restore_response("native-recovery-phrase", reason)
            }
        };
        host.run_blocking(
            "backup-local-restore",
            TaskFailureSite::BackupLocalRestoreTask,
            move |host| match crate::with_entered_words(words.as_ref(), |words| {
                host.runtime()
                    .backup()
                    .restore_local_data_backup_artifact_from_path(&source, words)
            }) {
                Ok(Ok(summary)) => facets_ipc::restored_response(summary),
                Ok(Err(error)) => restore_refused(
                    error.stage().as_str(),
                    error.public_reason().into(),
                    error.reason().to_string(),
                ),
                Err(reason) => {
                    facets_ipc::unavailable_restore_response("native-recovery-phrase", reason)
                }
            },
        )
        .await
        .unwrap_or_else(|failure| {
            restore_refused(
                "worker",
                DataBackupUnavailableReasonDto::Unavailable,
                worker_reason("backup-local-restore", failure),
            )
        })
    })
}

fn restore_refused(
    stage: &str,
    reason: DataBackupUnavailableReasonDto,
    diagnostic_reason: String,
) -> DataBackupRestoreResponseDto {
    DataBackupRestoreResponseDto {
        status: DataBackupRestoreStatusDto::Unavailable,
        unavailable_stage: Some(stage.to_string()),
        unavailable_reason: Some(reason),
        diagnostic_reason: Some(diagnostic_reason),
        ..facets_ipc::cancelled_restore_response()
    }
}

fn local_file_cancelled() -> DataBackupLocalFileResponseDto {
    DataBackupLocalFileResponseDto {
        status: DataBackupLocalFileStatusDto::Cancelled,
        artifact_size_bytes: None,
        unavailable_reason: None,
        diagnostic_reason: None,
    }
}

fn local_file_unavailable(
    reason: DataBackupUnavailableReasonDto,
    diagnostic_reason: String,
) -> DataBackupLocalFileResponseDto {
    DataBackupLocalFileResponseDto {
        status: DataBackupLocalFileStatusDto::Unavailable,
        artifact_size_bytes: None,
        unavailable_reason: Some(reason),
        diagnostic_reason: Some(diagnostic_reason),
    }
}

fn local_file_authority_refused(reason: &'static str) -> DataBackupLocalFileResponseDto {
    local_file_unavailable(
        DataBackupFailureReason::from_authority_reason(reason).into(),
        reason.to_string(),
    )
}

fn worker_reason(operation: &str, failure: TaskFailure) -> String {
    let failure = match failure {
        TaskFailure::Panicked => "panicked",
        TaskFailure::Cancelled => "cancelled",
        TaskFailure::JoinUnavailable => "unavailable",
        TaskFailure::Failed => "tauri-unavailable",
    };
    format!("{operation}-worker.{failure}")
}

pub fn record_backup_restore_diagnostic(
    host: &impl CommandHost,
    command: &'static str,
    response: &DataBackupRestoreResponseDto,
    duration: std::time::Duration,
) {
    record_backup_diagnostic(
        host,
        command,
        response.status.as_str(),
        response.unavailable_stage.as_deref(),
        response.unavailable_reason.map(HostRefusalReason::as_str),
        response.diagnostic_reason.as_deref(),
        duration,
    );
}

pub fn record_backup_diagnostic(
    host: &impl CommandHost,
    command: &'static str,
    status: &'static str,
    stage: Option<&str>,
    unavailable_reason: Option<&str>,
    diagnostic_reason: Option<&str>,
    duration: std::time::Duration,
) {
    let diagnostic_detail = stage
        .zip(diagnostic_reason)
        .map(|(stage, reason)| format!("{stage}.{reason}"));
    let backend = facets_ipc::status_from_runtime(host.runtime());
    crate::diagnostics::record_command(
        host.diagnostics_folder().as_deref(),
        crate::diagnostics::CommandDiagnostic {
            command,
            status,
            unavailable_reason,
            diagnostic_reason: diagnostic_detail
                .as_deref()
                .or(diagnostic_reason)
                .or(stage)
                .or(unavailable_reason),
            backend_state: crate::diagnostics::backend_state_label(&backend.state),
            local_store_state: crate::diagnostics::local_store_state_label(
                &backend.local_store.state,
            ),
            scope_kind: None,
            duration_ms: duration.as_millis(),
        },
    );
}
