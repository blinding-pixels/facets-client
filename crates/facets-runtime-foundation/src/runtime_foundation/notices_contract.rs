use std::collections::BTreeMap;

use facets_store::AccountNotification;
use serde::{Deserialize, Serialize};

pub const NOTICES_CONTENTS_VERSION: u32 = 1;
pub const NOTICES_KEPT: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NoticesContents {
    pub version: u32,
    pub notices: Vec<AccountNotification>,
}

impl NoticesContents {
    pub fn syncs_to_every_device(notice: &AccountNotification) -> bool {
        notice.entity_kind.as_deref() == Some("space-invite")
            || notice.reason == "account-recovered"
    }

    pub fn from_notices(notices: impl IntoIterator<Item = AccountNotification>) -> Self {
        let mut by_id = BTreeMap::<String, AccountNotification>::new();
        for notice in notices.into_iter().filter(Self::syncs_to_every_device) {
            match by_id.get_mut(&notice.notification_id) {
                Some(known) => {
                    known.read_at = match (known.read_at.take(), notice.read_at) {
                        (Some(known), Some(other)) => Some(known.min(other)),
                        (known, other) => known.or(other),
                    };
                }
                None => {
                    by_id.insert(notice.notification_id.clone(), notice);
                }
            }
        }
        let mut notices = by_id.into_values().collect::<Vec<_>>();
        notices.sort_by(|a, b| {
            b.created_at
                .cmp(&a.created_at)
                .then_with(|| a.notification_id.cmp(&b.notification_id))
        });
        notices.truncate(NOTICES_KEPT);
        notices.sort_by(|a, b| a.notification_id.cmp(&b.notification_id));
        Self {
            version: NOTICES_CONTENTS_VERSION,
            notices,
        }
    }
}

impl Default for NoticesContents {
    fn default() -> Self {
        Self::from_notices([])
    }
}

impl super::account_sealed_record_contract::AccountRecordContents for NoticesContents {
    const KIND: facets_crypto::AccountSealedRecordKind =
        facets_crypto::AccountSealedRecordKind::Notices;

    fn union(&self, other: &Self) -> Self {
        Self::from_notices(self.notices.iter().chain(&other.notices).cloned())
    }

    fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let decoded: Self = serde_json::from_slice(bytes)?;
        if decoded.version != NOTICES_CONTENTS_VERSION {
            return Err(serde::de::Error::custom("unsupported notices version"));
        }
        Ok(Self::from_notices(decoded.notices))
    }
}
