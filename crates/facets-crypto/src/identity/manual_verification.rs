use crate::digest::{sha256, sha256_hex};
use bip39::Language;
use subtle::ConstantTimeEq;

pub const FACETS_MANUAL_VERIFICATION_FINGERPRINT_DOMAIN: &str = "facets.manual-verification.v1";
pub const FACETS_MANUAL_VERIFICATION_WORD_ALGORITHM_ID: &str =
    "facets.manual-verification.bip39-english-word-list.v1";
const DISPLAY_WORD_COUNT: usize = 12;
const WORD_INDEX_BITS: usize = 11;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualVerificationPartyKey {
    pub account_id: String,
    pub account_binding_public_key: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManualVerificationFingerprint {
    pub algorithm_id: &'static str,
    pub digest_sha256: [u8; 32],
    pub words: Vec<String>,
    pub checksum_word: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManualVerificationFingerprintError {
    InvalidParty,
    DuplicateParty,
}

pub fn derive_manual_verification_fingerprint(
    first: ManualVerificationPartyKey,
    second: ManualVerificationPartyKey,
) -> Result<ManualVerificationFingerprint, ManualVerificationFingerprintError> {
    if first.account_id.trim().is_empty()
        || second.account_id.trim().is_empty()
        || first.account_binding_public_key.is_empty()
        || second.account_binding_public_key.is_empty()
    {
        return Err(ManualVerificationFingerprintError::InvalidParty);
    }
    let mut parties = [
        CanonicalManualVerificationParty::from(first),
        CanonicalManualVerificationParty::from(second),
    ];
    if parties[0].account_id == parties[1].account_id && parties[0].key_hash == parties[1].key_hash
    {
        return Err(ManualVerificationFingerprintError::DuplicateParty);
    }
    parties.sort_by(|left, right| {
        left.account_id
            .cmp(&right.account_id)
            .then_with(|| left.key_hash.cmp(&right.key_hash))
    });
    let canonical = canonical_fingerprint_input(&parties);
    let digest = sha256(&canonical);
    let words = words_from_digest(&digest, 0, DISPLAY_WORD_COUNT);
    let checksum_word = words_from_digest(&digest, DISPLAY_WORD_COUNT * WORD_INDEX_BITS, 1)
        .into_iter()
        .next()
        .expect("checksum word count is one");
    Ok(ManualVerificationFingerprint {
        algorithm_id: FACETS_MANUAL_VERIFICATION_WORD_ALGORITHM_ID,
        digest_sha256: digest,
        words,
        checksum_word,
    })
}

pub const FACETS_MEMBER_RETURN_VERIFICATION_DOMAIN: &str = "facets.member-return-verification.v1";
pub const FACETS_MEMBER_RETURN_VERIFICATION_WORD_ALGORITHM_ID: &str =
    "facets.member-return-verification.bip39-english-word-list.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemberReturnVerificationInput<'a> {
    pub account_id: &'a str,
    pub account_binding_public_key: &'a [u8],
    pub device_id: &'a str,
    pub device_binding_id: &'a str,
    pub device_signing_public_key: &'a [u8],
}

pub fn derive_member_return_verification_words(
    input: MemberReturnVerificationInput<'_>,
) -> Result<Vec<String>, ManualVerificationFingerprintError> {
    let fields: [&[u8]; 5] = [
        input.account_id.as_bytes(),
        input.account_binding_public_key,
        input.device_id.as_bytes(),
        input.device_binding_id.as_bytes(),
        input.device_signing_public_key,
    ];
    if input.account_id.trim().is_empty()
        || input.device_id.trim().is_empty()
        || input.device_binding_id.trim().is_empty()
        || fields.iter().any(|field| field.is_empty())
    {
        return Err(ManualVerificationFingerprintError::InvalidParty);
    }
    let mut encoded = Vec::new();
    encoded.extend_from_slice(FACETS_MEMBER_RETURN_VERIFICATION_DOMAIN.as_bytes());
    encoded.push(0);
    for field in fields {
        let length =
            u32::try_from(field.len()).map_err(|std::num::TryFromIntError { .. }| {
                ManualVerificationFingerprintError::InvalidParty
            })?;
        encoded.extend_from_slice(&length.to_be_bytes());
        encoded.extend_from_slice(field);
    }
    Ok(words_from_digest(&sha256(&encoded), 0, DISPLAY_WORD_COUNT))
}

pub fn member_return_verification_words_match(expected: &[String], supplied: &str) -> bool {
    let supplied = supplied
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect::<Vec<_>>();
    if expected.len() != DISPLAY_WORD_COUNT || supplied.len() != expected.len() {
        return false;
    }
    let expected = expected.join(" ");
    let supplied = supplied.join(" ");
    expected.len() == supplied.len() && bool::from(expected.as_bytes().ct_eq(supplied.as_bytes()))
}

pub fn manual_verification_commit_challenge_sha256_hex(challenge_bytes: &[u8]) -> String {
    sha256_hex(challenge_bytes)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CanonicalManualVerificationParty {
    account_id: String,
    key_hash: [u8; 32],
}

impl From<ManualVerificationPartyKey> for CanonicalManualVerificationParty {
    fn from(value: ManualVerificationPartyKey) -> Self {
        Self {
            account_id: value.account_id,
            key_hash: sha256(&value.account_binding_public_key),
        }
    }
}

fn canonical_fingerprint_input(parties: &[CanonicalManualVerificationParty; 2]) -> Vec<u8> {
    let mut encoded = Vec::new();
    encoded.extend_from_slice(FACETS_MANUAL_VERIFICATION_FINGERPRINT_DOMAIN.as_bytes());
    encoded.push(0);
    encoded.extend_from_slice(&(parties.len() as u32).to_be_bytes());
    for party in parties {
        let account = party.account_id.as_bytes();
        encoded.extend_from_slice(&(account.len() as u32).to_be_bytes());
        encoded.extend_from_slice(account);
        encoded.extend_from_slice(&party.key_hash);
    }
    encoded
}

fn words_from_digest(digest: &[u8; 32], bit_offset: usize, word_count: usize) -> Vec<String> {
    let list = Language::English.word_list();
    (0..word_count)
        .map(|index| {
            let word_index = read_word_index(digest, bit_offset + index * WORD_INDEX_BITS);
            list[word_index].to_string()
        })
        .collect()
}

fn read_word_index(digest: &[u8; 32], bit_offset: usize) -> usize {
    let mut value = 0_u16;
    for bit in 0..WORD_INDEX_BITS {
        let absolute = bit_offset + bit;
        let byte = digest[absolute / 8];
        let shift = 7 - (absolute % 8);
        value = (value << 1) | u16::from((byte >> shift) & 1);
    }
    usize::from(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn party(account_id: &str, key: &[u8]) -> ManualVerificationPartyKey {
        ManualVerificationPartyKey {
            account_id: account_id.to_string(),
            account_binding_public_key: key.to_vec(),
        }
    }

    #[test]
    fn manual_verification_fingerprint_is_order_deterministic_and_stable() {
        let left = derive_manual_verification_fingerprint(
            party("account-a", b"account-a-binding-key"),
            party("account-b", b"account-b-binding-key"),
        )
        .expect("fingerprint should derive");
        let right = derive_manual_verification_fingerprint(
            party("account-b", b"account-b-binding-key"),
            party("account-a", b"account-a-binding-key"),
        )
        .expect("fingerprint should derive in reverse order");

        assert_eq!(left, right);
        assert_eq!(
            left.algorithm_id,
            FACETS_MANUAL_VERIFICATION_WORD_ALGORITHM_ID
        );
        assert_eq!(left.words.len(), DISPLAY_WORD_COUNT);
        assert!(!left.checksum_word.is_empty());
    }

    #[test]
    fn manual_verification_fingerprint_changes_on_substituted_key() {
        let pinned = derive_manual_verification_fingerprint(
            party("account-a", b"account-a-binding-key"),
            party("account-b", b"account-b-binding-key"),
        )
        .expect("fingerprint should derive");
        let substituted = derive_manual_verification_fingerprint(
            party("account-a", b"account-a-binding-key"),
            party("account-b", b"attacker-carried-key"),
        )
        .expect("fingerprint should derive");

        assert_ne!(pinned.digest_sha256, substituted.digest_sha256);
        assert_ne!(pinned.words, substituted.words);
    }

    #[test]
    fn manual_verification_fingerprint_has_golden_vector() {
        let fingerprint = derive_manual_verification_fingerprint(
            party("account-a", b"account-a-binding-key"),
            party("account-b", b"account-b-binding-key"),
        )
        .expect("fingerprint should derive");

        assert_eq!(
            hex_string(&fingerprint.digest_sha256),
            "06facd6c1b3ddcf802cd4cc65b428d87b1be743a5371712c55c2a6395835516b"
        );
        assert_eq!(
            fingerprint.words,
            vec![
                "alone".to_string(),
                "stool".to_string(),
                "force".to_string(),
                "cushion".to_string(),
                "tape".to_string(),
                "lab".to_string(),
                "arctic".to_string(),
                "praise".to_string(),
                "shock".to_string(),
                "sure".to_string(),
                "pet".to_string(),
                "author".to_string(),
            ]
        );
        assert_eq!(fingerprint.checksum_word, "brief");
    }

    fn member_return_input<'a>(signing_key: &'a [u8]) -> MemberReturnVerificationInput<'a> {
        MemberReturnVerificationInput {
            account_id: "account-a",
            account_binding_public_key: b"account-a-binding-key",
            device_id: "device-new",
            device_binding_id: "device-binding-new",
            device_signing_public_key: signing_key,
        }
    }

    #[test]
    fn member_return_words_have_golden_vector_and_bind_the_device_key() {
        let words = derive_member_return_verification_words(member_return_input(
            b"returning-device-signing-key",
        ))
        .expect("member return words should derive");
        assert_eq!(words.len(), DISPLAY_WORD_COUNT);
        assert_eq!(
            words,
            MEMBER_RETURN_GOLDEN_WORDS.map(str::to_string).to_vec()
        );

        let thief = derive_member_return_verification_words(member_return_input(
            b"thief-device-signing-key",
        ))
        .expect("member return words should derive");
        assert_ne!(words, thief);
        assert!(member_return_verification_words_match(
            &words,
            &format!("  {}  ", words.join("   ").to_ascii_uppercase())
        ));
        assert!(!member_return_verification_words_match(
            &words,
            &thief.join(" ")
        ));
        assert!(!member_return_verification_words_match(
            &words,
            &words[..11].join(" ")
        ));
        let mut reversed = words.clone();
        reversed.reverse();
        assert!(!member_return_verification_words_match(
            &words,
            &reversed.join(" ")
        ));
        assert_eq!(
            derive_member_return_verification_words(member_return_input(b"")),
            Err(ManualVerificationFingerprintError::InvalidParty)
        );
    }

    const MEMBER_RETURN_GOLDEN_WORDS: [&str; 12] = [
        "walk", "wash", "vibrant", "measure", "spy", "across", "eyebrow", "flavor", "approve",
        "train", "essence", "doctor",
    ];

    fn hex_string(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}
