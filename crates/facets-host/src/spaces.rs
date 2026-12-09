use crate::{present, present_and_sync, refresh_only, CommandHost};
use facets_ipc::AppRuntimeSurfaceDto;

pub fn facets_home_read_model_query(
    host: &impl CommandHost,
    request: facets_ipc::QueryHomeReadModelRequestDto,
) -> Result<facets_ipc::QueryHomeReadModelResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_ipc::query_home_read_model(host.runtime(), request)
}

pub async fn facets_spaces_read_model_query(
    host: &impl CommandHost,
) -> Result<facets_ipc::QuerySpacesReadModelResponseDto, facets_bridge::PublicFailure> {
    dispatched_read(
        host,
        facets_dispatch::FACETS_SPACES_READ_MODEL_QUERY,
        serde_json::json!({}),
    )
    .await
}

pub async fn facets_space_detail_query(
    host: &impl CommandHost,
    request: facets_ipc::QuerySpaceDetailRequestDto,
) -> Result<facets_ipc::SpaceDetailReadModelDto, facets_bridge::PublicFailure> {
    dispatched_read(
        host,
        facets_dispatch::FACETS_SPACE_DETAIL_QUERY,
        serde_json::json!({ "spaceId": request.space_id }),
    )
    .await
}

async fn dispatched_read<Response: serde::de::DeserializeOwned>(
    host: &impl CommandHost,
    command: &str,
    request: serde_json::Value,
) -> Result<Response, facets_bridge::PublicFailure> {
    let runtime = host.runtime();
    let payload = crate::dispatch_json(command, request, runtime).await?;
    serde_json::from_value(payload).map_err(|error| {
        runtime.runtime_diagnostics_recorder().record_runtime_local_failure(
            "desktop-spaces-response",
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            facets_runtime::RuntimeDiagnosticErrorClass::desktop_spaces_response_json_diagnostic_class(
                error.classify(),
            ),
            false,
        );
        facets_bridge::failure_with_diagnostic(
            facets_bridge::PublicFailureCode::InternalError,
            ["tauri-spaces-read-model-response-invalid".to_string()],
        )
    })
}

pub fn facets_spaces_pending_invites_query(
    host: &impl CommandHost,
    request: facets_ipc::QueryPendingSpaceInvitesRequestDto,
) -> Result<facets_ipc::QueryPendingSpaceInvitesResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_ipc::query_pending_space_invites(host.runtime(), request)
}

pub fn facets_spaces_accept_invite(
    host: &impl CommandHost,
    request: facets_ipc::AcceptSpaceInviteRequestDto,
) -> facets_ipc::AcceptSpaceInviteResponseDto {
    let response = facets_ipc::accept_space_invite(host.runtime(), request);
    host.runtime().sync_service_host().request_sync();
    refresh_only(
        host,
        [AppRuntimeSurfaceDto::Home, AppRuntimeSurfaceDto::Spaces],
    );
    response
}

pub fn facets_spaces_create_space(
    host: &impl CommandHost,
    request: facets_ipc::CreateSpaceRequestDto,
) -> facets_ipc::CreateSpaceResponseDto {
    let response = facets_ipc::create_space(host.runtime(), request);
    present(
        host,
        [AppRuntimeSurfaceDto::Spaces, AppRuntimeSurfaceDto::Home],
    );
    response
}

pub fn facets_spaces_create_project(
    host: &impl CommandHost,
    request: facets_ipc::CreateProjectRequestDto,
) -> facets_ipc::CreateProjectResponseDto {
    let response = facets_ipc::create_project(host.runtime(), request);
    present(
        host,
        [AppRuntimeSurfaceDto::Spaces, AppRuntimeSurfaceDto::Home],
    );
    response
}

pub fn facets_spaces_reorder_projects(
    host: &impl CommandHost,
    request: facets_ipc::ReorderSpaceProjectsRequestDto,
) -> facets_ipc::SpaceProjectMutationResponseDto {
    let response = facets_ipc::reorder_projects(host.runtime(), request);
    present_and_sync(host, [AppRuntimeSurfaceDto::Spaces]);
    response
}

pub fn facets_spaces_delete_project(
    host: &impl CommandHost,
    request: facets_ipc::DeleteProjectRequestDto,
) -> facets_ipc::SpaceProjectMutationResponseDto {
    let response = facets_ipc::delete_project(host.runtime(), request);
    present_and_sync(
        host,
        [AppRuntimeSurfaceDto::Spaces, AppRuntimeSurfaceDto::Home],
    );
    response
}

pub fn facets_spaces_forget_space(
    host: &impl CommandHost,
    request: facets_ipc::ForgetSpaceRequestDto,
) -> facets_ipc::SpaceProjectMutationResponseDto {
    let response = facets_ipc::forget_space(host.runtime(), request);
    present(
        host,
        [AppRuntimeSurfaceDto::Spaces, AppRuntimeSurfaceDto::Home],
    );
    response
}

pub fn facets_spaces_query_storage(
    host: &impl CommandHost,
    request: facets_ipc::QuerySpaceStorageRequestDto,
) -> Result<facets_ipc::QuerySpaceStorageResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_ipc::query_space_storage(host.runtime(), request)
}

pub async fn facets_spaces_invite_member(
    host: &impl CommandHost,
    request: facets_ipc::InviteSpaceMemberRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let recorded_request = request.clone();
    facets_ipc::execute_invite_mutation(
        host.clone(),
        request.client_mutation_id.clone(),
        "spaces.invite-member",
        move |runtime| facets_ipc::existing_invite_result(runtime, &recorded_request),
        move |runtime| facets_ipc::ipc_invite_space_member(runtime, request, None),
    )
    .await
}

pub async fn facets_spaces_remove_member(
    host: &impl CommandHost,
    request: facets_ipc::RemoveSpaceMemberRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let id = request.client_mutation_id.clone();
    recorded_membership_change(
        host,
        request,
        id,
        "spaces.remove-member",
        facets_ipc::existing_remove_space_member_result,
        facets_ipc::ipc_remove_space_member,
    )
    .await
}

pub async fn facets_spaces_update_member_role(
    host: &impl CommandHost,
    request: facets_ipc::UpdateSpaceMemberRoleRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let id = request.client_mutation_id.clone();
    recorded_membership_change(
        host,
        request,
        id,
        "spaces.update-member-role",
        facets_ipc::existing_update_space_member_role_result,
        facets_ipc::ipc_update_space_member_role,
    )
    .await
}

pub async fn facets_spaces_approve_member_return(
    host: &impl CommandHost,
    request: facets_ipc::ApproveSpaceMemberReturnRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let id = request.client_mutation_id.clone();
    recorded_membership_change(
        host,
        request,
        id,
        "spaces.approve-member-return",
        facets_ipc::existing_approve_space_member_return_result,
        facets_ipc::ipc_approve_space_member_return,
    )
    .await
}

async fn recorded_membership_change<Request: Clone + Send + 'static>(
    host: &impl CommandHost,
    request: Request,
    client_mutation_id: String,
    mutation_kind: &'static str,
    recorded: fn(
        &facets_runtime::FacetsRuntime,
        &Request,
        Option<&str>,
    ) -> Option<facets_ipc::SpaceMembershipMutationResultDto>,
    execute: fn(
        &facets_runtime::FacetsRuntime,
        Request,
    ) -> facets_ipc::SpaceMembershipMutationResultDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let recorded_request = request.clone();
    facets_ipc::execute_membership_mutation(
        host.clone(),
        client_mutation_id,
        mutation_kind,
        move |runtime| recorded(runtime, &recorded_request, None),
        move |runtime| execute(runtime, request),
    )
    .await
}

pub async fn facets_spaces_delete_space(
    host: &impl CommandHost,
    request: facets_ipc::DeleteSpaceRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    execute_space_deletion(host.clone(), request, None).await
}

pub async fn execute_space_deletion(
    host: impl CommandHost,
    request: facets_ipc::DeleteSpaceRequestDto,
    expected_authority_fingerprint: Option<String>,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let existing = facets_ipc::existing_delete_space_result(
        facets_ipc::MembershipMutationHost::runtime(&host),
        &request,
        expected_authority_fingerprint.as_deref(),
    );
    if let Some(response) = existing {
        facets_ipc::publish_membership_work(&host, &response);
        return response;
    }
    host.unlock_orchestrator()
        .delete_space(host.clone(), request, expected_authority_fingerprint)
        .await
}

pub fn facets_spaces_cancel_invite(
    host: &impl CommandHost,
    request: facets_ipc::CancelSpaceInviteRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let response = facets_ipc::ipc_cancel_space_invite(host.runtime(), request);
    facets_ipc::publish_membership_work(host, &response);
    response
}

pub fn facets_spaces_own_member_returns_query(
    host: &impl CommandHost,
    request: facets_ipc::QueryOwnMemberReturnRequestsRequestDto,
) -> Result<facets_ipc::QueryOwnMemberReturnRequestsResponseDto, facets_ipc::OpaqueStoreErrorDto> {
    facets_ipc::ipc_query_own_member_return_requests(host.runtime(), request)
}

pub fn facets_spaces_member_returns_query(
    host: &impl CommandHost,
    request: facets_ipc::QuerySpaceMemberReturnRequestsRequestDto,
) -> Result<facets_ipc::QuerySpaceMemberReturnRequestsResponseDto, facets_ipc::OpaqueStoreErrorDto>
{
    facets_ipc::ipc_query_space_member_return_requests(host.runtime(), request)
}

pub async fn facets_spaces_retry_membership_action(
    host: &impl CommandHost,
    request: facets_ipc::RetryMembershipActionRequestDto,
) -> facets_ipc::SpaceMembershipMutationResultDto {
    let stage = facets_runtime::RuntimeDiagnosticStage::RETRY_ACTION_RESOLUTION;
    if let Err(reason) = facets_ipc::membership_retry_action_space_id(host.runtime(), &request) {
        host.runtime().runtime_diagnostics_recorder().record_runtime_local_failure(
            "desktop-membership-retry",
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            if reason == "membership-retry-unavailable" {
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MEMBERSHIP_RETRY_UNAVAILABLE
            } else {
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_MEMBERSHIP_RETRY_UNEXPECTED_REASON
            },
            false,
        );
        host.record_membership_readiness_transition(stage, "unavailable", None);
        return facets_ipc::sync_service_unavailable_membership_mutation_result(
            request.action_id,
            "spaces.retry-membership-action",
        );
    }
    host.record_membership_readiness_transition(stage, "completed", None);
    let recorded_request = request.clone();
    facets_ipc::execute_membership_mutation(
        host.clone(),
        request.action_id.clone(),
        "spaces.retry-membership-action",
        move |runtime| {
            facets_ipc::existing_retry_membership_action_result(runtime, &recorded_request)
        },
        move |runtime| facets_ipc::ipc_retry_membership_action(runtime, request),
    )
    .await
}

const DEFAULT_PAID_SPACE_BILLING_BASE_URL: &str =
    "https://account.getfacets.app/spaces/paid-intents";
const PAID_SPACE_BILLING_BASE_URL_ENV: &str = "FACETS_PAID_SPACE_BILLING_BASE_URL";
const PAID_SPACE_BILLING_PATH: &str = "/spaces/paid-intents";
type BillingUnavailableReason = facets_ipc::OpenSpaceBillingUnavailableReasonDto;

static BILLING_OPENED_IN_BROWSER: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

pub fn returned_from_billing() -> bool {
    BILLING_OPENED_IN_BROWSER.swap(false, std::sync::atomic::Ordering::AcqRel)
}

pub fn facets_spaces_open_paid_billing(
    host: &impl CommandHost,
    request: facets_ipc::OpenSpaceBillingRequestDto,
) -> facets_ipc::OpenSpaceBillingResponseDto {
    let runtime = host.runtime();
    let space_id: facets_sync::SpaceId = request.space_id.trim().into();
    if !paid_space_billing_opaque_id_allowed(&space_id) {
        return unavailable_paid_space_billing(
            BillingUnavailableReason::InvalidSpaceBillingRequest,
        );
    }
    let account_status = facets_ipc::query_account_status(runtime);
    let owner_facets_account_id = match paid_space_billing_account_id(&account_status) {
        Ok(account_id) => account_id.to_string(),
        Err(reason) => return unavailable_paid_space_billing(reason),
    };
    let space = match facets_ipc::query_space_detail(
        runtime,
        facets_ipc::QuerySpaceDetailRequestDto {
            space_id: space_id.clone(),
        },
    ) {
        Ok(detail) => detail.space,
        Err(error) => {
            runtime
                .runtime_diagnostics_recorder()
                .record_runtime_local_failure(
                    "desktop-billing-spaces-query",
                    facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                    error.diagnostic,
                    false,
                );
            return unavailable_paid_space_billing(
                BillingUnavailableReason::SpaceBillingUnavailable,
            );
        }
    };
    if !space.billing_status.can_manage_billing {
        return unavailable_paid_space_billing(open_billing_reason_from_management_reason(
            space.billing_status.management_unavailable_reason,
        ));
    }
    open_billing_in_browser(
        host,
        &[
            ("space", space_id.as_str()),
            ("account", &owner_facets_account_id),
        ],
    )
}

pub fn facets_account_open_billing(
    host: &impl CommandHost,
    request: facets_ipc::OpenAccountBillingRequestDto,
) -> facets_ipc::OpenSpaceBillingResponseDto {
    let account_status = facets_ipc::query_account_status(host.runtime());
    let account_id = match paid_space_billing_account_id(&account_status) {
        Ok(account_id) => account_id.to_string(),
        Err(reason) => return unavailable_paid_space_billing(reason),
    };
    open_billing_in_browser(host, &account_billing_subject(request.page, &account_id))
}

fn account_billing_subject(
    page: facets_ipc::AccountBillingPageDto,
    account_id: &str,
) -> [(&'static str, &str); 2] {
    match page {
        facets_ipc::AccountBillingPageDto::DeviceLinking => {
            [("account", account_id), ("product", "device-linking")]
        }
        facets_ipc::AccountBillingPageDto::PersonalStorage => {
            [("account", account_id), ("product", "personal-storage")]
        }
        facets_ipc::AccountBillingPageDto::ManageAll => {
            [("account", account_id), ("manage", "all")]
        }
    }
}

fn open_billing_in_browser(
    host: &impl CommandHost,
    subject: &[(&str, &str)],
) -> facets_ipc::OpenSpaceBillingResponseDto {
    let runtime = host.runtime();
    let diagnostics = runtime.runtime_diagnostics_recorder();
    let intent_id = runtime.new_paid_space_billing_intent_id();
    let Some(url) = paid_space_billing_url(
        &diagnostics,
        paid_space_billing_base_url_override(&diagnostics).as_deref(),
        &intent_id,
        subject,
    ) else {
        return unavailable_paid_space_billing(BillingUnavailableReason::BillingUrlUntrusted);
    };
    if !external_paid_billing_url_allowed(&url) {
        return unavailable_paid_space_billing(BillingUnavailableReason::BillingUrlUntrusted);
    }
    if !host.open_external_url(&url) {
        return unavailable_paid_space_billing(
            BillingUnavailableReason::ExternalBrowserUnavailable,
        );
    }
    BILLING_OPENED_IN_BROWSER.store(true, std::sync::atomic::Ordering::Release);
    facets_ipc::OpenSpaceBillingResponseDto {
        status: facets_ipc::OpenSpaceBillingStatusDto::Opened,
        unavailable_reason: None,
    }
}

fn paid_space_billing_base_url_override(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
) -> Option<String> {
    if cfg!(not(debug_assertions)) {
        return None;
    }
    let value = match std::env::var(PAID_SPACE_BILLING_BASE_URL_ENV) {
        Ok(value) => Some(value),
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(value)) => {
            drop(value);
            diagnostics.record_runtime_local_failure(
                "desktop-billing-base-url-env",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_BILLING_BASE_URL_NOT_UNICODE,
                false,
            );
            None
        }
    };
    value.filter(|value| !value.trim().is_empty())
}

fn paid_space_billing_account_id(
    account_status: &facets_ipc::AccountBootstrapStatusDto,
) -> Result<&str, BillingUnavailableReason> {
    account_status
        .account
        .as_ref()
        .map(|account| account.facets_account_id.trim())
        .filter(|account_id| paid_space_billing_opaque_id_allowed(account_id))
        .ok_or(BillingUnavailableReason::AccountLinkRequired)
}

fn paid_space_billing_url(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    base_url: Option<&str>,
    intent_id: &str,
    subject: &[(&str, &str)],
) -> Option<String> {
    if !paid_space_billing_opaque_id_allowed(intent_id)
        || !subject
            .iter()
            .all(|(_, value)| paid_space_billing_opaque_id_allowed(value))
    {
        return None;
    }
    let mut url = normalized_paid_space_billing_base_url(diagnostics, base_url)?;
    let mut query = url.query_pairs_mut();
    query.append_pair("intent", intent_id.trim());
    for (name, value) in subject {
        query.append_pair(name, value.trim());
    }
    drop(query);
    Some(url.to_string())
}

fn normalized_paid_space_billing_base_url(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    base_url: Option<&str>,
) -> Option<reqwest::Url> {
    let candidate = base_url
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(DEFAULT_PAID_SPACE_BILLING_BASE_URL);
    let validated = facets_sync::validate_configured_base_url(candidate, cfg!(debug_assertions));
    if let Err(facets_sync::ConfiguredBaseUrlError::Parse(error)) = validated {
        diagnostics.record_runtime_local_failure(
            "desktop-billing-base-url",
            facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
            facets_runtime::UrlFailureSite::DesktopBillingBaseUrl.class(error),
            false,
        );
    }
    let Ok(mut url) = validated else {
        return None;
    };
    match url.path() {
        "" | "/" => url.set_path(PAID_SPACE_BILLING_PATH),
        PAID_SPACE_BILLING_PATH => {}
        _ => return None,
    }
    external_paid_billing_url_allowed(url.as_str()).then_some(url)
}

fn external_paid_billing_url_allowed(url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    if !url.username().is_empty()
        || url.password().is_some()
        || url.path() != PAID_SPACE_BILLING_PATH
        || url.fragment().is_some()
    {
        return false;
    }
    match (url.scheme(), url.host_str()) {
        ("https", Some(host)) => {
            facets_runtime::sync_link_https_host_allowed(host) && url.port().is_none()
        }
        #[cfg(debug_assertions)]
        ("http", Some("127.0.0.1" | "localhost")) => url.port().is_some(),
        _ => false,
    }
}

fn paid_space_billing_opaque_id_allowed(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty()
        && trimmed.len() <= 128
        && trimmed
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'-'))
}

fn open_billing_reason_from_management_reason(
    reason: Option<facets_ipc::SpaceBillingManagementUnavailableReasonDto>,
) -> BillingUnavailableReason {
    use facets_ipc::SpaceBillingManagementUnavailableReasonDto as Management;
    match reason {
        Some(Management::AccountLinkRequired) => BillingUnavailableReason::AccountLinkRequired,
        Some(Management::OwnerAuthorityRequired) => {
            BillingUnavailableReason::OwnerAuthorityRequired
        }
        Some(Management::SpaceBillingUnavailable) => {
            BillingUnavailableReason::SpaceBillingUnavailable
        }
        Some(Management::BillingManagementUnavailable) | None => {
            BillingUnavailableReason::BillingManagementUnavailable
        }
    }
}

fn unavailable_paid_space_billing(
    reason: BillingUnavailableReason,
) -> facets_ipc::OpenSpaceBillingResponseDto {
    facets_ipc::OpenSpaceBillingResponseDto {
        status: facets_ipc::OpenSpaceBillingStatusDto::Unavailable,
        unavailable_reason: Some(reason),
    }
}

#[cfg(test)]
#[path = "spaces_billing_tests.rs"]
mod tests;

pub fn facets_spaces_open_space(
    host: &impl CommandHost,
    request: facets_ipc::OpenSpaceRequestDto,
) -> facets_ipc::BackendCommandDto {
    let response = facets_ipc::open_space(host.runtime(), request);
    present_and_sync(host, std::iter::empty::<AppRuntimeSurfaceDto>());
    response
}
