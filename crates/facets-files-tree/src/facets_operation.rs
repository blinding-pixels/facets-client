use serde::{Deserialize, Serialize};

use crate::{FacetsActorId, FacetsNodeId, FacetsTimestamp, FacetsTreeMetadata};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FacetsTreeOperation {
    timestamp: FacetsTimestamp,
    parent_id: FacetsNodeId,
    metadata: FacetsTreeMetadata,
    child_id: FacetsNodeId,
}

impl FacetsTreeOperation {
    pub fn received(
        timestamp: FacetsTimestamp,
        parent_id: FacetsNodeId,
        metadata: FacetsTreeMetadata,
        child_id: FacetsNodeId,
    ) -> Result<Self, crate::FacetsTreeError> {
        if parent_id == child_id {
            return Err(crate::FacetsTreeError::SelfParentRejected);
        }
        Ok(Self {
            timestamp,
            parent_id,
            metadata,
            child_id,
        })
    }

    pub fn timestamp(&self) -> &FacetsTimestamp {
        &self.timestamp
    }

    pub fn parent_id(&self) -> &FacetsNodeId {
        &self.parent_id
    }

    pub fn metadata(&self) -> &FacetsTreeMetadata {
        &self.metadata
    }

    pub fn child_id(&self) -> &FacetsNodeId {
        &self.child_id
    }

    pub(crate) fn local(
        actor_id: FacetsActorId,
        counter: u64,
        parent_id: FacetsNodeId,
        metadata: FacetsTreeMetadata,
        child_id: FacetsNodeId,
    ) -> Result<Self, crate::FacetsTreeError> {
        Self::received(
            FacetsTimestamp::new(actor_id, counter)?,
            parent_id,
            metadata,
            child_id,
        )
    }

    pub(crate) fn into_kernel(
        self,
    ) -> crate::kernel::OpMove<FacetsNodeId, FacetsTreeMetadata, FacetsActorId> {
        crate::kernel::OpMove::new(
            self.timestamp.into_kernel(),
            self.parent_id,
            self.metadata,
            self.child_id,
        )
    }
}
