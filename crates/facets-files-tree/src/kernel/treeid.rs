// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

use std::hash::Hash;

/// `TreeId` trait. `TreeId` are unique identifiers for each node in a tree.
pub(crate) trait TreeId: Eq + Clone + Hash {}
impl<ID: Eq + Clone + Hash> TreeId for ID {}
