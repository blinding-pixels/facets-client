use std::collections::BTreeMap;

use facets_store::QuickThought;
use serde::{Deserialize, Serialize};

pub const QUICK_THOUGHTS_CONTENTS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuickThoughtsContents {
    pub version: u32,
    pub thoughts: Vec<QuickThought>,
}

impl QuickThoughtsContents {
    pub fn from_thoughts(thoughts: impl IntoIterator<Item = QuickThought>) -> Self {
        let mut by_id = BTreeMap::new();
        for thought in thoughts {
            match by_id.get(&thought.thought_id) {
                Some(known) if !thought.supersedes(known) => {}
                _ => {
                    by_id.insert(thought.thought_id.clone(), thought);
                }
            }
        }
        Self {
            version: QUICK_THOUGHTS_CONTENTS_VERSION,
            thoughts: by_id.into_values().collect(),
        }
    }
}

impl Default for QuickThoughtsContents {
    fn default() -> Self {
        Self::from_thoughts([])
    }
}

impl super::account_sealed_record_contract::AccountRecordContents for QuickThoughtsContents {
    const KIND: facets_crypto::AccountSealedRecordKind =
        facets_crypto::AccountSealedRecordKind::QuickThoughts;

    fn union(&self, other: &Self) -> Self {
        Self::from_thoughts(self.thoughts.iter().chain(&other.thoughts).cloned())
    }

    fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let decoded: Self = serde_json::from_slice(bytes)?;
        if decoded.version != QUICK_THOUGHTS_CONTENTS_VERSION {
            return Err(serde::de::Error::custom(
                "unsupported quick thoughts version",
            ));
        }
        Ok(Self::from_thoughts(decoded.thoughts))
    }
}
