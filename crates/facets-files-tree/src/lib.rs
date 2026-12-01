#![deny(unreachable_pub)]
mod facade;
mod facets_baseline;
mod facets_ids;
mod facets_metadata;
mod facets_operation;
mod facets_projection;
mod facets_validation;
#[allow(
    dead_code,
    unused_imports,
    reason = "vendored MaidSafe crdt-tree kernel; the facade uses only a subset of its API"
)]
mod kernel;

pub use facade::{FacetsTree, FacetsTreeError};
pub use facets_baseline::{FacetsBaselineNode, FacetsTreeBaseline};
pub use facets_ids::{FacetsActorId, FacetsNodeId, FacetsTimestamp};
pub use facets_metadata::{FacetsNodeKind, FacetsTreeMetadata};
pub use facets_operation::FacetsTreeOperation;
pub use facets_projection::FacetsTreeNodeView;

#[cfg(test)]
mod tests;
