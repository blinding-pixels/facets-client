use serde::{Deserialize, Deserializer, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct FacetsActorId(String);

impl FacetsActorId {
    pub fn new(value: impl Into<String>) -> Result<Self, crate::FacetsTreeError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(crate::FacetsTreeError::EmptyActorId);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for FacetsActorId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct FacetsNodeId(String);

impl FacetsNodeId {
    pub fn new(value: impl Into<String>) -> Result<Self, crate::FacetsTreeError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(crate::FacetsTreeError::EmptyNodeId);
        }
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for FacetsNodeId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Self::new(String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct FacetsTimestamp {
    actor_id: FacetsActorId,
    counter: u64,
}

impl FacetsTimestamp {
    pub fn new(actor_id: FacetsActorId, counter: u64) -> Result<Self, crate::FacetsTreeError> {
        if counter == 0 {
            return Err(crate::FacetsTreeError::ZeroTimestampCounter);
        }
        Ok(Self { actor_id, counter })
    }

    pub fn actor_id(&self) -> &FacetsActorId {
        &self.actor_id
    }

    pub fn counter(&self) -> u64 {
        self.counter
    }

    pub(crate) fn from_kernel(clock: &crate::kernel::Clock<FacetsActorId>) -> Self {
        Self {
            actor_id: clock.actor_id().clone(),
            counter: clock.counter(),
        }
    }

    pub(crate) fn into_kernel(self) -> crate::kernel::Clock<FacetsActorId> {
        crate::kernel::Clock::new(self.actor_id, Some(self.counter))
    }
}

impl<'de> Deserialize<'de> for FacetsTimestamp {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct TimestampWire {
            actor_id: FacetsActorId,
            counter: u64,
        }

        let wire = TimestampWire::deserialize(deserializer)?;
        Self::new(wire.actor_id, wire.counter).map_err(serde::de::Error::custom)
    }
}

impl Ord for FacetsTimestamp {
    fn cmp(&self, other: &Self) -> Ordering {
        self.counter
            .cmp(&other.counter)
            .then_with(|| self.actor_id.cmp(&other.actor_id))
    }
}

impl PartialOrd for FacetsTimestamp {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
