use serde::{Deserialize, Serialize};

use crate::kernel::{State, Tree, TreeNode, TreeReplica};
use crate::{
    FacetsActorId, FacetsNodeId, FacetsTimestamp, FacetsTree, FacetsTreeError, FacetsTreeMetadata,
    FacetsTreeOperation,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacetsTreeBaseline {
    pub cut: FacetsTimestamp,
    pub nodes: Vec<FacetsBaselineNode>,
    pub tail: Vec<FacetsTreeOperation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FacetsBaselineNode {
    pub node_id: FacetsNodeId,
    pub parent_id: FacetsNodeId,
    pub metadata: FacetsTreeMetadata,
}

impl FacetsTree {
    pub fn confirmed_baseline(&self, cut: FacetsTimestamp) -> FacetsTreeBaseline {
        let mut nodes = self
            .state
            .state()
            .clone()
            .into_iter()
            .map(|(node_id, relation)| FacetsBaselineNode {
                node_id,
                parent_id: relation.parent_id().clone(),
                metadata: relation.metadata().clone(),
            })
            .collect::<Vec<_>>();
        nodes.sort_by(|left, right| left.node_id.cmp(&right.node_id));
        FacetsTreeBaseline {
            cut,
            nodes,
            tail: Vec::new(),
        }
    }

    pub fn from_authenticated_baseline(
        actor: FacetsActorId,
        baseline: FacetsTreeBaseline,
    ) -> Result<Self, FacetsTreeError> {
        let mut tree = Tree::new();
        for node in baseline.nodes {
            if node.node_id == node.parent_id || tree.find(&node.node_id).is_some() {
                return Err(FacetsTreeError::InvalidBaseline);
            }
            tree.add_node(node.node_id, TreeNode::new(node.parent_id, node.metadata));
        }
        let mut result = Self::new(actor.clone());
        result.state = TreeReplica::from_baseline_state(
            actor,
            State::from((Vec::new(), tree)),
            baseline.cut.clone().into_kernel(),
        );
        result.snapshot_floor = Some(baseline.cut.clone());
        if !result.is_acyclic() {
            return Err(FacetsTreeError::InvalidBaseline);
        }
        let mut previous = None;
        for operation in baseline.tail {
            if operation.timestamp() < &baseline.cut
                || previous
                    .as_ref()
                    .is_some_and(|prior| prior >= operation.timestamp())
                || operation.parent_id() == operation.child_id()
            {
                return Err(FacetsTreeError::InvalidBaseline);
            }
            previous = Some(operation.timestamp().clone());
            result.apply_operation(operation)?;
        }
        Ok(result)
    }
}
