#![deny(unreachable_pub)]

#[path = "runtime_background_component.rs"]
pub mod background;
use background::*;
use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::{
    bootstrap, runtime_authority, runtime_capabilities, runtime_foundation, *,
};
