use crate::{present_and_sync, refresh_only, CommandHost, PickedFileKind, ALL_RUNTIME_SURFACES};
use facets_ipc::AppRuntimeSurfaceDto;

pub fn facets_account_query_status(host: &impl CommandHost) -> facets_ipc::AccountStatusDto {
    facets_ipc::query_account_status_for_runtime(host.runtime())
}

pub fn facets_account_query_settings(
    host: &impl CommandHost,
    request: facets_ipc::QueryAccountSettingsRequestDto,
) -> facets_ipc::AccountSettingsDto {
    facets_ipc::ipc_query_account_settings(host.runtime(), request)
}

pub fn facets_account_set_setting(
    host: &impl CommandHost,
    request: facets_ipc::SetAccountSettingRequestDto,
) -> facets_ipc::SetAccountSettingResponseDto {
    let response = facets_ipc::ipc_set_account_setting(host.runtime(), request);
    if response.status == facets_ipc::AccountSettingMutationStatusDto::Applied {
        refresh_only(host, [AppRuntimeSurfaceDto::AccountSettings]);
    }
    response
}

pub fn facets_account_begin_bootstrap(
    host: &impl CommandHost,
    request: facets_ipc::SaveProfileRegistrationIntentRequestDto,
) -> facets_ipc::BackendCommandDto {
    let response = facets_ipc::begin_account_bootstrap(host.runtime(), request);
    present_and_sync(host, ALL_RUNTIME_SURFACES);
    response
}

pub fn facets_account_save_profile_intent(
    host: &impl CommandHost,
    request: facets_ipc::SaveProfileRegistrationIntentRequestDto,
) -> facets_ipc::BackendCommandDto {
    let response = facets_ipc::save_profile_registration_intent(host.runtime(), request);
    present_and_sync(host, ALL_RUNTIME_SURFACES);
    response
}

pub async fn facets_account_begin_profile_avatar_edit(
    host: &impl CommandHost,
) -> Result<facets_ipc::ProfileAvatarEditResultDto, facets_runtime::TaskFailure> {
    let runtime = host.runtime();
    let Some(handoff) = runtime.host_handoff() else {
        return Ok(facets_ipc::profile_avatar_edit_dismissed(runtime));
    };
    let Some(picked_path) = host.pick_file(&handoff, PickedFileKind::Image).await else {
        return Ok(facets_ipc::profile_avatar_edit_dismissed(runtime));
    };
    if !handoff.still_live() {
        return Ok(facets_ipc::profile_avatar_edit_dismissed(runtime));
    }
    drop(handoff);
    host.run_blocking(
        "desktop-avatar-edit",
        facets_runtime::TaskFailureSite::AvatarEditTask,
        move |host| {
            let runtime = host.runtime();
            facets_ipc::profile_avatar_edit_result(
                runtime,
                runtime
                    .profile_avatar()
                    .begin_profile_avatar_edit_from_path(&picked_path),
            )
        },
    )
    .await
}

pub fn facets_account_begin_profile_avatar_recrop(
    host: &impl CommandHost,
) -> facets_ipc::ProfileAvatarEditResultDto {
    let runtime = host.runtime();
    facets_ipc::profile_avatar_edit_result(
        runtime,
        runtime.profile_avatar().begin_profile_avatar_recrop(),
    )
}

pub fn facets_account_commit_profile_avatar(
    host: &impl CommandHost,
    request: facets_ipc::CommitProfileAvatarRequestDto,
) -> facets_ipc::BackendCommandDto {
    let response = facets_ipc::commit_profile_avatar(host.runtime(), request);
    present_and_sync(host, ALL_RUNTIME_SURFACES);
    response
}

pub fn facets_account_cancel_profile_avatar_edit(
    host: &impl CommandHost,
    request: facets_ipc::CancelProfileAvatarEditRequestDto,
) -> facets_ipc::BackendCommandDto {
    facets_ipc::cancel_profile_avatar_edit(host.runtime(), request)
}

pub fn facets_account_remove_profile_avatar(
    host: &impl CommandHost,
) -> facets_ipc::BackendCommandDto {
    let response = facets_ipc::remove_profile_avatar(host.runtime());
    present_and_sync(host, ALL_RUNTIME_SURFACES);
    response
}

pub fn facets_account_query_devices(
    host: &impl CommandHost,
    request: facets_ipc::QueryAccountDevicesRequestDto,
) -> facets_ipc::AccountDevicesDto {
    facets_ipc::ipc_query_account_devices(host.runtime(), request)
}

pub fn facets_account_query_storage(
    host: &impl CommandHost,
    request: facets_ipc::QueryAccountStorageRequestDto,
) -> facets_ipc::AccountStorageDto {
    facets_ipc::ipc_query_account_storage(host.runtime(), request)
}

pub async fn facets_account_remove_device(
    host: &impl CommandHost,
    request: facets_ipc::RemoveAccountDeviceRequestDto,
) -> facets_ipc::AccountDeviceMutationResultDto {
    let response = facets_ipc::ipc_remove_account_device(host.runtime(), request).await;
    if response.status == facets_ipc::BackendCommandStatusDto::Applied {
        refresh_only(host, [AppRuntimeSurfaceDto::AccountSettings]);
    }
    response
}

pub fn facets_account_update_profile_name(
    host: &impl CommandHost,
    request: facets_ipc::UpdateProfileNameRequestDto,
) -> facets_ipc::BackendCommandDto {
    let response = facets_ipc::update_profile_name(host.runtime(), request);
    present_and_sync(host, ALL_RUNTIME_SURFACES);
    response
}

pub fn facets_account_finish_first_run_step(
    host: &impl CommandHost,
    request: facets_ipc::FinishFirstRunStepRequestDto,
) -> facets_ipc::BackendCommandDto {
    if request.step == facets_ipc::FirstRunStepDto::Notifications {
        host.ask_notification_permission();
    }
    let response = facets_ipc::finish_first_run_step(host.runtime(), request);
    present_and_sync(host, ALL_RUNTIME_SURFACES);
    response
}

pub async fn facets_account_delete(
    host: &impl CommandHost,
    request: facets_ipc::DeleteAccountRequestDto,
) -> facets_ipc::DeleteAccountResponseDto {
    execute_account_deletion(host, request, None).await
}

pub async fn execute_account_deletion(
    host: &impl CommandHost,
    request: facets_ipc::DeleteAccountRequestDto,
    expected_authority_fingerprint: Option<String>,
) -> facets_ipc::DeleteAccountResponseDto {
    let response = host
        .unlock_orchestrator()
        .delete_account(host, request, expected_authority_fingerprint)
        .await;
    if response.status == facets_ipc::AccountSettingMutationStatusDto::Applied {
        present_and_sync(host, ALL_RUNTIME_SURFACES);
        refresh_only(host, [AppRuntimeSurfaceDto::AccountSettings]);
    }
    response
}
