use crate::{CommandHost, RuntimeRefresh};
use facets_ipc::HostRefusalReason;

async fn website_link_acknowledgement(
    app: &impl CommandHost,
    challenge: &facets_ipc::SyncLinkChallengeDto,
) -> (
    WebsiteLinkAcknowledgementPoll,
    Option<WebsiteLinkAcknowledgementBody>,
) {
    let url = match sync_link_api_url(
        &app.runtime().runtime_diagnostics_recorder(),
        challenge,
        "/api/link/ack",
        true,
    ) {
        Some(url) => url,
        None => {
            return (
                WebsiteLinkAcknowledgementPoll::Unavailable("sync-link-url-untrusted"),
                None,
            );
        }
    };
    let response = match sync_link_http_client().get(url).send().await {
        Ok(response) => response,
        Err(error) => {
            for cause in facets_runtime::RuntimeDiagnosticErrorClass::desktop_link_ack_request_diagnostic_classes(&error).into_iter().flatten() {
                app.runtime().runtime_diagnostics_recorder().record_runtime_local_failure("desktop-link-ack-request", facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK, cause, false);
            }
            record_sync_link_relay_failure(
                app,
                "sync-link",
                facets_runtime::RuntimeDiagnosticStage::ACKNOWLEDGEMENT_REQUEST,
                &facets_runtime::RelayClientError::Transport(
                    "sync-link-acknowledgement-request".into(),
                ),
            );
            return (
                WebsiteLinkAcknowledgementPoll::Unavailable("sync-link-service-unavailable"),
                None,
            );
        }
    };
    let status = response.status();
    if status == reqwest::StatusCode::OK {
        return match response.json::<WebsiteLinkAcknowledgementBody>().await {
            Ok(acknowledgement) => (
                sync_link_acknowledgement_result(Some(acknowledgement.signed_payload.clone())),
                Some(acknowledgement),
            ),
            Err(error) => {
                for cause in facets_runtime::RuntimeDiagnosticErrorClass::desktop_link_ack_decode_diagnostic_classes(&error).into_iter().flatten() {
                app.runtime().runtime_diagnostics_recorder().record_runtime_local_failure("desktop-link-ack-decode", facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK, cause, false);
            }
                record_sync_link_relay_failure(
                    app,
                    "sync-link",
                    facets_runtime::RuntimeDiagnosticStage::ACKNOWLEDGEMENT_DECODE,
                    &facets_runtime::RelayClientError::Decode(
                        "sync-link-acknowledgement-response".into(),
                    ),
                );
                (sync_link_acknowledgement_result(None), None)
            }
        };
    }
    let error = facets_runtime::relay_error_from_async_response(
        response,
        facets_runtime::RelayPayloadLimits::default(),
    )
    .await;
    record_sync_link_relay_failure(
        app,
        "sync-link",
        facets_runtime::RuntimeDiagnosticStage::ACKNOWLEDGEMENT_RESPONSE,
        &error,
    );
    (sync_link_acknowledgement_error_result(&error), None)
}

async fn obtain_link_minted_countersignature(
    app: &impl CommandHost,
    challenge: &facets_ipc::SyncLinkChallengeDto,
    backend_acknowledgement: &str,
    expires_at: time::OffsetDateTime,
    retry_state: &mut SyncLinkCallbackRetryState,
) -> Result<(), &'static str> {
    let prepared = app
        .runtime()
        .account()
        .prepare_link_countersignature_request(
            &challenge.link_challenge_id,
            backend_acknowledgement,
        );
    let request = match prepared {
        Ok(request) => request,
        Err(report) => {
            let reason = report
                .reason
                .unwrap_or(facets_runtime::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID);
            app.runtime()
                .account()
                .record_link_countersignature_unavailable(reason);
            return Err(reason.as_str());
        }
    };
    loop {
        ensure_sync_link_authority(app.runtime(), challenge)?;
        if submit_link_countersignature_request_to_website(app, challenge, &request).await {
            break;
        }
        let Some(delay) = retry_state.next_transient_delay(
            expires_at,
            time::OffsetDateTime::from(facets_clock_entropy::wall_now()),
        ) else {
            app.runtime()
                .account()
                .record_link_countersignature_unavailable(
                    facets_runtime::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED,
                );
            return Err(SYNC_LINK_COUNTERSIGNATURE_REQUIRED);
        };
        facets_clock_entropy::sleep(delay).await;
    }
    loop {
        ensure_sync_link_authority(app.runtime(), challenge)?;
        let (_, acknowledgement) = website_link_acknowledgement(app, challenge).await;
        if let Some(token) = acknowledgement
            .and_then(|acknowledgement| acknowledgement.countersignature_token)
            .filter(|token| !token.trim().is_empty())
        {
            let runtime = app.runtime();
            return match runtime
                .account()
                .record_link_minted_countersignature(&challenge.link_challenge_id, &token)
            {
                Ok(_) => Ok(()),
                Err(report) => {
                    let reason = report.reason.unwrap_or(
                        facets_runtime::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED,
                    );
                    runtime
                        .account()
                        .record_link_countersignature_unavailable(reason);
                    Err(reason.as_str())
                }
            };
        }
        let Some(delay) = retry_state.pending_delay(
            expires_at,
            time::OffsetDateTime::from(facets_clock_entropy::wall_now()),
        ) else {
            app.runtime()
                .account()
                .record_link_countersignature_unavailable(
                    facets_runtime::RuntimeDiagnosticErrorClass::COUNTERSIGNATURE_REQUIRED,
                );
            return Err(SYNC_LINK_COUNTERSIGNATURE_REQUIRED);
        };
        facets_clock_entropy::sleep(delay).await;
    }
}

async fn submit_link_countersignature_request_to_website(
    app: &impl CommandHost,
    challenge: &facets_ipc::SyncLinkChallengeDto,
    request: &facets_runtime::RuntimeLinkCountersignatureRequest,
) -> bool {
    let Some(url) = sync_link_api_url(
        &app.runtime().runtime_diagnostics_recorder(),
        challenge,
        "/api/link/countersignature-request",
        false,
    ) else {
        app.runtime()
            .account()
            .record_link_countersignature_unavailable(
                facets_runtime::RuntimeDiagnosticErrorClass::SYNC_LINK_URL_UNTRUSTED,
            );
        return false;
    };
    let body = WebsiteLinkCountersignatureRequestBody {
        link_challenge_id: challenge.link_challenge_id.clone(),
        short_code: challenge.short_code.clone(),
        challenge_nonce: challenge.challenge_nonce.clone(),
        request: WebsiteLinkCountersignatureRequestFields {
            schema_version: request.schema_version,
            facets_account_id: request.facets_account_id.clone(),
            clerk_subject_id: request.clerk_subject_id.clone(),
            authority_generation: request.authority_generation,
            issued_at_unix_ms: request.issued_at_unix_ms,
            assertion_digest_sha256_base64url: request.assertion_digest_sha256_base64url.clone(),
            account_binding_public_key_sha256_base64url: request
                .account_binding_public_key_sha256_base64url
                .clone(),
            invite_inbox_public_key_sha256_base64url: request
                .invite_inbox_public_key_sha256_base64url
                .clone(),
        },
    };
    match sync_link_http_client().post(url).json(&body).send().await {
        Ok(response) if response.status().is_success() => true,
        Ok(response) => {
            let error = facets_runtime::relay_error_from_async_response(
                response,
                facets_runtime::RelayPayloadLimits::default(),
            )
            .await;
            record_sync_link_relay_failure(
                app,
                "sync-link",
                facets_runtime::RuntimeDiagnosticStage::COUNTERSIGNATURE_REQUEST,
                &error,
            );
            false
        }
        Err(error) => {
            for cause in facets_runtime::RuntimeDiagnosticErrorClass::desktop_link_countersignature_request_diagnostic_classes(&error).into_iter().flatten() {
                app.runtime().runtime_diagnostics_recorder().record_runtime_local_failure("desktop-link-countersignature-request", facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK, cause, false);
            }
            record_sync_link_relay_failure(
                app,
                "sync-link",
                facets_runtime::RuntimeDiagnosticStage::COUNTERSIGNATURE_REQUEST,
                &facets_runtime::RelayClientError::Transport(
                    "sync-link-countersignature-request".into(),
                ),
            );
            false
        }
    }
}

async fn submit_sync_link_completion_to_website(
    app: &impl CommandHost,
    challenge: &facets_ipc::SyncLinkChallengeDto,
    response: facets_runtime::RuntimeSignedSyncLinkResponse,
) -> Result<(), &'static str> {
    if let Some(reason) = validate_sync_link_completion_pair(
        &app.runtime().runtime_diagnostics_recorder(),
        challenge,
        &response,
    ) {
        return Err(reason);
    }
    let url = sync_link_api_url(
        &app.runtime().runtime_diagnostics_recorder(),
        challenge,
        "/api/link/complete",
        false,
    )
    .ok_or("sync-link-url-untrusted")?;
    let body = website_desktop_signed_response_body(
        &app.runtime().runtime_diagnostics_recorder(),
        response,
    )
    .ok_or("sync-link-invalid")?;
    let completion = app
        .runtime()
        .cloud_session()
        .submit_sync_link_completion(
            facets_runtime::RuntimeSyncLinkCompletionTarget {
                completion_url: url.as_str(),
                facets_account_id: &challenge.facets_account_id,
                device_id: &challenge.device_id,
                account_public_key: &challenge.account_public_key,
            },
            &body,
        )
        .await;
    match completion {
        facets_runtime::RuntimeSyncLinkCompletion::Completed => Ok(()),
        facets_runtime::RuntimeSyncLinkCompletion::Unavailable {
            reason,
            relay_failure,
        } => {
            if let Some(failure) = relay_failure {
                record_sync_link_relay_failure(app, "sync-link", failure.stage, &failure.error);
            }
            Err(reason)
        }
    }
}

fn record_sync_link_relay_failure(
    app: &impl CommandHost,
    operation: &'static str,
    stage: facets_runtime::RuntimeDiagnosticStage,
    error: &facets_runtime::RelayClientError,
) {
    app.record_runtime_operation_error(
        facets_runtime::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
            operation, stage, error,
        ),
    );
}

pub(super) fn validate_sync_link_completion_pair(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    challenge: &facets_ipc::SyncLinkChallengeDto,
    response: &facets_runtime::RuntimeSignedSyncLinkResponse,
) -> Option<&'static str> {
    if response.link_challenge_id != challenge.link_challenge_id {
        return Some("sync-link-invalid");
    }
    if sync_link_challenge_expired(diagnostics, challenge) {
        return Some("sync-link-expired");
    }
    None
}

fn sync_link_challenge_expired(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    challenge: &facets_ipc::SyncLinkChallengeDto,
) -> bool {
    sync_link_challenge_expires_at(diagnostics, challenge).is_none_or(|expires_at| {
        expires_at <= time::OffsetDateTime::from(facets_clock_entropy::wall_now())
    })
}

fn sync_link_challenge_expires_at(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    challenge: &facets_ipc::SyncLinkChallengeDto,
) -> Option<time::OffsetDateTime> {
    match time::OffsetDateTime::parse(
        &challenge.expires_at,
        &time::format_description::well_known::Rfc3339,
    ) {
        Ok(expires_at) => Some(expires_at),
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "desktop-link-expiry",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                facets_runtime::RuntimeDiagnosticErrorClass::desktop_link_expiry_diagnostic_class(
                    error,
                ),
                false,
            );
            None
        }
    }
}

pub fn facets_account_open_sync_link(
    host: &impl CommandHost,
    request: facets_ipc::CreateSyncLinkChallengeRequestDto,
) -> facets_ipc::SyncLinkChallengeResultDto {
    let runtime = host.runtime();
    let response =
        facets_ipc::create_sync_link_challenge(runtime, request, host.sync_link_callback());
    let Some(challenge) = response.challenge.as_ref() else {
        return response;
    };
    if !external_sync_link_url_allowed(&challenge.website_url) {
        return facets_ipc::SyncLinkChallengeResultDto {
            status: facets_ipc::SyncLinkChallengeStatusDto::Unavailable,
            challenge: None,
            unavailable_reason: Some(facets_ipc::SyncLinkUnavailableReasonDto::UrlUntrusted),
        };
    }
    let browser_url = match runtime
        .account()
        .sync_link_browser_url(&challenge.link_challenge_id)
    {
        Ok(browser_url) => browser_url,
        Err(report) => {
            return facets_ipc::SyncLinkChallengeResultDto {
                status: facets_ipc::SyncLinkChallengeStatusDto::Unavailable,
                challenge: None,
                unavailable_reason: report.reason.and_then(|reason| {
                    facets_ipc::SyncLinkUnavailableReasonDto::from_str(reason.as_str())
                }),
            };
        }
    };
    let coordinator = host.sync_link_coordinator();
    if let Err(unavailable) = coordinator.stage(challenge) {
        runtime.record_sync_link_failure(
            facets_runtime::RuntimeDiagnosticStage::CHALLENGE_STAGE,
            facets_runtime::RuntimeDiagnosticErrorClass::SYNC_LINK_COORDINATOR_UNAVAILABLE,
        );
        return *unavailable;
    }
    if !host.open_sign_in(&browser_url, &challenge.callback_uri) {
        coordinator.clear_matching(&challenge.link_challenge_id);
        return facets_ipc::SyncLinkChallengeResultDto {
            status: facets_ipc::SyncLinkChallengeStatusDto::Unavailable,
            challenge: None,
            unavailable_reason: Some(
                facets_ipc::SyncLinkUnavailableReasonDto::ExternalBrowserUnavailable,
            ),
        };
    }
    let polling = host.clone();
    let polled = challenge.clone();
    host.spawn_async(async move { claim_polled_sync_link_approval(&polling, &polled).await });
    if let Some(until_expiry) =
        sync_link_challenge_expires_at(&runtime.runtime_diagnostics_recorder(), challenge).and_then(
            |expires_at| {
                sync_link_delay_before_expiry(
                    expires_at,
                    time::OffsetDateTime::from(facets_clock_entropy::wall_now()),
                    std::time::Duration::MAX,
                )
            },
        )
    {
        let expiring = host.clone();
        host.spawn_async(async move {
            facets_clock_entropy::sleep(until_expiry).await;
            expiring.emit_refresh(RuntimeRefresh::from_surfaces([
                facets_ipc::AppRuntimeSurfaceDto::Runtime,
            ]));
        });
    }
    response
}

async fn claim_polled_sync_link_approval(
    host: &impl CommandHost,
    challenge: &facets_ipc::SyncLinkChallengeDto,
) {
    let Some(expires_at) =
        sync_link_challenge_expires_at(&host.runtime().runtime_diagnostics_recorder(), challenge)
    else {
        return;
    };
    let mut retry_state = SyncLinkCallbackRetryState::default();
    while host
        .sync_link_coordinator()
        .callback_awaited(&challenge.link_challenge_id)
        == Some(true)
    {
        let now = time::OffsetDateTime::from(facets_clock_entropy::wall_now());
        let delay = match website_link_acknowledgement(host, challenge).await {
            (
                WebsiteLinkAcknowledgementPoll::Acknowledged(_),
                Some(WebsiteLinkAcknowledgementBody {
                    callback_url: Some(callback_url),
                    ..
                }),
            ) => {
                receive_sync_link_callback(host, &callback_url);
                return;
            }
            (WebsiteLinkAcknowledgementPoll::Unavailable(reason), _)
                if sync_link_unavailable_reason_retryable(Some(reason)) =>
            {
                retry_state.next_transient_delay(expires_at, now)
            }
            (WebsiteLinkAcknowledgementPoll::Unavailable(_), _) => return,
            _ => retry_state.pending_delay(expires_at, now),
        };
        let Some(delay) = delay else {
            return;
        };
        facets_clock_entropy::sleep(delay).await;
    }
}

pub fn facets_account_poll_sync_link_outcome(
    host: &impl CommandHost,
    request: facets_ipc::PollSyncLinkOutcomeRequestDto,
) -> facets_ipc::PollSyncLinkOutcomeResultDto {
    host.sync_link_coordinator().observe(
        &host.runtime().runtime_diagnostics_recorder(),
        &request.link_challenge_id,
        time::OffsetDateTime::from(facets_clock_entropy::wall_now()),
    )
}

fn external_sync_link_url_allowed(url: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(url) else {
        return false;
    };
    if !url.username().is_empty() || url.password().is_some() || url.path() != "/link" {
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

fn sync_link_api_url(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    challenge: &facets_ipc::SyncLinkChallengeDto,
    path: &str,
    include_lookup_params: bool,
) -> Option<reqwest::Url> {
    if !external_sync_link_url_allowed(&challenge.website_url) {
        return None;
    }
    let mut url = match reqwest::Url::parse(&challenge.website_url) {
        Ok(url) => url,
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "desktop-link-api-url",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                facets_runtime::UrlFailureSite::DesktopLinkApiUrl.class(error),
                false,
            );
            return None;
        }
    };
    url.set_path(path);
    url.set_query(None);
    if include_lookup_params {
        url.query_pairs_mut()
            .append_pair("challenge", &challenge.link_challenge_id)
            .append_pair("code", &challenge.short_code)
            .append_pair("nonce", &challenge.challenge_nonce);
    }
    Some(url)
}

fn sync_link_http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .default_headers(facets_sync::relay_client_default_headers())
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum WebsiteLinkAcknowledgementPoll {
    Acknowledged(String),
    Pending,
    Unavailable(&'static str),
}

fn sync_link_acknowledgement_result(
    signed_payload: Option<String>,
) -> WebsiteLinkAcknowledgementPoll {
    match signed_payload.filter(|value| !value.trim().is_empty()) {
        Some(signed_payload) => WebsiteLinkAcknowledgementPoll::Acknowledged(signed_payload),
        None => WebsiteLinkAcknowledgementPoll::Unavailable("sync-link-acknowledgement-invalid"),
    }
}

pub(super) fn sync_link_acknowledgement_error_result(
    error: &facets_runtime::RelayClientError,
) -> WebsiteLinkAcknowledgementPoll {
    match error.relay_error().map(|error| error.code) {
        Some(facets_runtime::RelayErrorCode::Conflict)
        | Some(facets_runtime::RelayErrorCode::NotFound) => WebsiteLinkAcknowledgementPoll::Pending,
        Some(facets_runtime::RelayErrorCode::LinkExpired)
        | Some(facets_runtime::RelayErrorCode::SessionExpired) => {
            WebsiteLinkAcknowledgementPoll::Unavailable("sync-link-expired")
        }
        Some(facets_runtime::RelayErrorCode::InvalidRequest) => {
            WebsiteLinkAcknowledgementPoll::Unavailable("sync-link-invalid")
        }
        _ => WebsiteLinkAcknowledgementPoll::Unavailable("sync-link-service-unavailable"),
    }
}

const SYNC_LINK_COORDINATOR_UNAVAILABLE: &str = "sync-link-coordinator-unavailable";
const SYNC_LINK_COUNTERSIGNATURE_REQUIRED: &str = "countersignature-required";

#[derive(Default)]
pub struct DesktopSyncLinkCoordinator {
    attempt: std::sync::Mutex<Option<DesktopSyncLinkAttempt>>,
}

enum DesktopSyncLinkAttempt {
    AwaitingCallback(facets_ipc::SyncLinkChallengeDto),
    Completing(facets_ipc::SyncLinkChallengeDto),
    Finished {
        link_challenge_id: String,
        outcome: Result<(), &'static str>,
    },
}

impl DesktopSyncLinkAttempt {
    fn link_challenge_id(&self) -> &str {
        match self {
            Self::AwaitingCallback(challenge) | Self::Completing(challenge) => {
                &challenge.link_challenge_id
            }
            Self::Finished {
                link_challenge_id, ..
            } => link_challenge_id,
        }
    }
}

impl DesktopSyncLinkCoordinator {
    pub fn stage(
        &self,
        challenge: &facets_ipc::SyncLinkChallengeDto,
    ) -> Result<(), Box<facets_ipc::SyncLinkChallengeResultDto>> {
        let Ok(mut attempt) = self.attempt.lock() else {
            return Err(Box::new(facets_ipc::SyncLinkChallengeResultDto {
                status: facets_ipc::SyncLinkChallengeStatusDto::Unavailable,
                challenge: None,
                unavailable_reason: None,
            }));
        };
        *attempt = Some(DesktopSyncLinkAttempt::AwaitingCallback(challenge.clone()));
        Ok(())
    }

    fn callback_awaited(&self, link_challenge_id: &str) -> Option<bool> {
        self.attempt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .filter(|attempt| attempt.link_challenge_id() == link_challenge_id)
            .map(|attempt| matches!(attempt, DesktopSyncLinkAttempt::AwaitingCallback(_)))
    }

    pub(super) fn claim_verified_callback(
        &self,
        link_challenge_id: &str,
    ) -> SyncLinkCallbackHandling {
        let Ok(mut attempt) = self.attempt.lock() else {
            return SyncLinkCallbackHandling::CoordinatorUnavailable;
        };
        let Some(DesktopSyncLinkAttempt::AwaitingCallback(challenge)) = attempt.as_ref() else {
            return SyncLinkCallbackHandling::FailureToast;
        };
        if challenge.link_challenge_id != link_challenge_id {
            return SyncLinkCallbackHandling::FailureToast;
        }
        let challenge = challenge.clone();
        *attempt = Some(DesktopSyncLinkAttempt::Completing(challenge.clone()));
        SyncLinkCallbackHandling::Complete(Box::new(challenge))
    }

    pub fn finish(&self, link_challenge_id: &str, outcome: Result<(), &'static str>) {
        let mut attempt = self
            .attempt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let completing = matches!(
            attempt.as_ref(),
            Some(DesktopSyncLinkAttempt::Completing(challenge))
                if challenge.link_challenge_id == link_challenge_id
        );
        if completing {
            *attempt = Some(DesktopSyncLinkAttempt::Finished {
                link_challenge_id: link_challenge_id.to_string(),
                outcome,
            });
        }
    }

    pub fn observe(
        &self,
        diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
        link_challenge_id: &str,
        now: time::OffsetDateTime,
    ) -> facets_ipc::PollSyncLinkOutcomeResultDto {
        let Ok(attempt) = self.attempt.lock() else {
            return sync_link_outcome(
                facets_ipc::SyncLinkOutcomeStatusDto::Unavailable,
                Some(SYNC_LINK_COORDINATOR_UNAVAILABLE),
            );
        };
        let current = attempt
            .as_ref()
            .filter(|attempt| attempt.link_challenge_id() == link_challenge_id);
        match current {
            Some(DesktopSyncLinkAttempt::AwaitingCallback(challenge))
                if sync_link_challenge_expires_at(diagnostics, challenge)
                    .is_none_or(|expires_at| expires_at <= now) =>
            {
                sync_link_outcome(
                    facets_ipc::SyncLinkOutcomeStatusDto::Unavailable,
                    Some("sync-link-expired"),
                )
            }
            Some(
                DesktopSyncLinkAttempt::AwaitingCallback(_) | DesktopSyncLinkAttempt::Completing(_),
            ) => sync_link_outcome(facets_ipc::SyncLinkOutcomeStatusDto::Pending, None),
            Some(DesktopSyncLinkAttempt::Finished {
                outcome: Ok(()), ..
            }) => sync_link_outcome(facets_ipc::SyncLinkOutcomeStatusDto::Completed, None),
            Some(DesktopSyncLinkAttempt::Finished {
                outcome: Err(reason),
                ..
            }) => sync_link_outcome(
                facets_ipc::SyncLinkOutcomeStatusDto::Unavailable,
                Some(reason),
            ),
            None => sync_link_outcome(
                facets_ipc::SyncLinkOutcomeStatusDto::Unavailable,
                Some("sync-link-stale"),
            ),
        }
    }

    pub fn clear_matching(&self, link_challenge_id: &str) {
        self.attempt
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take_if(|attempt| attempt.link_challenge_id() == link_challenge_id);
    }
}

fn sync_link_outcome(
    status: facets_ipc::SyncLinkOutcomeStatusDto,
    unavailable_reason: Option<&'static str>,
) -> facets_ipc::PollSyncLinkOutcomeResultDto {
    facets_ipc::PollSyncLinkOutcomeResultDto {
        status,
        unavailable_reason: unavailable_reason
            .and_then(facets_ipc::SyncLinkUnavailableReasonDto::from_str),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SyncLinkCallbackRequest {
    pub(super) link_challenge_id: String,
    pub(super) clerk_subject_id: String,
    pub(super) mac: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncLinkCallbackHandling {
    Ignored,
    FailureToast,
    CoordinatorUnavailable,
    Complete(Box<facets_ipc::SyncLinkChallengeDto>),
}

async fn run_sync_link_callback_completion(
    app: &impl CommandHost,
    challenge: &facets_ipc::SyncLinkChallengeDto,
) -> Result<(), &'static str> {
    let mut signed_response = None;
    let mut retry_state = SyncLinkCallbackRetryState::default();
    let expires_at =
        sync_link_challenge_expires_at(&app.runtime().runtime_diagnostics_recorder(), challenge)
            .ok_or("sync-link-invalid")?;
    loop {
        ensure_sync_link_authority(app.runtime(), challenge)?;
        if time::OffsetDateTime::from(facets_clock_entropy::wall_now()) >= expires_at {
            return Err("sync-link-expired");
        }
        if signed_response.is_none() {
            let (acknowledgement, _) = website_link_acknowledgement(app, challenge).await;
            ensure_sync_link_authority(app.runtime(), challenge)?;
            match acknowledgement {
                WebsiteLinkAcknowledgementPoll::Acknowledged(backend_acknowledgement) => {
                    let signed = app.runtime().account().sign_sync_link_acknowledgement(
                        &challenge.link_challenge_id,
                        &backend_acknowledgement,
                    );
                    let response = match signed {
                        Ok(response) => response,
                        Err(report) => {
                            let reason =
                                report.reason.unwrap_or(facets_runtime::RuntimeDiagnosticErrorClass::SYNC_LINK_ACKNOWLEDGEMENT_INVALID).as_str();
                            if sync_link_unavailable_reason_retryable(Some(reason)) {
                                wait_for_sync_link_transient_retry(
                                    &mut retry_state,
                                    expires_at,
                                    reason,
                                )
                                .await?;
                                continue;
                            }
                            return Err(reason);
                        }
                    };
                    signed_response = Some(response);
                    obtain_link_minted_countersignature(
                        app,
                        challenge,
                        &backend_acknowledgement,
                        expires_at,
                        &mut retry_state,
                    )
                    .await?;
                }
                WebsiteLinkAcknowledgementPoll::Pending => {
                    let delay = retry_state
                        .pending_delay(
                            expires_at,
                            time::OffsetDateTime::from(facets_clock_entropy::wall_now()),
                        )
                        .ok_or("sync-link-expired")?;
                    facets_clock_entropy::sleep(delay).await;
                    continue;
                }
                WebsiteLinkAcknowledgementPoll::Unavailable(reason)
                    if sync_link_unavailable_reason_retryable(Some(reason)) =>
                {
                    wait_for_sync_link_transient_retry(&mut retry_state, expires_at, reason)
                        .await?;
                    continue;
                }
                WebsiteLinkAcknowledgementPoll::Unavailable(reason) => return Err(reason),
            }
        }

        ensure_sync_link_authority(app.runtime(), challenge)?;
        let submission = submit_sync_link_completion_to_website(
            app,
            challenge,
            signed_response
                .clone()
                .expect("completion submission requires a signed response"),
        )
        .await;
        ensure_sync_link_authority(app.runtime(), challenge)?;
        if let Err(reason) = submission {
            if sync_link_unavailable_reason_retryable(Some(reason)) {
                wait_for_sync_link_transient_retry(&mut retry_state, expires_at, reason).await?;
                continue;
            }
            return Err(reason);
        }
        if let Some(reason) = mark_sync_link_remote_authority_verified(app, challenge) {
            return Err(reason);
        }
        return Ok(());
    }
}

async fn wait_for_sync_link_transient_retry(
    retry_state: &mut SyncLinkCallbackRetryState,
    expires_at: time::OffsetDateTime,
    reason: &'static str,
) -> Result<(), &'static str> {
    let delay = retry_state
        .next_transient_delay(
            expires_at,
            time::OffsetDateTime::from(facets_clock_entropy::wall_now()),
        )
        .ok_or(reason)?;
    facets_clock_entropy::sleep(delay).await;
    Ok(())
}

fn ensure_sync_link_authority(
    runtime: &facets_runtime::FacetsRuntime,
    challenge: &facets_ipc::SyncLinkChallengeDto,
) -> Result<(), &'static str> {
    let reason = match runtime
        .account()
        .sync_link_challenge_matches_current_authority(
            &challenge.facets_account_id,
            &challenge.device_id,
            &challenge.account_public_key,
        ) {
        Ok(true) => return Ok(()),
        Ok(false) => facets_runtime::RuntimeDiagnosticErrorClass::SYNC_LINK_STALE,
        Err(report) => report.reason.unwrap_or(
            facets_runtime::RuntimeDiagnosticErrorClass::SYNC_LINK_AUTHORITY_UNAVAILABLE,
        ),
    };
    runtime.record_sync_link_failure(
        facets_runtime::RuntimeDiagnosticStage::COMPLETION_AUTHORITY,
        reason,
    );
    Err(reason.as_str())
}

const MAX_SYNC_LINK_TRANSIENT_FAILURES: usize = 20;
const SYNC_LINK_ACKNOWLEDGEMENT_PENDING_DELAY: std::time::Duration =
    std::time::Duration::from_secs(2);

#[derive(Default)]
pub(super) struct SyncLinkCallbackRetryState {
    pub(super) transient_failures: usize,
}

impl SyncLinkCallbackRetryState {
    pub(super) fn pending_delay(
        &self,
        expires_at: time::OffsetDateTime,
        now: time::OffsetDateTime,
    ) -> Option<std::time::Duration> {
        sync_link_delay_before_expiry(expires_at, now, SYNC_LINK_ACKNOWLEDGEMENT_PENDING_DELAY)
    }

    pub(super) fn next_transient_delay(
        &mut self,
        expires_at: time::OffsetDateTime,
        now: time::OffsetDateTime,
    ) -> Option<std::time::Duration> {
        if self.transient_failures >= MAX_SYNC_LINK_TRANSIENT_FAILURES {
            return None;
        }
        let delay_attempt = self.transient_failures;
        self.transient_failures = self.transient_failures.saturating_add(1);
        if self.transient_failures >= MAX_SYNC_LINK_TRANSIENT_FAILURES {
            return None;
        }
        let delay = sync_link_delay_before_expiry(
            expires_at,
            now,
            sync_link_transient_retry_delay(delay_attempt),
        )?;
        Some(delay)
    }
}

fn sync_link_delay_before_expiry(
    expires_at: time::OffsetDateTime,
    now: time::OffsetDateTime,
    requested: std::time::Duration,
) -> Option<std::time::Duration> {
    let remaining = match std::time::Duration::try_from(expires_at - now) {
        Ok(remaining) => remaining,
        Err(time::error::ConversionRange) => return None,
    };
    if remaining.is_zero() {
        return None;
    }
    Some(requested.min(remaining))
}

pub(super) fn sync_link_transient_retry_delay(attempt: usize) -> std::time::Duration {
    const BASE_DELAY_SECONDS: u64 = 2;
    const MAX_DELAY_SECONDS: u64 = 30;

    let exponent = u32::try_from(attempt.min(4)).unwrap_or(4);
    std::time::Duration::from_secs(
        BASE_DELAY_SECONDS
            .saturating_mul(2_u64.saturating_pow(exponent))
            .min(MAX_DELAY_SECONDS),
    )
}

pub fn is_sync_link_callback_url(url: &reqwest::Url) -> bool {
    facets_runtime::RuntimeSyncLinkCallback::of(url).is_some()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SyncLinkCallback {
    Ignored,
    Refused,
    Accepted,
}

pub fn receive_sync_link_callback(host: &impl CommandHost, url: &str) -> SyncLinkCallback {
    let Ok(url) = reqwest::Url::parse(url) else {
        return SyncLinkCallback::Ignored;
    };
    let runtime = host.runtime();
    match sync_link_callback_handling(host.sync_link_coordinator(), runtime, &url) {
        SyncLinkCallbackHandling::Ignored => SyncLinkCallback::Ignored,
        SyncLinkCallbackHandling::FailureToast => SyncLinkCallback::Refused,
        SyncLinkCallbackHandling::CoordinatorUnavailable => {
            runtime.record_sync_link_failure(
                facets_runtime::RuntimeDiagnosticStage::CALLBACK_CLAIM,
                facets_runtime::RuntimeDiagnosticErrorClass::SYNC_LINK_COORDINATOR_UNAVAILABLE,
            );
            SyncLinkCallback::Refused
        }
        SyncLinkCallbackHandling::Complete(challenge) => {
            let completing = host.clone();
            host.spawn_async(async move {
                let outcome = run_sync_link_callback_completion(&completing, &challenge).await;
                let linked = outcome.is_ok();
                completing
                    .sync_link_coordinator()
                    .finish(&challenge.link_challenge_id, outcome);
                if linked {
                    completing
                        .present_and_sync_async(RuntimeRefresh::from_surfaces([
                            facets_ipc::AppRuntimeSurfaceDto::Runtime,
                            facets_ipc::AppRuntimeSurfaceDto::Profile,
                            facets_ipc::AppRuntimeSurfaceDto::Spaces,
                        ]))
                        .await;
                } else {
                    completing.emit_refresh(RuntimeRefresh::from_surfaces([
                        facets_ipc::AppRuntimeSurfaceDto::Runtime,
                    ]));
                }
            });
            SyncLinkCallback::Accepted
        }
    }
}

pub fn sync_link_callback_handling(
    coordinator: &DesktopSyncLinkCoordinator,
    runtime: &facets_runtime::FacetsRuntime,
    url: &reqwest::Url,
) -> SyncLinkCallbackHandling {
    if !is_sync_link_callback_url(url) {
        return SyncLinkCallbackHandling::Ignored;
    }
    let Some(callback) = sync_link_callback_request(url) else {
        return SyncLinkCallbackHandling::FailureToast;
    };
    if coordinator.callback_awaited(&callback.link_challenge_id) == Some(false) {
        return SyncLinkCallbackHandling::Ignored;
    }
    if let Err(report) = runtime.account().verify_sync_link_callback(
        &callback.link_challenge_id,
        &callback.clerk_subject_id,
        &callback.mac,
    ) {
        runtime.record_sync_link_failure(
            facets_runtime::RuntimeDiagnosticStage::CALLBACK_VERIFY,
            report
                .reason
                .unwrap_or(facets_runtime::RuntimeDiagnosticErrorClass::SYNC_LINK_CALLBACK_INVALID),
        );
        return SyncLinkCallbackHandling::FailureToast;
    }
    coordinator.claim_verified_callback(&callback.link_challenge_id)
}

fn mark_sync_link_remote_authority_verified(
    app: &impl CommandHost,
    challenge: &facets_ipc::SyncLinkChallengeDto,
) -> Option<&'static str> {
    app.runtime()
        .account()
        .mark_remote_authority_verified_for_sync_link_challenge(
            &challenge.facets_account_id,
            &challenge.device_id,
            &challenge.account_public_key,
        )
        .err()
        .map(|report| {
            report
                .reason
                .unwrap_or(
                    facets_runtime::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_UNAVAILABLE,
                )
                .as_str()
        })
}

pub(super) fn sync_link_callback_request(url: &reqwest::Url) -> Option<SyncLinkCallbackRequest> {
    facets_runtime::RuntimeSyncLinkCallback::of(url)?;
    let mut link_challenge_id = None;
    let mut clerk_subject_id = None;
    let mut mac = None;
    for (key, value) in url.query_pairs() {
        let slot = match key.as_ref() {
            "challenge" => &mut link_challenge_id,
            "subject" => &mut clerk_subject_id,
            "mac" => &mut mac,
            _ => continue,
        };
        if slot.replace(value.into_owned()).is_some() {
            return None;
        }
    }
    let present = |value: Option<String>| value.filter(|value| !value.is_empty());
    Some(SyncLinkCallbackRequest {
        link_challenge_id: present(link_challenge_id)?,
        clerk_subject_id: present(clerk_subject_id)?,
        mac: present(mac)?,
    })
}

pub(super) fn sync_link_unavailable_reason_retryable(reason: Option<&str>) -> bool {
    matches!(
        reason,
        Some("sync-link-service-unavailable" | "relay-unavailable")
    )
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WebsiteLinkAcknowledgementBody {
    pub(super) signed_payload: String,
    #[serde(default)]
    pub(super) countersignature_token: Option<String>,
    #[serde(default)]
    pub(super) callback_url: Option<String>,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WebsiteLinkCountersignatureRequestBody {
    pub(super) link_challenge_id: String,
    pub(super) short_code: String,
    pub(super) challenge_nonce: String,
    pub(super) request: WebsiteLinkCountersignatureRequestFields,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WebsiteLinkCountersignatureRequestFields {
    pub(super) schema_version: u16,
    pub(super) facets_account_id: String,
    pub(super) clerk_subject_id: String,
    pub(super) authority_generation: u64,
    pub(super) issued_at_unix_ms: u64,
    pub(super) assertion_digest_sha256_base64url: String,
    pub(super) account_binding_public_key_sha256_base64url: String,
    pub(super) invite_inbox_public_key_sha256_base64url: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct WebsiteDesktopSignedResponseBody {
    pub(super) response_version: u64,
    pub(super) link_challenge_id: String,
    pub(super) signed_payload: String,
    pub(super) signature: String,
    pub(super) signed_at: String,
}

pub(super) fn website_desktop_signed_response_body(
    diagnostics: &facets_runtime::RuntimeDiagnosticsRecorder,
    response: facets_runtime::RuntimeSignedSyncLinkResponse,
) -> Option<WebsiteDesktopSignedResponseBody> {
    let signed_at_format = match time::format_description::parse(
        "[year]-[month]-[day]T[hour]:[minute]:[second].[subsecond digits:3]Z",
    ) {
        Ok(format) => format,
        Err(error) => {
            diagnostics.record_runtime_local_failure("desktop-link-signed-at-format", facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK, facets_runtime::RuntimeDiagnosticErrorClass::desktop_link_signed_at_format_diagnostic_class(error), false);
            return None;
        }
    };
    let signed_at = match time::OffsetDateTime::from_unix_timestamp_nanos(
        i128::from(response.signed_at_unix_ms) * 1_000_000,
    ) {
        Ok(signed_at) => signed_at,
        Err(time::error::ComponentRange { .. }) => {
            diagnostics.record_runtime_local_failure(
                "desktop-link-signed-at-range",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                facets_runtime::RuntimeDiagnosticErrorClass::DESKTOP_LINK_SIGNED_AT_RANGE,
                false,
            );
            return None;
        }
    };
    let signed_at = match signed_at.format(&signed_at_format) {
        Ok(signed_at) => signed_at,
        Err(error) => {
            let class = facets_runtime::RuntimeDiagnosticErrorClass::desktop_link_signed_at_render_io_cause(&error).unwrap_or_else(|| facets_runtime::RuntimeDiagnosticErrorClass::desktop_link_signed_at_render_diagnostic_class(&error));
            diagnostics.record_runtime_local_failure(
                "desktop-link-signed-at-render",
                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                class,
                false,
            );
            return None;
        }
    };
    Some(WebsiteDesktopSignedResponseBody {
        response_version: response.response_version,
        link_challenge_id: response.link_challenge_id,
        signed_payload: response.signed_payload,
        signature: response.signature,
        signed_at,
    })
}

#[cfg(test)]
#[path = "sync_link_tests.rs"]
mod tests;
