#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]

#[path = "runtime_control.rs"]
pub mod runtime_control;
use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::{
    AdmittedParticipantIdentityVerdict, LocalRuntimeStore, LocalStoreHandle,
    RuntimeDiagnosticErrorClass,
};
