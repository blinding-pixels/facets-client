// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

use serde::{Deserialize, Serialize};
use std::cmp::{Eq, PartialEq};

use super::{Actor, Clock, LogOpMove, TreeId, TreeMeta};
use std::hash::Hash;

/// OpMove/Move t p m c: moves node c to be a child of p with metadata m at logical time t;
/// node ids must be globally unique, timestamps globally unique and totally ordered. Create =
/// move a fresh id into place; delete = move to a designated non-existent trash id. Paper: https://martin.kleppmann.com/papers/move-op.pdf
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub(crate) struct OpMove<ID: TreeId, TM: TreeMeta, A: Actor> {
    /// lamport clock + actor
    timestamp: Clock<A>,
    /// parent identifier
    parent_id: ID,
    /// metadata.  can be anything.
    metadata: TM,
    /// child identifier
    child_id: ID,
}

impl<ID: TreeId, TM: TreeMeta, A: Actor> OpMove<ID, TM, A> {
    /// create a new OpMove instance
    #[inline]
    pub(crate) fn new(timestamp: Clock<A>, parent_id: ID, metadata: TM, child_id: ID) -> Self {
        Self {
            timestamp,
            parent_id,
            metadata,
            child_id,
        }
    }

    /// returns timestamp reference
    #[inline]
    pub(crate) fn timestamp(&self) -> &Clock<A> {
        &self.timestamp
    }

    /// returns `parent_id` reference
    #[inline]
    pub(crate) fn parent_id(&self) -> &ID {
        &self.parent_id
    }

    /// returns metadata reference
    #[inline]
    pub(crate) fn metadata(&self) -> &TM {
        &self.metadata
    }

    /// returns `child_id` reference
    #[inline]
    pub(crate) fn child_id(&self) -> &ID {
        &self.child_id
    }
}

impl<ID: TreeId, A: Actor, TM: TreeMeta> From<LogOpMove<ID, TM, A>> for OpMove<ID, TM, A> {
    /// creates `OpMove` from a `LogOpMove`
    fn from(l: LogOpMove<ID, TM, A>) -> Self {
        l.op_into()
    }
}
