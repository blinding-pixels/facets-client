use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use subtle::ConstantTimeEq;
use unicode_normalization::UnicodeNormalization;
use zeroize::Zeroizing;

use crate::digest::{hkdf_sha256_32, sha256};
use crate::length_prefixed::append_length_prefixed;
use crate::FileContentKey;

pub const SHARE_LINK_ORIGIN: &str = "https://files.getfacets.app";
const SHARE_ID_BYTES: usize = 16;
const SHARE_LINK_SECRET_BYTES: usize = 32;
const SHARE_LINK_AUTH_BYTES: usize = 32;
pub const SHARE_SEALED_PAYLOAD_MAX_BYTES: usize = 16 * 1024;
const SHARE_PASSWORD_MEMORY_KIB: u32 = 64 * 1024;
const SHARE_PASSWORD_PASSES: u32 = 3;
const SHARE_PASSWORD_LANES: u32 = 4;
const SHARE_PAYLOAD_VERSION: u8 = 1;
const SHARE_PAYLOAD_NONCE_BYTES: usize = 12;
const SHARE_PAYLOAD_FIELDS: usize = 9;
const SHARE_PASSWORD_SALT_DOMAIN: &[u8] = b"facets-share-password-v1";
const SHARE_ROOT_DOMAIN: &[u8] = b"facets-share-root-v1";
const SHARE_WRAP_DOMAIN: &[u8] = b"facets-share-wrap-v1";
const SHARE_AUTH_DOMAIN: &[u8] = b"facets-share-auth-v1";
const SHARE_PAYLOAD_DOMAIN: &[u8] = b"facets-share-payload-v1";
const SHARE_LINK_FLAG_OPEN: char = 'A';
const SHARE_LINK_FLAG_PASSWORD: char = 'B';

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShareLinkError {
    MalformedLink,
    PasswordMismatch,
    PasswordMemoryUnavailable,
    PayloadRefused,
    PayloadMalformed,
    PayloadTooLarge,
    EntropyUnavailable,
}

macro_rules! share_link_error_from {
    ($($source:ty => $variant:ident),* $(,)?) => {$(
        impl From<$source> for ShareLinkError {
            fn from(_cause: $source) -> Self {
                Self::$variant
            }
        }
    )*};
}

share_link_error_from!(
    base64::DecodeError => MalformedLink,
    argon2::Error => PasswordMemoryUnavailable,
    std::collections::TryReserveError => PasswordMemoryUnavailable,
);

#[cfg(feature = "device")]
share_link_error_from!(facets_clock_entropy::EntropyUnavailable => EntropyUnavailable);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct ShareId([u8; SHARE_ID_BYTES]);

impl ShareId {
    #[cfg(feature = "device")]
    pub fn generate() -> Result<Self, ShareLinkError> {
        let mut bytes = [0_u8; SHARE_ID_BYTES];
        facets_clock_entropy::try_fill_bytes(&mut bytes)?;
        Ok(Self(bytes))
    }

    pub fn parse(text: &str) -> Result<Self, ShareLinkError> {
        decode_canonical::<SHARE_ID_BYTES>(text).map(|bytes| Self(*bytes))
    }

    pub fn to_text(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }
}

struct ShareLinkSecret(Zeroizing<[u8; SHARE_LINK_SECRET_BYTES]>);

pub struct ShareLinkAddress {
    share_id: ShareId,
    secret: ShareLinkSecret,
    has_password: bool,
}

impl ShareLinkAddress {
    #[cfg(feature = "device")]
    pub fn generate(has_password: bool) -> Result<Self, ShareLinkError> {
        let mut secret = Zeroizing::new([0_u8; SHARE_LINK_SECRET_BYTES]);
        facets_clock_entropy::try_fill_bytes(secret.as_mut())?;
        Ok(Self {
            share_id: ShareId::generate()?,
            secret: ShareLinkSecret(secret),
            has_password,
        })
    }

    #[cfg(feature = "device")]
    pub fn from_stored(
        share_id: &str,
        secret: &[u8],
        has_password: bool,
    ) -> Result<Self, ShareLinkError> {
        let secret: [u8; SHARE_LINK_SECRET_BYTES] = secret
            .try_into()
            .map_err(|std::array::TryFromSliceError { .. }| ShareLinkError::MalformedLink)?;
        Ok(Self {
            share_id: ShareId::parse(share_id)?,
            secret: ShareLinkSecret(Zeroizing::new(secret)),
            has_password,
        })
    }

    pub fn from_parts(share_id: &str, fragment: &str) -> Result<Self, ShareLinkError> {
        let mut characters = fragment.chars();
        let has_password = match characters.next() {
            Some(SHARE_LINK_FLAG_OPEN) => false,
            Some(SHARE_LINK_FLAG_PASSWORD) => true,
            _ => return Err(ShareLinkError::MalformedLink),
        };
        Ok(Self {
            share_id: ShareId::parse(share_id)?,
            secret: ShareLinkSecret(decode_canonical::<SHARE_LINK_SECRET_BYTES>(
                characters.as_str(),
            )?),
            has_password,
        })
    }

    pub fn share_id(&self) -> &ShareId {
        &self.share_id
    }

    pub fn has_password(&self) -> bool {
        self.has_password
    }

    #[cfg(feature = "device")]
    pub fn secret_bytes(&self) -> &[u8] {
        self.secret.0.as_slice()
    }

    pub fn to_url(&self) -> Zeroizing<String> {
        let flag = if self.has_password {
            SHARE_LINK_FLAG_PASSWORD
        } else {
            SHARE_LINK_FLAG_OPEN
        };
        let secret = Zeroizing::new(URL_SAFE_NO_PAD.encode(self.secret.0.as_ref()));
        Zeroizing::new(format!(
            "{SHARE_LINK_ORIGIN}/s/{}#{flag}{}",
            self.share_id.to_text(),
            secret.as_str()
        ))
    }

    pub fn keys(&self, password: Option<&str>) -> Result<ShareLinkKeys, ShareLinkError> {
        ShareLinkKeys::derive(self, password)
    }
}

fn decode_canonical<const N: usize>(text: &str) -> Result<Zeroizing<[u8; N]>, ShareLinkError> {
    let decoded = Zeroizing::new(URL_SAFE_NO_PAD.decode(text)?);
    let bytes: [u8; N] = decoded
        .as_slice()
        .try_into()
        .map_err(|std::array::TryFromSliceError { .. }| ShareLinkError::MalformedLink)?;
    let bytes = Zeroizing::new(bytes);
    if *Zeroizing::new(URL_SAFE_NO_PAD.encode(bytes.as_ref())) != text {
        return Err(ShareLinkError::MalformedLink);
    }
    Ok(bytes)
}

pub struct ShareLinkAuth(Zeroizing<[u8; SHARE_LINK_AUTH_BYTES]>);

impl ShareLinkAuth {
    pub fn parse(text: &str) -> Result<Self, ShareLinkError> {
        decode_canonical::<SHARE_LINK_AUTH_BYTES>(text).map(Self)
    }

    pub fn to_text(&self) -> Zeroizing<String> {
        Zeroizing::new(URL_SAFE_NO_PAD.encode(self.0.as_ref()))
    }

    pub fn verifier(&self) -> [u8; 32] {
        sha256(self.0.as_ref())
    }

    pub fn matches_verifier(&self, verifier: &[u8]) -> bool {
        self.verifier().as_slice().ct_eq(verifier).into()
    }
}

pub struct ShareLinkKeys {
    share_id: ShareId,
    wrap: Zeroizing<[u8; 32]>,
    auth: ShareLinkAuth,
}

impl ShareLinkKeys {
    fn derive(link: &ShareLinkAddress, password: Option<&str>) -> Result<Self, ShareLinkError> {
        let password_key = match (link.has_password, password) {
            (false, None) => Zeroizing::new(Vec::new()),
            (true, Some(password)) if !password.is_empty() => {
                Zeroizing::new(stretch_password(&link.share_id, password)?.to_vec())
            }
            _ => return Err(ShareLinkError::PasswordMismatch),
        };
        let share_id = link.share_id.0.as_slice();
        let mut ikm = Zeroizing::new(Vec::new());
        append_length_prefixed(&mut ikm, link.secret.0.as_ref());
        append_length_prefixed(&mut ikm, &password_key);
        let root = hkdf_sha256_32(None, &ikm, &domain_label(SHARE_ROOT_DOMAIN, share_id));
        Ok(Self {
            share_id: link.share_id,
            wrap: hkdf_sha256_32(
                None,
                root.as_ref(),
                &domain_label(SHARE_WRAP_DOMAIN, share_id),
            ),
            auth: ShareLinkAuth(hkdf_sha256_32(
                None,
                root.as_ref(),
                &domain_label(SHARE_AUTH_DOMAIN, share_id),
            )),
        })
    }

    pub fn auth(&self) -> &ShareLinkAuth {
        &self.auth
    }

    #[cfg(feature = "device")]
    pub fn seal(&self, payload: &SharePayload) -> Result<Vec<u8>, ShareLinkError> {
        let mut nonce = [0_u8; SHARE_PAYLOAD_NONCE_BYTES];
        facets_clock_entropy::try_fill_bytes(&mut nonce)?;
        self.seal_with_nonce(payload, nonce)
    }

    #[cfg(any(test, feature = "device"))]
    fn seal_with_nonce(
        &self,
        payload: &SharePayload,
        nonce: [u8; SHARE_PAYLOAD_NONCE_BYTES],
    ) -> Result<Vec<u8>, ShareLinkError> {
        let ciphertext = self
            .cipher()
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &payload.to_bytes(),
                    aad: &domain_label(SHARE_PAYLOAD_DOMAIN, &self.share_id.0),
                },
            )
            .map_err(|aes_gcm::Error| ShareLinkError::PayloadTooLarge)?;
        let sealed = [nonce.as_slice(), &ciphertext].concat();
        if sealed.len() > SHARE_SEALED_PAYLOAD_MAX_BYTES {
            return Err(ShareLinkError::PayloadTooLarge);
        }
        Ok(sealed)
    }

    pub fn open(&self, sealed: &[u8]) -> Result<SharePayload, ShareLinkError> {
        if sealed.len() > SHARE_SEALED_PAYLOAD_MAX_BYTES || sealed.len() < SHARE_PAYLOAD_NONCE_BYTES
        {
            return Err(ShareLinkError::PayloadRefused);
        }
        let (nonce, ciphertext) = sealed.split_at(SHARE_PAYLOAD_NONCE_BYTES);
        let plaintext = Zeroizing::new(
            self.cipher()
                .decrypt(
                    Nonce::from_slice(nonce),
                    Payload {
                        msg: ciphertext,
                        aad: &domain_label(SHARE_PAYLOAD_DOMAIN, &self.share_id.0),
                    },
                )
                .map_err(|aes_gcm::Error| ShareLinkError::PayloadRefused)?,
        );
        SharePayload::from_bytes(&plaintext)
    }

    fn cipher(&self) -> Aes256Gcm {
        Aes256Gcm::new(self.wrap.as_ref().into())
    }
}

fn domain_label(domain: &[u8], share_id: &[u8]) -> Vec<u8> {
    let mut label = Vec::new();
    append_length_prefixed(&mut label, domain);
    append_length_prefixed(&mut label, share_id);
    label
}

fn stretch_password(
    share_id: &ShareId,
    password: &str,
) -> Result<Zeroizing<[u8; 32]>, ShareLinkError> {
    let params = argon2::Params::new(
        SHARE_PASSWORD_MEMORY_KIB,
        SHARE_PASSWORD_PASSES,
        SHARE_PASSWORD_LANES,
        Some(32),
    )?;
    let mut memory = Vec::new();
    memory.try_reserve_exact(params.block_count())?;
    memory.resize(params.block_count(), argon2::Block::default());
    let normalized = Zeroizing::new(password.nfc().collect::<String>());
    let mut output = Zeroizing::new([0_u8; 32]);
    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
        .hash_password_into_with_memory(
            normalized.as_bytes(),
            &domain_label(SHARE_PASSWORD_SALT_DOMAIN, &share_id.0),
            output.as_mut(),
            &mut memory,
        )?;
    Ok(output)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "device",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum ShareLinkMode {
    PreviewView,
    View,
    Download,
}

impl ShareLinkMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PreviewView => "preview-view",
            Self::View => "view",
            Self::Download => "download",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "preview-view" => Some(Self::PreviewView),
            "view" => Some(Self::View),
            "download" => Some(Self::Download),
            _ => None,
        }
    }

    pub fn opens_original(self) -> bool {
        match self {
            Self::PreviewView => false,
            Self::View | Self::Download => true,
        }
    }
}

pub struct SharePayload {
    pub mode: ShareLinkMode,
    pub display_name: String,
    pub media_type: String,
    pub scope_id: String,
    pub revision_id: String,
    pub original_plaintext_size_bytes: u64,
    pub original_frame_count: u64,
    pub preview_plaintext_size_bytes: Option<u64>,
    pub key: FileContentKey,
}

impl SharePayload {
    pub fn decrypt_frame(
        &self,
        rendition: crate::FileRevisionRendition,
        frame_index: u64,
        record: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, ShareLinkError> {
        use crate::FileRevisionRendition::{Original, Preview};
        let refused = ShareLinkError::PayloadRefused;
        let (size, key) = match (self.mode, rendition) {
            (ShareLinkMode::PreviewView, Original) => return Err(refused),
            (_, Original) => (self.original_plaintext_size_bytes, None),
            (ShareLinkMode::PreviewView, Preview) => (self.preview_size()?, None),
            (_, Preview) => (self.preview_size()?, Some(self.key.derive_preview_key())),
        };
        let key = key.as_ref().unwrap_or(&self.key);
        let (frame_size, _, record_size) =
            crate::file_encryption_record_layout(size, frame_index).ok_or(refused)?;
        let frame_count = crate::file_encryption_record_count(size).ok_or(refused)?;
        let nonce_bytes = crate::FILE_ENCRYPTION_FRAME_NONCE_BYTES as usize;
        if record.len() as u64 != record_size || record.len() < nonce_bytes {
            return Err(refused);
        }
        let (nonce, ciphertext) = record.split_at(nonce_bytes);
        let nonce: &[u8; 12] = nonce
            .try_into()
            .map_err(|std::array::TryFromSliceError { .. }| refused)?;
        let padded = crate::FileFrameCipher::new(key)
            .and_then(|cipher| {
                cipher.decrypt(
                    nonce,
                    ciphertext,
                    &crate::FileFrameLabel {
                        rendition,
                        revision_id: &self.revision_id,
                        scope_id: &self.scope_id,
                        frame_index,
                        file_plaintext_size_bytes: size,
                        frame_plaintext_size_bytes: frame_size,
                        padded_plaintext_size_bytes: record_size
                            - crate::FILE_ENCRYPTION_FRAME_NONCE_BYTES
                            - crate::FILE_ENCRYPTION_FRAME_AEAD_TAG_BYTES,
                    }
                    .to_bytes(),
                )
            })
            .map_err(|crate::FileFrameCryptoError| refused)?;
        crate::unpadded_plaintext_frame(size, frame_size, frame_index + 1 == frame_count, &padded)
            .map(|plaintext| Zeroizing::new(plaintext.to_vec()))
            .ok_or(refused)
    }

    fn preview_size(&self) -> Result<u64, ShareLinkError> {
        self.preview_plaintext_size_bytes
            .ok_or(ShareLinkError::PayloadRefused)
    }

    pub fn describe(&self) -> Vec<u8> {
        let mut description = vec![SHARE_PAYLOAD_VERSION];
        for text in [self.mode.as_str(), &self.display_name, &self.media_type] {
            append_length_prefixed(&mut description, text.as_bytes());
        }
        append_length_prefixed(
            &mut description,
            &self.original_plaintext_size_bytes.to_be_bytes(),
        );
        append_length_prefixed(&mut description, &self.original_frame_count.to_be_bytes());
        let preview = self.preview_plaintext_size_bytes.map(u64::to_be_bytes);
        append_length_prefixed(&mut description, preview.as_ref().map_or(&[], |size| size));
        description
    }

    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut bytes = Zeroizing::new(vec![SHARE_PAYLOAD_VERSION]);
        for text in [
            self.mode.as_str(),
            &self.display_name,
            &self.media_type,
            &self.scope_id,
            &self.revision_id,
        ] {
            append_length_prefixed(&mut bytes, text.as_bytes());
        }
        append_length_prefixed(
            &mut bytes,
            &self.original_plaintext_size_bytes.to_be_bytes(),
        );
        append_length_prefixed(&mut bytes, &self.original_frame_count.to_be_bytes());
        let preview = self.preview_plaintext_size_bytes.map(u64::to_be_bytes);
        append_length_prefixed(&mut bytes, preview.as_ref().map_or(&[], |size| size));
        append_length_prefixed(&mut bytes, self.key.expose_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ShareLinkError> {
        let malformed = ShareLinkError::PayloadMalformed;
        let (&version, mut rest) = bytes.split_first().ok_or(malformed)?;
        if version != SHARE_PAYLOAD_VERSION {
            return Err(malformed);
        }
        let mut fields = Vec::with_capacity(SHARE_PAYLOAD_FIELDS);
        while !rest.is_empty() && fields.len() < SHARE_PAYLOAD_FIELDS {
            let (length, after) = rest.split_first_chunk::<8>().ok_or(malformed)?;
            let length = usize::try_from(u64::from_be_bytes(*length))
                .map_err(|std::num::TryFromIntError { .. }| malformed)?;
            if length > after.len() {
                return Err(malformed);
            }
            let (field, after) = after.split_at(length);
            fields.push(field);
            rest = after;
        }
        let [mode, display_name, media_type, scope_id, revision_id, size, frames, preview, key] =
            fields.as_slice()
        else {
            return Err(malformed);
        };
        if !rest.is_empty() {
            return Err(malformed);
        }
        let text = |field: &[u8]| {
            std::str::from_utf8(field)
                .map(str::to_owned)
                .map_err(|std::str::Utf8Error { .. }| malformed)
        };
        let number = |field: &[u8]| {
            <[u8; 8]>::try_from(field)
                .map(u64::from_be_bytes)
                .map_err(|std::array::TryFromSliceError { .. }| malformed)
        };
        let mode = ShareLinkMode::parse(&text(mode)?).ok_or(malformed)?;
        let original_plaintext_size_bytes = number(size)?;
        let original_frame_count = number(frames)?;
        let preview_plaintext_size_bytes = if preview.is_empty() {
            None
        } else {
            Some(number(preview)?)
        };
        let scope_id = text(scope_id)?;
        let revision_id = text(revision_id)?;
        if scope_id.is_empty()
            || revision_id.is_empty()
            || crate::file_encryption_record_count(original_plaintext_size_bytes)
                != Some(original_frame_count)
            || preview_plaintext_size_bytes == Some(0)
            || (mode == ShareLinkMode::PreviewView && preview_plaintext_size_bytes.is_none())
        {
            return Err(malformed);
        }
        Ok(Self {
            mode,
            display_name: text(display_name)?,
            media_type: text(media_type)?,
            scope_id,
            revision_id,
            original_plaintext_size_bytes,
            original_frame_count,
            preview_plaintext_size_bytes,
            key: FileContentKey::from_slice(key).ok_or(malformed)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHARE_ID: &str = "AAECAwQFBgcICQoLDA0ODw";
    const SECRET: &str = "ERERERERERERERERERERERERERERERERERERERERERE";
    const PASSWORD: &str = "Cafe\u{301} \u{fc}n\u{131}code";
    const OPEN_AUTH: &str = "292e8de5a0cecfaf14ce9995208f223f4c45dce65cfa97a9454fb5f4e570e3b3";
    const OPEN_VERIFIER: &str = "9992a67831d9fd58c1451e18cebdeb20c62b0c17be5bcbc1db7f5ec70b0d9abd";
    const PASSWORD_AUTH: &str = "20c652df2a66bba29076607489065deec958768185b13778a475bd4584fc5418";
    const PASSWORD_VERIFIER: &str =
        "a8844214e5fdc1f59d025d52ba8706aede89732da8f65fe155ff593b57097df1";
    const DOWNLOAD_PAYLOAD: &str = "010000000000000008646f776e6c6f616400000000000000105265706f727420c3a974c3a92e706466000000000000000f6170706c69636174696f6e2f706466000000000000000773706163652d6100000000000000057265762d610000000000000008000000000000303900000000000000080000000000000001000000000000000000000000000000200909090909090909090909090909090909090909090909090909090909090909";
    const DOWNLOAD_SEALED: &str = "070707070707070707070707e1fd4821874f65ccd906c6d18f0545b47450d027a66569812d72822a953cbf6c874e7b3c76651a29b580f1fae0fcbb27b028200188610f856a9cc083007dbe310bd7e0b8fabc98764f53b0fd9fd07820f5407b9def1c0bacd233f6eec89a2d50ad7fb3cbeb24eb3f3a82cde7ccff5e143990187661edafafb37c47ec9157a205d2065bcc7800fbd7ddd3f7c8c49a0a7384c1f05b07f0675d732b019da636596797e20f1399f51c0d5157db521e95c98097329309b94cf2c34b2843a1";
    const PREVIEW_PAYLOAD: &str = "01000000000000000c707265766965772d76696577000000000000000c494d475f303030312e4a5047000000000000000a696d6167652f6a706567000000000000000773706163652d6100000000000000057265762d62000000000000000800000000008954400000000000000008000000000000000200000000000000080000000000009c4000000000000000209f82bd638f5caca1b0d89291db52eb289318a714ba6d203bae4c6dc996eaee26";
    const PREVIEW_SEALED: &str = "0808080808080808080808085395b68e663ce3a6003eb17612e840d26de3dd4357a43aea1edad76edf065c1af7579ecdfaa9e670ab8aba5f99f4ef74c897bc10a44332df64bd53162d48bbe5ce367d4dd35a2f47126ba6ed4b51a279bad3baf25833bdf7af4e8fff2d9a949d268fcc693c6b80659352ce4afe731483fb9bcfafd65415b11113e80d0d3017f680d2afb761fc4c6d5bf7e63e37b583a12c06df8453d7c311eb7d4c566b6adacdc5284d61f00916098a3d515568fc58e1ca1951c704d51e4f057db84833f1af";

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn unhex(text: &str) -> Vec<u8> {
        (0..text.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&text[index..index + 2], 16).expect("hex"))
            .collect()
    }

    fn link(has_password: bool) -> ShareLinkAddress {
        ShareLinkAddress::from_parts(
            SHARE_ID,
            &format!("{}{SECRET}", if has_password { 'B' } else { 'A' }),
        )
        .expect("the vector link parses")
    }

    fn download_payload() -> SharePayload {
        SharePayload {
            mode: ShareLinkMode::Download,
            display_name: "Report \u{e9}t\u{e9}.pdf".to_owned(),
            media_type: "application/pdf".to_owned(),
            scope_id: "space-a".to_owned(),
            revision_id: "rev-a".to_owned(),
            original_plaintext_size_bytes: 12345,
            original_frame_count: 1,
            preview_plaintext_size_bytes: None,
            key: FileContentKey::from_slice(&[9; 32]).expect("fixed key"),
        }
    }

    #[test]
    fn a_link_without_a_password_derives_the_vector_auth_and_seals_the_vector_payload() {
        let link = link(false);
        assert_eq!(
            link.to_url().as_str(),
            format!("https://files.getfacets.app/s/{SHARE_ID}#A{SECRET}")
        );
        let keys = link.keys(None).expect("derive");
        assert_eq!(hex(keys.auth().0.as_ref()), OPEN_AUTH);
        assert_eq!(hex(&keys.auth().verifier()), OPEN_VERIFIER);
        assert!(keys.auth().matches_verifier(&unhex(OPEN_VERIFIER)));
        assert!(!keys.auth().matches_verifier(&unhex(PASSWORD_VERIFIER)));
        assert_eq!(hex(&download_payload().to_bytes()), DOWNLOAD_PAYLOAD);
        let sealed = keys
            .seal_with_nonce(&download_payload(), [7; 12])
            .expect("seal");
        assert_eq!(hex(&sealed), DOWNLOAD_SEALED);
        let opened = keys.open(&sealed).expect("open");
        assert_eq!(hex(&opened.to_bytes()), DOWNLOAD_PAYLOAD);
        assert_eq!(opened.key.expose_bytes(), &[9; 32]);
    }

    #[test]
    fn a_password_link_stretches_the_nfc_password_with_argon2id_and_opens_the_preview_vector() {
        let link = link(true);
        assert!(link.to_url().ends_with(&format!("#B{SECRET}")));
        let keys = link.keys(Some(PASSWORD)).expect("derive");
        assert_eq!(hex(keys.auth().0.as_ref()), PASSWORD_AUTH);
        assert_eq!(hex(&keys.auth().verifier()), PASSWORD_VERIFIER);
        let composed = link
            .keys(Some("Caf\u{e9} \u{fc}n\u{131}code"))
            .expect("derive the composed spelling");
        assert_eq!(hex(composed.auth().0.as_ref()), PASSWORD_AUTH);
        let opened = keys.open(&unhex(PREVIEW_SEALED)).expect("open");
        assert_eq!(opened.mode, ShareLinkMode::PreviewView);
        assert!(!opened.mode.opens_original());
        assert_eq!(opened.preview_plaintext_size_bytes, Some(40000));
        assert_eq!(
            opened.key.expose_bytes(),
            FileContentKey::from_slice(&[9; 32])
                .expect("fixed key")
                .derive_preview_key()
                .expose_bytes()
        );
        assert_eq!(hex(&opened.to_bytes()), PREVIEW_PAYLOAD);
    }

    #[test]
    fn a_wrong_or_missing_password_or_a_changed_link_never_opens_the_payload() {
        let sealed = unhex(PREVIEW_SEALED);
        let link_with_password = link(true);
        for password in [Some("Cafe ünıcode"), Some("cafe\u{301} \u{fc}n\u{131}code")] {
            let keys = link_with_password.keys(password).expect("derive");
            assert_ne!(hex(keys.auth().0.as_ref()), PASSWORD_AUTH);
            assert_eq!(
                keys.open(&sealed).err(),
                Some(ShareLinkError::PayloadRefused)
            );
        }
        for password in [None, Some("")] {
            assert_eq!(
                link_with_password.keys(password).err(),
                Some(ShareLinkError::PasswordMismatch)
            );
        }
        assert_eq!(
            link(false).keys(Some(PASSWORD)).err(),
            Some(ShareLinkError::PasswordMismatch)
        );
        let keys = link(false).keys(None).expect("derive");
        let other_share =
            ShareLinkAddress::from_parts("AAECAwQFBgcICQoLDA0OEA", &format!("A{SECRET}"))
                .expect("another id");
        assert_eq!(
            other_share
                .keys(None)
                .expect("derive")
                .open(&unhex(DOWNLOAD_SEALED))
                .err(),
            Some(ShareLinkError::PayloadRefused)
        );
        let mut flipped = unhex(DOWNLOAD_SEALED);
        flipped[20] ^= 1;
        assert_eq!(
            keys.open(&flipped).err(),
            Some(ShareLinkError::PayloadRefused)
        );
        let other_secret =
            ShareLinkAddress::from_parts(SHARE_ID, &format!("A{}", "E".repeat(42) + "Q"))
                .expect("another secret");
        assert_ne!(
            hex(other_secret.keys(None).expect("derive").auth().0.as_ref()),
            OPEN_AUTH
        );
    }

    #[test]
    fn link_text_parses_only_in_its_one_canonical_spelling() {
        for (share_id, fragment) in [
            (SHARE_ID, format!("C{SECRET}")),
            (SHARE_ID, SECRET.to_owned()),
            (SHARE_ID, format!("A{SECRET}=")),
            (SHARE_ID, format!("A{}", &SECRET[1..])),
            (SHARE_ID, format!("A{SECRET}E")),
            (SHARE_ID, format!("A{}F", &SECRET[..42])),
            ("AAECAwQFBgcICQoLDA0ODx", format!("A{SECRET}")),
            ("AAECAwQFBgcICQoLDA0OD", format!("A{SECRET}")),
            ("AAECAwQFBgcICQoLDA0OD+", format!("A{SECRET}")),
        ] {
            assert_eq!(
                ShareLinkAddress::from_parts(share_id, &fragment).err(),
                Some(ShareLinkError::MalformedLink),
                "{share_id}#{fragment}"
            );
        }
        assert_eq!(ShareId::parse(SHARE_ID).expect("id").to_text(), SHARE_ID);
        let auth = ShareLinkAuth::parse(&URL_SAFE_NO_PAD.encode(unhex(OPEN_AUTH))).expect("auth");
        assert_eq!(hex(&auth.verifier()), OPEN_VERIFIER);
        assert!(ShareLinkAuth::parse(SHARE_ID).is_err());
    }

    #[test]
    fn a_payload_decrypts_only_the_renditions_its_link_opens() {
        let file_key = FileContentKey::from_slice(&[9; 32]).expect("fixed key");
        let seal_frame = |key: &FileContentKey, rendition, plaintext: &[u8]| {
            let size = plaintext.len() as u64;
            let mut padded = plaintext.to_vec();
            let padded_size =
                crate::pad_plaintext_frame(size, true, &mut padded).expect("pads one frame");
            let label = crate::FileFrameLabel {
                rendition,
                revision_id: "rev-b",
                scope_id: "space-a",
                frame_index: 0,
                file_plaintext_size_bytes: size,
                frame_plaintext_size_bytes: size,
                padded_plaintext_size_bytes: padded_size,
            }
            .to_bytes();
            let ciphertext = crate::FileFrameCipher::new(key)
                .expect("cipher")
                .encrypt(&[3; 12], &padded, &label)
                .expect("seal");
            [[3_u8; 12].as_slice(), &ciphertext].concat()
        };
        let original = seal_frame(
            &file_key,
            crate::FileRevisionRendition::Original,
            b"the original",
        );
        let preview = seal_frame(
            &file_key.derive_preview_key(),
            crate::FileRevisionRendition::Preview,
            b"the preview",
        );
        let payload = |mode, key: FileContentKey| SharePayload {
            mode,
            display_name: "photo.jpg".to_owned(),
            media_type: "image/jpeg".to_owned(),
            scope_id: "space-a".to_owned(),
            revision_id: "rev-b".to_owned(),
            original_plaintext_size_bytes: 12,
            original_frame_count: 1,
            preview_plaintext_size_bytes: Some(11),
            key,
        };
        let download = payload(
            ShareLinkMode::Download,
            FileContentKey::from_slice(&[9; 32]).expect("key"),
        );
        assert_eq!(
            download
                .decrypt_frame(crate::FileRevisionRendition::Original, 0, &original)
                .expect("original")
                .as_slice(),
            b"the original"
        );
        assert_eq!(
            download
                .decrypt_frame(crate::FileRevisionRendition::Preview, 0, &preview)
                .expect("preview")
                .as_slice(),
            b"the preview"
        );
        let view = payload(ShareLinkMode::PreviewView, file_key.derive_preview_key());
        assert_eq!(
            view.decrypt_frame(crate::FileRevisionRendition::Preview, 0, &preview)
                .expect("preview")
                .as_slice(),
            b"the preview"
        );
        for (rendition, record) in [
            (crate::FileRevisionRendition::Original, &original),
            (crate::FileRevisionRendition::Preview, &original),
        ] {
            assert_eq!(
                view.decrypt_frame(rendition, 0, record).err(),
                Some(ShareLinkError::PayloadRefused)
            );
        }
        let mut flipped = original.clone();
        flipped[20] ^= 1;
        assert_eq!(
            download
                .decrypt_frame(crate::FileRevisionRendition::Original, 0, &flipped)
                .err(),
            Some(ShareLinkError::PayloadRefused)
        );
        assert!(download
            .describe()
            .windows(9)
            .all(|window| window != [9; 9]));
    }

    #[test]
    fn the_payload_decoder_refuses_every_shape_the_encoder_never_writes() {
        let valid = unhex(DOWNLOAD_PAYLOAD);
        assert!(SharePayload::from_bytes(&valid).is_ok());
        let mut trailing = valid.clone();
        trailing.push(0);
        let mut wrong_version = valid.clone();
        wrong_version[0] = 2;
        let mut unknown_mode = valid.clone();
        unknown_mode[9..17].copy_from_slice(b"dowNload");
        let mut wrong_frames = download_payload();
        wrong_frames.original_frame_count = 2;
        let mut preview_view_without_preview = download_payload();
        preview_view_without_preview.mode = ShareLinkMode::PreviewView;
        let mut zero_preview = download_payload();
        zero_preview.preview_plaintext_size_bytes = Some(0);
        let mut empty_file = download_payload();
        empty_file.original_plaintext_size_bytes = 0;
        empty_file.original_frame_count = 0;
        let mut empty_scope = download_payload();
        empty_scope.scope_id.clear();
        let mut huge_length = valid[..1].to_vec();
        huge_length.extend_from_slice(&u64::MAX.to_be_bytes());
        for bytes in [
            Vec::new(),
            valid[..1].to_vec(),
            valid[..valid.len() - 1].to_vec(),
            trailing,
            wrong_version,
            unknown_mode,
            wrong_frames.to_bytes().to_vec(),
            preview_view_without_preview.to_bytes().to_vec(),
            zero_preview.to_bytes().to_vec(),
            empty_file.to_bytes().to_vec(),
            empty_scope.to_bytes().to_vec(),
            huge_length,
        ] {
            assert_eq!(
                SharePayload::from_bytes(&bytes).err(),
                Some(ShareLinkError::PayloadMalformed)
            );
        }
    }
}
