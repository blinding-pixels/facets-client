#[path = "bootstrap/main_store_access.rs"]
pub mod main_store_access;
#[path = "bootstrap/runtime_foundation_bootstrap_operation_gate.rs"]
pub mod operation_gate;
#[path = "bootstrap/runtime_store_port_contracts.rs"]
pub mod store_traits;

use crate::bootstrap::main_store_access::MainStoreHandle;
use std::sync::{Arc, Mutex};

pub type LocalStoreHandle = Arc<MainStoreHandle>;
pub type VaultBootstrapStoreHandle =
    Arc<Mutex<Box<dyn facets_store::VaultBootstrapAuthorityStore>>>;

pub type CloudSessionRefresherHandle =
    Arc<dyn crate::cloud_session::types::RuntimeCloudSessionRefresher>;

use crate::runtime_authority::TeardownGateTicket;
use crate::runtime_capabilities::RuntimeHostHandoff;

pub struct NativeHostHandoffLease<'a> {
    host: &'a (dyn RuntimeHostHandoff + Sync),
    ticket: TeardownGateTicket,
}

impl<'a> NativeHostHandoffLease<'a> {
    pub fn new(host: &'a (dyn RuntimeHostHandoff + Sync), ticket: TeardownGateTicket) -> Self {
        Self { host, ticket }
    }

    pub fn still_live(&self) -> bool {
        self.ticket.still_open() && self.host.host_handoff_authority_is_live()
    }
}
