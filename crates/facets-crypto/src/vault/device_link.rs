use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hpke_rs::{Hpke, HpkePrivateKey, HpkePublicKey, Mode};
use hpke_rs_crypto::types::{AeadAlgorithm, KdfAlgorithm, KemAlgorithm};
use hpke_rs_libcrux::HpkeLibcrux;
use zeroize::Zeroizing;

use super::recovery::{
    recovery_context, validate_recovery_metadata_binding, RECOVERY_PHRASE_PUBLIC_KEY_BYTES,
};
use super::secrets::LocalRootSecret;
use super::wrap_cipher::LOCAL_ROOT_LEN;
use super::{
    ProvisionedVaultWrap, UnwrappedVaultRoot, VaultDenialCategory, VaultProviderContext,
    VaultProviderFailure, VaultWrapMetadata, VaultWrapProvider, VaultWrapRequest, WrappedLocalRoot,
};

const DEVICE_LINK_CODE_BYTES: usize = 64;
const DEVICE_LINK_KEY_BYTES: usize = 32;
const DEVICE_LINK_ENC_BYTES: usize = 32;
const DEVICE_LINK_PAYLOAD_VERSION: u8 = 3;
const DEVICE_LINK_IDENTIFIER_MAX_BYTES: usize = 256;
const DEVICE_LINK_CLERK_KEY_MAX_BYTES: usize = 4 * 1024;
pub const DEVICE_LINK_CLERK_KEYS_MAX: usize = 64;
const DEVICE_LINK_COUNTERSIGNATURE_MAX_BYTES: usize = 16 * 1024;
const DEVICE_LINK_PSK_ID: &[u8] = b"facets-device-link-v1";
const DEVICE_LINK_MAILBOX_DOMAIN: &[u8] = b"facets-device-link-mailbox-v1";
const DEVICE_LINK_PAYLOAD_INFO: &[u8] = b"facets-device-link-payload-v1";
const DEVICE_LINK_REPLY_INFO: &[u8] = b"facets-device-link-reply-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceLinkError {
    Malformed,
    OpenRefused,
    EntropyUnavailable,
}

impl DeviceLinkError {
    fn refused(error: hpke_rs::HpkeError) -> Self {
        drop(error);
        Self::OpenRefused
    }

    fn entropy(error: hpke_rs::HpkeError) -> Self {
        drop(error);
        Self::EntropyUnavailable
    }
}

macro_rules! malformed_from {
    ($($source:ty),*) => {$(
        impl From<$source> for DeviceLinkError {
            fn from(_malformed: $source) -> Self {
                Self::Malformed
            }
        }
    )*};
}

malformed_from!(
    base64::DecodeError,
    data_encoding::DecodeError,
    std::array::TryFromSliceError,
    std::str::Utf8Error,
    std::num::TryFromIntError,
    super::VaultProviderFailure
);

pub struct DeviceLinkCode {
    public_key: [u8; DEVICE_LINK_KEY_BYTES],
    secret: Zeroizing<[u8; DEVICE_LINK_KEY_BYTES]>,
}

pub struct DeviceLinkKeys {
    private_key: HpkePrivateKey,
    code: DeviceLinkCode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceLinkClerkKey {
    pub entry_id: String,
    pub issuer_url: String,
    pub jwks_snapshot_bytes: Vec<u8>,
    pub trusted_jwks_bytes: Vec<u8>,
    pub captured_at_unix_ms: u64,
}

pub struct DeviceLinkAccount {
    pub facets_account_id: String,
    pub vault_id: String,
    pub account_authority_generation: u64,
    pub clerk_key_history: Vec<DeviceLinkClerkKey>,
    pub phrase_public_key: [u8; RECOVERY_PHRASE_PUBLIC_KEY_BYTES],
    pub recovery_wrap: DeviceLinkRecoveryWrap,
    pub countersignature: Option<DeviceLinkCountersignature>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceLinkCountersignature {
    pub link_challenge_id: String,
    pub clerk_subject_id: String,
    pub authority_generation: u64,
    pub issued_at_unix_ms: u64,
    pub compact_jws_token: String,
}

impl std::fmt::Debug for DeviceLinkCountersignature {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeviceLinkCountersignature")
            .field("authority_generation", &self.authority_generation)
            .finish_non_exhaustive()
    }
}

pub struct DeviceLinkGrant(Zeroizing<[u8; DEVICE_LINK_KEY_BYTES]>);

impl DeviceLinkGrant {
    pub fn generate() -> Result<Self, DeviceLinkError> {
        let mut grant = Zeroizing::new([0_u8; DEVICE_LINK_KEY_BYTES]);
        if facets_clock_entropy::try_fill_bytes(grant.as_mut()).is_err() {
            return Err(DeviceLinkError::EntropyUnavailable);
        }
        Ok(Self(grant))
    }

    pub fn from_text(text: &str) -> Result<Self, DeviceLinkError> {
        let decoded = Zeroizing::new(URL_SAFE_NO_PAD.decode(text)?);
        Ok(Self(Zeroizing::new(decoded.as_slice().try_into()?)))
    }

    pub fn to_text(&self) -> Zeroizing<String> {
        Zeroizing::new(URL_SAFE_NO_PAD.encode(self.0.as_ref()))
    }

    pub fn sha256(&self) -> String {
        URL_SAFE_NO_PAD.encode(crate::digest::sha256(self.0.as_ref()))
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct DeviceLinkRecoveryWrap {
    pub wrap_id: String,
    pub root_generation: u64,
    pub wrapped_root: Vec<u8>,
    pub recovery_root_binding_mac: Vec<u8>,
    pub public_metadata_json: String,
}

impl std::fmt::Debug for DeviceLinkRecoveryWrap {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DeviceLinkRecoveryWrap")
            .field("wrap_id", &self.wrap_id)
            .field("root_generation", &self.root_generation)
            .field("wrapped_root", &"[redacted]")
            .field("recovery_root_binding_mac", &"[redacted]")
            .finish_non_exhaustive()
    }
}

pub struct DeviceLinkPayload {
    pub account: DeviceLinkAccount,
    pub local_root: LocalRootSecret,
    pub grant: DeviceLinkGrant,
}

fn device_link_hpke() -> Hpke<HpkeLibcrux> {
    Hpke::new(
        Mode::Psk,
        KemAlgorithm::DhKem25519,
        KdfAlgorithm::HkdfSha256,
        AeadAlgorithm::ChaCha20Poly1305,
    )
}

fn check_byte(code: &[u8]) -> u8 {
    crate::digest::sha256(code)[0]
}

impl DeviceLinkCode {
    pub fn to_bytes(&self) -> Zeroizing<[u8; DEVICE_LINK_CODE_BYTES]> {
        let mut bytes = Zeroizing::new([0_u8; DEVICE_LINK_CODE_BYTES]);
        bytes[..DEVICE_LINK_KEY_BYTES].copy_from_slice(&self.public_key);
        bytes[DEVICE_LINK_KEY_BYTES..].copy_from_slice(self.secret.as_ref());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DeviceLinkError> {
        if bytes.len() != DEVICE_LINK_CODE_BYTES {
            return Err(DeviceLinkError::Malformed);
        }
        let mut public_key = [0_u8; DEVICE_LINK_KEY_BYTES];
        public_key.copy_from_slice(&bytes[..DEVICE_LINK_KEY_BYTES]);
        let mut secret = Zeroizing::new([0_u8; DEVICE_LINK_KEY_BYTES]);
        secret.copy_from_slice(&bytes[DEVICE_LINK_KEY_BYTES..]);
        Ok(Self { public_key, secret })
    }

    pub fn to_text(&self) -> Zeroizing<String> {
        let mut bytes = Zeroizing::new(self.to_bytes().to_vec());
        let check = check_byte(&bytes);
        bytes.push(check);
        let encoded = Zeroizing::new(data_encoding::BASE32_NOPAD.encode(&bytes));
        Zeroizing::new(
            encoded
                .as_bytes()
                .chunks(4)
                .map(|group| std::str::from_utf8(group).unwrap_or_default())
                .collect::<Vec<_>>()
                .join("-"),
        )
    }

    pub fn from_text(text: &str) -> Result<Self, DeviceLinkError> {
        let compact = Zeroizing::new(
            text.chars()
                .filter(|character| !character.is_whitespace() && *character != '-')
                .map(|character| character.to_ascii_uppercase())
                .collect::<String>(),
        );
        let decoded = Zeroizing::new(data_encoding::BASE32_NOPAD.decode(compact.as_bytes())?);
        let Some((check, code)) = decoded.split_last() else {
            return Err(DeviceLinkError::Malformed);
        };
        if check_byte(code) != *check {
            return Err(DeviceLinkError::Malformed);
        }
        Self::from_bytes(code)
    }

    pub fn mailbox_address(&self) -> String {
        let derived =
            crate::digest::hkdf_sha256_32(None, self.secret.as_ref(), DEVICE_LINK_MAILBOX_DOMAIN);
        URL_SAFE_NO_PAD.encode(&derived[..16])
    }

    fn seal(&self, info: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, DeviceLinkError> {
        let (enc, ciphertext) = device_link_hpke()
            .seal(
                &HpkePublicKey::new(self.public_key.to_vec()),
                info,
                self.mailbox_address().as_bytes(),
                plaintext,
                Some(self.secret.as_ref()),
                Some(DEVICE_LINK_PSK_ID),
                None,
            )
            .map_err(DeviceLinkError::entropy)?;
        Ok([enc, ciphertext].concat())
    }

    pub fn seal_payload(
        &self,
        local_root: &LocalRootSecret,
        account: &DeviceLinkAccount,
        grant: &DeviceLinkGrant,
    ) -> Result<Vec<u8>, DeviceLinkError> {
        self.seal(
            DEVICE_LINK_PAYLOAD_INFO,
            &encode_payload(local_root, account, grant)?,
        )
    }

    pub fn seal_reply(&self, answering: &DeviceLinkKeys) -> Result<Vec<u8>, DeviceLinkError> {
        self.seal(DEVICE_LINK_REPLY_INFO, &answering.code.public_key)
    }

    fn answered_by(&self, public_key: [u8; DEVICE_LINK_KEY_BYTES]) -> Self {
        Self {
            public_key,
            secret: self.secret.clone(),
        }
    }
}

impl DeviceLinkKeys {
    pub fn generate() -> Result<Self, DeviceLinkError> {
        let mut secret = Zeroizing::new([0_u8; DEVICE_LINK_KEY_BYTES]);
        if facets_clock_entropy::try_fill_bytes(secret.as_mut()).is_err() {
            return Err(DeviceLinkError::EntropyUnavailable);
        }
        Self::with_secret(secret)
    }

    pub fn answering(code: &DeviceLinkCode) -> Result<Self, DeviceLinkError> {
        Self::with_secret(code.secret.clone())
    }

    fn with_secret(
        secret: Zeroizing<[u8; DEVICE_LINK_KEY_BYTES]>,
    ) -> Result<Self, DeviceLinkError> {
        let (private_key, public_key) = device_link_hpke()
            .generate_key_pair()
            .map_err(DeviceLinkError::entropy)?
            .into_keys();
        let public_key = <[u8; DEVICE_LINK_KEY_BYTES]>::try_from(public_key.as_slice())?;
        Ok(Self {
            private_key,
            code: DeviceLinkCode { public_key, secret },
        })
    }

    pub fn code(&self) -> &DeviceLinkCode {
        &self.code
    }

    fn open(&self, info: &[u8], sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, DeviceLinkError> {
        if sealed.len() < DEVICE_LINK_ENC_BYTES {
            return Err(DeviceLinkError::Malformed);
        }
        let (enc, ciphertext) = sealed.split_at(DEVICE_LINK_ENC_BYTES);
        device_link_hpke()
            .open(
                enc,
                &self.private_key,
                info,
                self.code.mailbox_address().as_bytes(),
                ciphertext,
                Some(self.code.secret.as_ref()),
                Some(DEVICE_LINK_PSK_ID),
                None,
            )
            .map(Zeroizing::new)
            .map_err(DeviceLinkError::refused)
    }

    pub fn open_payload(&self, sealed: &[u8]) -> Result<DeviceLinkPayload, DeviceLinkError> {
        DeviceLinkPayload::decode(&self.open(DEVICE_LINK_PAYLOAD_INFO, sealed)?)
    }

    pub fn open_reply(&self, sealed: &[u8]) -> Result<DeviceLinkCode, DeviceLinkError> {
        let opened = self.open(DEVICE_LINK_REPLY_INFO, sealed)?;
        let (public_key, rest) = take_array::<DEVICE_LINK_KEY_BYTES>(&opened)?;
        if !rest.is_empty() {
            return Err(DeviceLinkError::Malformed);
        }
        Ok(self.code.answered_by(public_key))
    }
}

impl DeviceLinkPayload {
    pub fn decode(bytes: &[u8]) -> Result<Self, DeviceLinkError> {
        let (&version, rest) = bytes.split_first().ok_or(DeviceLinkError::Malformed)?;
        if version != DEVICE_LINK_PAYLOAD_VERSION {
            return Err(DeviceLinkError::Malformed);
        }
        let (facets_account_id, rest) = take_identifier(rest)?;
        let (vault_id, rest) = take_identifier(rest)?;
        let (generation, rest) = take_array::<8>(rest)?;
        let account_authority_generation = u64::from_be_bytes(generation);
        if account_authority_generation == 0 {
            return Err(DeviceLinkError::Malformed);
        }
        if rest.len() < LOCAL_ROOT_LEN {
            return Err(DeviceLinkError::Malformed);
        }
        let (root, rest) = rest.split_at(LOCAL_ROOT_LEN);
        let local_root = LocalRootSecret::from_bytes(root.to_vec())?;
        let (count, mut rest) = take_array::<2>(rest)?;
        let count = usize::from(u16::from_be_bytes(count));
        if count > DEVICE_LINK_CLERK_KEYS_MAX {
            return Err(DeviceLinkError::Malformed);
        }
        let mut clerk_key_history = Vec::with_capacity(count);
        for _ in 0..count {
            let (entry_id, after) = take_identifier(rest)?;
            let (issuer_url, after) = take_identifier(after)?;
            let (jwks_snapshot_bytes, after) = take_blob(after)?;
            let (trusted_jwks_bytes, after) = take_blob(after)?;
            let (captured_at, after) = take_array::<8>(after)?;
            clerk_key_history.push(DeviceLinkClerkKey {
                entry_id,
                issuer_url,
                jwks_snapshot_bytes,
                trusted_jwks_bytes,
                captured_at_unix_ms: u64::from_be_bytes(captured_at),
            });
            rest = after;
        }
        let (phrase_public_key, rest) = take_array::<RECOVERY_PHRASE_PUBLIC_KEY_BYTES>(rest)?;
        let (wrap_id, rest) = take_identifier(rest)?;
        let (root_generation, rest) = take_array::<8>(rest)?;
        let (wrapped_root, rest) = take_blob(rest)?;
        let (recovery_root_binding_mac, rest) = take_blob(rest)?;
        let (public_metadata_json, rest) = take_blob(rest)?;
        let recovery_wrap = DeviceLinkRecoveryWrap {
            wrap_id,
            root_generation: u64::from_be_bytes(root_generation),
            wrapped_root,
            recovery_root_binding_mac,
            public_metadata_json: std::str::from_utf8(&public_metadata_json)?.to_owned(),
        };
        let (grant, rest) = take_array::<DEVICE_LINK_KEY_BYTES>(rest)?;
        let (countersignature, rest) = match rest.split_first() {
            Some((0, rest)) => (None, rest),
            Some((1, rest)) => {
                let (link_challenge_id, rest) = take_identifier(rest)?;
                let (clerk_subject_id, rest) = take_identifier(rest)?;
                let (authority_generation, rest) = take_array::<8>(rest)?;
                let (issued_at, rest) = take_array::<8>(rest)?;
                let (token, rest) = take_bounded(rest, DEVICE_LINK_COUNTERSIGNATURE_MAX_BYTES)?;
                let countersignature = DeviceLinkCountersignature {
                    link_challenge_id,
                    clerk_subject_id,
                    authority_generation: u64::from_be_bytes(authority_generation),
                    issued_at_unix_ms: u64::from_be_bytes(issued_at),
                    compact_jws_token: std::str::from_utf8(token)?.to_owned(),
                };
                (Some(countersignature), rest)
            }
            _ => return Err(DeviceLinkError::Malformed),
        };
        if !rest.is_empty() {
            return Err(DeviceLinkError::Malformed);
        }
        Ok(Self {
            account: DeviceLinkAccount {
                facets_account_id,
                vault_id,
                account_authority_generation,
                clerk_key_history,
                phrase_public_key,
                recovery_wrap,
                countersignature,
            },
            local_root,
            grant: DeviceLinkGrant(Zeroizing::new(grant)),
        })
    }
}

fn encode_payload(
    local_root: &LocalRootSecret,
    account: &DeviceLinkAccount,
    grant: &DeviceLinkGrant,
) -> Result<Zeroizing<Vec<u8>>, DeviceLinkError> {
    let root = local_root.expose_bytes();
    let identifier_fits =
        |value: &str| !value.is_empty() && value.len() <= DEVICE_LINK_IDENTIFIER_MAX_BYTES;
    let blob_fits =
        |value: &[u8]| !value.is_empty() && value.len() <= DEVICE_LINK_CLERK_KEY_MAX_BYTES;
    if root.len() != LOCAL_ROOT_LEN
        || account.account_authority_generation == 0
        || !identifier_fits(&account.facets_account_id)
        || !identifier_fits(&account.vault_id)
        || !identifier_fits(&account.recovery_wrap.wrap_id)
        || !blob_fits(&account.recovery_wrap.wrapped_root)
        || !blob_fits(&account.recovery_wrap.recovery_root_binding_mac)
        || !blob_fits(account.recovery_wrap.public_metadata_json.as_bytes())
        || account.clerk_key_history.len() > DEVICE_LINK_CLERK_KEYS_MAX
        || account.clerk_key_history.iter().any(|key| {
            !identifier_fits(&key.entry_id)
                || !identifier_fits(&key.issuer_url)
                || !blob_fits(&key.jwks_snapshot_bytes)
                || !blob_fits(&key.trusted_jwks_bytes)
        })
        || account
            .countersignature
            .as_ref()
            .is_some_and(|countersignature| {
                !identifier_fits(&countersignature.link_challenge_id)
                    || !identifier_fits(&countersignature.clerk_subject_id)
                    || countersignature.compact_jws_token.is_empty()
                    || countersignature.compact_jws_token.len()
                        > DEVICE_LINK_COUNTERSIGNATURE_MAX_BYTES
            })
    {
        return Err(DeviceLinkError::Malformed);
    }
    let mut encoded = Zeroizing::new(vec![DEVICE_LINK_PAYLOAD_VERSION]);
    crate::length_prefixed::append_length_prefixed(
        &mut encoded,
        account.facets_account_id.as_bytes(),
    );
    crate::length_prefixed::append_length_prefixed(&mut encoded, account.vault_id.as_bytes());
    encoded.extend_from_slice(&account.account_authority_generation.to_be_bytes());
    encoded.extend_from_slice(root);
    encoded.extend_from_slice(&u16::try_from(account.clerk_key_history.len())?.to_be_bytes());
    for key in &account.clerk_key_history {
        crate::length_prefixed::append_length_prefixed(&mut encoded, key.entry_id.as_bytes());
        crate::length_prefixed::append_length_prefixed(&mut encoded, key.issuer_url.as_bytes());
        crate::length_prefixed::append_length_prefixed(&mut encoded, &key.jwks_snapshot_bytes);
        crate::length_prefixed::append_length_prefixed(&mut encoded, &key.trusted_jwks_bytes);
        encoded.extend_from_slice(&key.captured_at_unix_ms.to_be_bytes());
    }
    encoded.extend_from_slice(&account.phrase_public_key);
    let wrap = &account.recovery_wrap;
    crate::length_prefixed::append_length_prefixed(&mut encoded, wrap.wrap_id.as_bytes());
    encoded.extend_from_slice(&wrap.root_generation.to_be_bytes());
    crate::length_prefixed::append_length_prefixed(&mut encoded, &wrap.wrapped_root);
    crate::length_prefixed::append_length_prefixed(&mut encoded, &wrap.recovery_root_binding_mac);
    crate::length_prefixed::append_length_prefixed(
        &mut encoded,
        wrap.public_metadata_json.as_bytes(),
    );
    encoded.extend_from_slice(grant.0.as_ref());
    match &account.countersignature {
        None => encoded.push(0),
        Some(countersignature) => {
            encoded.push(1);
            crate::length_prefixed::append_length_prefixed(
                &mut encoded,
                countersignature.link_challenge_id.as_bytes(),
            );
            crate::length_prefixed::append_length_prefixed(
                &mut encoded,
                countersignature.clerk_subject_id.as_bytes(),
            );
            encoded.extend_from_slice(&countersignature.authority_generation.to_be_bytes());
            encoded.extend_from_slice(&countersignature.issued_at_unix_ms.to_be_bytes());
            crate::length_prefixed::append_length_prefixed(
                &mut encoded,
                countersignature.compact_jws_token.as_bytes(),
            );
        }
    }
    Ok(encoded)
}

pub struct DeviceLinkVaultProvider {
    context: VaultProviderContext,
    local_root: LocalRootSecret,
}

impl DeviceLinkPayload {
    pub fn into_parts(
        self,
        device_binding_id: &str,
    ) -> (DeviceLinkAccount, DeviceLinkVaultProvider) {
        let provider = DeviceLinkVaultProvider {
            context: recovery_context(self.account.facets_account_id.clone(), device_binding_id),
            local_root: self.local_root,
        };
        (self.account, provider)
    }
}

impl VaultWrapProvider for DeviceLinkVaultProvider {
    fn current_context(&self) -> Result<VaultProviderContext, VaultProviderFailure> {
        Ok(self.context.clone())
    }

    fn provision_wrap(
        &self,
        _request: &VaultWrapRequest,
    ) -> Result<ProvisionedVaultWrap, VaultProviderFailure> {
        Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryProviderProvisionUnsupported,
        ))
    }

    fn unwrap_wrap(
        &self,
        metadata: &VaultWrapMetadata,
        _wrapped_root: &WrappedLocalRoot,
        account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
        if account_subject != self.context.account_subject {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::AccountMismatch,
                crate::VaultProviderDiagnosticClass::ProviderAccountMismatch,
            ));
        }
        validate_recovery_metadata_binding(account_subject, None, metadata)?;
        Ok(UnwrappedVaultRoot {
            local_root: LocalRootSecret::from_bytes(self.local_root.expose_bytes().to_vec())?,
        })
    }
}

fn take_array<const N: usize>(bytes: &[u8]) -> Result<([u8; N], &[u8]), DeviceLinkError> {
    if bytes.len() < N {
        return Err(DeviceLinkError::Malformed);
    }
    let (value, rest) = bytes.split_at(N);
    Ok((value.try_into()?, rest))
}

fn take_bounded(bytes: &[u8], max: usize) -> Result<(&[u8], &[u8]), DeviceLinkError> {
    let (length, rest) = take_array::<8>(bytes)?;
    let length = usize::try_from(u64::from_be_bytes(length))?;
    if length == 0 || length > max || length > rest.len() {
        return Err(DeviceLinkError::Malformed);
    }
    Ok(rest.split_at(length))
}

fn take_identifier(bytes: &[u8]) -> Result<(String, &[u8]), DeviceLinkError> {
    let (identifier, rest) = take_bounded(bytes, DEVICE_LINK_IDENTIFIER_MAX_BYTES)?;
    Ok((std::str::from_utf8(identifier)?.to_owned(), rest))
}

fn take_blob(bytes: &[u8]) -> Result<(Vec<u8>, &[u8]), DeviceLinkError> {
    let (blob, rest) = take_bounded(bytes, DEVICE_LINK_CLERK_KEY_MAX_BYTES)?;
    Ok((blob.to_vec(), rest))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixed_code() -> DeviceLinkCode {
        let bytes: Vec<u8> = (1..=32).chain(101..=132).collect();
        DeviceLinkCode::from_bytes(&bytes).expect("code")
    }

    fn clerk_key() -> DeviceLinkClerkKey {
        DeviceLinkClerkKey {
            entry_id: "entry-1".to_owned(),
            issuer_url: "https://clerk.example".to_owned(),
            jwks_snapshot_bytes: br#"{"keys":["a","b"]}"#.to_vec(),
            trusted_jwks_bytes: br#"{"keys":["a"]}"#.to_vec(),
            captured_at_unix_ms: 5,
        }
    }

    fn account() -> DeviceLinkAccount {
        DeviceLinkAccount {
            facets_account_id: "facets_acct_1".to_owned(),
            vault_id: "vault_1".to_owned(),
            account_authority_generation: 7,
            clerk_key_history: vec![clerk_key()],
            phrase_public_key: [4; RECOVERY_PHRASE_PUBLIC_KEY_BYTES],
            recovery_wrap: DeviceLinkRecoveryWrap {
                wrap_id: "wrap_1".to_owned(),
                root_generation: 3,
                wrapped_root: vec![5; 4],
                recovery_root_binding_mac: vec![6; 2],
                public_metadata_json: "{}".to_owned(),
            },
            countersignature: Some(DeviceLinkCountersignature {
                link_challenge_id: "link_1".to_owned(),
                clerk_subject_id: "user_1".to_owned(),
                authority_generation: 7,
                issued_at_unix_ms: 8,
                compact_jws_token: "a.b.c".to_owned(),
            }),
        }
    }

    fn grant() -> DeviceLinkGrant {
        DeviceLinkGrant(Zeroizing::new([7; DEVICE_LINK_KEY_BYTES]))
    }

    fn root() -> LocalRootSecret {
        LocalRootSecret::from_bytes(vec![9_u8; 32]).expect("root")
    }

    fn assert_payload(opened: &DeviceLinkPayload) {
        assert_eq!(opened.account.facets_account_id, "facets_acct_1");
        assert_eq!(opened.account.vault_id, "vault_1");
        assert_eq!(opened.account.account_authority_generation, 7);
        assert_eq!(opened.account.clerk_key_history, vec![clerk_key()]);
        assert_eq!(
            opened.account.phrase_public_key,
            [4; RECOVERY_PHRASE_PUBLIC_KEY_BYTES]
        );
        assert_eq!(opened.account.recovery_wrap, account().recovery_wrap);
        assert_eq!(opened.account.countersignature, account().countersignature);
        assert_eq!(opened.local_root.expose_bytes(), &[9_u8; 32]);
        assert_eq!(opened.grant.sha256(), grant().sha256());
    }

    const PAYLOAD_HEX_BEFORE_PHRASE_KEY: &str = "03000000000000000d6661636574735f616363745f3100000000000000077661756c745f310000000000000007090909090909090909090909090909090909090909090909090909090909090900010000000000000007656e7472792d31000000000000001568747470733a2f2f636c65726b2e6578616d706c6500000000000000127b226b657973223a5b2261222c2262225d7d000000000000000e7b226b657973223a5b2261225d7d0000000000000005";
    const PAYLOAD_HEX_AFTER_PHRASE_KEY: &str = "0000000000000006777261705f3100000000000000030000000000000004050505050000000000000002060600000000000000027b7d";

    const PAYLOAD_HEX_COUNTERSIGNATURE: &str = "0100000000000000066c696e6b5f310000000000000006757365725f31000000000000000700000000000000080000000000000005612e622e63";

    fn payload_hex() -> String {
        [
            PAYLOAD_HEX_BEFORE_PHRASE_KEY,
            &"04".repeat(RECOVERY_PHRASE_PUBLIC_KEY_BYTES),
            PAYLOAD_HEX_AFTER_PHRASE_KEY,
            &"07".repeat(DEVICE_LINK_KEY_BYTES),
            PAYLOAD_HEX_COUNTERSIGNATURE,
        ]
        .concat()
    }

    #[test]
    fn the_payload_encodes_to_its_known_bytes_and_decodes_back() {
        let encoded = encode_payload(&root(), &account(), &grant()).expect("encode");
        assert_eq!(data_encoding::HEXLOWER.encode(&encoded), payload_hex());
        assert_payload(&DeviceLinkPayload::decode(&encoded).expect("decode"));
    }

    #[test]
    fn the_code_text_form_and_mailbox_address_match_their_known_values() {
        let code = fixed_code();
        let text = code.to_text();
        assert_eq!(
            text.as_str(),
            "AEBA-GBAF-AYDQ-QCIK-BMGA-2DQP-CAIR-EEYU-CULB-OGAZ-DINR-YHI6-D4QG-KZTH-NBUW-U23M-NVXG-64DR-OJZX-I5LW-O54H-S6T3-PR6X-474A-QGBI-HBHD"
        );
        assert_eq!(code.mailbox_address(), "7_irhZscNhTOmS7hDr7Ntw");
        let typed = text.to_ascii_lowercase().replace('-', " ");
        assert_eq!(
            DeviceLinkCode::from_text(&typed)
                .expect("typed")
                .to_bytes()
                .as_ref(),
            code.to_bytes().as_ref()
        );
        let mistyped = text.replacen("AEBA", "AEBB", 1);
        assert_eq!(
            DeviceLinkCode::from_text(&mistyped).err(),
            Some(DeviceLinkError::Malformed)
        );
        assert_eq!(
            DeviceLinkCode::from_text(&text[..text.len() - 5]).err(),
            Some(DeviceLinkError::Malformed)
        );
    }

    #[test]
    fn the_new_device_answers_the_shown_code_and_only_it_opens_the_payload() {
        let shown = DeviceLinkKeys::generate().expect("existing device keys");
        let scanned = DeviceLinkCode::from_text(&shown.code().to_text()).expect("scan");
        let answering = DeviceLinkKeys::answering(&scanned).expect("new device keys");
        let reply = scanned.seal_reply(&answering).expect("reply");
        let to_new_device = shown.open_reply(&reply).expect("open reply");
        let sealed = to_new_device
            .seal_payload(&root(), &account(), &grant())
            .expect("seal");
        assert_payload(&answering.open_payload(&sealed).expect("open"));

        assert_eq!(
            shown.open_payload(&sealed).err(),
            Some(DeviceLinkError::OpenRefused)
        );
        assert_eq!(
            answering.open_reply(&reply).err(),
            Some(DeviceLinkError::OpenRefused)
        );
        assert_eq!(
            answering.open_reply(&sealed).err(),
            Some(DeviceLinkError::OpenRefused)
        );
        let mut changed = sealed.clone();
        let last = changed.len() - 1;
        changed[last] ^= 1;
        assert_eq!(
            answering.open_payload(&changed).err(),
            Some(DeviceLinkError::OpenRefused)
        );
        assert_eq!(
            answering.open_payload(&sealed[..20]).err(),
            Some(DeviceLinkError::Malformed)
        );
    }

    #[test]
    fn a_reply_or_payload_from_someone_without_the_codes_secret_is_refused() {
        let shown = DeviceLinkKeys::generate().expect("existing device keys");
        let stranger = DeviceLinkKeys::generate().expect("stranger");
        let forged_reply = stranger
            .code()
            .answered_by(shown.code().public_key)
            .seal_reply(&stranger)
            .expect("forged reply");
        assert_eq!(
            shown.open_reply(&forged_reply).err(),
            Some(DeviceLinkError::OpenRefused)
        );
        let answering = DeviceLinkKeys::answering(shown.code()).expect("new device keys");
        let forged_payload = stranger
            .code()
            .answered_by(answering.code().public_key)
            .seal_payload(&root(), &account(), &grant())
            .expect("forged payload");
        assert_eq!(
            answering.open_payload(&forged_payload).err(),
            Some(DeviceLinkError::OpenRefused)
        );
    }

    #[test]
    fn a_malformed_payload_is_refused() {
        let encoded = encode_payload(&root(), &account(), &grant()).expect("encode");
        let other_version = [&[DEVICE_LINK_PAYLOAD_VERSION - 1][..], &encoded[1..]].concat();
        let trailing = [&encoded[..], &[0_u8][..]].concat();
        let short = &encoded[..encoded.len() - 1];
        let mut zero_generation = encoded.to_vec();
        let generation_at = 1 + 8 + 13 + 8 + 7;
        zero_generation[generation_at..generation_at + 8].copy_from_slice(&[0; 8]);
        for refused in [
            &other_version[..],
            &trailing[..],
            short,
            &zero_generation[..],
        ] {
            assert_eq!(
                DeviceLinkPayload::decode(refused).err(),
                Some(DeviceLinkError::Malformed)
            );
        }
        let mut too_many = account();
        too_many.clerk_key_history = vec![clerk_key(); DEVICE_LINK_CLERK_KEYS_MAX + 1];
        assert_eq!(
            encode_payload(&root(), &too_many, &grant()).err(),
            Some(DeviceLinkError::Malformed)
        );
        let mut no_generation = account();
        no_generation.account_authority_generation = 0;
        assert_eq!(
            encode_payload(&root(), &no_generation, &grant()).err(),
            Some(DeviceLinkError::Malformed)
        );
    }
}
