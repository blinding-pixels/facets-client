// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

//! Tree CRDT implementation of Kleppmann et al., "A highly-available move operation for
//! replicated trees and distributed filesystems" (https://martin.kleppmann.com/papers/move-op.pdf); see examples/demo.rs and tests/tree.rs for usage.
//! Naming follows the paper (State, Tree, OpMove≈Move, LogOpMove≈LogOp); TreeId/TreeMeta/TreeNode/Clock are not named in the paper.
#![deny(missing_docs)]

mod tree;
pub(crate) use self::tree::Tree;

mod actor;
pub(crate) use self::actor::Actor;

mod state;
pub(crate) use self::state::State;

mod clock;
pub(crate) use self::clock::Clock;

mod opmove;
pub(crate) use self::opmove::OpMove;

mod logopmove;
pub(crate) use self::logopmove::LogOpMove;

mod treeid;
pub(crate) use self::treeid::TreeId;

mod treemeta;
pub(crate) use self::treemeta::TreeMeta;

mod treenode;
pub(crate) use self::treenode::TreeNode;

mod treereplica;
pub(crate) use self::treereplica::TreeReplica;
