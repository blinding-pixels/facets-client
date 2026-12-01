use crate::CommandHost;
use facets_ipc::{FeedbackKindDto, FeedbackSendRequestDto, FeedbackSendResultDto};
use facets_runtime::{
    RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage, RuntimeDiagnosticsRecorder,
};
use serde::{Deserialize, Serialize};

const MAX_REPORT_BYTES: usize = 1024 * 1024;
pub const FEEDBACK_URL: &str = env!("FACETS_FEEDBACK_URL_BUILD");

#[derive(Serialize)]
struct ProductFeedback<'a> {
    kind: &'static str,
    text: &'a str,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProblemReport {
    kind: FeedbackKindDto,
    title: String,
    diagnostics: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FeedbackReceipt {
    id: String,
}

fn valid_mutation_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    bytes.len() == 36
        && bytes[14] == b'4'
        && matches!(bytes[19], b'8' | b'9' | b'a' | b'b')
        && bytes.iter().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                *byte == b'-'
            } else {
                byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')
            }
        })
}

fn report_bytes(
    request: &FeedbackSendRequestDto,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> Result<Vec<u8>, FeedbackSendResultDto> {
    if !valid_mutation_id(&request.client_mutation_id) || request.text.trim().is_empty() {
        return Err(FeedbackSendResultDto::Rejected);
    }
    let bytes = match request.kind {
        FeedbackKindDto::Feedback => {
            if request.text.chars().count() > 5000 {
                return Err(FeedbackSendResultDto::TooLarge);
            }
            if request.problem_bundle.is_some() {
                return Err(FeedbackSendResultDto::Rejected);
            }
            serde_json::to_vec(&ProductFeedback {
                kind: "feedback",
                text: request.text.trim(),
            })
            .map_err(|error| {
                diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::DESKTOP_TASK,
                    RuntimeDiagnosticErrorClass::FEEDBACK_PRODUCT_ENCODE,
                    facets_runtime::JsonFailureSite::FeedbackJson.class(error.classify()),
                    false,
                );
                FeedbackSendResultDto::Unavailable
            })?
        }
        FeedbackKindDto::Problem => {
            if request.text.trim().len() > 4096 {
                return Err(FeedbackSendResultDto::TooLarge);
            }
            let bundle = request
                .problem_bundle
                .as_ref()
                .ok_or(FeedbackSendResultDto::Rejected)?;
            if bundle.len() > MAX_REPORT_BYTES {
                return Err(FeedbackSendResultDto::TooLarge);
            }
            let report: ProblemReport = serde_json::from_slice(bundle).map_err(|error| {
                diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::DESKTOP_TASK,
                    RuntimeDiagnosticErrorClass::FEEDBACK_BUNDLE_DECODE,
                    facets_runtime::JsonFailureSite::FeedbackJson.class(error.classify()),
                    false,
                );
                FeedbackSendResultDto::Rejected
            })?;
            if report.kind != FeedbackKindDto::Problem
                || report.title != request.text.trim()
                || !report.diagnostics.iter().all(serde_json::Value::is_object)
            {
                return Err(FeedbackSendResultDto::Rejected);
            }
            bundle.clone()
        }
    };
    if bytes.len() > MAX_REPORT_BYTES {
        return Err(FeedbackSendResultDto::TooLarge);
    }
    Ok(bytes)
}

fn transport_failure(
    diagnostics: &RuntimeDiagnosticsRecorder,
    step: RuntimeDiagnosticErrorClass,
    error: reqwest::Error,
) -> FeedbackSendResultDto {
    diagnostics.record_runtime_local_cause(
        RuntimeDiagnosticStage::DESKTOP_TASK,
        step,
        RuntimeDiagnosticErrorClass::feedback_http_diagnostic_class(&error),
        true,
    );
    if error.is_connect() {
        FeedbackSendResultDto::Offline
    } else {
        FeedbackSendResultDto::Unavailable
    }
}

pub async fn facets_feedback_send(
    host: &impl CommandHost,
    request: facets_ipc::FeedbackSendRequestDto,
) -> facets_ipc::FeedbackSendResultDto {
    let diagnostics = host.runtime().runtime_diagnostics_recorder();
    let result = match deliver_report(request, &diagnostics).await {
        Ok(id) => FeedbackSendResultDto::Sent { id },
        Err(reason) => reason,
    };
    if let Some(class) = result.feedback_send_result_diagnostic_class() {
        diagnostics.record_runtime_local_failure(
            "feedback-send",
            RuntimeDiagnosticStage::DESKTOP_TASK,
            class,
            true,
        );
    }
    result
}

async fn deliver_report(
    request: FeedbackSendRequestDto,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> Result<String, FeedbackSendResultDto> {
    let body = report_bytes(&request, diagnostics)?;
    let base = facets_sync::validate_configured_base_url(FEEDBACK_URL, cfg!(debug_assertions))
        .map_err(|error| {
            if let facets_sync::ConfiguredBaseUrlError::Parse(error) = error {
                diagnostics.record_runtime_local_cause(
                    RuntimeDiagnosticStage::DESKTOP_TASK,
                    RuntimeDiagnosticErrorClass::FEEDBACK_ENDPOINT_PARSE,
                    facets_runtime::UrlFailureSite::FeedbackUrl.class(error),
                    false,
                );
            }
            FeedbackSendResultDto::Unavailable
        })?;
    let endpoint = base.join("/v1/feedback").map_err(|error| {
        diagnostics.record_runtime_local_cause(
            RuntimeDiagnosticStage::DESKTOP_TASK,
            RuntimeDiagnosticErrorClass::FEEDBACK_ENDPOINT_JOIN,
            facets_runtime::UrlFailureSite::FeedbackUrl.class(error),
            false,
        );
        FeedbackSendResultDto::Unavailable
    })?;
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|error| {
            diagnostics.record_runtime_local_cause(
                RuntimeDiagnosticStage::DESKTOP_TASK,
                RuntimeDiagnosticErrorClass::FEEDBACK_CLIENT_BUILD,
                RuntimeDiagnosticErrorClass::feedback_http_diagnostic_class(&error),
                false,
            );
            FeedbackSendResultDto::Unavailable
        })?;
    let mut response = client
        .post(endpoint)
        .header("Content-Type", "application/json")
        .header("Idempotency-Key", &request.client_mutation_id)
        .body(body)
        .send()
        .await
        .map_err(|error| {
            transport_failure(
                diagnostics,
                RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_SEND,
                error,
            )
        })?;
    match response.status().as_u16() {
        200 => (),
        413 => return Err(FeedbackSendResultDto::TooLarge),
        400 | 401 | 403 | 404 | 405 | 409 | 415 | 422 | 429 => {
            return Err(FeedbackSendResultDto::Rejected)
        }
        _ => return Err(FeedbackSendResultDto::Unavailable),
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|error| {
        transport_failure(
            diagnostics,
            RuntimeDiagnosticErrorClass::FEEDBACK_HTTP_READ,
            error,
        )
    })? {
        if bytes.len() + chunk.len() > 1024 {
            return Err(FeedbackSendResultDto::Unavailable);
        }
        bytes.extend_from_slice(&chunk);
    }
    let receipt: FeedbackReceipt = serde_json::from_slice(&bytes).map_err(|error| {
        diagnostics.record_runtime_local_cause(
            RuntimeDiagnosticStage::DESKTOP_TASK,
            RuntimeDiagnosticErrorClass::FEEDBACK_RECEIPT_DECODE,
            facets_runtime::JsonFailureSite::FeedbackJson.class(error.classify()),
            false,
        );
        FeedbackSendResultDto::Unavailable
    })?;
    if !valid_mutation_id(&receipt.id) || receipt.id != request.client_mutation_id {
        return Err(FeedbackSendResultDto::Unavailable);
    }
    Ok(receipt.id)
}
