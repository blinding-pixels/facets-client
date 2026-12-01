#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]

#[path = "project_documents.rs"]
pub mod project_documents;
use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use facets_runtime_foundation::*;
use facets_runtime_foundation::{
    diagnostics, runtime_authority, runtime_capabilities, runtime_foundation,
};
