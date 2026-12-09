use facets_ipc::{DiagnosticsStatusDto, WebDiagnosticEventDto};
use serde::Serialize;
use std::path::{Path, PathBuf};

const REDACTED: &str = "redacted";
const DIAGNOSTIC_SCHEMA: &str = "activity-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticScopeKind {
    Home,
    Space,
    Project,
}

impl DiagnosticScopeKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Space => "space",
            Self::Project => "project",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct CommandDiagnostic<'a> {
    pub command: &'static str,
    pub status: &'a str,
    pub unavailable_reason: Option<&'a str>,
    pub diagnostic_reason: Option<&'a str>,
    pub backend_state: String,
    pub local_store_state: String,
    pub scope_kind: Option<DiagnosticScopeKind>,
    pub duration_ms: u128,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticEvent {
    timestamp: String,
    kind: String,
    side: &'static str,
    diagnostic_schema: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    correlation_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    command: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    route_pattern: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    scope_kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    status: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error_category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    message_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    duration_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    backend_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    local_store_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    grant_epoch: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accepted_epoch: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base_epoch: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    target_epoch: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    relay_head_sequence: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    accepted_cursor_sequence: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    operation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    invite_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    space_id: Option<facets_sync::SpaceId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    store_error_variant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    #[serde(flatten)]
    openmls_application: Option<OpenMlsApplicationDiagnosticEvent>,
    #[serde(flatten)]
    relay_response: Option<RelayResponseDiagnosticEvent>,
    #[serde(flatten)]
    document_lane: Option<DocumentLaneDiagnosticEvent>,
    #[serde(flatten)]
    sync_pass_summary: Option<SyncPassSummaryDiagnosticEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct RelayResponseDiagnosticEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    http_status: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_content_type: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    response_byte_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    via_cloudflare: Option<bool>,
}

impl RelayResponseDiagnosticEvent {
    fn from_safe_parts(
        http_status: Option<u16>,
        coordinates: Option<&facets_runtime::SafeRelayResponseCoordinates>,
    ) -> Option<Self> {
        if http_status.is_none() && coordinates.is_none() {
            return None;
        }
        Some(Self {
            http_status,
            response_content_type: coordinates.and_then(|value| value.content_type_category),
            response_byte_count: coordinates.and_then(|value| value.body_bytes),
            via_cloudflare: coordinates.map(|value| value.via_cloudflare),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct SyncPassSummaryDiagnosticEvent {
    space_count: u64,
    waiting_space_count: u64,
    transport_unavailable: bool,
    follow_up_scheduled: bool,
    work_progressed: bool,
    obligations_durable_work_created: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    obligations_unexpected_reason: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    join_attention_delay_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pass_attention_delay_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    final_attention_delay_ms: Option<u64>,
    selected_attention_source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    immediate_continuation_reason: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct DocumentLaneDiagnosticEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    expected_part_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    authored_part_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    receipted_part_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fetched_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    applied_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    denied_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    document_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    outbox_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    opaque_update_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mutation_ledger_count: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    search_projection_count: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct OpenMlsApplicationDiagnosticEvent {
    diagnostic_ordinal: u64,
    application_semantic: &'static str,
    stream_role: &'static str,
    public_epoch_relation: &'static str,
    shared_group_state_persisted: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_persisted_diagnostic_ordinal: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_persisted_stream_relation: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    prior_persisted_stream_role: Option<&'static str>,
}

pub fn runtime_operation_error_event(
    timestamp: String,
    event: facets_runtime::RuntimeOperationErrorDiagnostic,
) -> impl Serialize {
    DiagnosticEvent {
        timestamp,
        kind: "runtime.operation.failed".to_string(),
        side: "host",
        diagnostic_schema: DIAGNOSTIC_SCHEMA,
        correlation_id: sanitize_relay_correlation_id(event.relay_correlation_id.as_deref()),
        command: None,
        route_pattern: None,
        scope_kind: None,
        status: Some(
            if event.retryable {
                "retryable"
            } else {
                "failed"
            }
            .to_string(),
        ),
        error_category: sanitize_label(Some(event.error_class.as_str()), 96),
        message_code: sanitize_label(Some(event.stage.as_str()), 96),
        duration_ms: None,
        backend_state: None,
        local_store_state: None,
        grant_epoch: None,
        accepted_epoch: None,
        base_epoch: None,
        target_epoch: None,
        relay_head_sequence: None,
        accepted_cursor_sequence: None,
        operation: sanitize_label(Some(event.operation), 96),
        invite_id: None,
        space_id: None,
        store_error_variant: None,
        detail: None,
        openmls_application: None,
        relay_response: RelayResponseDiagnosticEvent::from_safe_parts(
            event.http_status,
            event.relay_response.as_ref(),
        ),
        document_lane: None,
        sync_pass_summary: None,
    }
}

mod imp {
    use super::{
        command_event_kind, now_timestamp, runtime_operation_error_event, sanitize_command_name,
        sanitize_identifier, sanitize_label, sanitize_message_code, sanitize_public_failure_reason,
        sanitize_relay_correlation_id, sanitize_route_pattern, sanitize_web_event_kind,
        sanitize_web_scope_kind, CommandDiagnostic, DiagnosticEvent, DiagnosticsStatusDto,
        DocumentLaneDiagnosticEvent, OpenMlsApplicationDiagnosticEvent,
        RelayResponseDiagnosticEvent, SyncPassSummaryDiagnosticEvent, WebDiagnosticEventDto,
        DIAGNOSTIC_SCHEMA,
    };
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Once, OnceLock};
    static EVENT_COUNT: AtomicU64 = AtomicU64::new(0);
    static MEASUREMENT_LOSS: AtomicU64 = AtomicU64::new(0);
    #[cfg(feature = "perf-observers")]
    static MEASUREMENT_COUNT: AtomicU64 = AtomicU64::new(0);
    static SINK_PATH: OnceLock<PathBuf> = OnceLock::new();
    static PANIC_HOOK: Once = Once::new();

    const SINK_LABEL: &str = "app-data/diagnostics/activity.ndjson";

    pub(crate) fn status() -> DiagnosticsStatusDto {
        DiagnosticsStatusDto {
            compiled: true,
            enabled: true,
            sink: SINK_LABEL.to_string(),
            recent_event_count: EVENT_COUNT.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn prepare(folder: Option<&Path>) {
        install_panic_hook();
        if SINK_PATH.get().is_some() {
            return;
        }
        let path = match folder.map_or_else(
            || Err(std::io::ErrorKind::NotFound.into()),
            super::super::files::prepare_sink_path,
        ) {
            Ok(path) => path,
            Err(error) => {
                facets_runtime::IoFailureSite::DiagnosticExportDestinationWriteIo
                    .class(error.kind())
                    .write_diagnostic_to_stderr();
                return;
            }
        };
        let _ = SINK_PATH.set(path);
    }

    pub(crate) fn record_command(folder: Option<&Path>, event: CommandDiagnostic<'_>) {
        prepare(folder);
        let diagnostic_event = DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: command_event_kind(event.status).to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: None,
            command: sanitize_command_name(Some(event.command)),
            route_pattern: None,
            scope_kind: event.scope_kind.map(|scope| scope.as_str().to_string()),
            status: sanitize_label(Some(event.status), 64),
            error_category: sanitize_public_failure_reason(event.unavailable_reason),
            message_code: sanitize_message_code(event.diagnostic_reason),
            duration_ms: Some(clamp_duration(event.duration_ms)),
            backend_state: sanitize_label(Some(&event.backend_state), 64),
            local_store_state: sanitize_label(Some(&event.local_store_state), 64),
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: None,
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: None,
            openmls_application: None,
            relay_response: None,
            document_lane: None,
            sync_pass_summary: None,
        };
        append_event(diagnostic_event);
    }

    pub(crate) fn record_web_event(
        folder: Option<&Path>,
        runtime: &facets_runtime::FacetsRuntime,
        event: WebDiagnosticEventDto,
    ) {
        if event.kind == "performance.measurement" {
            let measurements = event.measurements.and_then(|value| {
                match serde_json::from_value::<Vec<facets_runtime::PerformanceMeasurement>>(value) {
                    Ok(measurements) => Some(measurements),
                    Err(error) => {
                        runtime
                            .runtime_diagnostics_recorder()
                            .record_runtime_local_failure(
                                "diagnostic-web-measurement-batch",
                                facets_runtime::RuntimeDiagnosticStage::DESKTOP_TASK,
                                facets_runtime::JsonFailureSite::DiagnosticWebMeasurementBatchDecodeJson.class(error.classify()),
                                false,
                            );
                        None
                    }
                }
            });
            let Some(measurements) =
                measurements.filter(|values| measurement_batch_is_valid(values))
            else {
                MEASUREMENT_LOSS.fetch_add(1, Ordering::Relaxed);
                return;
            };
            #[cfg(feature = "perf-observers")]
            for measurement in &measurements {
                super::record_native_readiness(folder, measurement);
            }
            record_performance_measurements(folder, measurements);
            return;
        }
        if event.kind == "web.editor.observation" {
            let Some(event) = document_editor_diagnostic_event(event) else {
                return;
            };
            prepare(folder);
            append_event(event);
            return;
        }
        prepare(folder);
        append_event(web_diagnostic_event(event));
    }

    pub(super) fn document_editor_diagnostic_event(
        event: WebDiagnosticEventDto,
    ) -> Option<DiagnosticEvent> {
        let sanitized = super::sanitize_document_editor_observation(event)?;
        let mut event = web_diagnostic_event(sanitized);
        event.operation = Some("document-editor".to_string());
        Some(event)
    }

    fn web_diagnostic_event(event: WebDiagnosticEventDto) -> DiagnosticEvent {
        DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: sanitize_web_event_kind(&event.kind),
            side: "web",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: sanitize_label(event.correlation_id.as_deref(), 96),
            command: sanitize_command_name(event.command.as_deref()),
            route_pattern: sanitize_route_pattern(event.route_pattern.as_deref()),
            scope_kind: sanitize_web_scope_kind(event.scope_kind.as_deref()),
            status: sanitize_label(event.status.as_deref(), 64),
            error_category: sanitize_label(event.error_category.as_deref(), 96),
            message_code: sanitize_message_code(event.message_code.as_deref()),
            duration_ms: event.duration_ms,
            backend_state: sanitize_label(event.backend_state.as_deref(), 64),
            local_store_state: sanitize_label(event.local_store_state.as_deref(), 64),
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: None,
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: None,
            openmls_application: None,
            relay_response: None,
            document_lane: None,
            sync_pass_summary: None,
        }
    }

    pub(crate) fn record_public_failure(
        folder: Option<&Path>,
        failure: &facets_bridge::PublicFailure,
        command: Option<&str>,
    ) {
        prepare(folder);
        append_event(public_failure_event(failure, command));
    }

    pub(crate) fn public_failure_event(
        failure: &facets_bridge::PublicFailure,
        command: Option<&str>,
    ) -> DiagnosticEvent {
        let diagnostic = facets_bridge::resolve_failure_diagnostic(&failure.correlation_id);
        let message_code = diagnostic
            .as_ref()
            .and_then(|chain| chain.entries.last())
            .and_then(|entry| sanitize_message_code(Some(entry)));
        DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: "host.public_failure".to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: sanitize_label(Some(&failure.correlation_id), 96),
            command: sanitize_command_name(command),
            route_pattern: None,
            scope_kind: None,
            status: Some("failed".to_string()),
            error_category: Some(failure.code.to_string()),
            message_code,
            duration_ms: None,
            backend_state: None,
            local_store_state: None,
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: None,
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: None,
            openmls_application: None,
            relay_response: None,
            document_lane: None,
            sync_pass_summary: None,
        }
    }

    pub(crate) fn record_runtime_store_error(
        folder: Option<&Path>,
        event: facets_runtime::RuntimeStoreErrorDiagnostic,
    ) {
        prepare(folder);
        let diagnostic_event = DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: "runtime.store_error".to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: None,
            command: None,
            route_pattern: None,
            scope_kind: None,
            status: Some("failed".to_string()),
            error_category: sanitize_label(Some(event.error_variant), 96),
            message_code: sanitize_label(Some(event.operation), 96),
            duration_ms: None,
            backend_state: None,
            local_store_state: None,
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: sanitize_label(Some(event.operation), 96),
            invite_id: sanitize_identifier(event.invite_id.as_deref()),
            space_id: sanitize_identifier(event.space_id.as_deref()).map(Into::into),
            store_error_variant: sanitize_label(Some(event.error_variant), 96),
            detail: None,
            openmls_application: None,
            relay_response: None,
            document_lane: None,
            sync_pass_summary: None,
        };
        append_event(diagnostic_event);
    }

    pub(crate) fn record_runtime_operation_error(
        folder: Option<&Path>,
        event: facets_runtime::RuntimeOperationErrorDiagnostic,
    ) {
        prepare(folder);
        append_event(runtime_operation_error_event(now_timestamp(), event));
    }

    pub(crate) fn record_runtime_openmls_application(
        folder: Option<&Path>,
        event: facets_runtime::RuntimeOpenMlsApplicationDiagnostic,
    ) {
        prepare(folder);
        let diagnostic_event = DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: "runtime.openmls.application".to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: None,
            command: None,
            route_pattern: None,
            scope_kind: None,
            status: Some(event.status.to_string()),
            error_category: event
                .rejection_code
                .map(|_| "replay-sink-invalid-envelope".to_string()),
            message_code: event.rejection_code.map(str::to_string),
            duration_ms: None,
            backend_state: None,
            local_store_state: None,
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: Some("sync-cycle".to_string()),
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: None,
            openmls_application: Some(OpenMlsApplicationDiagnosticEvent {
                diagnostic_ordinal: event.diagnostic_ordinal,
                application_semantic: event.application_semantic,
                stream_role: event.stream_role,
                public_epoch_relation: event.public_epoch_relation,
                shared_group_state_persisted: event.shared_group_state_persisted,
                prior_persisted_diagnostic_ordinal: event.prior_persisted_diagnostic_ordinal,
                prior_persisted_stream_relation: event.prior_persisted_stream_relation,
                prior_persisted_stream_role: event.prior_persisted_stream_role,
            }),
            relay_response: None,
            document_lane: None,
            sync_pass_summary: None,
        };
        append_event(diagnostic_event);
    }

    pub(crate) fn record_runtime_operation_transition(
        folder: Option<&Path>,
        event: facets_runtime::RuntimeOperationTransitionDiagnostic,
    ) {
        prepare(folder);
        record_runtime_operation_transition_prepared(event);
    }

    pub(crate) fn record_runtime_operation_transition_prepared(
        event: facets_runtime::RuntimeOperationTransitionDiagnostic,
    ) {
        let diagnostic_event = DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: "runtime.state_transition".to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: None,
            command: None,
            route_pattern: None,
            scope_kind: sanitize_label(Some(event.scope_kind), 64),
            status: sanitize_label(Some(event.status), 64),
            error_category: None,
            message_code: sanitize_label(Some(event.stage.as_str()), 96),
            duration_ms: None,
            backend_state: None,
            local_store_state: None,
            grant_epoch: event.grant_epoch,
            accepted_epoch: event.accepted_epoch,
            base_epoch: event.base_epoch,
            target_epoch: event.target_epoch,
            relay_head_sequence: event.relay_head_sequence,
            accepted_cursor_sequence: event.accepted_cursor_sequence,
            operation: sanitize_label(Some(event.operation), 96),
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: event
                .detail
                .and_then(|detail| sanitize_label(Some(detail), 64)),
            openmls_application: None,
            relay_response: None,
            document_lane: None,
            sync_pass_summary: None,
        };
        append_event(diagnostic_event);
    }

    pub(crate) fn record_runtime_document_lane(
        folder: Option<&Path>,
        event: facets_runtime::RuntimeDocumentLaneDiagnostic,
    ) {
        prepare(folder);
        let diagnostic_event = DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: "runtime.state_transition".to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: None,
            command: None,
            route_pattern: None,
            scope_kind: Some("sync-scope".to_string()),
            status: sanitize_label(Some(event.status), 64),
            error_category: sanitize_label(event.error_category, 96),
            message_code: sanitize_label(Some(event.message_code), 96),
            duration_ms: None,
            backend_state: None,
            local_store_state: None,
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: Some("sync-cycle".to_string()),
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: None,
            openmls_application: None,
            relay_response: None,
            document_lane: Some(DocumentLaneDiagnosticEvent {
                expected_part_count: event.expected_part_count,
                authored_part_count: event.authored_part_count,
                receipted_part_count: event.receipted_part_count,
                fetched_count: event.fetched_count,
                applied_count: event.applied_count,
                denied_count: event.denied_count,
                document_count: event.document_count,
                outbox_count: event.outbox_count,
                opaque_update_count: event.opaque_update_count,
                mutation_ledger_count: event.mutation_ledger_count,
                search_projection_count: event.search_projection_count,
            }),
            sync_pass_summary: None,
        };
        append_event(diagnostic_event);
    }

    pub(crate) fn record_runtime_sync_pass_summary(
        folder: Option<&Path>,
        event: facets_runtime::RuntimeSyncPassSummaryDiagnostic,
    ) {
        prepare(folder);
        let diagnostic_event = DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: "runtime.sync_pass.summary".to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: None,
            command: None,
            route_pattern: None,
            scope_kind: None,
            status: None,
            error_category: None,
            message_code: None,
            duration_ms: None,
            backend_state: None,
            local_store_state: None,
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: Some("product-sync".to_string()),
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: None,
            openmls_application: None,
            relay_response: None,
            document_lane: None,
            sync_pass_summary: Some(SyncPassSummaryDiagnosticEvent {
                space_count: event.space_count,
                waiting_space_count: event.waiting_space_count,
                transport_unavailable: event.transport_unavailable,
                follow_up_scheduled: event.follow_up_scheduled,
                work_progressed: event.work_progressed,
                obligations_durable_work_created: event.obligations_durable_work_created,
                obligations_unexpected_reason: event.obligations_unexpected_reason,
                join_attention_delay_ms: event.join_attention_delay_ms,
                pass_attention_delay_ms: event.pass_attention_delay_ms,
                final_attention_delay_ms: event.final_attention_delay_ms,
                selected_attention_source: event.selected_attention_source,
                immediate_continuation_reason: event.immediate_continuation_reason,
            }),
        };
        append_event(diagnostic_event);
    }

    pub(crate) fn record_runtime_live_sync_error(
        folder: Option<&Path>,
        stage: facets_runtime::RuntimeDiagnosticStage,
        error: &facets_runtime::RuntimeLiveSyncError,
    ) {
        prepare(folder);
        let diagnostic_event = DiagnosticEvent {
            timestamp: now_timestamp(),
            kind: "runtime.live_sync.failed".to_string(),
            side: "host",
            diagnostic_schema: DIAGNOSTIC_SCHEMA,
            correlation_id: sanitize_relay_correlation_id(error.relay_correlation_id()),
            command: None,
            route_pattern: None,
            scope_kind: None,
            status: Some("failed".to_string()),
            error_category: sanitize_label(Some(error.diagnostic_class().as_str()), 96),
            message_code: sanitize_label(Some(stage.as_str()), 96),
            duration_ms: None,
            backend_state: None,
            local_store_state: None,
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            operation: Some("live-sync".to_string()),
            invite_id: None,
            space_id: None,
            store_error_variant: None,
            detail: None,
            openmls_application: None,
            relay_response: RelayResponseDiagnosticEvent::from_safe_parts(
                error.safe_http_status(),
                error.safe_response_coordinates(),
            ),
            document_lane: None,
            sync_pass_summary: None,
        };
        append_event(diagnostic_event);
    }

    pub(crate) fn record_performance_measurement(
        folder: Option<&Path>,
        event: facets_runtime::PerformanceMeasurement,
    ) {
        record_performance_measurements(folder, vec![event]);
    }

    fn measurement_batch_is_valid(events: &[facets_runtime::PerformanceMeasurement]) -> bool {
        !events.is_empty()
            && events.len() <= 64
            && events
                .iter()
                .all(facets_runtime::PerformanceMeasurement::validate)
    }

    pub(crate) fn record_performance_measurements(
        folder: Option<&Path>,
        events: Vec<facets_runtime::PerformanceMeasurement>,
    ) {
        if !measurement_batch_is_valid(&events) {
            MEASUREMENT_LOSS.fetch_add(events.len().max(1) as u64, Ordering::Relaxed);
            return;
        }
        #[cfg(feature = "perf-observers")]
        let started = facets_clock_entropy::monotonic_now();
        prepare(folder);
        let Some(path) = SINK_PATH.get() else {
            MEASUREMENT_LOSS.fetch_add(events.len() as u64, Ordering::Relaxed);
            return;
        };
        let written = super::super::files::with_sink_writer(path, |sink| sink.append(&events));
        EVENT_COUNT.fetch_add(written, Ordering::Relaxed);
        #[cfg(feature = "perf-observers")]
        record_performance_capture(path, events, started);
    }

    #[cfg(feature = "perf-observers")]
    fn record_performance_capture(
        path: &std::path::Path,
        events: Vec<facets_runtime::PerformanceMeasurement>,
        started: std::time::Instant,
    ) {
        super::super::files::with_performance_capture_writer(path, |sink| {
            if events
                .iter()
                .any(|event| event.stage == facets_runtime::MeasurementStage::StartupNative)
            {
                if sink.start_performance_capture_session().is_err() {
                    MEASUREMENT_LOSS.fetch_add(events.len() as u64, Ordering::Relaxed);
                    return;
                }
                MEASUREMENT_COUNT.store(0, Ordering::Relaxed);
                MEASUREMENT_LOSS.store(0, Ordering::Relaxed);
            }
            let mut records = Vec::with_capacity(events.len() + 1);
            for event in events {
                if event.stage == facets_runtime::MeasurementStage::Checkpoint {
                    let mut checkpoint = facets_runtime::PerformanceMeasurement::new(
                        facets_runtime::MeasurementCommand::Diagnostics,
                        facets_runtime::MeasurementStage::NativeCheckpoint,
                        std::time::Duration::ZERO,
                    );
                    checkpoint.calls = MEASUREMENT_COUNT
                        .load(Ordering::Relaxed)
                        .saturating_add(records.len() as u64);
                    records.push(checkpoint);
                }
                records.push(event);
            }
            records[0].lost = records[0]
                .lost
                .saturating_add(MEASUREMENT_LOSS.swap(0, Ordering::Relaxed));
            let written = sink.append_capture_measurements(&records);
            MEASUREMENT_COUNT.fetch_add(written, Ordering::Relaxed);
            if written != records.len() as u64 {
                let loss = records
                    .iter()
                    .skip(written as usize)
                    .fold(records.len() as u64 - written, |sum, event| {
                        sum.saturating_add(event.lost)
                    });
                MEASUREMENT_LOSS.fetch_add(loss, Ordering::Relaxed);
            }
            let overhead = facets_runtime::PerformanceMeasurement::new(
                facets_runtime::MeasurementCommand::Diagnostics,
                facets_runtime::MeasurementStage::Overhead,
                started.elapsed(),
            );
            if sink.append_capture_measurements(&[overhead]) == 1 {
                MEASUREMENT_COUNT.fetch_add(1, Ordering::Relaxed);
            } else {
                MEASUREMENT_LOSS.fetch_add(1, Ordering::Relaxed);
            }
        });
    }

    pub(super) fn outbox_measurement(
        event: facets_runtime::RuntimeOutboxPublishDiagnostic,
    ) -> facets_runtime::PerformanceMeasurement {
        let mut measurement = facets_runtime::PerformanceMeasurement::new(
            facets_runtime::MeasurementCommand::OutboxPublication,
            facets_runtime::MeasurementStage::OutboxPublication,
            std::time::Duration::ZERO,
        );
        if event.status == facets_runtime::RuntimeOutboxPublishStatus::Attempting {
            measurement.stage = facets_runtime::MeasurementStage::OutboxAttempt;
        }
        measurement.outcome = match event.status {
            facets_runtime::RuntimeOutboxPublishStatus::Attempting
            | facets_runtime::RuntimeOutboxPublishStatus::Accepted => {
                facets_runtime::MeasurementOutcome::Success
            }
            facets_runtime::RuntimeOutboxPublishStatus::Rejected => {
                facets_runtime::MeasurementOutcome::Failed
            }
        };
        measurement.duration_us = None;
        measurement.bytes = event.serialized_envelope_bytes;
        measurement
    }

    fn append_event(event: impl serde::Serialize) {
        EVENT_COUNT.fetch_add(1, Ordering::Relaxed);
        let Some(path) = SINK_PATH.get() else {
            return;
        };
        super::super::files::append_event_to_path(path, &event);
    }

    fn install_panic_hook() {
        PANIC_HOOK.call_once(|| {
            let previous_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |panic_info| {
                if let Some(path) = SINK_PATH.get() {
                    let event = DiagnosticEvent {
                        timestamp: now_timestamp(),
                        kind: "host.panic".to_string(),
                        side: "host",
                        diagnostic_schema: DIAGNOSTIC_SCHEMA,
                        correlation_id: None,
                        command: None,
                        route_pattern: None,
                        scope_kind: None,
                        status: Some("failed".to_string()),
                        error_category: Some("panic".to_string()),
                        message_code: Some(panic_message_code(panic_info)),
                        duration_ms: None,
                        backend_state: None,
                        local_store_state: None,
                        grant_epoch: None,
                        accepted_epoch: None,
                        base_epoch: None,
                        target_epoch: None,
                        relay_head_sequence: None,
                        accepted_cursor_sequence: None,
                        operation: None,
                        invite_id: None,
                        space_id: None,
                        store_error_variant: None,
                        detail: None,
                        openmls_application: None,
                        relay_response: None,
                        document_lane: None,
                        sync_pass_summary: None,
                    };
                    EVENT_COUNT.fetch_add(1, Ordering::Relaxed);
                    super::super::files::try_append_event_to_path(path, &event);
                }
                previous_hook(panic_info);
            }));
        });
    }

    fn panic_message_code(info: &std::panic::PanicHookInfo<'_>) -> String {
        if info.payload().downcast_ref::<&str>().is_some() {
            "rust-panic-str".to_string()
        } else if info.payload().downcast_ref::<String>().is_some() {
            "rust-panic-string".to_string()
        } else {
            "rust-panic-payload".to_string()
        }
    }

    fn clamp_duration(duration_ms: u128) -> u64 {
        duration_ms.min(u128::from(u64::MAX)) as u64
    }
}

pub(super) fn status() -> DiagnosticsStatusDto {
    imp::status()
}

pub fn prepare(folder: Option<&Path>) {
    imp::prepare(folder);
}

pub fn record_command(folder: Option<&Path>, event: CommandDiagnostic<'_>) {
    imp::record_command(folder, event);
}

pub fn record_web_event(
    folder: Option<&Path>,
    runtime: &facets_runtime::FacetsRuntime,
    event: WebDiagnosticEventDto,
) {
    imp::record_web_event(folder, runtime, event);
}

pub fn record_public_failure(
    folder: Option<&Path>,
    failure: &facets_bridge::PublicFailure,
    command: Option<&str>,
) {
    imp::record_public_failure(folder, failure, command);
}

pub fn record_native_account_ceremony_transition(
    folder: Option<&Path>,
    stage: facets_runtime::RuntimeDiagnosticStage,
    status: &'static str,
) {
    record_runtime_operation_transition(
        folder,
        facets_runtime::RuntimeOperationTransitionDiagnostic {
            operation: "native-account-ceremony",
            stage,
            status,
            scope_kind: "account",
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            detail: None,
        },
    );
}

pub fn record_native_account_ceremony_transition_prepared(
    stage: facets_runtime::RuntimeDiagnosticStage,
    status: &'static str,
) {
    imp::record_runtime_operation_transition_prepared(
        facets_runtime::RuntimeOperationTransitionDiagnostic {
            operation: "native-account-ceremony",
            stage,
            status,
            scope_kind: "account",
            grant_epoch: None,
            accepted_epoch: None,
            base_epoch: None,
            target_epoch: None,
            relay_head_sequence: None,
            accepted_cursor_sequence: None,
            detail: None,
        },
    );
}

pub(crate) fn record_runtime_store_error(
    folder: Option<&Path>,
    event: facets_runtime::RuntimeStoreErrorDiagnostic,
) {
    imp::record_runtime_store_error(folder, event);
}

pub fn record_runtime_operation_error(
    folder: Option<&Path>,
    event: facets_runtime::RuntimeOperationErrorDiagnostic,
) {
    imp::record_runtime_operation_error(folder, event);
}

pub fn record_runtime_operation_transition(
    folder: Option<&Path>,
    event: facets_runtime::RuntimeOperationTransitionDiagnostic,
) {
    imp::record_runtime_operation_transition(folder, event);
}

pub(crate) fn record_runtime_document_lane(
    folder: Option<&Path>,
    event: facets_runtime::RuntimeDocumentLaneDiagnostic,
) {
    imp::record_runtime_document_lane(folder, event);
}

pub(crate) fn record_runtime_sync_pass_summary(
    folder: Option<&Path>,
    event: facets_runtime::RuntimeSyncPassSummaryDiagnostic,
) {
    imp::record_runtime_sync_pass_summary(folder, event);
}

pub fn record_runtime_live_sync_error(
    folder: Option<&Path>,
    stage: facets_runtime::RuntimeDiagnosticStage,
    error: &facets_runtime::RuntimeLiveSyncError,
) {
    imp::record_runtime_live_sync_error(folder, stage, error);
}

pub struct DiagnosticsSink {
    folder: Option<PathBuf>,
}

impl DiagnosticsSink {
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self { folder }
    }
}

impl facets_runtime::RuntimeDiagnosticsSink for DiagnosticsSink {
    fn clear_local_diagnostics(&self) -> Result<(), std::io::ErrorKind> {
        super::files::clear_diagnostic_files(self.folder.as_deref()).map_err(|error| error.kind())
    }

    fn record_performance_measurement(&self, event: facets_runtime::PerformanceMeasurement) {
        imp::record_performance_measurement(self.folder.as_deref(), event);
    }

    fn record_performance_measurements(&self, events: Vec<facets_runtime::PerformanceMeasurement>) {
        imp::record_performance_measurements(self.folder.as_deref(), events);
    }

    fn record_runtime_admission_timing(
        &self,
        event: facets_runtime::RuntimeAdmissionTimingDiagnostic,
    ) {
        imp::record_performance_measurements(self.folder.as_deref(), event.measurements());
    }

    fn record_runtime_outbox_publish(&self, event: facets_runtime::RuntimeOutboxPublishDiagnostic) {
        let measurement = imp::outbox_measurement(event);
        imp::record_performance_measurement(self.folder.as_deref(), measurement);
    }

    fn record_runtime_store_error(&self, event: facets_runtime::RuntimeStoreErrorDiagnostic) {
        record_runtime_store_error(self.folder.as_deref(), event);
    }

    fn record_runtime_operation_error(
        &self,
        event: facets_runtime::RuntimeOperationErrorDiagnostic,
    ) {
        record_runtime_operation_error(self.folder.as_deref(), event);
    }

    fn record_runtime_operation_transition(
        &self,
        event: facets_runtime::RuntimeOperationTransitionDiagnostic,
    ) {
        record_runtime_operation_transition(self.folder.as_deref(), event);
    }

    fn record_runtime_document_lane(&self, event: facets_runtime::RuntimeDocumentLaneDiagnostic) {
        record_runtime_document_lane(self.folder.as_deref(), event);
    }

    fn record_runtime_sync_pass_summary(
        &self,
        event: facets_runtime::RuntimeSyncPassSummaryDiagnostic,
    ) {
        record_runtime_sync_pass_summary(self.folder.as_deref(), event);
    }

    fn record_runtime_openmls_application(
        &self,
        event: facets_runtime::RuntimeOpenMlsApplicationDiagnostic,
    ) {
        imp::record_runtime_openmls_application(self.folder.as_deref(), event);
    }
}

pub fn backend_state_label(state: &facets_ipc::BackendStateDto) -> String {
    kebab_debug(state)
}

pub fn local_store_state_label(state: &facets_ipc::LocalStoreStateDto) -> String {
    kebab_debug(state)
}

fn command_event_kind(status: &str) -> &'static str {
    match status {
        "applied" | "submitted" | "completed" | "success" | "ok" => "host.command.completed",
        _ => "host.command.failed",
    }
}

fn sanitize_web_event_kind(kind: &str) -> String {
    const ALLOWED: &[&str] = &[
        "ipc.call.started",
        "ipc.call.completed",
        "ipc.call.failed",
        "ipc.call.undefined_response",
        "ipc.call.dto_invalid",
        "web.error",
        "web.unhandled_rejection",
        "react.render_error",
        "runtime.state_transition",
    ];
    allowlisted_value(kind, ALLOWED, "web.error")
}

fn sanitize_web_scope_kind(value: Option<&str>) -> Option<String> {
    const ALLOWED: &[&str] = &["home", "space", "project"];
    value.map(|raw| allowlisted_value(raw, ALLOWED, REDACTED))
}

fn sanitize_route_pattern(value: Option<&str>) -> Option<String> {
    const ALLOWED: &[&str] = &[
        "/",
        "/home",
        "/spaces",
        "/spaces/:spaceId",
        "/spaces/:spaceId/overview",
        "/spaces/:spaceId/projects",
        "/spaces/:spaceId/projects/:projectId",
        "unknown",
    ];
    value.map(|raw| allowlisted_value(raw, ALLOWED, REDACTED))
}

fn sanitize_relay_correlation_id(value: Option<&str>) -> Option<String> {
    value
        .filter(|value| facets_runtime::is_valid_relay_error_correlation_id(value))
        .map(str::to_owned)
}

fn sanitize_command_name(value: Option<&str>) -> Option<String> {
    let command = sanitize_token(value, 96, false)?;
    if command.starts_with("facets-") {
        Some(command)
    } else {
        Some(REDACTED.to_string())
    }
}

fn sanitize_label(value: Option<&str>, max_len: usize) -> Option<String> {
    sanitize_token(value, max_len, true)
}

fn sanitize_message_code(value: Option<&str>) -> Option<String> {
    sanitize_token(value, 96, true)
}

fn sanitize_public_failure_reason(value: Option<&str>) -> Option<String> {
    sanitize_token(value, 96, false)
}

pub(super) fn sanitize_identifier(value: Option<&str>) -> Option<String> {
    sanitize_token(value, 128, true)
}

fn sanitize_token(
    value: Option<&str>,
    max_len: usize,
    redact_sensitive_terms: bool,
) -> Option<String> {
    let raw = value?.trim();
    if raw.is_empty() {
        return None;
    }
    let normalized = raw.replace('_', "-").to_ascii_lowercase();
    if normalized.len() > max_len
        || !normalized.chars().all(is_safe_token_char)
        || (redact_sensitive_terms && contains_sensitive_term(&normalized))
    {
        return Some(REDACTED.to_string());
    }
    Some(normalized)
}

fn allowlisted_value(value: &str, allowed: &[&str], fallback: &str) -> String {
    let trimmed = value.trim();
    if allowed.contains(&trimmed) {
        trimmed.to_string()
    } else {
        fallback.to_string()
    }
}

fn contains_sensitive_term(value: &str) -> bool {
    const SENSITIVE_TERMS: &[&str] = &[
        "authorization",
        "bearer",
        "credential",
        "database-url",
        "file://",
        "http://",
        "https://",
        "localstorage",
        "passkey",
        "password",
        "private-key",
        "recovery-phrase",
        "secret",
        "local-store-key",
        "token",
        "y-doc",
        "ydoc",
    ];
    SENSITIVE_TERMS.iter().any(|term| value.contains(term))
}

fn is_safe_token_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | ':')
}

fn now_timestamp() -> String {
    use time::format_description::well_known::Rfc3339;
    use time::OffsetDateTime;

    OffsetDateTime::from(facets_clock_entropy::wall_now())
        .format(&Rfc3339)
        .unwrap_or_else(|_| "time-unavailable".to_string())
}

fn kebab_debug(value: &impl std::fmt::Debug) -> String {
    let raw = format!("{value:?}");
    raw.chars()
        .enumerate()
        .flat_map(|(index, ch)| {
            if ch.is_ascii_uppercase() {
                let lower = ch.to_ascii_lowercase();
                if index == 0 {
                    vec![lower]
                } else {
                    vec!['-', lower]
                }
            } else {
                vec![ch]
            }
        })
        .collect()
}

fn sanitize_document_editor_observation(
    event: WebDiagnosticEventDto,
) -> Option<WebDiagnosticEventDto> {
    let stage = event.message_code.as_deref()?;
    let status = event.status.as_deref()?;
    if event.kind != "web.editor.observation"
        || !facets_runtime::is_document_editor_diagnostic_stage(stage)
        || !facets_runtime::DOCUMENT_EDITOR_DIAGNOSTIC_STATUSES.contains(&status)
    {
        return None;
    }
    Some(WebDiagnosticEventDto {
        measurements: None,
        kind: "runtime.state_transition".to_string(),
        correlation_id: None,
        command: None,
        route_pattern: None,
        scope_kind: Some("project".to_string()),
        status: Some(status.to_string()),
        error_category: match status {
            "selection-diverged" => Some("editor-selection-diverged".to_string()),
            "inspection-failed" => Some("editor-selection-inspection-failed".to_string()),
            _ => None,
        },
        message_code: Some(stage.to_string()),
        duration_ms: None,
        backend_state: None,
        local_store_state: None,
    })
}

#[cfg(feature = "perf-observers")]
fn record_performance_measurement(
    folder: Option<&Path>,
    event: facets_runtime::PerformanceMeasurement,
) {
    imp::record_performance_measurement(folder, event);
}

#[cfg(feature = "perf-observers")]
static PROCESS_STARTED: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
#[cfg(feature = "perf-observers")]
static LOCKED_RECORDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(feature = "perf-observers")]
static READY_RECORDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "perf-observers")]
pub fn start_native_bootstrap() {
    let _ = PROCESS_STARTED.set(facets_clock_entropy::monotonic_now());
}

#[cfg(feature = "perf-observers")]
pub fn record_native_startup(folder: Option<&Path>) {
    if let Some(started) = PROCESS_STARTED.get() {
        record_performance_measurement(
            folder,
            facets_runtime::PerformanceMeasurement::new(
                facets_runtime::MeasurementCommand::AppOpen,
                facets_runtime::MeasurementStage::StartupNative,
                started.elapsed(),
            ),
        );
    }
}

#[cfg(feature = "perf-observers")]
fn record_native_readiness(folder: Option<&Path>, event: &facets_runtime::PerformanceMeasurement) {
    use facets_runtime::{MeasurementCommand, MeasurementStage, PerformanceMeasurement};
    if event.command != MeasurementCommand::AppOpen {
        return;
    }
    let (recorded, stage) = match event.stage {
        MeasurementStage::StartupToLocked => (
            &LOCKED_RECORDED,
            MeasurementStage::ProcessToLockedUpperBound,
        ),
        MeasurementStage::StartupToReady => {
            (&READY_RECORDED, MeasurementStage::ProcessToReadyUpperBound)
        }
        _ => return,
    };
    if !recorded.swap(true, std::sync::atomic::Ordering::Relaxed) {
        if let Some(started) = PROCESS_STARTED.get() {
            record_performance_measurement(
                folder,
                PerformanceMeasurement::new(MeasurementCommand::AppOpen, stage, started.elapsed()),
            );
        }
    }
}
