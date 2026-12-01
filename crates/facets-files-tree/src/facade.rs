use std::collections::HashSet;
use std::fmt;

use crate::kernel::TreeReplica;
use crate::{
    FacetsActorId, FacetsNodeId, FacetsTimestamp, FacetsTreeMetadata, FacetsTreeNodeView,
    FacetsTreeOperation,
};

type KernelReplica = TreeReplica<FacetsNodeId, FacetsTreeMetadata, FacetsActorId>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FacetsTreeError {
    EmptyActorId,
    EmptyNodeId,
    ZeroTimestampCounter,
    EmptyDisplayName,
    DisplayNameContainsPathSeparator,
    EmptySiblingOrderKey,
    SelfParentRejected,
    DuplicateTimestamp(FacetsTimestamp),
    ClockExhausted,
    InvalidBaseline,
    BelowConfirmedFloor,
}

impl fmt::Display for FacetsTreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyActorId => write!(f, "actor id must not be empty"),
            Self::EmptyNodeId => write!(f, "node id must not be empty"),
            Self::ZeroTimestampCounter => write!(f, "timestamp counter must be greater than zero"),
            Self::EmptyDisplayName => write!(f, "display name must not be empty"),
            Self::DisplayNameContainsPathSeparator => {
                write!(f, "display name must not contain path separators")
            }
            Self::EmptySiblingOrderKey => write!(f, "sibling order key must not be empty"),
            Self::SelfParentRejected => write!(f, "node cannot be moved under itself"),
            Self::DuplicateTimestamp(timestamp) => write!(
                f,
                "duplicate timestamp {}:{}",
                timestamp.actor_id().as_str(),
                timestamp.counter()
            ),
            Self::InvalidBaseline => write!(f, "invalid tree baseline"),
            Self::BelowConfirmedFloor => {
                write!(f, "operation is at or below the confirmed tree state")
            }
            Self::ClockExhausted => write!(f, "local Lamport clock exhausted"),
        }
    }
}

impl std::error::Error for FacetsTreeError {}

#[derive(Debug, Clone)]
pub struct FacetsTree {
    pub(crate) state: KernelReplica,
    pub(crate) snapshot_floor: Option<FacetsTimestamp>,
    pub(crate) seen_timestamps: HashSet<FacetsTimestamp>,
}

impl FacetsTree {
    pub fn new(local_actor_id: FacetsActorId) -> Self {
        Self {
            state: KernelReplica::new(local_actor_id),
            snapshot_floor: None,
            seen_timestamps: HashSet::new(),
        }
    }

    pub fn create_optimization_enabled(&self) -> bool {
        false
    }

    pub fn move_node(
        &mut self,
        parent_id: FacetsNodeId,
        metadata: FacetsTreeMetadata,
        child_id: FacetsNodeId,
    ) -> Result<FacetsTreeOperation, FacetsTreeError> {
        let next_counter = self
            .state
            .time()
            .counter()
            .checked_add(1)
            .ok_or(FacetsTreeError::ClockExhausted)?;
        let op = FacetsTreeOperation::local(
            self.state.id().clone(),
            next_counter,
            parent_id,
            metadata,
            child_id,
        )?;
        self.apply_operation(op.clone())?;
        Ok(op)
    }

    pub fn apply_operation(&mut self, op: FacetsTreeOperation) -> Result<(), FacetsTreeError> {
        let timestamp = op.timestamp().clone();
        if self
            .snapshot_floor
            .as_ref()
            .is_some_and(|cut| &timestamp < cut)
        {
            return Err(FacetsTreeError::BelowConfirmedFloor);
        }
        if self.seen_timestamps.contains(&timestamp) {
            return Err(FacetsTreeError::DuplicateTimestamp(timestamp));
        }
        self.seen_timestamps.insert(timestamp);

        let kernel_op = op.into_kernel();
        self.state.apply_op(kernel_op);
        Ok(())
    }

    pub fn node(&self, node_id: &FacetsNodeId) -> Option<FacetsTreeNodeView> {
        self.state.tree().find(node_id).map(|node| {
            FacetsTreeNodeView::new(
                node_id.clone(),
                node.parent_id().clone(),
                node.metadata().clone(),
            )
        })
    }

    pub fn children(&self, parent_id: &FacetsNodeId) -> Vec<FacetsTreeNodeView> {
        let mut children: Vec<_> = self
            .state
            .tree()
            .children(parent_id)
            .into_iter()
            .filter_map(|child_id| self.node(&child_id))
            .collect();
        children.sort_by(|a, b| {
            a.metadata()
                .sibling_order_key()
                .cmp(b.metadata().sibling_order_key())
                .then_with(|| a.metadata().display_name().cmp(b.metadata().display_name()))
                .then_with(|| a.node_id().cmp(b.node_id()))
        });
        children
    }

    pub fn is_acyclic(&self) -> bool {
        let tree = self.state.tree();
        let node_count = tree.num_nodes();
        for (child_id, _) in tree.clone().into_iter() {
            let mut current = child_id;
            let mut ancestors_walked = 0;
            while let Some(node) = tree.find(&current) {
                ancestors_walked += 1;
                if ancestors_walked > node_count {
                    return false;
                }
                current = node.parent_id().clone();
            }
        }
        true
    }

    pub fn node_count(&self) -> usize {
        self.state.tree().num_nodes()
    }

    pub fn operation_log_timestamps(&self) -> Vec<FacetsTimestamp> {
        self.state
            .state()
            .log()
            .iter()
            .map(|entry| FacetsTimestamp::from_kernel(entry.timestamp()))
            .collect()
    }

    pub fn operation_log_timestamps_after(
        &self,
        snapshot_floor: &FacetsTimestamp,
    ) -> Vec<FacetsTimestamp> {
        self.operation_log_timestamps()
            .into_iter()
            .filter(|timestamp| timestamp > snapshot_floor)
            .collect()
    }
}
