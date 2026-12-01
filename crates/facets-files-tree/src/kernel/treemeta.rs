// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

/// `TreeMeta` represent the app-defined data that an application stores in each node
/// of the tree.
pub(crate) trait TreeMeta: Clone {}
impl<TM: Clone> TreeMeta for TM {}
