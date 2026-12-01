use crate::CommandHost;
use facets_runtime::ManualVerificationNativeDisplay;
use serde::{Deserialize, Serialize};

pub const HELPER_FAILURE_REASON: &str = "native-manual-verification-window-unavailable";
pub const CANCELLED_REASON: &str = "native-manual-verification-window-cancelled";

pub enum NativeManualVerificationOutcome {
    Confirmed { session_id: String },
    Dismissed { session_id: String },
    Failed(&'static str),
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualVerificationHelperRequest<'a> {
    peer_display_name: &'a str,
    algorithm_id: &'a str,
    words: Vec<&'a str>,
    checksum_word: &'a str,
    expires_at_unix_ms: u64,
}

impl<'a> ManualVerificationHelperRequest<'a> {
    pub fn for_display(display: &'a ManualVerificationNativeDisplay) -> Self {
        Self {
            peer_display_name: &display.peer_display_name,
            algorithm_id: &display.algorithm_id,
            words: display.words.iter().map(|word| word.as_str()).collect(),
            checksum_word: &display.checksum_word,
            expires_at_unix_ms: display.expires_at_unix_ms,
        }
    }
}

impl std::fmt::Debug for ManualVerificationHelperRequest<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ManualVerificationHelperRequest")
            .field("peer_display_name", &"<redacted>")
            .field("algorithm_id", &self.algorithm_id)
            .field("words", &"redacted")
            .field("checksum_word", &"redacted")
            .field("expires_at_unix_ms", &self.expires_at_unix_ms)
            .finish()
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ManualVerificationHelperResponse {
    status: String,
    error_code: Option<String>,
}

pub fn response_to_outcome(
    session_id: String,
    response: ManualVerificationHelperResponse,
) -> NativeManualVerificationOutcome {
    match response.status.as_str() {
        "confirmed" => NativeManualVerificationOutcome::Confirmed { session_id },
        "dismissed" => NativeManualVerificationOutcome::Dismissed { session_id },
        "failed" => NativeManualVerificationOutcome::Failed(error_code_reason(
            response.error_code.as_deref(),
        )),
        _ => NativeManualVerificationOutcome::Failed("invalid-native-manual-verification-output"),
    }
}

fn error_code_reason(error_code: Option<&str>) -> &'static str {
    match error_code {
        Some("invalid-native-manual-verification-input") => {
            "invalid-native-manual-verification-input"
        }
        Some("invalid-native-manual-verification-output") => {
            "invalid-native-manual-verification-output"
        }
        Some("native-manual-verification-window-timeout") => {
            "native-manual-verification-window-timeout"
        }
        Some(CANCELLED_REASON) => CANCELLED_REASON,
        Some("native-manual-verification-window-output-failed") => {
            "invalid-native-manual-verification-output"
        }
        _ => HELPER_FAILURE_REASON,
    }
}

pub async fn facets_account_begin_manual_verification_for_member(
    host: &impl CommandHost,
    request: facets_ipc::BeginManualVerificationForMemberRequestDto,
) -> facets_ipc::BeginManualVerificationResponseDto {
    let cancel_epoch = host.manual_verification_cancel_epoch();
    let runtime = host.runtime();
    let report = runtime
        .spaces_read_model()
        .begin_manual_verification_for_space_member(
            facets_runtime::BeginManualVerificationForMemberRequest {
                space_id: request.space_id,
                member_id: request.member_id,
            },
        );
    native_manual_verification_begin_response(
        host,
        runtime,
        "begin-manual-verification-for-member",
        report,
        cancel_epoch,
    )
    .await
}

pub async fn facets_account_confirm_manual_verification(
    host: &impl CommandHost,
    request: facets_ipc::ConfirmManualVerificationRequestDto,
) -> facets_ipc::ConfirmManualVerificationResponseDto {
    let response = host
        .unlock_orchestrator()
        .confirm_manual_verification(host, host.runtime(), request)
        .await;
    host.present_and_sync_async(crate::RuntimeRefresh::from_surfaces(
        crate::ALL_RUNTIME_SURFACES,
    ))
    .await;
    response
}

async fn native_manual_verification_begin_response(
    host: &impl CommandHost,
    runtime: &facets_runtime::FacetsRuntime,
    command_name: &'static str,
    report: facets_runtime::BeginManualVerificationReport,
    cancel_epoch: u64,
) -> facets_ipc::BeginManualVerificationResponseDto {
    if report.command.status != facets_runtime::RuntimeCommandStatus::Applied {
        return facets_ipc::begin_manual_verification_member_response(runtime, report);
    }
    let Some(native_display) = report.native_display.clone() else {
        return native_manual_verification_terminal_response(
            runtime,
            command_name,
            facets_ipc::ManualVerificationFlowStateDto::Failed,
            "native-manual-verification-window-unavailable",
        );
    };
    let session_id = native_display.session_id.clone();
    let native_result = host
        .compare_verification_words(native_display, cancel_epoch)
        .await;
    match native_result {
        Ok(NativeManualVerificationOutcome::Confirmed {
            session_id: confirmed_session_id,
        }) if confirmed_session_id == session_id => {
            facets_ipc::begin_manual_verification_member_response(runtime, report)
        }
        Ok(NativeManualVerificationOutcome::Dismissed {
            session_id: dismissed_session_id,
        }) => {
            runtime
                .security_engine()
                .dismiss_manual_verification_session(&dismissed_session_id);
            native_manual_verification_terminal_response(
                runtime,
                command_name,
                facets_ipc::ManualVerificationFlowStateDto::Dismissed,
                "native-manual-verification-dismissed",
            )
        }
        Ok(NativeManualVerificationOutcome::Failed(reason)) => {
            runtime
                .security_engine()
                .dismiss_manual_verification_session(&session_id);
            native_manual_verification_terminal_response(
                runtime,
                command_name,
                facets_ipc::ManualVerificationFlowStateDto::Failed,
                reason,
            )
        }
        Ok(NativeManualVerificationOutcome::Confirmed { .. }) | Err(()) => {
            runtime
                .security_engine()
                .dismiss_manual_verification_session(&session_id);
            native_manual_verification_terminal_response(
                runtime,
                command_name,
                facets_ipc::ManualVerificationFlowStateDto::Failed,
                "native-manual-verification-window-unavailable",
            )
        }
    }
}

fn native_manual_verification_terminal_response(
    runtime: &facets_runtime::FacetsRuntime,
    command_name: &'static str,
    state: facets_ipc::ManualVerificationFlowStateDto,
    reason: &'static str,
) -> facets_ipc::BeginManualVerificationResponseDto {
    let command = facets_ipc::unavailable_command(command_name, runtime, reason);
    facets_ipc::manual_verification_terminal_response(command, state, Some(reason))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn display_for_peer() -> ManualVerificationNativeDisplay {
        ManualVerificationNativeDisplay {
            session_id: "manual-verification::account-a::account-b::7".to_string(),
            peer_account_id: "account-b".to_string(),
            peer_display_name: "Ava Member".to_string(),
            algorithm_id: "facets.manual-verification.bip39-english-word-list.v1".to_string(),
            words: vec!["actual-secret-word".to_string()],
            checksum_word: "actual-checksum-word".to_string(),
            expires_at_unix_ms: 42,
        }
    }

    #[test]
    fn helper_request_debug_redacts_manual_verification_words() {
        let display = display_for_peer();
        let request = ManualVerificationHelperRequest::for_display(&display);

        let debug = format!("{request:?}");

        assert!(debug.contains("redacted"));
        assert!(!debug.contains("actual-secret-word"));
        assert!(!debug.contains("actual-checksum-word"));
        assert!(!debug.contains("Ava Member"));
    }

    #[test]
    fn native_window_request_names_the_member_without_account_or_session_ids() {
        let display = display_for_peer();

        let sent = serde_json::to_string(&ManualVerificationHelperRequest::for_display(&display))
            .expect("helper request should serialize");

        assert!(
            sent.contains("Ava Member"),
            "window must name the member: {sent}"
        );
        assert!(
            !sent.contains(&display.peer_account_id),
            "account id reached the window: {sent}"
        );
        assert!(
            !sent.contains(&display.session_id),
            "session id reached the window: {sent}"
        );
    }

    #[test]
    fn helper_response_confirmed_and_dismissed_map_to_session_status() {
        for status in ["confirmed", "dismissed"] {
            let outcome = response_to_outcome(
                "session-a".to_string(),
                ManualVerificationHelperResponse {
                    status: status.to_string(),
                    error_code: None,
                },
            );

            let session_id = match (status, outcome) {
                ("confirmed", NativeManualVerificationOutcome::Confirmed { session_id })
                | ("dismissed", NativeManualVerificationOutcome::Dismissed { session_id }) => {
                    session_id
                }
                _ => panic!("expected {status} outcome"),
            };
            assert_eq!(session_id, "session-a");
        }
    }

    #[test]
    fn helper_response_failed_maps_known_error_codes() {
        for (error_code, expected_reason) in [
            (
                "invalid-native-manual-verification-input",
                "invalid-native-manual-verification-input",
            ),
            (
                "invalid-native-manual-verification-output",
                "invalid-native-manual-verification-output",
            ),
            (
                "native-manual-verification-window-timeout",
                "native-manual-verification-window-timeout",
            ),
            (
                "native-manual-verification-window-output-failed",
                "invalid-native-manual-verification-output",
            ),
        ] {
            let outcome = response_to_outcome(
                "session-a".to_string(),
                ManualVerificationHelperResponse {
                    status: "failed".to_string(),
                    error_code: Some(error_code.to_string()),
                },
            );

            match outcome {
                NativeManualVerificationOutcome::Failed(reason) => {
                    assert_eq!(reason, expected_reason);
                }
                _ => panic!("expected failed outcome for {error_code}"),
            }
        }
    }

    #[test]
    fn helper_response_rejects_unknown_status_and_error_codes() {
        let unknown_status = response_to_outcome(
            "session-a".to_string(),
            ManualVerificationHelperResponse {
                status: "waiting".to_string(),
                error_code: None,
            },
        );
        let unknown_code = response_to_outcome(
            "session-a".to_string(),
            ManualVerificationHelperResponse {
                status: "failed".to_string(),
                error_code: Some("provider-detail".to_string()),
            },
        );

        match unknown_status {
            NativeManualVerificationOutcome::Failed(reason) => {
                assert_eq!(reason, "invalid-native-manual-verification-output");
            }
            _ => panic!("expected failed outcome for unknown status"),
        }
        match unknown_code {
            NativeManualVerificationOutcome::Failed(reason) => {
                assert_eq!(reason, HELPER_FAILURE_REASON);
            }
            _ => panic!("expected failed outcome for unknown error code"),
        }
    }
}
