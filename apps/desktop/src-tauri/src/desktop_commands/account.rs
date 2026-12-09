use super::desktop_command_error::DesktopCommandError;
use super::helpers::record_backend_command;
use super::DesktopCommandHost;
use tauri::Wry;

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_query_status(
    app: tauri::AppHandle<Wry>,
) -> facets_ipc::AccountStatusDto {
    facets_host::facets_account_query_status(&DesktopCommandHost::new(&app))
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_open_billing(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::OpenAccountBillingRequestDto,
) -> facets_ipc::OpenSpaceBillingResponseDto {
    facets_host::facets_account_open_billing(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_query_settings(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryAccountSettingsRequestDto,
) -> facets_ipc::AccountSettingsDto {
    facets_host::facets_account_query_settings(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_query_devices(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryAccountDevicesRequestDto,
) -> facets_ipc::AccountDevicesDto {
    facets_host::facets_account_query_devices(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_query_storage(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryAccountStorageRequestDto,
) -> facets_ipc::AccountStorageDto {
    facets_host::facets_account_query_storage(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_remove_device(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RemoveAccountDeviceRequestDto,
) -> Result<facets_ipc::AccountDeviceMutationResultDto, DesktopCommandError> {
    Ok(facets_host::facets_account_remove_device(&DesktopCommandHost::new(&app), request).await)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_set_setting(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::SetAccountSettingRequestDto,
) -> facets_ipc::SetAccountSettingResponseDto {
    facets_host::facets_account_set_setting(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_delete(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::DeleteAccountRequestDto,
) -> facets_ipc::DeleteAccountResponseDto {
    execute_account_deletion(app, request, None).await
}

pub(crate) async fn execute_account_deletion(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::DeleteAccountRequestDto,
    expected_authority_fingerprint: Option<String>,
) -> facets_ipc::DeleteAccountResponseDto {
    facets_host::execute_account_deletion(
        &DesktopCommandHost::new(&app),
        request,
        expected_authority_fingerprint,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_begin_bootstrap(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::SaveProfileRegistrationIntentRequestDto,
) -> facets_ipc::BackendCommandDto {
    facets_host::facets_account_begin_bootstrap(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_create_unlock_key(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::BackendCommandDto, DesktopCommandError> {
    let started = facets_clock_entropy::monotonic_now();
    let response =
        facets_host::facets_account_create_unlock_key(&DesktopCommandHost::new(&app)).await;
    record_backend_command(&app, "facets-account-create-unlock-key", &response, started);
    Ok(response)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_reveal_recovery_phrase(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    orchestrator: tauri::State<'_, crate::platform_unlock::DesktopUnlockOrchestrator>,
) -> Result<facets_ipc::RecoveryPhraseFlowResultDto, DesktopCommandError> {
    let host = DesktopCommandHost::new(&app);
    let response = orchestrator
        .core
        .reveal_recovery_phrase(
            &host,
            facets_host::CommandHost::recovery_phrase_screen(&host),
        )
        .await;
    if let Err(reason) = crate::hosts::sync_runtime_to_host_async(&app).await {
        runtime
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_REVEAL_PHRASE_REFRESH
                    .as_str(),
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                match reason { "desktop-runtime-refresh-unavailable" => facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_REVEAL_PHRASE_REFRESH, _ => facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_REVEAL_PHRASE_REFRESH_UNEXPECTED_REASON },
                false,
            );
    }
    Ok(response)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_begin_manual_verification_for_member(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::BeginManualVerificationForMemberRequestDto,
) -> Result<facets_ipc::BeginManualVerificationResponseDto, DesktopCommandError> {
    Ok(
        facets_host::facets_account_begin_manual_verification_for_member(
            &DesktopCommandHost::new(&app),
            request,
        )
        .await,
    )
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_confirm_manual_verification(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    orchestrator: tauri::State<'_, crate::platform_unlock::DesktopUnlockOrchestrator>,
    request: facets_ipc::ConfirmManualVerificationRequestDto,
) -> Result<facets_ipc::ConfirmManualVerificationResponseDto, DesktopCommandError> {
    let started = facets_clock_entropy::monotonic_now();
    let response = orchestrator
        .core
        .confirm_manual_verification(&DesktopCommandHost::new(&app), &runtime, request)
        .await;
    if let Err(reason) = crate::hosts::sync_runtime_to_host_async(&app).await {
        runtime
            .runtime_diagnostics_recorder()
            .record_runtime_local_failure(
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_CONFIRM_VERIFICATION_REFRESH
                    .as_str(),
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                match reason { "desktop-runtime-refresh-unavailable" => facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_CONFIRM_VERIFICATION_REFRESH, _ => facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_CONFIRM_VERIFICATION_REFRESH_UNEXPECTED_REASON },
                false,
            );
    }
    record_backend_command(
        &app,
        "facets-account-confirm-manual-verification",
        &response.command,
        started,
    );
    Ok(response)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_save_profile_intent(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::SaveProfileRegistrationIntentRequestDto,
) -> facets_ipc::BackendCommandDto {
    DesktopCommandHost::new(&app)
        .on_host_refresh_thread(move |host| {
            facets_host::facets_account_save_profile_intent(host, request)
        })
        .await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_begin_profile_avatar_edit(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::ProfileAvatarEditResultDto, DesktopCommandError> {
    facets_host::facets_account_begin_profile_avatar_edit(&DesktopCommandHost::new(&app))
        .await
        .map_err(DesktopCommandError)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_begin_profile_avatar_recrop(
    app: tauri::AppHandle<Wry>,
) -> facets_ipc::ProfileAvatarEditResultDto {
    facets_host::facets_account_begin_profile_avatar_recrop(&DesktopCommandHost::new(&app))
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_commit_profile_avatar(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CommitProfileAvatarRequestDto,
) -> facets_ipc::BackendCommandDto {
    facets_host::facets_account_commit_profile_avatar(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_cancel_profile_avatar_edit(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CancelProfileAvatarEditRequestDto,
) -> facets_ipc::BackendCommandDto {
    facets_host::facets_account_cancel_profile_avatar_edit(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_update_profile_name(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::UpdateProfileNameRequestDto,
) -> facets_ipc::BackendCommandDto {
    facets_host::facets_account_update_profile_name(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_finish_first_run_step(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::FinishFirstRunStepRequestDto,
) -> facets_ipc::BackendCommandDto {
    facets_host::facets_account_finish_first_run_step(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_account_remove_profile_avatar(
    app: tauri::AppHandle<Wry>,
) -> facets_ipc::BackendCommandDto {
    facets_host::facets_account_remove_profile_avatar(&DesktopCommandHost::new(&app))
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_account_add_device(
    app: tauri::AppHandle<Wry>,
) -> Result<facets_ipc::AccountDeviceMutationResultDto, DesktopCommandError> {
    Ok(facets_host::facets_account_add_device(&DesktopCommandHost::new(&app)).await)
}
