use super::MeasurementOutcome;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementCommand {
    AppOpen,
    Unlock,
    Home,
    AppRuntimeSnapshot,
    SpaceReadModel,
    SpaceOperationalData,
    SpaceFiles,
    ProjectFiles,
    FilesTree,
    ProjectDocumentList,
    LargeDocument,
    Search,
    Admission,
    OutboxPublication,
    Diagnostics,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementStage {
    Store,
    Assembly,
    NativeTotal,
    Serialization,
    IpcRoundtrip,
    RequestToCommit,
    ReceiptToCommit,
    ReceiptToPaint,
    RequestToPaint,
    StartupNative,
    ProcessToLockedUpperBound,
    ProcessToReadyUpperBound,
    StartupToLocked,
    StartupToReady,
    UnlockToReady,
    AdmissionTotal,
    Preflight,
    Reserve,
    Preparation,
    AuthorSeal,
    Settlement,
    Accepted,
    OutboxPublication,
    OutboxAttempt,
    Checkpoint,
    NativeCheckpoint,
    Overhead,
}

impl Serialize for MeasurementStage {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        super::RuntimeDiagnosticStage::from(*self).serialize(serializer)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PerformanceMeasurement {
    pub schema_version: u8,
    pub kind: MeasurementKind,
    pub command: MeasurementCommand,
    pub stage: MeasurementStage,
    pub outcome: MeasurementOutcome,
    pub duration_us: Option<u64>,
    pub transport: MeasurementTransport,
    pub calls: u64,
    pub rows: u64,
    pub bytes: u64,
    pub lost: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeasurementTransport {
    Native,
    Tauri,
    Web,
    Headless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeasurementKind {
    #[serde(rename = "performance.measurement")]
    Performance,
}

impl PerformanceMeasurement {
    pub fn new(command: MeasurementCommand, stage: MeasurementStage, duration: Duration) -> Self {
        Self {
            schema_version: 1,
            kind: MeasurementKind::Performance,
            command,
            stage,
            outcome: MeasurementOutcome::Success,
            duration_us: Some(duration.as_micros().min(u128::from(u64::MAX)) as u64),
            transport: MeasurementTransport::Native,
            calls: 1,
            rows: 0,
            bytes: 0,
            lost: 0,
        }
    }

    pub fn validate(&self) -> bool {
        self.schema_version == 1
            && self
                .duration_us
                .is_none_or(|duration| duration <= 86_400_000_000)
            && [self.calls, self.rows, self.bytes, self.lost]
                .iter()
                .all(|value| *value <= 9_007_199_254_740_991)
    }
}

impl From<MeasurementStage> for super::RuntimeDiagnosticStage {
    fn from(stage: MeasurementStage) -> Self {
        match stage {
            MeasurementStage::Store => Self::MEASUREMENT_STORE,
            MeasurementStage::Assembly => Self::MEASUREMENT_ASSEMBLY,
            MeasurementStage::NativeTotal => Self::MEASUREMENT_NATIVE_TOTAL,
            MeasurementStage::Serialization => Self::MEASUREMENT_SERIALIZATION,
            MeasurementStage::IpcRoundtrip => Self::MEASUREMENT_IPC_ROUNDTRIP,
            MeasurementStage::RequestToCommit => Self::MEASUREMENT_REQUEST_TO_COMMIT,
            MeasurementStage::ReceiptToCommit => Self::MEASUREMENT_RECEIPT_TO_COMMIT,
            MeasurementStage::ReceiptToPaint => Self::MEASUREMENT_RECEIPT_TO_PAINT,
            MeasurementStage::RequestToPaint => Self::MEASUREMENT_REQUEST_TO_PAINT,
            MeasurementStage::StartupNative => Self::MEASUREMENT_STARTUP_NATIVE,
            MeasurementStage::ProcessToLockedUpperBound => {
                Self::MEASUREMENT_PROCESS_TO_LOCKED_UPPER_BOUND
            }
            MeasurementStage::ProcessToReadyUpperBound => {
                Self::MEASUREMENT_PROCESS_TO_READY_UPPER_BOUND
            }
            MeasurementStage::StartupToLocked => Self::MEASUREMENT_STARTUP_TO_LOCKED,
            MeasurementStage::StartupToReady => Self::MEASUREMENT_STARTUP_TO_READY,
            MeasurementStage::UnlockToReady => Self::MEASUREMENT_UNLOCK_TO_READY,
            MeasurementStage::AdmissionTotal => Self::MEASUREMENT_ADMISSION_TOTAL,
            MeasurementStage::Preflight => Self::PREFLIGHT,
            MeasurementStage::Reserve => Self::MEASUREMENT_RESERVE,
            MeasurementStage::Preparation => Self::MEASUREMENT_PREPARATION,
            MeasurementStage::AuthorSeal => Self::MEASUREMENT_AUTHOR_SEAL,
            MeasurementStage::Settlement => Self::MEASUREMENT_SETTLEMENT,
            MeasurementStage::Accepted => Self::MEASUREMENT_ACCEPTED,
            MeasurementStage::OutboxPublication => Self::MEASUREMENT_OUTBOX_PUBLICATION,
            MeasurementStage::OutboxAttempt => Self::MEASUREMENT_OUTBOX_ATTEMPT,
            MeasurementStage::Checkpoint => Self::MEASUREMENT_CHECKPOINT,
            MeasurementStage::NativeCheckpoint => Self::MEASUREMENT_NATIVE_CHECKPOINT,
            MeasurementStage::Overhead => Self::MEASUREMENT_OVERHEAD,
        }
    }
}
