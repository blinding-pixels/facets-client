#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]

#[path = "runtime_mls_component.rs"]
pub mod mls;
pub(crate) use facets_runtime_foundation::{
    diagnostics, runtime_authority, runtime_capabilities, runtime_foundation, JsonFailureSite,
    LocalRuntimeStore, LocalStoreHandle, RuntimeDiagnosticErrorClass, RuntimeDiagnosticStage,
    RuntimeStoreAccessError, RuntimeSyncStartError, SecurityFailureCode, SyncGateRefusal,
};
pub use mls::RuntimeMls;

pub(crate) use facets_runtime_foundation::runtime_foundation::{
    mls_artifact_read_transport_port::AsyncMlsArtifactReadTransport,
    spaces_mls_artifact_receive_contracts::AuthenticatedTerminalSelfRemovalCommit,
    spaces_mls_artifact_receive_contracts::MlsArtifactCryptoError,
    spaces_mls_artifact_receive_contracts::MlsArtifactReceiveError,
    sync_authority_conversion::known_frontiers_from_store_authority,
    sync_authority_conversion::sync_authority_from_store,
    sync_authority_conversion::validate_persisted_sync_keying_epoch_alignment,
};
pub(crate) use facets_sync::RelayClientError;

pub(crate) use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
