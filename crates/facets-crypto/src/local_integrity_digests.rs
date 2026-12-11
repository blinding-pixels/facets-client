use crate::digest::{purpose_sha256_hasher, sha256_hex, Sha256Hasher};

pub fn store_migration_sql_sha256_hex(sql: &str) -> String {
    sha256_hex(sql.as_bytes())
}

pub fn account_picture_sha256_hex(bytes: &[u8]) -> String {
    sha256_hex(bytes)
}

pub fn windows_hello_gesture_message_sha256(message: &[u8]) -> [u8; 32] {
    crate::digest::sha256(message)
}

pub fn account_billing_key(clerk_user_id: &str, facets_account_id: &str) -> String {
    billing_key_text(account_billing_key_bytes(clerk_user_id, facets_account_id))
}

pub fn account_billing_key_bytes(clerk_user_id: &str, facets_account_id: &str) -> [u8; 16] {
    billing_key_bytes(&format!("{clerk_user_id}\0{facets_account_id}"))
}

pub fn paid_space_billing_key(
    clerk_user_id: &str,
    facets_space_id: &str,
    owner_facets_account_id: &str,
) -> String {
    billing_key_text(paid_space_billing_key_bytes(
        clerk_user_id,
        facets_space_id,
        owner_facets_account_id,
    ))
}

pub fn paid_space_billing_key_bytes(
    clerk_user_id: &str,
    facets_space_id: &str,
    owner_facets_account_id: &str,
) -> [u8; 16] {
    billing_key_bytes(&format!(
        "{clerk_user_id}\0{facets_space_id}\0{owner_facets_account_id}"
    ))
}

fn billing_key_bytes(fields: &str) -> [u8; 16] {
    let digest = crate::digest::sha256(fields.as_bytes());
    let mut key = [0_u8; 16];
    key.copy_from_slice(&digest[..16]);
    key[6] = (key[6] & 0x0f) | 0x80;
    key[8] = (key[8] & 0x3f) | 0x80;
    key
}

fn billing_key_text(key: [u8; 16]) -> String {
    let mut digest = [0_u8; 32];
    digest[..16].copy_from_slice(&key);
    let hex = crate::digest::lowercase_hex(&digest);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

const SPACE_STRUCTURE_CLIENT_MUTATION_DOMAIN_V1: &[u8] =
    b"facets-space-structure-client-mutation-v1";
const SPACE_INVITE_CLIENT_MUTATION_DOMAIN_V1: &[u8] = b"facets-space-invite-client-mutation-v1";
const HOME_ROLLUP_READ_MODEL_GENERATION_DOMAIN_V1: &[u8] =
    b"facets-home-rollup-read-model-generation-v1";
const ACCOUNT_RECOVERY_WRAP_CLIENT_MUTATION_DOMAIN_V1: &[u8] =
    b"facets-account-recovery-wrap-client-mutation-v1";
const ACCOUNT_RECOVERY_NOTICE_CLIENT_MUTATION_DOMAIN_V1: &[u8] =
    b"facets-account-recovery-notice-client-mutation-v1";
const CONFLICTING_CARRIER_NOTIFICATION_KEY_DOMAIN_V1: &[u8] =
    b"facets-conflicting-carrier-notification-key-v1";
const SHELL_MUTATION_REQUEST_DOMAIN_V1: &[u8] = b"facets-shell-mutation-request-v1";
const MEMBERSHIP_CLIENT_MUTATION_DOMAIN_V1: &[u8] = b"facets-membership-client-mutation-v1";
const PLATFORM_NOTIFICATION_TAG_DOMAIN_V1: &[u8] = b"facets-platform-notification-tag-v1";

pub fn membership_client_mutation_id(
    kind: &str,
    space_id: &str,
    base_epoch: u64,
    targets: &[&str],
) -> String {
    let mut sorted = targets.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut hasher = Sha256Hasher::default();
    hasher.update(MEMBERSHIP_CLIENT_MUTATION_DOMAIN_V1);
    for part in std::iter::once(kind)
        .chain(std::iter::once(space_id))
        .chain(sorted.iter().copied())
    {
        hasher.update(&(part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.update(&base_epoch.to_be_bytes());
    format!("{kind}:{}", hasher.finalize_hex())
}

fn domain_pair_sha256_hex(domain: &[u8], first: &str, second: &str) -> String {
    let mut hasher = Sha256Hasher::default();
    hasher.update(domain);
    hasher.update(first.as_bytes());
    hasher.update(second.as_bytes());
    hasher.finalize_hex()
}

pub fn conflicting_carrier_notification_key_sha256_hex(
    space_id: &str,
    author_device_id: &str,
    epoch: u64,
    lane_sequence: u64,
) -> String {
    let mut hasher = Sha256Hasher::default();
    hasher.update(CONFLICTING_CARRIER_NOTIFICATION_KEY_DOMAIN_V1);
    for part in [space_id, author_device_id] {
        hasher.update(&(part.len() as u64).to_be_bytes());
        hasher.update(part.as_bytes());
    }
    hasher.update(&epoch.to_be_bytes());
    hasher.update(&lane_sequence.to_be_bytes());
    hasher.finalize_hex()
}

pub fn space_structure_client_mutation_id_sha256_hex(
    domain: &str,
    client_mutation_id: &str,
) -> String {
    domain_pair_sha256_hex(
        SPACE_STRUCTURE_CLIENT_MUTATION_DOMAIN_V1,
        domain,
        client_mutation_id,
    )
}

pub fn space_invite_client_mutation_id_sha256_hex(client_mutation_id: &str) -> String {
    let mut hasher = Sha256Hasher::default();
    hasher.update(SPACE_INVITE_CLIENT_MUTATION_DOMAIN_V1);
    hasher.update(client_mutation_id.as_bytes());
    hasher.finalize_hex()
}

pub fn platform_notification_tag_sha256_hex(notification_id: &str) -> String {
    let mut hasher = Sha256Hasher::default();
    hasher.update(PLATFORM_NOTIFICATION_TAG_DOMAIN_V1);
    hasher.update(notification_id.as_bytes());
    hasher.finalize_hex()
}

pub fn shell_mutation_request_sha256_hex(mutation_kind: &str, request_content: &[u8]) -> String {
    let mut hasher = Sha256Hasher::default();
    hasher.update(SHELL_MUTATION_REQUEST_DOMAIN_V1);
    hasher.update(&(mutation_kind.len() as u64).to_be_bytes());
    hasher.update(mutation_kind.as_bytes());
    hasher.update(request_content);
    hasher.finalize_hex()
}

pub fn home_rollup_read_model_generation_sha256_hex(generation_fields: &[u8]) -> String {
    let mut hasher = Sha256Hasher::default();
    hasher.update(HOME_ROLLUP_READ_MODEL_GENERATION_DOMAIN_V1);
    hasher.update(generation_fields);
    hasher.finalize_hex()
}

pub fn account_recovery_wrap_client_mutation_id_sha256_hex(
    account_subject: &str,
    wrap_id: &str,
) -> String {
    domain_pair_sha256_hex(
        ACCOUNT_RECOVERY_WRAP_CLIENT_MUTATION_DOMAIN_V1,
        account_subject,
        wrap_id,
    )
}

pub fn account_recovery_notice_client_mutation_id_sha256_hex(
    account_subject: &str,
    binding_payload_base64: &str,
) -> String {
    domain_pair_sha256_hex(
        ACCOUNT_RECOVERY_NOTICE_CLIENT_MUTATION_DOMAIN_V1,
        account_subject,
        binding_payload_base64,
    )
}

purpose_sha256_hasher!(BridgeAuthorityFingerprintHasher);

#[cfg(test)]
mod membership_client_mutation_id_tests {
    use super::membership_client_mutation_id;

    #[test]
    fn the_same_change_on_any_device_gets_one_id_and_any_other_change_another() {
        let id = membership_client_mutation_id(
            "device-retirement",
            "space-a",
            7,
            &["label-b", "label-a"],
        );
        assert_eq!(
            id,
            "device-retirement:cfda7ed4ce2138ab9a6908e5dad8a9970186bbc2f5ed74cc14db0229eac9e348"
        );
        assert_eq!(
            id,
            membership_client_mutation_id(
                "device-retirement",
                "space-a",
                7,
                &["label-a", "label-b"]
            )
        );
        for other in [
            membership_client_mutation_id(
                "device-retirement",
                "space-a",
                8,
                &["label-a", "label-b"],
            ),
            membership_client_mutation_id(
                "device-retirement",
                "space-b",
                7,
                &["label-a", "label-b"],
            ),
            membership_client_mutation_id("device-retirement", "space-a", 7, &["label-a"]),
            membership_client_mutation_id("key-refresh", "space-a", 7, &["label-a", "label-b"]),
        ] {
            assert_ne!(id, other);
        }
        assert!(crate::ClientMutationId::parse(&id).is_ok());
    }
}
