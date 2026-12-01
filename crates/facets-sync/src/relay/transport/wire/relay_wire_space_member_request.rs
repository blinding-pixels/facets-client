use serde::{Deserialize, Serialize};

pub const RELAY_SPACE_MEMBER_HEADER: &str = "x-facets-space-member";
pub const RELAY_SPACE_DEVICE_HEADER: &str = "x-facets-space-device";
pub const RELAY_SPACE_SIGNATURE_HEADER: &str = "x-facets-space-signature";
pub const RELAY_SPACE_MEMBER_PUBLIC_KEY_HEADER: &str = "x-facets-space-member-public-key";
pub const SPACE_DEVICE_LABEL_PREFIX: &str = facets_crypto::SPACE_DEVICE_LABEL_PREFIX;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceMemberRequestSignature {
    pub member_key_id: String,
    pub device_label: String,
    #[serde(with = "crate::wire_byte_encoding::base64_bytes")]
    pub signature: Vec<u8>,
}

impl std::fmt::Debug for SpaceMemberRequestSignature {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpaceMemberRequestSignature")
            .field("member_key_id", &self.member_key_id)
            .field("device_label", &self.device_label)
            .finish_non_exhaustive()
    }
}

pub fn valid_space_device_label(label: &str) -> bool {
    label
        .strip_prefix(SPACE_DEVICE_LABEL_PREFIX)
        .is_some_and(|suffix| {
            suffix.len() == 32
                && suffix
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        })
}
