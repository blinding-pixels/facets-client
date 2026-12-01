// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

use std::hash::Hash;

/// Local stand-in for upstream crdts::Actor, kept here so the vendored kernel avoids
/// depending on the external crdts crate for a single marker trait.
pub(crate) trait Actor: Eq + Ord + Clone + Hash {}

impl<A: Eq + Ord + Clone + Hash> Actor for A {}
