use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub const SPACE_DIRECTORY_CONTENTS_VERSION: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SpaceDirectoryEntryState {
    Active,
    Left,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceDirectoryEntry {
    pub space_id: String,
    pub participant_id: String,
    pub member_key_generation: u64,
    pub role: String,
    pub state: SpaceDirectoryEntryState,
    pub membership_epoch: u64,
    pub return_recipient_epoch: u64,
    pub return_recipient_public_key_base64: String,
    pub updated_at_unix_ms: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceDirectoryContents {
    pub version: u32,
    pub entries: Vec<SpaceDirectoryEntry>,
}

impl SpaceDirectoryContents {
    pub fn from_entries(entries: impl IntoIterator<Item = SpaceDirectoryEntry>) -> Self {
        let mut by_space = BTreeMap::new();
        for entry in entries {
            merge_entry(&mut by_space, entry);
        }
        Self {
            version: SPACE_DIRECTORY_CONTENTS_VERSION,
            entries: by_space.into_values().collect(),
        }
    }
}

impl super::account_sealed_record_contract::AccountRecordContents for SpaceDirectoryContents {
    const KIND: facets_crypto::AccountSealedRecordKind =
        facets_crypto::AccountSealedRecordKind::SpaceDirectory;

    fn union(&self, other: &Self) -> Self {
        Self::from_entries(self.entries.iter().chain(&other.entries).cloned())
    }

    fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let decoded: Self = serde_json::from_slice(bytes)?;
        if decoded.version != SPACE_DIRECTORY_CONTENTS_VERSION {
            return Err(serde::de::Error::custom(
                "unsupported space directory version",
            ));
        }
        Ok(Self::from_entries(decoded.entries))
    }
}

fn merge_entry(by_space: &mut BTreeMap<String, SpaceDirectoryEntry>, entry: SpaceDirectoryEntry) {
    match by_space.get(&entry.space_id) {
        Some(known) if !entry_supersedes(&entry, known) => {}
        _ => {
            by_space.insert(entry.space_id.clone(), entry);
        }
    }
}

fn entry_order(entry: &SpaceDirectoryEntry) -> (u64, bool, u64, u64, &str, u64, &str, &str) {
    (
        entry.membership_epoch,
        entry.state == SpaceDirectoryEntryState::Left,
        entry.return_recipient_epoch,
        entry.updated_at_unix_ms,
        &entry.participant_id,
        entry.member_key_generation,
        &entry.role,
        &entry.return_recipient_public_key_base64,
    )
}

fn entry_supersedes(candidate: &SpaceDirectoryEntry, known: &SpaceDirectoryEntry) -> bool {
    entry_order(candidate) > entry_order(known)
}
