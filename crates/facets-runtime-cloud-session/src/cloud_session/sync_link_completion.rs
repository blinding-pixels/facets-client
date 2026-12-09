use super::{CloudSessionRuntimeHost, RuntimeCloudSession};
use facets_sync::{RelayClientError, RelayErrorCode, RelayPayloadLimits};

#[derive(Debug)]
pub enum RuntimeSyncLinkCompletion {
    Completed,
    Unavailable {
        reason: &'static str,
        relay_failure: Option<Box<RuntimeSyncLinkRelayFailure>>,
    },
}

#[derive(Debug)]
pub struct RuntimeSyncLinkRelayFailure {
    pub stage: crate::RuntimeDiagnosticStage,
    pub error: RelayClientError,
}

pub struct RuntimeSyncLinkCompletionTarget<'a> {
    pub completion_url: &'a str,
    pub facets_account_id: &'a str,
    pub device_id: &'a str,
    pub account_public_key: &'a str,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebsiteLinkCompletion {
    cloud_session: Option<WebsiteCloudSessionCredential>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebsiteCloudSessionCredential {
    bearer: String,
    issued_at_unix_ms: u64,
    expires_at_unix_ms: u64,
}

impl RuntimeSyncLinkCompletion {
    fn unavailable(reason: &'static str) -> Self {
        Self::Unavailable {
            reason,
            relay_failure: None,
        }
    }

    fn relay_failure(
        reason: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: RelayClientError,
    ) -> Self {
        Self::Unavailable {
            reason,
            relay_failure: Some(Box::new(RuntimeSyncLinkRelayFailure { stage, error })),
        }
    }
}

pub(crate) fn sync_link_error_reason(error: &RelayClientError) -> &'static str {
    let Some(code) = error.relay_error().map(|error| error.code) else {
        return "sync-link-service-unavailable";
    };
    match code {
        RelayErrorCode::LinkExpired | RelayErrorCode::SessionExpired => "sync-link-expired",
        RelayErrorCode::NotFound => "sync-link-challenge-missing",
        RelayErrorCode::Conflict => "sync-link-conflict",
        RelayErrorCode::InvalidRequest => "sync-link-invalid",
        RelayErrorCode::DeviceRelinkRequired => "sync-link-device-relink-required",
        RelayErrorCode::VerificationRequired => "sync-link-verification-required",
        RelayErrorCode::UpdateRequired => "app-update-required",
        RelayErrorCode::ScopeDenied
        | RelayErrorCode::ScopeClosed
        | RelayErrorCode::MemberRemoved
        | RelayErrorCode::EntitlementDenied
        | RelayErrorCode::EntitlementPending
        | RelayErrorCode::SeatLimitReached
        | RelayErrorCode::QuotaDenied
        | RelayErrorCode::RateLimited
        | RelayErrorCode::HeadMoved
        | RelayErrorCode::AdmissionFrozen
        | RelayErrorCode::EpochSuperseded
        | RelayErrorCode::RelayBehind
        | RelayErrorCode::MembershipProofRequired
        | RelayErrorCode::AccountReconciliationRequired
        | RelayErrorCode::StaleQuotaReservation
        | RelayErrorCode::ObjectUnavailable
        | RelayErrorCode::ObjectNotDeleted
        | RelayErrorCode::TemporarilyUnavailable => "sync-link-service-unavailable",
    }
}

impl<'a, H: CloudSessionRuntimeHost + ?Sized> RuntimeCloudSession<'a, H> {
    pub async fn submit_sync_link_completion<S>(
        &self,
        target: RuntimeSyncLinkCompletionTarget<'_>,
        signed_response: &S,
    ) -> RuntimeSyncLinkCompletion
    where
        S: serde::Serialize + Sync + ?Sized,
    {
        let Ok(url) = reqwest::Url::parse(target.completion_url) else {
            return RuntimeSyncLinkCompletion::unavailable("sync-link-url-untrusted");
        };
        let Ok(client) = link_site_http_client() else {
            return RuntimeSyncLinkCompletion::unavailable("sync-link-service-unavailable");
        };
        let response = match client.post(url).json(signed_response).send().await {
            Ok(response) => response,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::COMPLETION_REQUEST,
                    crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_COMPLETION_REQUEST_SEND,
                    facets_runtime_foundation::diagnostics::runtime_relay_diagnostic_class(
                        RelayClientError::from_reqwest_transport(error).diagnostic_class(),
                    ),
                    true,
                );
                return RuntimeSyncLinkCompletion::relay_failure(
                    "sync-link-service-unavailable",
                    crate::RuntimeDiagnosticStage::COMPLETION_REQUEST,
                    RelayClientError::Transport("sync-link-completion-request".into()),
                );
            }
        };
        if !response.status().is_success() {
            let error = facets_sync::relay_error_from_async_response(
                response,
                RelayPayloadLimits::default(),
            )
            .await;
            return RuntimeSyncLinkCompletion::relay_failure(
                sync_link_error_reason(&error),
                crate::RuntimeDiagnosticStage::COMPLETION_RESPONSE,
                error,
            );
        }
        let completion = match response.json::<WebsiteLinkCompletion>().await {
            Ok(completion) => completion,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::COMPLETION_DECODE,
                    crate::RuntimeDiagnosticErrorClass::CLOUD_SESSION_COMPLETION_RESPONSE_DECODE,
                    crate::RuntimeDiagnosticErrorClass::cloud_session_completion_response_decode_diagnostic_class(&error),
                    true,
                );
                return RuntimeSyncLinkCompletion::relay_failure(
                    "sync-link-cloud-session-missing",
                    crate::RuntimeDiagnosticStage::COMPLETION_DECODE,
                    RelayClientError::Decode("sync-link-completion-response".into()),
                );
            }
        };
        let installed = match completion.cloud_session {
            Some(credential) => self
                .install_sync_link_cloud_session_credential(
                    target.facets_account_id,
                    target.device_id,
                    target.account_public_key,
                    credential.bearer,
                    credential.issued_at_unix_ms,
                    credential.expires_at_unix_ms,
                )
                .or(Err("sync-link-cloud-session-invalid")),
            None => self
                .restore_sync_link_cloud_session_for_challenge(
                    target.facets_account_id,
                    target.device_id,
                    target.account_public_key,
                )
                .await
                .or(Err("sync-link-cloud-session-restore-unavailable")),
        };
        match installed {
            Ok(()) => RuntimeSyncLinkCompletion::Completed,
            Err(reason) => RuntimeSyncLinkCompletion::unavailable(reason),
        }
    }
}

fn link_site_http_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .default_headers(facets_sync::relay_client_default_headers())
        .timeout(std::time::Duration::from_secs(10))
        .build()
}
