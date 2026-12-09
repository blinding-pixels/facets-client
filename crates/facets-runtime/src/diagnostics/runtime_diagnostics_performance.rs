#[cfg(feature = "perf-observers")]
use super::MeasurementOutcome;
pub use facets_runtime_foundation::diagnostics::performance::*;
#[cfg(feature = "perf-observers")]
use std::time::{Duration, Instant};

#[cfg(feature = "perf-observers")]
pub struct ReadMeasurement {
    sink: Option<super::RuntimeDiagnosticsHandle>,
    command: MeasurementCommand,
    started: Instant,
    store: facets_store::StoreCallCapture,
    completed: bool,
}

#[cfg(feature = "perf-observers")]
impl ReadMeasurement {
    pub fn start(runtime: &crate::FacetsRuntime, command: MeasurementCommand) -> Self {
        Self::from_sink(runtime.diagnostics.runtime_diagnostics_handle(), command)
    }

    fn from_sink(
        sink: Option<super::RuntimeDiagnosticsHandle>,
        command: MeasurementCommand,
    ) -> Self {
        Self {
            sink,
            command,
            started: facets_clock_entropy::monotonic_now(),
            store: facets_store::StoreCallCapture::default(),
            completed: false,
        }
    }

    pub fn capture<T>(&mut self, operation: impl FnOnce() -> T) -> T {
        self.store.capture(operation)
    }

    pub fn finish(&mut self, outcome: MeasurementOutcome, rows: u64) {
        if self.completed {
            return;
        }
        let total = self.started.elapsed();
        self.completed = true;
        let store = self.store.timing();
        let events = [
            (MeasurementStage::Store, store.elapsed),
            (
                MeasurementStage::Assembly,
                total.saturating_sub(store.elapsed),
            ),
            (MeasurementStage::NativeTotal, total),
        ]
        .into_iter()
        .map(|(stage, duration)| {
            let mut event = PerformanceMeasurement::new(self.command, stage, duration);
            event.outcome = outcome;
            event.rows = rows;
            if stage == MeasurementStage::Store {
                event.calls = store.calls;
            }
            event
        })
        .collect();
        if let Some(sink) = &self.sink {
            sink.record_performance_measurements(events);
        }
    }

    pub fn record_serialization(
        &self,
        duration: Duration,
        bytes: u64,
        outcome: MeasurementOutcome,
    ) {
        let mut event =
            PerformanceMeasurement::new(self.command, MeasurementStage::Serialization, duration);
        event.transport = MeasurementTransport::Tauri;
        event.bytes = bytes;
        event.outcome = outcome;
        self.emit(event);
    }

    fn emit(&self, event: PerformanceMeasurement) {
        if let Some(sink) = &self.sink {
            sink.record_performance_measurement(event);
        }
    }
}

#[cfg(feature = "perf-observers")]
impl Drop for ReadMeasurement {
    fn drop(&mut self) {
        self.finish(MeasurementOutcome::Cancelled, 0);
    }
}
