#![deny(unreachable_pub)]

#[path = "runtime_shared_surfaces_component.rs"]
pub mod shared_surfaces;
use facets_runtime_foundation::{
    runtime_authority, runtime_capabilities, runtime_foundation, LocalRuntimeStore,
    LocalStoreHandle, RuntimeStoreAccessError, SyncGateRefusal,
};
use shared_surfaces::*;
