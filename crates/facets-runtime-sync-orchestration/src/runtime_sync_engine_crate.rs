#![deny(unreachable_pub)]
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![cfg_attr(not(test), deny(clippy::print_stderr))]
#![cfg_attr(not(test), deny(clippy::print_stdout))]

#[path = "runtime_product_sync_module.rs"]
pub mod sync;
use facets_runtime_foundation::cloud_session::authority::CloudSessionAuthority;
use facets_runtime_foundation::cloud_session::types::{
    RuntimeCloudRelayConfigError, RuntimeCloudSessionRequestFence,
};
use facets_runtime_foundation::diagnostics::*;
use facets_runtime_foundation::runtime_foundation::account_contracts::RuntimeAccountBinding;
use facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ClerkJwksTrustFetch;
use facets_runtime_foundation::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use facets_runtime_foundation::*;
use facets_runtime_foundation::{
    diagnostics, runtime_authority, runtime_capabilities, runtime_foundation,
};
use sync::config_types::{runtime_sync_start_error_class, runtime_sync_store_error_class};
use sync::*;

use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;

use facets_runtime_foundation::runtime_foundation::sync_authority_conversion::{
    sync_authority_from_store, validate_persisted_sync_keying_epoch_alignment,
};
