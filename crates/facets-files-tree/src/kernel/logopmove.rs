// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

use serde::{Deserialize, Serialize};
use std::cmp::{Eq, PartialEq};

use super::{Actor, Clock, OpMove, TreeId, TreeMeta, TreeNode};

/// LogOpMove records a Move's pre-image: t, p, m, c come from the Move; oldp holds the
/// child's prior (parent, meta) before the move, or None if it didn't exist yet. The log
/// must stay in descending timestamp order — get_parent() depends on it. Paper: https://martin.kleppmann.com/papers/move-op.pdf
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct LogOpMove<ID: TreeId, TM: TreeMeta, A: Actor> {
    // an operation that is being logged.
    op: OpMove<ID, TM, A>,

    /// parent and metadata prior to application of op.
    /// None if `op.child_id` did not previously exist in tree.
    oldp: Option<TreeNode<ID, TM>>,
}

impl<ID: TreeId, TM: TreeMeta, A: Actor> LogOpMove<ID, TM, A> {
    /// create a new instance of `LogOpMove`
    pub(crate) fn new(
        op: OpMove<ID, TM, A>,
        oldp: Option<TreeNode<ID, TM>>,
    ) -> LogOpMove<ID, TM, A> {
        LogOpMove { op, oldp }
    }

    /// returns `timestamp` reference
    #[inline]
    pub(crate) fn timestamp(&self) -> &Clock<A> {
        self.op.timestamp()
    }

    /// returns `parent_id` reference
    #[inline]
    pub(crate) fn parent_id(&self) -> &ID {
        self.op.parent_id()
    }

    /// returns `metadata` reference
    #[inline]
    pub(crate) fn metadata(&self) -> &TM {
        self.op.metadata()
    }

    /// returns `child_id` reference
    #[inline]
    pub(crate) fn child_id(&self) -> &ID {
        self.op.child_id()
    }

    /// returns oldp reference
    #[inline]
    pub(crate) fn oldp(&self) -> &Option<TreeNode<ID, TM>> {
        &self.oldp
    }

    /// converts `LogOpMove` into an `OpMove`
    #[inline]
    pub(crate) fn op_into(self) -> OpMove<ID, TM, A> {
        self.op
    }
}
