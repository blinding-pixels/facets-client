use super::DesktopCommandHost;
use tauri::Wry;

#[tauri::command]
#[specta::specta]
pub(super) fn facets_home_read_model_query(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QueryHomeReadModelRequestDto,
) -> Result<
    crate::diagnostics::MeasuredResponse<facets_ipc::QueryHomeReadModelResponseDto>,
    facets_ipc::OpaqueStoreErrorDto,
> {
    crate::diagnostics::measured_result!(
        &runtime,
        Home,
        facets_host::facets_home_read_model_query(&DesktopCommandHost::new(&app), request),
        |response| (response.notifications.len() + response.quick_thoughts.len()) as u64
    )
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_read_model_query(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
) -> Result<
    crate::diagnostics::MeasuredResponse<facets_ipc::QuerySpacesReadModelResponseDto>,
    facets_bridge::PublicFailure,
> {
    crate::diagnostics::measured_async_result!(
        &runtime,
        SpaceReadModel,
        {
            facets_host::facets_spaces_read_model_query(&DesktopCommandHost::new(&app))
                .await
                .inspect_err(|failure| {
                    crate::diagnostics::record_public_failure(
                        &app,
                        failure,
                        Some(facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY),
                    );
                })
        },
        |response| {
            (
                facets_runtime::MeasurementOutcome::Success,
                (response.spaces.len() + response.projects.len() + response.invite_policies.len())
                    as u64,
            )
        }
    )
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_space_detail_query(
    app: tauri::AppHandle<Wry>,
    runtime: tauri::State<'_, facets_runtime::FacetsRuntime>,
    request: facets_ipc::QuerySpaceDetailRequestDto,
) -> Result<
    crate::diagnostics::MeasuredResponse<facets_ipc::SpaceDetailReadModelDto>,
    facets_bridge::PublicFailure,
> {
    crate::diagnostics::measured_async_result!(
        &runtime,
        SpaceReadModel,
        {
            facets_host::facets_space_detail_query(&DesktopCommandHost::new(&app), request)
                .await
                .inspect_err(|failure| {
                    crate::diagnostics::record_public_failure(
                        &app,
                        failure,
                        Some(facets_dispatch::FACETS_SPACE_DETAIL_QUERY),
                    );
                })
        },
        |response| {
            (
                facets_runtime::MeasurementOutcome::Success,
                (response.projects.len() + response.members.len() + response.open_invites.len())
                    as u64,
            )
        }
    )
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_pending_invites_query(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryPendingSpaceInvitesRequestDto,
) -> Result<facets_ipc::QueryPendingSpaceInvitesResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_host::facets_spaces_pending_invites_query(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_accept_invite(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::AcceptSpaceInviteRequestDto,
) -> facets_ipc::AcceptSpaceInviteResponseDto {
    DesktopCommandHost::new(&app)
        .on_host_refresh_thread(move |host| facets_host::facets_spaces_accept_invite(host, request))
        .await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_create_space(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CreateSpaceRequestDto,
) -> facets_ipc::CreateSpaceResponseDto {
    facets_host::facets_spaces_create_space(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_create_project(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CreateProjectRequestDto,
) -> facets_ipc::CreateProjectResponseDto {
    facets_host::facets_spaces_create_project(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_reorder_projects(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::ReorderSpaceProjectsRequestDto,
) -> facets_ipc::SpaceProjectMutationResponseDto {
    facets_host::facets_spaces_reorder_projects(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_delete_project(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::DeleteProjectRequestDto,
) -> facets_ipc::SpaceProjectMutationResponseDto {
    facets_host::facets_spaces_delete_project(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_delete_space(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::DeleteSpaceRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::facets_spaces_delete_space(&DesktopCommandHost::new(&app), request).await
}

pub(crate) async fn execute_space_deletion(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::DeleteSpaceRequestDto,
    expected_authority_fingerprint: Option<String>,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::execute_space_deletion(
        DesktopCommandHost::new(&app),
        request,
        expected_authority_fingerprint,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_open_space(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::OpenSpaceRequestDto,
) -> facets_ipc::BackendCommandDto {
    facets_host::facets_spaces_open_space(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_forget_space(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::ForgetSpaceRequestDto,
) -> facets_ipc::SpaceProjectMutationResponseDto {
    facets_host::facets_spaces_forget_space(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_open_paid_billing(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::OpenSpaceBillingRequestDto,
) -> facets_ipc::OpenSpaceBillingResponseDto {
    facets_host::facets_spaces_open_paid_billing(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_query_storage(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QuerySpaceStorageRequestDto,
) -> Result<facets_ipc::QuerySpaceStorageResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_host::facets_spaces_query_storage(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_invite_member(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::InviteSpaceMemberRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::facets_spaces_invite_member(&DesktopCommandHost::new(&app), request).await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_remove_member(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RemoveSpaceMemberRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::facets_spaces_remove_member(&DesktopCommandHost::new(&app), request).await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_cancel_invite(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::CancelSpaceInviteRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::facets_spaces_cancel_invite(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_update_member_role(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::UpdateSpaceMemberRoleRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::facets_spaces_update_member_role(&DesktopCommandHost::new(&app), request).await
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_own_member_returns_query(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QueryOwnMemberReturnRequestsRequestDto,
) -> Result<facets_ipc::QueryOwnMemberReturnRequestsResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_host::facets_spaces_own_member_returns_query(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) fn facets_spaces_member_returns_query(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::QuerySpaceMemberReturnRequestsRequestDto,
) -> Result<facets_ipc::QuerySpaceMemberReturnRequestsResponseDto, facets_ipc::OpaqueStoreErrorDto>
{
    facets_host::facets_spaces_member_returns_query(&DesktopCommandHost::new(&app), request)
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_approve_member_return(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::ApproveSpaceMemberReturnRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::facets_spaces_approve_member_return(&DesktopCommandHost::new(&app), request).await
}

#[tauri::command]
#[specta::specta]
pub(super) async fn facets_spaces_retry_membership_action(
    app: tauri::AppHandle<Wry>,
    request: facets_ipc::RetryMembershipActionRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    facets_host::facets_spaces_retry_membership_action(&DesktopCommandHost::new(&app), request)
        .await
}

#[cfg(feature = "test-support")]
pub(crate) async fn execute_local_bridge_membership_mutation(
    app: tauri::AppHandle<Wry>,
    mutation: facets_dispatch::LocalBridgeMembershipMutation,
    authorize_live_authority: impl Fn(&facets_runtime::FacetsRuntime) -> Option<String>
        + Clone
        + Send
        + Sync
        + 'static,
) -> facets_dispatch::LocalBridgeMembershipOutcome {
    facets_dispatch::execute_local_bridge_membership_mutation(
        DesktopCommandHost::new(&app),
        mutation,
        authorize_live_authority,
    )
    .await
}
