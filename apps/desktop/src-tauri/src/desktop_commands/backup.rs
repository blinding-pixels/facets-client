use super::desktop_command_error::DesktopCommandError;
use super::DesktopCommandHost;
pub(super) use facets_ipc::{
    DataBackupCloudCreateResponseDto, DataBackupCloudCreateStateDto,
    DataBackupLocalFileResponseDto, DataBackupLocalFileStatusDto, DataBackupRestoreResponseDto,
    DataBackupRestoreStatusDto,
};
use facets_ipc::{DataBackupUnavailableReasonDto, HostRefusalReason};
use tauri::Wry;

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_backup_query_cloud_status(
    app: tauri::AppHandle<Wry>,
) -> facets_ipc::DataBackupCloudStatusDto {
    let started = facets_clock_entropy::monotonic_now();
    let host = DesktopCommandHost::new(&app);
    let worker_host = host.clone();
    let response = facets_sync::run_blocking(move || {
        facets_host::facets_backup_query_cloud_status(&worker_host)
    })
    .await
    .unwrap_or_else(|error| facets_ipc::DataBackupCloudStatusDto {
        state: facets_ipc::DataBackupCloudStateDto::Unavailable,
        backup_generation: None,
        artifact_size_bytes: None,
        artifact_created_at_unix_ms: None,
        last_backed_up_at_unix_ms: None,
        checked_at_unix_ms: None,
        unavailable_stage: Some("worker".to_string()),
        unavailable_reason: Some(DataBackupUnavailableReasonDto::Unavailable),
        diagnostic_reason: Some(
            DesktopCommandError::from_join_error(&error)
                .backup_cloud_query_diagnostic_reason()
                .to_owned(),
        ),
    });
    facets_host::record_backup_diagnostic(
        &host,
        "facets-backup-query-cloud-status",
        response.state.as_str(),
        response.unavailable_stage.as_deref(),
        response.unavailable_reason.map(HostRefusalReason::as_str),
        response.diagnostic_reason.as_deref(),
        started.elapsed(),
    );
    response
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_backup_create_cloud(
    app: tauri::AppHandle<Wry>,
) -> DataBackupCloudCreateResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    let host = DesktopCommandHost::new(&app);
    let worker_host = host.clone();
    let response =
        facets_sync::run_blocking(move || facets_host::facets_backup_create_cloud(&worker_host))
            .await
            .unwrap_or_else(|error| DataBackupCloudCreateResponseDto {
                status: DataBackupCloudCreateStateDto::Unavailable,
                backup: None,
                unavailable_stage: Some("worker".to_string()),
                unavailable_reason: Some(DataBackupUnavailableReasonDto::Unavailable),
                diagnostic_reason: Some(
                    DesktopCommandError::from_join_error(&error)
                        .backup_cloud_create_diagnostic_reason()
                        .to_owned(),
                ),
            });
    facets_host::record_backup_diagnostic(
        &host,
        "facets-backup-create-cloud",
        response.status.as_str(),
        response.unavailable_stage.as_deref(),
        response.unavailable_reason.map(HostRefusalReason::as_str),
        response.diagnostic_reason.as_deref(),
        started.elapsed(),
    );
    response
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_backup_save_to_native_file(
    app: tauri::AppHandle<Wry>,
) -> DataBackupLocalFileResponseDto {
    facets_host::facets_backup_save_to_native_file(&DesktopCommandHost::new(&app)).await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_backup_restore_from_native_file(
    app: tauri::AppHandle<Wry>,
) -> DataBackupRestoreResponseDto {
    facets_host::facets_backup_restore_from_native_file(&DesktopCommandHost::new(&app)).await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_backup_restore_from_cloud(
    app: tauri::AppHandle<Wry>,
    confirmed_backup_generation: Option<u64>,
) -> DataBackupRestoreResponseDto {
    let started = facets_clock_entropy::monotonic_now();
    let host = DesktopCommandHost::new(&app);
    let worker_host = host.clone();
    let response = facets_sync::run_blocking(move || {
        facets_host::facets_backup_restore_from_cloud(
            &worker_host,
            facets_ipc::RestoreCloudDataBackupRequestDto {
                confirmed_backup_generation,
            },
        )
    })
    .await
    .unwrap_or_else(|error| {
        let mut response = facets_ipc::cancelled_restore_response();
        response.status = DataBackupRestoreStatusDto::Unavailable;
        response.unavailable_stage = Some("worker".to_string());
        response.unavailable_reason = Some(DataBackupUnavailableReasonDto::Unavailable);
        response.diagnostic_reason = Some(
            DesktopCommandError::from_join_error(&error)
                .backup_cloud_restore_diagnostic_reason()
                .to_owned(),
        );
        response
    });
    facets_host::record_backup_restore_diagnostic(
        &host,
        "facets-backup-restore-from-cloud",
        &response,
        started.elapsed(),
    );
    response
}
