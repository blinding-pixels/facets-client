use std::collections::{BTreeMap, BTreeSet};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use facets_crypto::{LocalRootSecret, PushWakeSecret};
use serde::{Deserialize, Serialize};

pub const DEVICE_LIST_CONTENTS_VERSION: u32 = 1;
pub const DEVICE_NAME_MAX_CHARS: usize = 64;
pub const FREE_ACCOUNT_DEVICES: u64 = 1;
const DEVICE_LIST_MAX_ENTRIES: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceListEntry {
    pub device_id: String,
    pub name: String,
    pub name_updated_at_unix_ms: u64,
    pub added_at_generation: u64,
    pub state: AccountDeviceState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AccountDeviceState {
    Active,
    HandingOver,
    HandedOver,
    Removed,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MintedWakeSecret {
    pub minted_at_unix_ms: u64,
    secret: String,
}

impl std::fmt::Debug for MintedWakeSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("MintedWakeSecret")
            .field("minted_at_unix_ms", &self.minted_at_unix_ms)
            .finish_non_exhaustive()
    }
}

impl MintedWakeSecret {
    pub fn mint(now_unix_ms: u64) -> Self {
        Self {
            minted_at_unix_ms: now_unix_ms,
            secret: URL_SAFE_NO_PAD.encode(PushWakeSecret::random().bytes()),
        }
    }

    fn wake_secret(&self) -> Option<PushWakeSecret> {
        match URL_SAFE_NO_PAD.decode(&self.secret) {
            Ok(bytes) => PushWakeSecret::from_bytes(&bytes),
            Err(base64_failure) => {
                drop(base64_failure);
                None
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DeviceListContents {
    pub version: u32,
    pub generation: u64,
    pub devices: Vec<DeviceListEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    wake_secrets: Vec<MintedWakeSecret>,
}

impl DeviceListContents {
    pub fn from_parts(generation: u64, entries: impl IntoIterator<Item = DeviceListEntry>) -> Self {
        let mut by_id = BTreeMap::<String, DeviceListEntry>::new();
        for entry in entries {
            match by_id.get_mut(&entry.device_id) {
                Some(known) => {
                    known.state = known.state.max(entry.state);
                    known.added_at_generation =
                        known.added_at_generation.max(entry.added_at_generation);
                    if (entry.name_updated_at_unix_ms, &entry.name)
                        > (known.name_updated_at_unix_ms, &known.name)
                    {
                        known.name = entry.name;
                        known.name_updated_at_unix_ms = entry.name_updated_at_unix_ms;
                    }
                }
                None => {
                    by_id.insert(entry.device_id.clone(), entry);
                }
            }
        }
        Self {
            version: DEVICE_LIST_CONTENTS_VERSION,
            generation,
            devices: by_id.into_values().collect(),
            wake_secrets: Vec::new(),
        }
    }

    fn keeping(mut self, wake_secrets: impl IntoIterator<Item = MintedWakeSecret>) -> Self {
        self.wake_secrets = wake_secrets.into_iter().collect();
        self.wake_secrets.sort();
        self.wake_secrets.dedup();
        self
    }

    pub fn with_minted_wake_secret(&self, minted: MintedWakeSecret) -> Self {
        self.clone().keeping(
            self.wake_secrets
                .iter()
                .cloned()
                .chain(std::iter::once(minted)),
        )
    }

    pub fn current_wake_secret(&self, local_root: &LocalRootSecret) -> (u64, PushWakeSecret) {
        self.wake_secrets
            .last()
            .and_then(|minted| Some((minted.minted_at_unix_ms, minted.wake_secret()?)))
            .unwrap_or_else(|| (0, PushWakeSecret::of_account(local_root)))
    }

    pub fn replaced_wake_addresses(&self, derived_address: &str) -> BTreeSet<String> {
        let Some((_, replaced)) = self.wake_secrets.split_last() else {
            return BTreeSet::new();
        };
        std::iter::once(derived_address.to_owned())
            .chain(
                replaced
                    .iter()
                    .filter_map(MintedWakeSecret::wake_secret)
                    .map(|secret| secret.address()),
            )
            .collect()
    }

    pub fn wake_secret_at(
        &self,
        address: &str,
        local_root: &LocalRootSecret,
    ) -> Option<PushWakeSecret> {
        std::iter::once(PushWakeSecret::of_account(local_root))
            .chain(
                self.wake_secrets
                    .iter()
                    .filter_map(MintedWakeSecret::wake_secret),
            )
            .find(|secret| secret.address() == address)
    }

    pub fn entry(&self, device_id: &str) -> Option<&DeviceListEntry> {
        self.devices
            .iter()
            .find(|entry| entry.device_id == device_id)
    }

    pub fn is_active(&self, entry: &DeviceListEntry) -> bool {
        matches!(
            entry.state,
            AccountDeviceState::Active | AccountDeviceState::HandingOver
        ) && entry.added_at_generation >= self.generation
    }

    pub fn device_is_handing_over(&self, device_id: &str) -> bool {
        self.entry(device_id).is_some_and(|entry| {
            self.is_active(entry) && entry.state == AccountDeviceState::HandingOver
        })
    }

    pub fn device_is_active(&self, device_id: &str) -> bool {
        self.entry(device_id)
            .is_some_and(|entry| self.is_active(entry))
    }

    pub fn device_is_removed(&self, device_id: &str) -> bool {
        self.entry(device_id)
            .is_some_and(|entry| !self.is_active(entry))
    }

    pub fn past_allowance(&self, devices_allowed: u64) -> bool {
        let staying = self
            .active_devices()
            .filter(|entry| entry.state == AccountDeviceState::Active)
            .count();
        u64::try_from(staying).unwrap_or(u64::MAX) > devices_allowed
    }

    pub fn active_devices(&self) -> impl Iterator<Item = &DeviceListEntry> {
        self.devices.iter().filter(|entry| self.is_active(entry))
    }

    pub fn with_entry(&self, entry: DeviceListEntry) -> Self {
        Self::from_parts(
            self.generation,
            self.devices.iter().cloned().chain(std::iter::once(entry)),
        )
        .keeping(self.wake_secrets.clone())
    }

    pub fn with_removed(&self, device_id: &str) -> Self {
        self.with_state(device_id, AccountDeviceState::Removed)
    }

    pub fn with_state(&self, device_id: &str, state: AccountDeviceState) -> Self {
        Self::from_parts(
            self.generation,
            self.devices.iter().cloned().map(|mut entry| {
                if entry.device_id == device_id {
                    entry.state = entry.state.max(state);
                }
                entry
            }),
        )
        .keeping(self.wake_secrets.clone())
    }
}

impl Default for DeviceListContents {
    fn default() -> Self {
        Self::from_parts(0, [])
    }
}

impl super::account_sealed_record_contract::AccountRecordContents for DeviceListContents {
    const KIND: facets_crypto::AccountSealedRecordKind =
        facets_crypto::AccountSealedRecordKind::DeviceList;

    fn union(&self, other: &Self) -> Self {
        Self::from_parts(
            self.generation.max(other.generation),
            self.devices.iter().chain(&other.devices).cloned(),
        )
        .keeping(self.wake_secrets.iter().chain(&other.wake_secrets).cloned())
    }

    fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let decoded: Self = serde_json::from_slice(bytes)?;
        if decoded.version != DEVICE_LIST_CONTENTS_VERSION
            || decoded.devices.len() > DEVICE_LIST_MAX_ENTRIES
            || decoded.devices.iter().any(|entry| {
                entry.device_id.trim().is_empty()
                    || entry.name.chars().count() > DEVICE_NAME_MAX_CHARS
            })
            || decoded.wake_secrets.len() > DEVICE_LIST_MAX_ENTRIES
            || decoded
                .wake_secrets
                .iter()
                .any(|minted| minted.wake_secret().is_none())
        {
            return Err(serde::de::Error::custom("invalid device list"));
        }
        Ok(Self::from_parts(decoded.generation, decoded.devices).keeping(decoded.wake_secrets))
    }
}

#[cfg(test)]
mod tests {
    use super::super::account_sealed_record_contract::AccountRecordContents;
    use super::*;

    fn entry(device_id: &str, generation: u64, removed: bool) -> DeviceListEntry {
        DeviceListEntry {
            device_id: device_id.to_string(),
            name: device_id.to_string(),
            name_updated_at_unix_ms: 1,
            added_at_generation: generation,
            state: if removed {
                AccountDeviceState::Removed
            } else {
                AccountDeviceState::Active
            },
        }
    }

    fn active_ids(list: &DeviceListContents) -> Vec<&str> {
        list.active_devices()
            .map(|entry| entry.device_id.as_str())
            .collect()
    }

    #[test]
    fn a_merge_gives_the_same_list_whichever_side_arrives_first() {
        let mac =
            DeviceListContents::from_parts(1, [entry("mac", 1, false), entry("old", 1, true)]);
        let mut renamed = entry("mac", 1, false);
        renamed.name = "Studio".to_string();
        renamed.name_updated_at_unix_ms = 9;
        let linked = entry("phone", 1, false);
        let phone = DeviceListContents::from_parts(1, [renamed, linked, entry("old", 1, false)]);
        let left = mac.union(&phone);
        assert_eq!(left, phone.union(&mac));
        assert_eq!(left, left.union(&left));
        assert_eq!(active_ids(&left), ["mac", "phone"]);
        assert_eq!(
            left.entry("mac").map(|entry| entry.name.as_str()),
            Some("Studio")
        );
    }

    #[test]
    fn a_removal_is_never_undone_by_an_older_copy() {
        let removed =
            DeviceListContents::from_parts(1, [entry("mac", 1, false), entry("phone", 1, true)]);
        let stale =
            DeviceListContents::from_parts(1, [entry("mac", 1, false), entry("phone", 1, false)]);
        assert!(stale.union(&removed).device_is_removed("phone"));
        assert!(!stale.union(&removed).device_is_active("phone"));
    }

    #[test]
    fn a_recovery_removes_every_device_added_before_it_and_keeps_later_ones() {
        let before =
            DeviceListContents::from_parts(1, [entry("mac", 1, false), entry("phone", 1, false)]);
        let recovered = DeviceListContents::from_parts(2, [entry("recovered", 2, false)]);
        let merged = before.union(&recovered);
        assert_eq!(merged, recovered.union(&before));
        assert_eq!(active_ids(&merged), ["recovered"]);
        assert!(merged.device_is_removed("mac") && merged.device_is_removed("phone"));
        let linked_after = merged.with_entry(entry("tablet", 2, false));
        assert_eq!(
            active_ids(&linked_after.union(&before)),
            ["recovered", "tablet"]
        );
    }

    #[test]
    fn a_device_handing_over_stays_mine_until_it_has_handed_over() {
        let moving =
            DeviceListContents::from_parts(1, [entry("old", 1, false), entry("new", 1, false)])
                .with_state("old", AccountDeviceState::HandingOver);
        assert!(moving.device_is_active("old") && moving.device_is_handing_over("old"));
        assert!(!moving.device_is_removed("old"));
        let handed = moving.with_state("old", AccountDeviceState::HandedOver);
        assert!(handed.device_is_removed("old") && !handed.device_is_active("old"));
        assert_eq!(moving.union(&handed), handed.union(&moving));
        assert!(moving.union(&handed).device_is_removed("old"));
    }

    #[test]
    fn a_device_missing_from_the_list_is_neither_active_nor_removed() {
        let list = DeviceListContents::from_parts(1, [entry("mac", 1, false)]);
        assert!(!list.device_is_active("phone"));
        assert!(!list.device_is_removed("phone"));
    }

    #[test]
    fn decoding_refuses_another_version_an_empty_device_and_a_long_name() {
        let good = DeviceListContents::from_parts(1, [entry("mac", 1, false)]);
        let encoded = good.encode().expect("encode");
        assert_eq!(DeviceListContents::decode(&encoded).expect("decode"), good);
        let mut other_version = good.clone();
        other_version.version = 2;
        let mut empty_id = good.clone();
        empty_id.devices[0].device_id = " ".to_string();
        let mut long_name = good.clone();
        long_name.devices[0].name = "x".repeat(DEVICE_NAME_MAX_CHARS + 1);
        for refused in [other_version, empty_id, long_name] {
            let bytes = serde_json::to_vec(&refused).expect("encode");
            assert!(DeviceListContents::decode(&bytes).is_err());
        }
        assert!(DeviceListContents::decode(
            br#"{"version":1,"generation":1,"devices":[],"extra":1}"#
        )
        .is_err());
    }
}
