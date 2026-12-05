use crate::{present_and_sync, refresh_only, CaptureApplySave, CommandHost};
use facets_ipc::AppRuntimeSurfaceDto;

pub fn facets_shell_open_legal_page(
    host: &impl CommandHost,
    page: facets_ipc::LegalPageKindDto,
) -> bool {
    host.open_external_url(page.url())
}

pub fn facets_shell_query_profile(
    host: &impl CommandHost,
    request: facets_ipc::QueryShellProfileRequestDto,
) -> Result<facets_ipc::QueryShellProfileResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_ipc::query_shell_profile(host.runtime(), request)
}

pub fn facets_search_query(
    host: &impl CommandHost,
    request: facets_ipc::QuerySearchRequestDto,
) -> Result<facets_ipc::QuerySearchResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_ipc::query_search(host.runtime(), request)
}

pub fn facets_shell_mark_notification_read(
    host: &impl CommandHost,
    request: facets_ipc::MarkShellNotificationReadRequestDto,
) -> facets_ipc::ShellMutationResultDto {
    let response = facets_ipc::mark_shell_notification_read(host.runtime(), request);
    refresh_only(host, [AppRuntimeSurfaceDto::Home]);
    response
}

pub fn facets_shell_dismiss_quick_thought(
    host: &impl CommandHost,
    request: facets_ipc::DismissShellQuickThoughtRequestDto,
) -> facets_ipc::ShellMutationResultDto {
    let response = facets_ipc::dismiss_shell_quick_thought(host.runtime(), request);
    present_and_sync(host, [AppRuntimeSurfaceDto::Home]);
    response
}

pub fn facets_preview_capture(
    host: &impl CommandHost,
    request: facets_ipc::CapturePreviewRequestDto,
) -> facets_ipc::CapturePreviewResultDto {
    facets_ipc::preview_capture_with_account_settings(
        host.runtime(),
        host.capture_parser(),
        request,
    )
}

pub fn facets_warm_capture_parser(host: &impl CommandHost) {
    host.capture_parser().warm_up();
}

pub fn facets_event_end_after_start_moves(
    host: &impl CommandHost,
    request: facets_ipc::CaptureEventEndRequestDto,
) -> facets_ipc::CaptureEventEndDto {
    facets_ipc::event_end_after_start_moves(host.runtime(), request)
}

pub fn facets_submit_capture(
    host: &impl CommandHost,
    request: facets_ipc::CaptureSubmitRequestDto,
) -> facets_ipc::CaptureSubmitResponseDto {
    let runtime = host.runtime();
    let response = match request.capture_apply_capability.clone() {
        Some(capability) => match host.capture_apply_save(
            &capability,
            &request.client_mutation_id.clone(),
            |authority_fingerprint| {
                facets_ipc::submit_capture_for_local_bridge(runtime, request, authority_fingerprint)
            },
            |response| {
                response.status == facets_ipc::CaptureSubmitStatusDto::Applied
                    && response.unavailable_reason.is_none()
            },
        ) {
            CaptureApplySave::Applied(response) => response,
            CaptureApplySave::Denied | CaptureApplySave::Unavailable => {
                facets_ipc::capture_shell_surface_unavailable_response()
            }
        },
        None => facets_ipc::submit_capture(runtime, request),
    };
    if response.status == facets_ipc::CaptureSubmitStatusDto::Applied
        && response
            .kind
            .is_some_and(|kind| kind != facets_ipc::CaptureEditableKindDto::Thought)
    {
        host.reschedule_notifications();
    }
    present_and_sync(host, [AppRuntimeSurfaceDto::Home]);
    response
}

pub fn facets_capture_apply_via_shell(
    _host: &impl CommandHost,
    _request: facets_ipc::CaptureSubmitRequestDto,
) -> facets_ipc::CaptureSubmitResponseDto {
    facets_ipc::capture_shell_surface_unavailable_response()
}

pub fn facets_resolve_capture(
    host: &impl CommandHost,
    request: facets_ipc::CaptureResolveRequestDto,
) -> facets_ipc::CaptureResolveResponseDto {
    facets_ipc::resolve_capture(host.runtime(), request)
}

pub fn facets_record_capture_space(
    host: &impl CommandHost,
    request: facets_ipc::RecordCaptureSpaceRequestDto,
) -> facets_ipc::ShellMutationResultDto {
    let response = facets_ipc::record_capture_space(host.runtime(), request);
    refresh_only(
        host,
        [AppRuntimeSurfaceDto::Spaces, AppRuntimeSurfaceDto::Home],
    );
    response
}

pub fn facets_space_operational_surfaces_load(
    host: &impl CommandHost,
    request: facets_ipc::QuerySpaceOperationalSurfacesRequestDto,
) -> facets_ipc::QuerySpaceOperationalSurfacesResponseDto {
    facets_ipc::load_space_operational_surfaces(host.runtime(), request)
}

pub fn facets_space_operational_day_load(
    host: &impl CommandHost,
    request: facets_ipc::SpaceOperationalDayRequestDto,
) -> facets_ipc::SpaceOperationalDaysDto {
    facets_ipc::load_space_operational_day(host.runtime(), request)
}

pub async fn reminder_alert_action(
    host: &impl CommandHost,
    request: facets_ipc::ReminderAlertActionRequestDto,
    within: std::time::Duration,
) -> Option<facets_ipc::SpaceOperationalSurfaceCommandStatusDto> {
    if !crate::background_sync::data_open(host).await {
        return None;
    }
    let runtime = host.runtime();
    let status = facets_ipc::apply_reminder_alert_action(runtime, request).status;
    runtime
        .sync_service_host()
        .sync_one_round_within(within)
        .await;
    Some(status)
}

pub fn facets_space_operational_surface_apply_mutation(
    host: &impl CommandHost,
    request: facets_ipc::ApplySpaceOperationalMutationRequestDto,
) -> facets_ipc::SpaceOperationalSurfaceMutationResultDto {
    let response = facets_ipc::apply_space_operational_mutation(host.runtime(), request);
    if response.unavailable_reason.is_some() {
        refresh_only(
            host,
            [AppRuntimeSurfaceDto::Spaces, AppRuntimeSurfaceDto::Home],
        );
    }
    if response.status.applied() {
        host.reschedule_notifications();
    }
    response
}
