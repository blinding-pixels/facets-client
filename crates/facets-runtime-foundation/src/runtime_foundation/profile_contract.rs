use serde::{Deserialize, Serialize};

use super::account_sealed_record_contract::AccountRecordContents;

pub const PROFILE_CONTENTS_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Stamped<T> {
    pub updated_at_unix_ms: u64,
    pub value: T,
}

impl<T> Stamped<T> {
    pub fn edit_after(held: Option<&Self>, now_unix_ms: u64, value: T) -> Self {
        Self {
            updated_at_unix_ms: held.map_or(now_unix_ms, |held| {
                now_unix_ms.max(held.updated_at_unix_ms.saturating_add(1))
            }),
            value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileName {
    pub first_name: String,
    pub last_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileIdentity {
    pub authority_generation: u64,
    pub assertion_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProfileContents {
    pub version: u32,
    pub name: Option<Stamped<ProfileName>>,
    pub picture: Option<Stamped<Option<String>>>,
    pub identity: Option<ProfileIdentity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wake_address: Option<Stamped<String>>,
}

impl Default for ProfileContents {
    fn default() -> Self {
        Self {
            version: PROFILE_CONTENTS_VERSION,
            name: None,
            picture: None,
            identity: None,
            wake_address: None,
        }
    }
}

impl ProfileContents {
    pub fn shown_name(
        &self,
        onboarded: (Option<String>, Option<String>),
    ) -> (Option<String>, Option<String>) {
        match &self.name {
            Some(name) => (
                Some(name.value.first_name.clone()),
                Some(name.value.last_name.clone()),
            ),
            None => onboarded,
        }
    }

    pub fn shown_picture(
        &self,
        local: Option<Vec<u8>>,
    ) -> Result<Option<Vec<u8>>, facets_store::StoreError> {
        match &self.picture {
            Some(picture) => picture
                .value
                .as_ref()
                .map(|jpeg| {
                    base64::Engine::decode(&base64::engine::general_purpose::STANDARD, jpeg)
                        .map_err(|_| facets_store::StoreError::InvalidLocalAccountState)
                })
                .transpose(),
            None => Ok(local),
        }
    }

    pub fn edit_held<S: facets_store::AccountRecordContentsStore + ?Sized>(
        store: &mut S,
        edit: impl FnOnce(&mut Self),
    ) -> Result<(), facets_store::StoreError> {
        let mut held = Self::load_held(store)?;
        edit(&mut held);
        held.save_held(store, true)
    }
}

impl AccountRecordContents for ProfileContents {
    const KIND: facets_crypto::AccountSealedRecordKind =
        facets_crypto::AccountSealedRecordKind::Profile;

    fn union(&self, other: &Self) -> Self {
        Self {
            version: PROFILE_CONTENTS_VERSION,
            name: self.name.clone().max(other.name.clone()),
            picture: self.picture.clone().max(other.picture.clone()),
            identity: self.identity.clone().max(other.identity.clone()),
            wake_address: self.wake_address.clone().max(other.wake_address.clone()),
        }
    }

    fn encode(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let decoded: Self = serde_json::from_slice(bytes)?;
        if decoded.version != PROFILE_CONTENTS_VERSION {
            return Err(serde::de::Error::custom("unsupported profile version"));
        }
        Ok(decoded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(first_name: &str, at: u64) -> ProfileContents {
        ProfileContents {
            name: Some(Stamped {
                updated_at_unix_ms: at,
                value: ProfileName {
                    first_name: first_name.to_string(),
                    last_name: String::new(),
                },
            }),
            ..ProfileContents::default()
        }
    }

    fn pictured(picture: Option<&str>, at: u64) -> ProfileContents {
        ProfileContents {
            picture: Some(Stamped {
                updated_at_unix_ms: at,
                value: picture.map(str::to_string),
            }),
            ..ProfileContents::default()
        }
    }

    #[test]
    fn a_name_edited_on_one_device_and_a_picture_on_another_both_survive_in_either_order() {
        let mac = named("Alice", 1).union(&named("Ally", 5));
        let phone = mac.union(&pictured(Some("cGhvdG8="), 3));
        let merged = phone.union(&mac);
        assert_eq!(merged, mac.union(&phone));
        assert_eq!(
            merged
                .name
                .as_ref()
                .map(|name| name.value.first_name.as_str()),
            Some("Ally")
        );
        assert_eq!(
            merged
                .picture
                .as_ref()
                .and_then(|picture| picture.value.as_deref()),
            Some("cGhvdG8=")
        );
    }

    #[test]
    fn a_later_removal_wins_over_an_earlier_picture_and_the_newest_identity_is_kept() {
        let removed = pictured(Some("b2xk"), 2).union(&pictured(None, 4));
        assert_eq!(removed.picture.map(|picture| picture.value), Some(None));
        let identity = |generation: u64| ProfileContents {
            identity: Some(ProfileIdentity {
                authority_generation: generation,
                assertion_base64: format!("assertion-{generation}"),
            }),
            ..ProfileContents::default()
        };
        assert_eq!(
            identity(3).union(&identity(2)),
            identity(2).union(&identity(3))
        );
        assert_eq!(
            identity(3)
                .union(&identity(2))
                .identity
                .map(|identity| identity.authority_generation),
            Some(3)
        );
        assert!(ProfileContents::decode(
            br#"{"version":2,"name":null,"picture":null,"identity":null}"#
        )
        .is_err());
    }
}
