#[path = "runtime_authority/selection_lifecycle.rs"]
pub mod selection_lifecycle;
#[path = "runtime_authority/teardown_gate.rs"]
pub mod teardown_gate;
pub use teardown_gate::{StoreAccessTicket, TeardownGate, TeardownGateClosed, TeardownGateTicket};
#[path = "runtime_authority/runtime_authority_bridge_dispatch.rs"]
mod bridge_dispatch;
pub use bridge_dispatch::LocalBridgeDispatchAuthority;
#[path = "runtime_authority/runtime_presentation_lock_authority.rs"]
pub mod presentation_lock;

#[path = "runtime_authority/file_authority_context.rs"]
mod file_authority_context;
pub use file_authority_context::{FileAuthorityContext, FileAuthorityPurpose};

#[path = "runtime_authority/runtime_authority_core_state_source.rs"]
mod authority_core;
#[path = "runtime_authority/authority_gate.rs"]
mod authority_gate;
pub use authority_core::{
    RuntimeAuthorityCore, RuntimeLockFence, RuntimeSelectionState, RuntimeSyncEnrollment,
    SpaceRuntimeProjection,
};
pub use authority_gate::{RuntimeAuthorityGate, RuntimeAuthorityReadGuard};

pub const LOCAL_BRIDGE_READ_AUTHORITY_WAIT_TIMEOUT: std::time::Duration =
    std::time::Duration::from_secs(5);
