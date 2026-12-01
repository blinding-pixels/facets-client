#![deny(unreachable_pub)]

#[path = "runtime_search_component.rs"]
pub mod search;
use facets_runtime_foundation::iso_timestamp::unix_ms_to_iso;
use facets_runtime_foundation::runtime_foundation::spaces_read_model_query_vocabulary::QuerySpacesReadModelResponse;
use facets_runtime_foundation::{
    runtime_authority, runtime_capabilities, runtime_foundation, LocalRuntimeStore,
    LocalStoreHandle, RuntimeStoreAccessError,
};
use search::*;
