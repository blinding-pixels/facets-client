#[cfg(not(feature = "perf-observers"))]
pub(crate) type MeasuredResponse<T> = T;

#[cfg(feature = "perf-observers")]
pub(crate) struct MeasuredResponse<T> {
    value: T,
    measurement: facets_runtime::ReadMeasurement,
}

#[cfg(feature = "perf-observers")]
impl<T: specta::Type> specta::Type for MeasuredResponse<T> {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        T::definition(types)
    }
}

#[cfg(feature = "perf-observers")]
impl<T: tauri::ipc::IpcResponse> tauri::ipc::IpcResponse for MeasuredResponse<T> {
    fn body(self) -> tauri::Result<tauri::ipc::InvokeResponseBody> {
        let started = facets_clock_entropy::monotonic_now();
        let payload = self.value.body();
        let elapsed = started.elapsed();
        self.measurement.record_serialization(
            elapsed,
            payload.as_ref().map_or(0, |body| match body {
                tauri::ipc::InvokeResponseBody::Json(json) => json.len() as u64,
                tauri::ipc::InvokeResponseBody::Raw(bytes) => bytes.len() as u64,
            }),
            if payload.is_ok() {
                facets_runtime::MeasurementOutcome::Success
            } else {
                facets_runtime::MeasurementOutcome::Failed
            },
        );
        payload
    }
}

#[cfg(feature = "perf-observers")]
pub(crate) fn measure_read<T>(
    runtime: &facets_runtime::FacetsRuntime,
    command: facets_runtime::MeasurementCommand,
    read: impl FnOnce() -> T,
    summary: impl FnOnce(&T) -> (facets_runtime::MeasurementOutcome, u64),
) -> MeasuredResponse<T> {
    let mut measurement = facets_runtime::ReadMeasurement::start(runtime, command);
    let value = measurement.capture(read);
    let (outcome, rows) = summary(&value);
    measurement.finish(outcome, rows);
    MeasuredResponse { value, measurement }
}

#[cfg(feature = "perf-observers")]
pub(crate) async fn measure_read_result<T, E>(
    runtime: &facets_runtime::FacetsRuntime,
    command: facets_runtime::MeasurementCommand,
    read: impl std::future::Future<Output = Result<T, E>>,
    summary: impl FnOnce(&T) -> (facets_runtime::MeasurementOutcome, u64),
) -> Result<MeasuredResponse<T>, E> {
    let mut measurement = facets_runtime::ReadMeasurement::start(runtime, command);
    let mut read = std::pin::pin!(read);
    let result = std::future::poll_fn(|cx| measurement.capture(|| read.as_mut().poll(cx))).await;
    match result {
        Ok(value) => {
            let (outcome, rows) = summary(&value);
            measurement.finish(outcome, rows);
            Ok(MeasuredResponse { value, measurement })
        }
        Err(error) => {
            measurement.finish(facets_runtime::MeasurementOutcome::Failed, 0);
            Err(error)
        }
    }
}

#[cfg(feature = "perf-observers")]
pub(crate) fn measure_read_result_sync<T, E>(
    runtime: &facets_runtime::FacetsRuntime,
    command: facets_runtime::MeasurementCommand,
    read: impl FnOnce() -> Result<T, E>,
    rows: impl FnOnce(&T) -> u64,
) -> Result<MeasuredResponse<T>, E> {
    let MeasuredResponse { value, measurement } = measure_read(runtime, command, read, |value| {
        value
            .as_ref()
            .map_or((facets_runtime::MeasurementOutcome::Failed, 0), |value| {
                (facets_runtime::MeasurementOutcome::Success, rows(value))
            })
    });
    value.map(|value| MeasuredResponse { value, measurement })
}

macro_rules! measured_read {
    ($runtime:expr, $command:ident, $read:expr, $summary:expr) => {{
        #[cfg(feature = "perf-observers")]
        {
            $crate::diagnostics::measure_read(
                $runtime,
                facets_runtime::MeasurementCommand::$command,
                || $read,
                $summary,
            )
        }
        #[cfg(not(feature = "perf-observers"))]
        {
            $read
        }
    }};
}

macro_rules! measured_result {
    ($runtime:expr, $command:ident, $read:expr, $rows:expr) => {{
        #[cfg(feature = "perf-observers")]
        {
            $crate::diagnostics::measure_read_result_sync(
                $runtime,
                facets_runtime::MeasurementCommand::$command,
                || $read,
                $rows,
            )
        }
        #[cfg(not(feature = "perf-observers"))]
        {
            $read
        }
    }};
}

macro_rules! measured_async_result {
    ($runtime:expr, $command:ident, $read:block, $summary:expr) => {{
        #[cfg(feature = "perf-observers")]
        { $crate::diagnostics::measure_read_result($runtime, facets_runtime::MeasurementCommand::$command, async $read, $summary).await }
        #[cfg(not(feature = "perf-observers"))]
        { $read }
    }};
}

pub(crate) use measured_async_result;

pub(crate) use measured_read;
pub(crate) use measured_result;

pub(crate) fn store_worker<T, F>(action: F) -> impl FnOnce() -> T + Send
where
    F: FnOnce() -> T + Send,
{
    #[cfg(feature = "perf-observers")]
    let capture = facets_runtime::current_store_call_capture();
    facets_runtime::LocalBridgeDispatchAuthority::capture_current(move || {
        #[cfg(feature = "perf-observers")]
        if let Some(capture) = capture {
            return capture.capture(action);
        }
        action()
    })
}

#[cfg(all(test, feature = "perf-observers"))]
mod tests {
    use super::*;
    use tauri::ipc::IpcResponse;

    #[derive(Default)]
    struct Sink(std::sync::Mutex<Vec<facets_runtime::PerformanceMeasurement>>);

    impl facets_runtime::RuntimeDiagnosticsSink for Sink {
        fn record_runtime_store_error(&self, _: facets_runtime::RuntimeStoreErrorDiagnostic) {}
        fn record_runtime_operation_error(
            &self,
            _: facets_runtime::RuntimeOperationErrorDiagnostic,
        ) {
        }
        fn record_performance_measurement(&self, event: facets_runtime::PerformanceMeasurement) {
            self.0.lock().unwrap().push(event);
        }
    }

    #[test]
    fn measured_body_and_blocking_unlock_preserve_payload_and_store_accounting() {
        let directory = tempfile::tempdir().unwrap();
        let runtime = facets_runtime::FacetsRuntime::test_fixture_locked_with_persisted_store_provider_and_account_provider(
            directory.path().join("main.sqlcipher"),
            facets_runtime::ScriptedPlatformUnlockKey::new(91).vault_provider(),
            facets_runtime::MockAccountVerificationProvider::verified(),
        ).unwrap();
        let sink = std::sync::Arc::new(Sink::default());
        runtime.set_runtime_diagnostics_sink(sink.clone());
        let response = measure_read(
            &runtime,
            facets_runtime::MeasurementCommand::Home,
            || serde_json::json!({"content":"private-value-私", "id":"private-id", "rows":[1,2]}),
            |_| (facets_runtime::MeasurementOutcome::Success, 2),
        );
        let body = response.body().expect("production response must serialize");
        let tauri::ipc::InvokeResponseBody::Json(body) = body else {
            panic!("response must remain JSON")
        };
        let dto: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(dto["content"], "private-value-私");
        assert_eq!(dto["id"], "private-id");
        assert!(dto.get("measurement").is_none());
        let events = sink.0.lock().unwrap();
        let serializations: Vec<_> = events
            .iter()
            .filter(|event| event.stage == facets_runtime::MeasurementStage::Serialization)
            .collect();
        assert_eq!(serializations.len(), 1);
        assert_eq!(serializations[0].bytes, body.len() as u64);
        assert!(body.len() > body.chars().count());
        let output = serde_json::to_string(&*events).unwrap();
        assert!(!output.contains("private-value"));
        assert!(!output.contains("private-id"));
        drop(events);
        let mut unlock = facets_runtime::ReadMeasurement::start(
            &runtime,
            facets_runtime::MeasurementCommand::Unlock,
        );
        let action = unlock.capture(|| store_worker(|| runtime.vault_unlock()));
        std::thread::scope(|scope| scope.spawn(action).join().unwrap());
        assert!(runtime.main_store_is_open());
        unlock.finish(facets_runtime::MeasurementOutcome::Success, 0);
        let events = sink.0.lock().unwrap();
        let store = events
            .iter()
            .find(|event| {
                event.command == facets_runtime::MeasurementCommand::Unlock
                    && event.stage == facets_runtime::MeasurementStage::Store
            })
            .unwrap();
        assert!(store.calls > 0);
        assert!(store.duration_us.unwrap() > 0);
        let total = events
            .iter()
            .find(|event| {
                event.command == facets_runtime::MeasurementCommand::Unlock
                    && event.stage == facets_runtime::MeasurementStage::NativeTotal
            })
            .unwrap();
        assert!(total.duration_us >= store.duration_us);
    }
}
