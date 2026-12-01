#![deny(unreachable_pub)]

#[path = "runtime_profile_avatar_component.rs"]
pub mod profile_avatar;
use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::{
    runtime_authority, runtime_capabilities, runtime_foundation, IoFailureSite, LocalStoreHandle,
    RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage, RuntimeStoreAccessError,
    RuntimeSyncStartError,
};
use profile_avatar::*;
