// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

use serde::{Deserialize, Serialize};
use std::cmp::{Eq, PartialEq};

use super::{TreeId, TreeMeta};

/// TreeNode: a (parent_id, metadata, child_id) triple; child_id is stored as the key
/// in Tree::triples HashMap<ID, TreeNode> rather than as a field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct TreeNode<ID: TreeId, TM: TreeMeta> {
    parent_id: ID,
    metadata: TM,
}

impl<ID: TreeId, TM: TreeMeta> TreeNode<ID, TM> {
    // `parent_id: ID`,
    // `metadata: TM`,
    // note: `child_id` is stored only as a map key in tree.

    /// creates a new `TreeNode` instance
    pub(crate) fn new(parent_id: ID, metadata: TM) -> Self {
        Self {
            parent_id,
            metadata,
        }
    }

    /// returns `parent_id` reference
    pub(crate) fn parent_id(&self) -> &ID {
        &self.parent_id
    }

    /// returns metadata reference
    pub(crate) fn metadata(&self) -> &TM {
        &self.metadata
    }
}
