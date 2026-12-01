use crate::{FacetsNodeId, FacetsTreeMetadata};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacetsTreeNodeView {
    node_id: FacetsNodeId,
    parent_id: FacetsNodeId,
    metadata: FacetsTreeMetadata,
}

impl FacetsTreeNodeView {
    pub(crate) fn new(
        node_id: FacetsNodeId,
        parent_id: FacetsNodeId,
        metadata: FacetsTreeMetadata,
    ) -> Self {
        Self {
            node_id,
            parent_id,
            metadata,
        }
    }

    pub fn node_id(&self) -> &FacetsNodeId {
        &self.node_id
    }

    pub fn parent_id(&self) -> &FacetsNodeId {
        &self.parent_id
    }

    pub fn metadata(&self) -> &FacetsTreeMetadata {
        &self.metadata
    }
}
