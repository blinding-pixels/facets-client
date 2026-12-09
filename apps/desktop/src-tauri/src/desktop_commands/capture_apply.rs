use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use serde::Deserialize;
use tokio::sync::oneshot;

#[cfg(feature = "test-support")]
#[path = "capture_apply/cli_dispatch.rs"]
mod cli_dispatch;
#[cfg(feature = "test-support")]
pub(crate) use cli_dispatch::dispatch_capture_apply_via_shell;

#[derive(Default)]
pub(crate) struct CaptureApplyBridge {
    pending: Mutex<HashMap<String, PendingCaptureApply>>,
}

struct PendingCaptureApply {
    window_label: String,
    capability_id: String,
    client_mutation_id: String,
    authority_fingerprint: String,
    dispatch_authority: Option<facets_runtime::LocalBridgeDispatchAuthority>,
    expires_at: Instant,
    durable_save_in_flight: bool,
    durable_save_confirmed: bool,
    sender: oneshot::Sender<facets_ipc::CaptureSubmitResponseDto>,
}

impl CaptureApplyBridge {
    fn complete_from_window_label(
        &self,
        window_label: &str,
        request_id: &str,
        response: facets_ipc::CaptureSubmitResponseDto,
    ) -> bool {
        let Ok(mut pending) = self.pending.lock() else {
            return false;
        };
        let Some(entry) = pending.get(request_id) else {
            return false;
        };
        if entry.window_label != window_label {
            return false;
        }
        if facets_clock_entropy::monotonic_now() > entry.expires_at {
            pending.remove(request_id);
            return false;
        }
        if response.status == facets_ipc::CaptureSubmitStatusDto::Applied
            && !entry.durable_save_confirmed
        {
            return false;
        }
        let Some(entry) = pending.remove(request_id) else {
            return false;
        };
        let _ = entry.sender.send(response);
        true
    }

    fn complete_serialized_response_from_window_label(
        &self,
        window_label: &str,
        request_id: &str,
        response: serde_json::Value,
    ) -> bool {
        let response = serde_json::from_value::<CaptureApplyResultResponseDto>(response)
            .map(Into::into)
            .unwrap_or_else(|_| facets_ipc::capture_apply_response_invalid_response());
        self.complete_from_window_label(window_label, request_id, response)
    }

    pub(crate) fn begin_durable_save(
        &self,
        window_label: &str,
        capability_id: &str,
        client_mutation_id: &str,
    ) -> Result<
        Option<(String, Option<facets_runtime::LocalBridgeDispatchAuthority>)>,
        facets_runtime::RuntimeDiagnosticErrorClass,
    > {
        let Ok(mut pending) = self.pending.lock() else {
            return Err(facets_runtime::RuntimeDiagnosticErrorClass::CAPTURE_APPLY_DURABLE_SAVE_PENDING_LOCK_POISONED);
        };
        let Some(entry) = pending
            .values_mut()
            .find(|entry| entry.capability_id == capability_id)
        else {
            return Ok(None);
        };
        if entry.window_label != window_label
            || entry.client_mutation_id != client_mutation_id
            || entry.durable_save_in_flight
            || entry.durable_save_confirmed
            || facets_clock_entropy::monotonic_now() > entry.expires_at
        {
            return Ok(None);
        }
        entry.durable_save_in_flight = true;
        Ok(Some((
            entry.authority_fingerprint.clone(),
            entry.dispatch_authority.clone(),
        )))
    }

    pub(crate) fn record_durable_save_result(
        &self,
        window_label: &str,
        capability_id: &str,
        applied: bool,
    ) {
        let Ok(mut pending) = self.pending.lock() else {
            return;
        };
        let Some(entry) = pending
            .values_mut()
            .find(|entry| entry.capability_id == capability_id)
        else {
            return;
        };
        if entry.window_label == window_label && entry.durable_save_in_flight {
            entry.durable_save_in_flight = false;
            entry.durable_save_confirmed = applied;
        }
    }
    #[cfg(all(test, feature = "test-support"))]
    fn pending_len(&self) -> usize {
        self.pending
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .len()
    }
}

#[derive(Debug, Clone, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct CaptureApplyResultResponseDto {
    status: facets_ipc::CaptureSubmitStatusDto,
    kind: Option<facets_ipc::CaptureEditableKindDto>,
    message: String,
    unavailable_reason: Option<facets_ipc::SpaceRefusalReasonDto>,
    #[serde(default)]
    #[specta(type = Option<specta_typescript::Unknown>)]
    shell_state: Option<serde_json::Value>,
}

impl From<CaptureApplyResultResponseDto> for facets_ipc::CaptureSubmitResponseDto {
    fn from(value: CaptureApplyResultResponseDto) -> Self {
        if value.status == facets_ipc::CaptureSubmitStatusDto::Unavailable {
            return facets_ipc::capture_shell_surface_unavailable_response();
        }
        let _ = value.shell_state;
        facets_ipc::CaptureSubmitResponseDto {
            status: value.status,
            kind: value.kind,
            message: value.message,
            unavailable_reason: value.unavailable_reason,
            shell_state: None,
            diagnostic_reason: None,
        }
    }
}

#[tauri::command]
#[specta::specta]
pub(crate) fn facets_capture_apply_via_shell_result(
    bridge: tauri::State<'_, CaptureApplyBridge>,
    window: tauri::WebviewWindow,
    request_id: String,
    response: serde_json::Value,
) {
    bridge.complete_serialized_response_from_window_label(window.label(), &request_id, response);
}

#[cfg(all(test, feature = "test-support"))]
#[path = "capture_apply/tests.rs"]
mod tests;
