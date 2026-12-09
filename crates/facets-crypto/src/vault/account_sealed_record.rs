use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use zeroize::Zeroizing;

use super::secrets::{LocalRootDerivation, LocalRootSecret};

pub const ACCOUNT_SEALED_RECORD_VERSION: u8 = 1;
pub const ACCOUNT_SEALED_RECORD_BUCKET_BYTES: usize = 4096;
pub const ACCOUNT_SEALED_RECORD_MAX_PLAINTEXT_BYTES: usize = 1024 * 1024;
const ACCOUNT_SEALED_RECORD_NONCE_BYTES: usize = 12;
const ACCOUNT_SEALED_RECORD_LENGTH_BYTES: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSealedRecordKind {
    SpaceDirectory,
    QuickThoughts,
    DeviceList,
    TrustDecisions,
    Invites,
    Profile,
    Notices,
}

impl AccountSealedRecordKind {
    pub const ALL: [Self; 7] = [
        Self::SpaceDirectory,
        Self::QuickThoughts,
        Self::DeviceList,
        Self::TrustDecisions,
        Self::Invites,
        Self::Profile,
        Self::Notices,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::SpaceDirectory => "space-directory",
            Self::QuickThoughts => "quick-thoughts",
            Self::DeviceList => "device-list",
            Self::TrustDecisions => "trust-decisions",
            Self::Invites => "invites",
            Self::Profile => "profile",
            Self::Notices => "notices",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.slug() == slug)
    }

    fn derivation(self) -> LocalRootDerivation {
        match self {
            Self::SpaceDirectory => LocalRootDerivation::SpaceDirectoryKey,
            Self::QuickThoughts => LocalRootDerivation::QuickThoughtsKey,
            Self::DeviceList => LocalRootDerivation::DeviceListKey,
            Self::TrustDecisions => LocalRootDerivation::TrustDecisionsKey,
            Self::Invites => LocalRootDerivation::AccountInvitesKey,
            Self::Profile => LocalRootDerivation::ProfileKey,
            Self::Notices => LocalRootDerivation::NoticesKey,
        }
    }

    fn aad_domain(self) -> &'static [u8] {
        match self {
            Self::SpaceDirectory => b"facets-space-directory-v1",
            Self::QuickThoughts => b"facets-quick-thoughts-v1",
            Self::DeviceList => b"facets-device-list-v1",
            Self::TrustDecisions => b"facets-trust-decisions-v1",
            Self::Invites => b"facets-account-invites-v1",
            Self::Profile => b"facets-profile-v1",
            Self::Notices => b"facets-notices-v1",
        }
    }
}

const PROFILE_SEAL_INFO: &[u8] = b"facets-profile-seal-v1";
const PROFILE_LOCATOR_INFO: &[u8] = b"facets-profile-locator-v1";
const PROFILE_SIGNATURE_DOMAIN: &[u8] = b"facets-profile-signature-v1";
const PROFILE_SIGNATURE_BYTES: usize = 64;
pub const PROFILE_KEY_BYTES: usize = 32;

pub struct ProfileKey(Zeroizing<[u8; PROFILE_KEY_BYTES]>);

impl ProfileKey {
    pub fn of_account(local_root: &LocalRootSecret) -> Self {
        Self(local_root.derive(LocalRootDerivation::ProfileKey))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, std::array::TryFromSliceError> {
        bytes.try_into().map(|key| Self(Zeroizing::new(key)))
    }

    pub fn bytes(&self) -> &[u8] {
        self.0.as_slice()
    }

    pub fn locator(&self) -> String {
        base64::Engine::encode(
            &base64::engine::general_purpose::URL_SAFE_NO_PAD,
            crate::digest::hkdf_sha256_32(None, self.0.as_slice(), PROFILE_LOCATOR_INFO).as_slice(),
        )
    }

    fn seal_key(&self) -> Zeroizing<[u8; 32]> {
        crate::digest::hkdf_sha256_32(None, self.0.as_slice(), PROFILE_SEAL_INFO)
    }
}

pub fn account_sealed_record_locator(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
) -> Option<String> {
    (kind == AccountSealedRecordKind::Profile).then(|| ProfileKey::of_account(local_root).locator())
}

pub struct OpenedProfileRecord {
    revision: u64,
    signed: Zeroizing<Vec<u8>>,
}

impl OpenedProfileRecord {
    pub fn unverified_contents(&self) -> &[u8] {
        &self.signed[PROFILE_SIGNATURE_BYTES..]
    }

    pub fn verified_contents(
        &self,
        account_binding_public_key: &[u8],
    ) -> Result<&[u8], AccountSealedRecordError> {
        let (signature, contents) = self.signed.split_at(PROFILE_SIGNATURE_BYTES);
        crate::identity::account_binding::verify_account_binding_payload_signature(
            account_binding_public_key,
            &profile_signed_bytes(self.revision, contents),
            signature,
        )
        .map_err(AccountSealedRecordError::SignatureInvalid)?;
        Ok(contents)
    }
}

pub fn open_profile_record(
    profile_key: &ProfileKey,
    revision: u64,
    sealed: &[u8],
) -> Result<OpenedProfileRecord, AccountSealedRecordError> {
    let signed = open_with_key(
        &profile_key.seal_key(),
        AccountSealedRecordKind::Profile,
        revision,
        sealed,
    )?;
    if signed.len() < PROFILE_SIGNATURE_BYTES {
        return Err(AccountSealedRecordError::Malformed);
    }
    Ok(OpenedProfileRecord { revision, signed })
}

fn profile_signed_bytes(revision: u64, contents: &[u8]) -> Vec<u8> {
    let mut signed = PROFILE_SIGNATURE_DOMAIN.to_vec();
    signed.extend_from_slice(&revision.to_be_bytes());
    signed.extend_from_slice(contents);
    signed
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountSealedRecordError {
    TooLarge,
    Malformed,
    OpenRefused,
    SignatureInvalid(crate::RecoveryProofArtifactVerificationError),
}

impl From<std::num::TryFromIntError> for AccountSealedRecordError {
    fn from(_: std::num::TryFromIntError) -> Self {
        Self::TooLarge
    }
}

fn record_key(local_root: &LocalRootSecret, kind: AccountSealedRecordKind) -> Zeroizing<[u8; 32]> {
    match kind {
        AccountSealedRecordKind::Profile => ProfileKey::of_account(local_root).seal_key(),
        kind => local_root.derive(kind.derivation()),
    }
}

fn account_sealed_record_aad(kind: AccountSealedRecordKind, revision: u64) -> Vec<u8> {
    let mut aad = kind.aad_domain().to_vec();
    aad.push(ACCOUNT_SEALED_RECORD_VERSION);
    aad.extend_from_slice(&revision.to_be_bytes());
    aad
}

const ACCOUNT_SEALED_RECORD_CLIENT_MUTATION_KEY_INFO: &[u8] =
    b"facets-account-sealed-record-client-mutation-key-v2";

pub fn account_sealed_record_client_mutation_id(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
    expected_revision: u64,
    plaintext: &[u8],
) -> String {
    let key = crate::digest::hkdf_sha256_32(
        None,
        record_key(local_root, kind).as_slice(),
        ACCOUNT_SEALED_RECORD_CLIENT_MUTATION_KEY_INFO,
    );
    let mut message = Zeroizing::new(Vec::with_capacity(8 + plaintext.len()));
    message.extend_from_slice(&expected_revision.to_be_bytes());
    message.extend_from_slice(plaintext);
    let label = crate::digest::hkdf_sha256_32(Some(key.as_slice()), &message, kind.aad_domain());
    format!("{}:{}", kind.slug(), crate::digest::lowercase_hex(&label))
}

pub fn account_sealed_record_padded_len(plaintext_len: usize) -> usize {
    (ACCOUNT_SEALED_RECORD_LENGTH_BYTES + plaintext_len)
        .div_ceil(ACCOUNT_SEALED_RECORD_BUCKET_BYTES)
        * ACCOUNT_SEALED_RECORD_BUCKET_BYTES
}

pub fn seal_account_record(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
    revision: u64,
    plaintext: &[u8],
) -> Result<Vec<u8>, AccountSealedRecordError> {
    if kind != AccountSealedRecordKind::Profile {
        return seal_with_key(&record_key(local_root, kind), kind, revision, plaintext);
    }
    let mut signed = Zeroizing::new(
        crate::identity::account_binding::sign_account_binding_payload_bytes(
            local_root,
            &profile_signed_bytes(revision, plaintext),
        ),
    );
    signed.extend_from_slice(plaintext);
    seal_with_key(&record_key(local_root, kind), kind, revision, &signed)
}

fn seal_with_key(
    key: &[u8; 32],
    kind: AccountSealedRecordKind,
    revision: u64,
    plaintext: &[u8],
) -> Result<Vec<u8>, AccountSealedRecordError> {
    if plaintext.len() > ACCOUNT_SEALED_RECORD_MAX_PLAINTEXT_BYTES {
        return Err(AccountSealedRecordError::TooLarge);
    }
    let length = u32::try_from(plaintext.len()).map_err(AccountSealedRecordError::from)?;
    let mut padded = Zeroizing::new(Vec::with_capacity(account_sealed_record_padded_len(
        plaintext.len(),
    )));
    padded.extend_from_slice(&length.to_be_bytes());
    padded.extend_from_slice(plaintext);
    padded.resize(account_sealed_record_padded_len(plaintext.len()), 0);
    let mut nonce = [0_u8; ACCOUNT_SEALED_RECORD_NONCE_BYTES];
    facets_clock_entropy::fill_bytes(&mut nonce);
    let ciphertext = Aes256Gcm::new(key.into())
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: padded.as_slice(),
                aad: &account_sealed_record_aad(kind, revision),
            },
        )
        .map_err(|aes_gcm::aead::Error| AccountSealedRecordError::Malformed)?;
    let mut sealed = ciphertext;
    sealed.splice(
        0..0,
        std::iter::once(ACCOUNT_SEALED_RECORD_VERSION).chain(nonce),
    );
    Ok(sealed)
}

pub fn open_account_record(
    local_root: &LocalRootSecret,
    kind: AccountSealedRecordKind,
    revision: u64,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, AccountSealedRecordError> {
    if kind != AccountSealedRecordKind::Profile {
        return open_with_key(&record_key(local_root, kind), kind, revision, sealed);
    }
    let opened = open_profile_record(&ProfileKey::of_account(local_root), revision, sealed)?;
    let contents = opened.verified_contents(
        &crate::identity::account_binding::account_binding_public_key_bytes(local_root),
    )?;
    Ok(Zeroizing::new(contents.to_vec()))
}

fn open_with_key(
    key: &[u8; 32],
    kind: AccountSealedRecordKind,
    revision: u64,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, AccountSealedRecordError> {
    if sealed.len() < 1 + ACCOUNT_SEALED_RECORD_NONCE_BYTES
        || sealed[0] != ACCOUNT_SEALED_RECORD_VERSION
    {
        return Err(AccountSealedRecordError::Malformed);
    }
    let (nonce, ciphertext) = sealed[1..].split_at(ACCOUNT_SEALED_RECORD_NONCE_BYTES);
    let padded = Zeroizing::new(
        Aes256Gcm::new(key.into())
            .decrypt(
                Nonce::from_slice(nonce),
                Payload {
                    msg: ciphertext,
                    aad: &account_sealed_record_aad(kind, revision),
                },
            )
            .map_err(|aes_gcm::aead::Error| AccountSealedRecordError::OpenRefused)?,
    );
    if padded.len() < ACCOUNT_SEALED_RECORD_LENGTH_BYTES
        || padded.len() % ACCOUNT_SEALED_RECORD_BUCKET_BYTES != 0
    {
        return Err(AccountSealedRecordError::Malformed);
    }
    let (length, rest) = padded.split_at(ACCOUNT_SEALED_RECORD_LENGTH_BYTES);
    let length = u32::from_be_bytes(
        *length
            .as_array::<ACCOUNT_SEALED_RECORD_LENGTH_BYTES>()
            .ok_or(AccountSealedRecordError::Malformed)?,
    ) as usize;
    if length > rest.len()
        || account_sealed_record_padded_len(length) != padded.len()
        || rest[length..].iter().any(|byte| *byte != 0)
    {
        return Err(AccountSealedRecordError::Malformed);
    }
    Ok(Zeroizing::new(rest[..length].to_vec()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [AccountSealedRecordKind; 7] = AccountSealedRecordKind::ALL;

    fn root(byte: u8) -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![byte; 32]).expect("root")
    }

    #[test]
    fn a_store_retried_with_the_same_contents_reuses_its_mutation_id_and_nothing_else_does() {
        let id = |root_byte, kind, revision, plaintext: &[u8]| {
            account_sealed_record_client_mutation_id(&root(root_byte), kind, revision, plaintext)
        };
        let label = id(7, AccountSealedRecordKind::DeviceList, 4, b"contents");
        assert_eq!(
            label,
            id(7, AccountSealedRecordKind::DeviceList, 4, b"contents")
        );
        for other in [
            id(8, AccountSealedRecordKind::DeviceList, 4, b"contents"),
            id(7, AccountSealedRecordKind::QuickThoughts, 4, b"contents"),
            id(7, AccountSealedRecordKind::DeviceList, 5, b"contents"),
            id(7, AccountSealedRecordKind::DeviceList, 4, b"contents."),
        ] {
            assert_ne!(label, other);
        }
        assert!(crate::ClientMutationId::parse(&label).is_ok());
    }

    #[test]
    fn a_sealed_record_opens_to_its_plaintext_and_its_size_is_bucketed() {
        let root = root(3);
        for kind in KINDS {
            let signature = if kind == AccountSealedRecordKind::Profile {
                64
            } else {
                0
            };
            for plaintext in [&b""[..], b"x", &[5_u8; 4092], &[5_u8; 4093]] {
                let sealed = seal_account_record(&root, kind, 7, plaintext).expect("seal");
                assert_eq!(
                    sealed.len(),
                    1 + ACCOUNT_SEALED_RECORD_NONCE_BYTES
                        + account_sealed_record_padded_len(signature + plaintext.len())
                        + 16
                );
                assert_eq!(
                    open_account_record(&root, kind, 7, &sealed)
                        .expect("open")
                        .as_slice(),
                    plaintext
                );
            }
        }
        assert_eq!(account_sealed_record_padded_len(0), 4096);
        assert_eq!(account_sealed_record_padded_len(4092), 4096);
        assert_eq!(account_sealed_record_padded_len(4093), 8192);
    }

    #[test]
    fn a_record_opens_only_as_its_own_kind_under_its_own_root_and_revision_and_unaltered() {
        for kind in KINDS {
            let sealed = seal_account_record(&root(3), kind, 7, b"record").expect("seal");
            let other_kind = KINDS
                .into_iter()
                .find(|candidate| *candidate != kind)
                .expect("two kinds");
            assert_eq!(
                open_account_record(&root(3), other_kind, 7, &sealed),
                Err(AccountSealedRecordError::OpenRefused)
            );
            assert_eq!(
                open_account_record(&root(4), kind, 7, &sealed),
                Err(AccountSealedRecordError::OpenRefused)
            );
            assert_eq!(
                open_account_record(&root(3), kind, 8, &sealed),
                Err(AccountSealedRecordError::OpenRefused)
            );
            let mut flipped = sealed.clone();
            let last = flipped.len() - 1;
            flipped[last] ^= 1;
            assert_eq!(
                open_account_record(&root(3), kind, 7, &flipped),
                Err(AccountSealedRecordError::OpenRefused)
            );
            assert_eq!(
                open_account_record(&root(3), kind, 7, &sealed[..10]),
                Err(AccountSealedRecordError::Malformed)
            );
            let mut wrong_version = sealed.clone();
            wrong_version[0] = 2;
            assert_eq!(
                open_account_record(&root(3), kind, 7, &wrong_version),
                Err(AccountSealedRecordError::Malformed)
            );
            assert_eq!(
                seal_account_record(
                    &root(3),
                    kind,
                    7,
                    &vec![0_u8; ACCOUNT_SEALED_RECORD_MAX_PLAINTEXT_BYTES + 1]
                ),
                Err(AccountSealedRecordError::TooLarge)
            );
        }
    }

    #[test]
    fn a_profile_key_comes_from_the_root_and_its_locator_names_nothing_else() {
        let key = ProfileKey::of_account(&root(3));
        assert_eq!(key.bytes(), ProfileKey::of_account(&root(3)).bytes());
        assert_ne!(key.bytes(), ProfileKey::of_account(&root(4)).bytes());
        assert_eq!(
            key.locator(),
            ProfileKey::from_bytes(key.bytes()).expect("key").locator()
        );
        assert_eq!(key.locator().len(), 43);
        assert_ne!(key.locator(), ProfileKey::of_account(&root(4)).locator());
        assert_eq!(
            account_sealed_record_locator(&root(3), AccountSealedRecordKind::Profile),
            Some(key.locator())
        );
        assert_eq!(
            account_sealed_record_locator(&root(3), AccountSealedRecordKind::DeviceList),
            None
        );
        assert!(ProfileKey::from_bytes(&[1; 31]).is_err());
        assert_eq!(
            crate::digest::lowercase_hex(&crate::digest::sha256(key.bytes())),
            "2ba217e03631eaa4f72c8ed388923b6bbe0e13d6a6a2a1393cc06b06ad38d658"
        );
        assert_eq!(key.locator(), "qas969JrDzrFHOfonv17KtZvqGsa4NOqtbY6gBqlwJA");
    }

    #[test]
    fn a_member_holding_the_profile_key_opens_it_and_only_its_owners_key_verifies_it() {
        let alice = root(3);
        let sealed = seal_account_record(&alice, AccountSealedRecordKind::Profile, 4, b"alice")
            .expect("seal");
        let key = ProfileKey::from_bytes(ProfileKey::of_account(&alice).bytes()).expect("key");
        let opened = open_profile_record(&key, 4, &sealed).expect("open");
        assert_eq!(opened.unverified_contents(), b"alice");
        let alice_key = crate::identity::account_binding::account_binding_public_key_bytes(&alice);
        let mallory_key =
            crate::identity::account_binding::account_binding_public_key_bytes(&root(9));
        assert_eq!(opened.verified_contents(&alice_key), Ok(&b"alice"[..]));
        assert_eq!(
            opened.verified_contents(&mallory_key).err(),
            Some(AccountSealedRecordError::SignatureInvalid(
                crate::RecoveryProofArtifactVerificationError::SignatureVerificationFailed
            ))
        );
        assert_eq!(
            open_profile_record(&key, 5, &sealed).err(),
            Some(AccountSealedRecordError::OpenRefused)
        );
        assert_eq!(
            open_profile_record(&ProfileKey::of_account(&root(9)), 4, &sealed).err(),
            Some(AccountSealedRecordError::OpenRefused)
        );
    }

    #[test]
    fn a_profile_forged_by_someone_holding_the_key_is_refused_by_its_owner_and_its_readers() {
        let alice = root(3);
        let key = ProfileKey::of_account(&alice);
        let mut signed = Zeroizing::new(
            crate::identity::account_binding::sign_account_binding_payload_bytes(
                &root(9),
                &profile_signed_bytes(4, b"forged"),
            ),
        );
        signed.extend_from_slice(b"forged");
        let forged = seal_with_key(
            &key.seal_key(),
            AccountSealedRecordKind::Profile,
            4,
            &signed,
        )
        .expect("seal");
        let alice_key = crate::identity::account_binding::account_binding_public_key_bytes(&alice);
        assert_eq!(
            open_profile_record(&key, 4, &forged)
                .expect("the key opens it")
                .verified_contents(&alice_key)
                .err(),
            Some(AccountSealedRecordError::SignatureInvalid(
                crate::RecoveryProofArtifactVerificationError::SignatureVerificationFailed
            ))
        );
        assert_eq!(
            open_account_record(&alice, AccountSealedRecordKind::Profile, 4, &forged).err(),
            Some(AccountSealedRecordError::SignatureInvalid(
                crate::RecoveryProofArtifactVerificationError::SignatureVerificationFailed
            ))
        );
        let short = seal_with_key(
            &key.seal_key(),
            AccountSealedRecordKind::Profile,
            4,
            &[1; 63],
        )
        .expect("seal");
        assert_eq!(
            open_profile_record(&key, 4, &short).err(),
            Some(AccountSealedRecordError::Malformed)
        );
    }
}
