#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]

#[path = "runtime_identity_component.rs"]
pub mod identity;
use identity::*;
pub type IdentityAssertionSourceHandle = std::sync::Arc<dyn RuntimeIdentityAssertionSource>;
use facets_runtime_foundation::cloud_session::authority::CloudSessionAuthority;
use facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfigError;
use facets_runtime_foundation::runtime_foundation::cloud_session_fenced_sync_transport::CloudSessionFencedSyncTransport;
use facets_runtime_foundation::{
    runtime_authority, runtime_capabilities, runtime_foundation, IoFailureSite, JsonFailureSite,
    LocalRuntimeStore, LocalStoreHandle, RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage,
    RuntimeStoreAccessError, SecurityFailureCode, SyncGateRefusal,
};

use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
