#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]

#[path = "runtime_cloud_session_component.rs"]
pub mod cloud_session;
use cloud_session::*;
use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::{
    runtime_authority, runtime_capabilities, runtime_foundation, RuntimeDiagnosticErrorClass,
    RuntimeDiagnosticStage, RuntimeStoreAccessError, SecurityFailureCode, SyncGateRefusal,
};
