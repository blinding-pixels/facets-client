use serde::Serialize;
use serde_json::{Map, Value};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};

const ACTIVE_LOG_FILE: &str = "activity.ndjson";
const PERFORMANCE_CAPTURE_FILE: &str = "perf-capture.ndjson";
const MAX_LOCAL_LOG_BYTES: u64 = 256 * 1024;
const MAX_SOURCE_FILE_BYTES: u64 = 512 * 1024;
const MAX_EXPORT_BYTES: usize = 1024 * 1024;
const EXPORTED_EVENT_KINDS: &[&str] = &[
    "host.command.completed",
    "host.command.failed",
    "host.panic",
    "host.public_failure",
    "ipc.call.completed",
    "ipc.call.dto_invalid",
    "ipc.call.failed",
    "ipc.call.started",
    "ipc.call.undefined_response",
    "react.render_error",
    "runtime.live_sync.failed",
    "runtime.openmls.application",
    "runtime.operation.failed",
    "runtime.state_transition",
    "runtime.store_error",
    "runtime.sync_pass.summary",
    "web.error",
    "web.unhandled_rejection",
];
const EXPORTED_STATUSES: &[&str] = &[
    "applied",
    "bootstrap-incomplete",
    "cancelled",
    "complete",
    "completed",
    "deferred",
    "dismissed",
    "denied",
    "ensured",
    "existing",
    "failed",
    "gap",
    "incomplete",
    "no-artifact",
    "ok",
    "persisted",
    "redacted",
    "rejected",
    "removed",
    "retryable",
    "started",
    "staged",
    "submitted",
    "success",
    "unavailable",
    "undefined",
    "waiting",
];
const EXPORTED_ERROR_CATEGORIES: &[&str] = &[
    "editor-selection-diverged",
    "editor-selection-inspection-failed",
    "account-authentication-required",
    "account-link-required",
    "account-reconciliation-required",
    "access-denied",
    "artifact-decode",
    "artifact-store-failure",
    "authority-transition-busy",
    "backup-capture-in-progress",
    "backup-configuration-commit-failed",
    "backup-lifecycle-unavailable",
    "backup-root-open-failed",
    "bootstrap-store-lock-failed",
    "cancellation-state-commit-failed",
    "capture-transition-failed",
    "client-mutation-invalid",
    "clerk-session-required",
    "clock-unavailable",
    "cloud-session-expired",
    "cloud-backup-unavailable",
    "creation-task-failed",
    "cursor-behind-receipt",
    "drain-failed",
    "dto-invalid",
    "envelope-seal-failed",
    "error",
    "file-operation-pending",
    "fresh-signer-rotation-failed",
    "frontier-digest-failed",
    "generation-conflict",
    "generation-request-commit-failed",
    "host-unavailable",
    "internal-error",
    "invalid-request",
    "interruption-state-commit-failed",
    "invite-upload-pending",
    "leaf-confidentiality-rotation-rejected",
    "live-transport-failed",
    "local-bundle-validation-rejected",
    "local-phrase-open-rejected",
    "local-root-unavailable",
    "local-write-failed",
    "lock-already-requested",
    "logical-bundle-encode-failed",
    "local-store-failed",
    "manifest-digest-failed",
    "membership-reconciliation-pending",
    "mls-crypto",
    "native-phrase-ceremony-unavailable",
    "operation-cancelled-after-capture",
    "operation-cancelled-after-seal",
    "operation-cancelled-before-capture",
    "operational-record-id-invalid",
    "outbox-store-failure",
    "panic",
    "peer-unverified",
    "phrase-recovery-wrap-invalid",
    "phrase-wrap-encode-failed",
    "phrase-wrap-invalid",
    "promise-rejection",
    "protocol-version-unsupported",
    "provider-temporarily-unavailable",
    "quota-denied",
    "redacted",
    "reconcile-state-unhandled",
    "reconcile-task-failed",
    "recovery-authority-denied",
    "recovery-commit-not-observed",
    "recovery-control-publish-invalid",
    "recovery-control-receipt-pending",
    "recovery-epoch-transition-invalid",
    "recovery-event-not-observed",
    "recovery-grant-activation-pending",
    "recovery-reconciliation-pending",
    "recovery-reconciliation-unobserved",
    "recovery-ticket-seal-failed",
    "recovery-transition-pending",
    "registration-task-failed",
    "relay",
    "relay-config-failed",
    "relay-conflict",
    "relay-disconnected",
    "relay-entitlement-denied",
    "relay-envelope-invalid",
    "relay-error-response-invalid",
    "relay-limit-rejected",
    "relay-not-found",
    "relay-object-unavailable",
    "relay-path-invalid",
    "relay-payload-too-large",
    "relay-protocol",
    "relay-rate-limited",
    "relay-request-invalid",
    "relay-request-invalidated",
    "relay-response-decode",
    "relay-transport",
    "relay-transport-body",
    "relay-transport-connect",
    "relay-transport-decode",
    "relay-transport-redirect",
    "relay-transport-request",
    "render-error",
    "replay-failed",
    "safe-continuation-unavailable",
    "sealed-artifact-encode-failed",
    "sealed-artifact-invalid",
    "sealed-artifact-unavailable",
    "sealed-generation-commit-failed",
    "sealed-generation-unavailable",
    "session-invalid",
    "session-not-connected",
    "settlement-evaluation-failed",
    "settlement-pending",
    "space-authority-denied",
    "stale-quota-reservation",
    "storage-overage",
    "sync-start-failed",
    "sync-link-expired",
    "sync-fence-busy",
    "sync-outbox-pending",
    "tauri-invoke-rejected",
    "target-already-initialized",
    "undefined-response",
    "unclassified-recovery-failure",
    "unknown",
    "upload-failure-state-commit-failed",
    "upload-task-failed",
    "vault-bootstrap-unavailable",
    "vault-image-export-failed",
    "vault-root-wrap-encode-failed",
    "vault-root-wrap-invalid",
    "vault-store-lock-failed",
    "verified-generation-unavailable",
    "waiting-state-commit-failed",
];
const EXPORTED_BACKEND_STATES: &[&str] = &[
    "account-bound",
    "error",
    "local-store-open",
    "locked",
    "offline",
    "paused",
    "revoked",
    "runtime-material-ready",
    "sync-enrolled",
    "unlocked",
    "workspace-grant-required",
    "workspace-granted",
];
const EXPORTED_LOCAL_STORE_STATES: &[&str] = &["closed", "open", "unavailable"];

static FILE_IO_GATE: facets_runtime::OperationGate = facets_runtime::OperationGate::new();

pub(super) fn active_sink_path(folder: &Path) -> PathBuf {
    folder.join(ACTIVE_LOG_FILE)
}

pub(super) fn prepare_sink_path(folder: &Path) -> std::io::Result<PathBuf> {
    let active = active_sink_path(folder);
    clear_diagnostic_paths(&[
        active.with_file_name("alpha.ndjson"),
        active.with_file_name("alpha.ndjson.1"),
    ])?;
    #[cfg(not(feature = "perf-observers"))]
    clear_diagnostic_paths(&[
        active.with_file_name(PERFORMANCE_CAPTURE_FILE),
        active
            .with_file_name(PERFORMANCE_CAPTURE_FILE)
            .with_extension("ndjson.1"),
    ])?;
    Ok(active)
}

pub fn append_event_to_path(path: &Path, event: &impl Serialize) {
    with_sink_writer(path, |sink| sink.append(std::slice::from_ref(event)));
}

pub(crate) struct DiagnosticSinkWriter<'a> {
    path: &'a Path,
}

impl DiagnosticSinkWriter<'_> {
    pub(crate) fn append(&self, events: &[impl Serialize]) -> u64 {
        append_events_to_path_locked(self.path, events)
    }
}

pub(crate) fn with_sink_writer<T: Default>(
    path: &Path,
    write: impl FnOnce(&DiagnosticSinkWriter<'_>) -> T,
) -> T {
    match FILE_IO_GATE.serialize(|| write(&DiagnosticSinkWriter { path })) {
        Ok(written) => written,
        Err(error) => gate_refused(facets_runtime::runtime_store_error_diagnostic_class(&error)),
    }
}

pub(crate) fn try_append_event_to_path(path: &Path, event: &impl Serialize) {
    let appended = FILE_IO_GATE
        .try_serialize(|| append_events_to_path_locked(path, std::slice::from_ref(event)));
    if let Err(error) = appended {
        gate_refused::<()>(facets_runtime::runtime_store_error_diagnostic_class(&error));
    }
}

fn gate_refused<T: Default>(class: facets_runtime::RuntimeDiagnosticErrorClass) -> T {
    class.write_diagnostic_to_stderr();
    T::default()
}

fn append_events_to_path_locked(path: &Path, events: &[impl Serialize]) -> u64 {
    let lines = events.iter().filter_map(|event| {
        let Ok(raw) = serde_json::to_string(&event) else {
            return None;
        };
        let filtered = privacy_filtered_event(&raw)?;
        let Ok(line) = serde_json::to_string(&filtered) else {
            return None;
        };
        Some(line)
    });
    append_lines_to_path_locked(path, lines, MAX_LOCAL_LOG_BYTES)
}

#[cfg(feature = "perf-observers")]
pub struct PerformanceCaptureWriter<'a> {
    path: &'a Path,
}

#[cfg(feature = "perf-observers")]
impl PerformanceCaptureWriter<'_> {
    pub fn start_performance_capture_session(&self) -> std::io::Result<()> {
        clear_diagnostic_paths_locked(&[self.path.to_owned(), self.path.with_extension("ndjson.1")])
    }

    pub fn append_capture_measurements(
        &self,
        events: &[facets_runtime::PerformanceMeasurement],
    ) -> u64 {
        if !events
            .iter()
            .all(facets_runtime::PerformanceMeasurement::validate)
        {
            return 0;
        }
        let lines = events.iter().filter_map(|measurement| {
            let Ok(line) = serde_json::to_string(measurement) else {
                return None;
            };
            Some(line)
        });
        append_lines_to_path_locked(self.path, lines, 8 * 1024 * 1024)
    }
}

#[cfg(feature = "perf-observers")]
pub fn with_performance_capture_writer<T: Default>(
    activity_path: &Path,
    write: impl FnOnce(&PerformanceCaptureWriter<'_>) -> T,
) -> T {
    let path = activity_path.with_file_name(PERFORMANCE_CAPTURE_FILE);
    match FILE_IO_GATE.serialize(|| write(&PerformanceCaptureWriter { path: &path })) {
        Ok(written) => written,
        Err(error) => gate_refused(facets_runtime::runtime_store_error_diagnostic_class(&error)),
    }
}

fn append_lines_to_path_locked(
    path: &Path,
    lines: impl Iterator<Item = String>,
    max_local_bytes: u64,
) -> u64 {
    let Some(parent) = path.parent() else {
        return 0;
    };
    if fs::create_dir_all(parent).is_err() {
        return 0;
    }
    rotate_if_needed(path, max_local_bytes);
    let Ok(mut file) = facets_runtime::append_private_file(path) else {
        return 0;
    };
    let mut written = 0;
    for line in lines {
        if writeln!(file, "{line}").is_err() {
            break;
        }
        written += 1;
    }
    written
}

pub fn prepare_problem_report_from_paths(
    paths: &[PathBuf],
    title: String,
) -> Result<facets_ipc::ProblemReportBundleDto, DiagnosticsExportError> {
    let title = title.trim();
    if title.is_empty() || title.len() > 4096 {
        return Err(DiagnosticsExportError::InvalidTitle);
    }
    let read = FILE_IO_GATE.serialize(|| {
        let sources = open_source_logs(paths)?;
        build_export(&sources, MAX_EXPORT_BYTES)
    });
    let (diagnostics, preview_lines) = read.map_err(|error| {
        DiagnosticsExportError::ReadFailed(facets_runtime::runtime_store_error_diagnostic_class(
            &error,
        ))
    })??;
    let bundle_bytes = serde_json::to_vec(&serde_json::json!({
        "kind": "problem", "title": title, "diagnostics": diagnostics,
    }))
    .map_err(|error| {
        DiagnosticsExportError::SerializeFailed(
            facets_runtime::JsonFailureSite::DiagnosticExportEventEncodeJson
                .class(error.classify()),
        )
    })?;
    Ok(facets_ipc::ProblemReportBundleDto {
        bundle_bytes,
        preview_lines,
    })
}

pub fn clear_diagnostic_files(folder: Option<&Path>) -> std::io::Result<()> {
    let Some(active) = folder.map(active_sink_path) else {
        return Err(std::io::ErrorKind::NotFound.into());
    };
    clear_diagnostic_files_at(&active)
}

fn clear_diagnostic_files_at(active: &Path) -> std::io::Result<()> {
    clear_diagnostic_paths(&[
        active.with_file_name("alpha.ndjson"),
        active.with_file_name("alpha.ndjson.1"),
        active.with_file_name(PERFORMANCE_CAPTURE_FILE),
        active
            .with_file_name(PERFORMANCE_CAPTURE_FILE)
            .with_extension("ndjson.1"),
        active.with_extension("ndjson.1"),
        active.to_owned(),
    ])
}

fn clear_diagnostic_paths(paths: &[PathBuf]) -> std::io::Result<()> {
    match FILE_IO_GATE.serialize(|| clear_diagnostic_paths_locked(paths)) {
        Ok(cleared) => cleared,
        Err(error) => {
            gate_refused::<()>(facets_runtime::runtime_store_error_diagnostic_class(&error));
            Err(std::io::ErrorKind::ResourceBusy.into())
        }
    }
}

fn clear_diagnostic_paths_locked(paths: &[PathBuf]) -> std::io::Result<()> {
    for path in paths {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn open_source_logs(source_paths: &[PathBuf]) -> Result<Vec<File>, DiagnosticsExportError> {
    let mut sources = Vec::new();

    for source_path in source_paths {
        let file = match File::open(source_path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(DiagnosticsExportError::ReadFailed(
                    facets_runtime::IoFailureSite::DiagnosticExportSourceOpenIo.class(error.kind()),
                ))
            }
        };
        sources.push(file);
    }

    Ok(sources)
}

fn build_export(
    sources: &[File],
    max_export_bytes: usize,
) -> Result<(Vec<Value>, Vec<String>), DiagnosticsExportError> {
    let mut diagnostics = Vec::new();
    let mut preview_lines = Vec::new();
    let mut bytes = 0;

    for source in sources {
        let mut source_file = source.try_clone().map_err(|error| {
            DiagnosticsExportError::ReadFailed(
                facets_runtime::IoFailureSite::DiagnosticExportSourceCloneIo.class(error.kind()),
            )
        })?;
        source_file.rewind().map_err(|error| {
            DiagnosticsExportError::ReadFailed(
                facets_runtime::IoFailureSite::DiagnosticExportSourceRewindIo.class(error.kind()),
            )
        })?;
        let reader = BufReader::new(source_file).take(MAX_SOURCE_FILE_BYTES);
        for line in reader.lines() {
            let line = line.map_err(|error| {
                DiagnosticsExportError::ReadFailed(
                    facets_runtime::IoFailureSite::DiagnosticExportSourceReadIo.class(error.kind()),
                )
            })?;
            let Some(event) = privacy_filtered_event(&line) else {
                continue;
            };
            let encoded = serde_json::to_string(&event).map_err(|error| {
                DiagnosticsExportError::SerializeFailed(
                    facets_runtime::JsonFailureSite::DiagnosticExportEventEncodeJson
                        .class(error.classify()),
                )
            })?;
            bytes += encoded.len() + 1;
            if bytes > max_export_bytes {
                return Ok((diagnostics, preview_lines));
            }
            diagnostics.push(event);
            preview_lines.push(encoded);
        }
    }

    Ok((diagnostics, preview_lines))
}

fn privacy_filtered_event(line: &str) -> Option<Value> {
    let source = match serde_json::from_str::<Value>(line) {
        Ok(source) => source,
        Err(serde_json::Error { .. }) => return None,
    };
    if source.get("kind").and_then(Value::as_str) == Some("performance.measurement") {
        return privacy_filtered_measurement(source);
    }
    let source = source.as_object()?;
    let timestamp = safe_timestamp(source.get("timestamp")?.as_str()?)?;
    let kind = allowed_value(source.get("kind")?.as_str()?, EXPORTED_EVENT_KINDS)?;
    let side = allowed_value(source.get("side")?.as_str()?, &["host", "web"])?;
    let diagnostic_schema =
        allowed_value(source.get("diagnosticSchema")?.as_str()?, &["activity-v1"])?;

    let mut filtered = Map::new();
    filtered.insert(
        "timestamp".to_string(),
        Value::String(timestamp.to_string()),
    );
    filtered.insert("kind".to_string(), Value::String(kind.to_string()));
    filtered.insert("side".to_string(), Value::String(side.to_string()));
    filtered.insert(
        "diagnosticSchema".to_string(),
        Value::String(diagnostic_schema.to_string()),
    );

    copy_allowed(
        source,
        &mut filtered,
        "routePattern",
        &[
            "/",
            "/home",
            "/spaces",
            "/spaces/:spaceId",
            "/spaces/:spaceId/overview",
            "/spaces/:spaceId/projects",
            "/spaces/:spaceId/projects/:projectId",
            "unknown",
            "redacted",
        ],
    );
    copy_allowed(
        source,
        &mut filtered,
        "scopeKind",
        &[
            "account",
            "home",
            "host",
            "space",
            "project",
            "sync-scope",
            "redacted",
        ],
    );
    let document_editor_event = kind == "runtime.state_transition"
        && source.get("operation").and_then(Value::as_str) == Some("document-editor")
        && source
            .get("messageCode")
            .and_then(Value::as_str)
            .is_some_and(facets_runtime::is_document_editor_diagnostic_stage);
    copy_allowed(
        source,
        &mut filtered,
        "status",
        if document_editor_event {
            facets_runtime::DOCUMENT_EDITOR_DIAGNOSTIC_STATUSES
        } else {
            EXPORTED_STATUSES
        },
    );

    copy_error_category(source, &mut filtered);
    copy_allowed(
        source,
        &mut filtered,
        "backendState",
        EXPORTED_BACKEND_STATES,
    );
    copy_allowed(
        source,
        &mut filtered,
        "localStoreState",
        EXPORTED_LOCAL_STORE_STATES,
    );
    if matches!(
        kind,
        "runtime.live_sync.failed"
            | "runtime.openmls.application"
            | "runtime.operation.failed"
            | "runtime.state_transition"
    ) {
        copy_allowed(
            source,
            &mut filtered,
            "operation",
            facets_runtime::RUNTIME_DIAGNOSTIC_OPERATIONS,
        );
        copy_allowed(
            source,
            &mut filtered,
            "messageCode",
            facets_runtime::RUNTIME_DIAGNOSTIC_STAGES,
        );
    }
    if matches!(
        kind,
        "runtime.live_sync.failed" | "runtime.operation.failed"
    ) {
        if let Some(correlation_id) = source
            .get("correlationId")
            .and_then(Value::as_str)
            .filter(|value| facets_runtime::is_valid_relay_error_correlation_id(value))
        {
            filtered.insert(
                "correlationId".to_string(),
                Value::String(correlation_id.to_string()),
            );
        }
        copy_u64_in_range(source, &mut filtered, "httpStatus", 100, 599);
        copy_allowed(
            source,
            &mut filtered,
            "responseContentType",
            &["json", "html", "text", "other"],
        );
        copy_bucket(source, &mut filtered, "responseByteCount");
        copy_bool(source, &mut filtered, "viaCloudflare");
    }
    if kind == "runtime.state_transition" {
        copy_bucket(source, &mut filtered, "fetchedCount");
        copy_bucket(source, &mut filtered, "appliedCount");
        copy_bucket(source, &mut filtered, "deniedCount");
        copy_bucket(source, &mut filtered, "documentCount");
        copy_bucket(source, &mut filtered, "expectedPartCount");
        copy_bucket(source, &mut filtered, "authoredPartCount");
        copy_bucket(source, &mut filtered, "receiptedPartCount");
        copy_bucket(source, &mut filtered, "outboxCount");
        copy_bucket(source, &mut filtered, "opaqueUpdateCount");
        copy_bucket(source, &mut filtered, "mutationLedgerCount");
        copy_bucket(source, &mut filtered, "searchProjectionCount");
    }
    if kind == "runtime.openmls.application" {
        copy_allowed(
            source,
            &mut filtered,
            "applicationSemantic",
            &[
                "authority-control",
                "files-tree",
                "member-display",
                "opaque-product",
                "projection-update",
                "structure-carrier",
                "unclassified",
            ],
        );
        copy_allowed(
            source,
            &mut filtered,
            "streamRole",
            &["canonical-root", "derived-product"],
        );
        copy_allowed(
            source,
            &mut filtered,
            "publicEpochRelation",
            &["same", "mismatched"],
        );
        copy_bool(source, &mut filtered, "sharedGroupStatePersisted");
        copy_allowed(
            source,
            &mut filtered,
            "priorPersistedStreamRelation",
            &["same-stream", "different-stream"],
        );
        copy_allowed(
            source,
            &mut filtered,
            "priorPersistedStreamRole",
            &["canonical-root", "derived-product"],
        );
    }
    if kind == "runtime.sync_pass.summary" {
        copy_allowed(
            source,
            &mut filtered,
            "operation",
            facets_runtime::RUNTIME_DIAGNOSTIC_OPERATIONS,
        );
        for field in [
            "spaceCount",
            "waitingSpaceCount",
            "joinAttentionDelayMs",
            "passAttentionDelayMs",
            "finalAttentionDelayMs",
        ] {
            copy_bucket(source, &mut filtered, field);
        }
        for field in [
            "transportUnavailable",
            "followUpScheduled",
            "workProgressed",
            "obligationsDurableWorkCreated",
        ] {
            copy_bool(source, &mut filtered, field);
        }
        copy_allowed(
            source,
            &mut filtered,
            "selectedAttentionSource",
            facets_runtime::RUNTIME_SYNC_ATTENTION_SOURCES,
        );
        copy_allowed(
            source,
            &mut filtered,
            "immediateContinuationReason",
            facets_runtime::RUNTIME_SYNC_IMMEDIATE_REASONS,
        );
    }
    copy_bucket(source, &mut filtered, "durationMs");

    Some(Value::Object(filtered))
}

fn privacy_filtered_measurement(source: Value) -> Option<Value> {
    let original = source.as_object()?;
    let mut normalized = original.clone();
    for field in ["durationUs", "calls", "rows", "bytes", "lost"] {
        if let Some(bucket) = normalized.remove(&format!("{field}Bucket")) {
            allowed_value(bucket.as_str()?, DIAGNOSTIC_BUCKETS)?;
            normalized.insert(field.to_string(), Value::from(0));
        }
    }
    let Ok(measurement) =
        serde_json::from_value::<facets_runtime::PerformanceMeasurement>(Value::Object(normalized))
    else {
        return None;
    };
    if !measurement.validate() {
        return None;
    }
    let Ok(Value::Object(mut filtered)) = serde_json::to_value(measurement) else {
        return None;
    };
    for field in ["durationUs", "calls", "rows", "bytes", "lost"] {
        filtered.remove(field);
        copy_bucket(original, &mut filtered, field);
    }
    Some(Value::Object(filtered))
}

const DIAGNOSTIC_BUCKETS: &[&str] = &[
    "zero",
    "one",
    "2-10",
    "11-100",
    "101-1000",
    "1001-10000",
    "over-10000",
];

fn diagnostic_bucket(value: u64) -> &'static str {
    match value {
        0 => "zero",
        1 => "one",
        2..=10 => "2-10",
        11..=100 => "11-100",
        101..=1000 => "101-1000",
        1001..=10000 => "1001-10000",
        _ => "over-10000",
    }
}

fn copy_bucket(source: &Map<String, Value>, filtered: &mut Map<String, Value>, field: &str) {
    let key = format!("{field}Bucket");
    if let Some(value) = source.get(field).and_then(Value::as_u64) {
        filtered.insert(key, Value::from(diagnostic_bucket(value)));
    } else {
        copy_allowed(source, filtered, &key, DIAGNOSTIC_BUCKETS);
    }
}

fn copy_u64_in_range(
    source: &Map<String, Value>,
    filtered: &mut Map<String, Value>,
    field: &str,
    minimum: u64,
    maximum: u64,
) {
    if let Some(value) = source
        .get(field)
        .and_then(Value::as_u64)
        .filter(|value| (minimum..=maximum).contains(value))
    {
        filtered.insert(field.to_string(), Value::from(value));
    }
}

fn copy_bool(source: &Map<String, Value>, filtered: &mut Map<String, Value>, field: &str) {
    if let Some(value) = source.get(field).and_then(Value::as_bool) {
        filtered.insert(field.to_string(), Value::from(value));
    }
}

fn copy_allowed(
    source: &Map<String, Value>,
    output: &mut Map<String, Value>,
    key: &str,
    allowed: &[&str],
) {
    let Some(value) = source
        .get(key)
        .and_then(Value::as_str)
        .and_then(|value| allowed_value(value, allowed))
    else {
        return;
    };
    output.insert(key.to_string(), Value::String(value.to_string()));
}

fn copy_error_category(source: &Map<String, Value>, output: &mut Map<String, Value>) {
    let Some(value) = source.get("errorCategory").and_then(Value::as_str) else {
        return;
    };
    if EXPORTED_ERROR_CATEGORIES.contains(&value)
        || facets_runtime::RuntimeDiagnosticErrorClass::is_registered(value)
    {
        output.insert(
            "errorCategory".to_string(),
            Value::String(value.to_string()),
        );
    }
}

fn safe_timestamp(value: &str) -> Option<String> {
    if value == "time-unavailable" {
        return Some(value.to_string());
    }
    let Ok(timestamp) =
        time::OffsetDateTime::parse(value, &time::format_description::well_known::Rfc3339)
    else {
        return None;
    };
    let timestamp = timestamp.checked_to_offset(time::UtcOffset::UTC)?;
    Some(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:00Z",
        timestamp.year(),
        timestamp.month() as u8,
        timestamp.day(),
        timestamp.hour(),
        timestamp.minute()
    ))
}

fn allowed_value<'a>(value: &'a str, allowed: &[&str]) -> Option<&'a str> {
    allowed.contains(&value).then_some(value)
}

fn rotate_if_needed(path: &Path, max_local_bytes: u64) {
    let Ok(metadata) = fs::metadata(path) else {
        return;
    };
    if metadata.len() <= max_local_bytes {
        return;
    }
    let rotated = path.with_extension("ndjson.1");
    let _ = fs::rename(path, rotated);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticsExportError {
    InvalidTitle,
    ReadFailed(facets_runtime::RuntimeDiagnosticErrorClass),
    SerializeFailed(facets_runtime::RuntimeDiagnosticErrorClass),
}
