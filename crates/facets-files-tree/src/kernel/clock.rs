// Copyright (c) 2022, MaidSafe. All rights reserved.
// Licensed under the BSD-3-Clause license; see the LICENSE file for details.

use serde::{Deserialize, Serialize};
use std::cmp::{Eq, Ord, Ordering, PartialEq, PartialOrd};

use super::Actor;
use std::hash::{Hash, Hasher};

/// Implements a `Lamport Clock` consisting of an `Actor` and an integer counter.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Clock<A: Actor> {
    actor_id: A,
    counter: u64,
}

impl<A: Actor> Clock<A> {
    /// create new Clock instance
    ///
    /// typically counter should be None
    pub(crate) fn new(actor_id: A, counter: Option<u64>) -> Self {
        Self {
            actor_id,
            counter: counter.unwrap_or(0),
        }
    }

    /// returns a new Clock with same actor but counter incremented by 1.
    pub(crate) fn inc(&self) -> Self {
        Self::new(self.actor_id.clone(), Some(self.counter.saturating_add(1)))
    }

    /// increments clock counter and returns a clone
    pub(crate) fn tick(&mut self) -> Self {
        self.counter = self.counter.saturating_add(1);
        self.clone()
    }

    /// returns actor_id reference
    #[inline]
    pub(crate) fn actor_id(&self) -> &A {
        &self.actor_id
    }

    /// returns counter
    #[inline]
    pub(crate) fn counter(&self) -> u64 {
        self.counter
    }

    /// returns a new Clock with same actor but counter is
    /// max(this_counter, other_counter)
    pub(crate) fn merge(&self, other: &Self) -> Self {
        Self::new(
            self.actor_id.clone(),
            Some(std::cmp::max(self.counter, other.counter)),
        )
    }
}

impl<A: Actor> Ord for Clock<A> {
    /// Compares by counter first; ties break on actor_id (arbitrary but deterministic).
    fn cmp(&self, other: &Self) -> Ordering {
        match self.counter.cmp(&other.counter) {
            Ordering::Equal => self.actor_id.cmp(&other.actor_id),
            Ordering::Greater => Ordering::Greater,
            Ordering::Less => Ordering::Less,
        }
    }
}

impl<A: Actor> PartialOrd for Clock<A> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<A: Actor> PartialEq for Clock<A> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<A: Actor> Eq for Clock<A> {}

impl<A: Actor> Hash for Clock<A> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.actor_id.hash(state);
        self.counter.hash(state);
    }
}
