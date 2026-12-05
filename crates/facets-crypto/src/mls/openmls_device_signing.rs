use openmls::prelude::{OpenMlsCrypto, OpenMlsProvider};
use openmls_traits::types::SignatureScheme;
use zeroize::Zeroizing;

use super::openmls_group_state::FacetsOpenMlsProvider;
use crate::EnvelopeCryptoError;

#[derive(PartialEq, Eq)]
pub struct OpenMlsDeviceSigningKeyPair {
    private_key: Zeroizing<Vec<u8>>,
    public_key: Vec<u8>,
}

impl OpenMlsDeviceSigningKeyPair {
    pub fn public_key(&self) -> &[u8] {
        &self.public_key
    }

    pub(crate) fn private_key(&self) -> &[u8] {
        self.private_key.as_slice()
    }
}

impl std::fmt::Debug for OpenMlsDeviceSigningKeyPair {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenMlsDeviceSigningKeyPair")
            .field("private_key", &"redacted")
            .field(
                "public_key",
                &format_args!("<redacted:{}>", self.public_key.len()),
            )
            .finish()
    }
}

pub fn generate_openmls_device_signing_key_pair(
) -> Result<OpenMlsDeviceSigningKeyPair, EnvelopeCryptoError> {
    let provider = FacetsOpenMlsProvider::new()?;
    let (private_key, public_key) = provider
        .crypto()
        .signature_key_gen(SignatureScheme::ED25519)
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningGenerate.rejection(error),
            )
        })?;
    Ok(OpenMlsDeviceSigningKeyPair {
        private_key: Zeroizing::new(private_key),
        public_key,
    })
}

pub fn export_openmls_device_signing_key_pair_bytes(
    key_pair: &OpenMlsDeviceSigningKeyPair,
) -> (Vec<u8>, Zeroizing<Vec<u8>>) {
    (
        key_pair.public_key.clone(),
        Zeroizing::new(key_pair.private_key.as_slice().to_vec()),
    )
}

pub fn openmls_device_signing_key_pair_from_bytes(
    private_key: Zeroizing<Vec<u8>>,
    public_key: Vec<u8>,
) -> Result<OpenMlsDeviceSigningKeyPair, EnvelopeCryptoError> {
    let pair = OpenMlsDeviceSigningKeyPair {
        private_key,
        public_key,
    };
    let signature = sign_openmls_device_authority(&pair, b"facets-device-authority-validate")?;
    verify_openmls_device_authority(
        pair.public_key(),
        b"facets-device-authority-validate",
        &signature,
    )?;
    Ok(pair)
}

#[allow(
    clippy::too_many_arguments,
    reason = "each argument is one relay header field the sealed author signature covers"
)]
pub fn relay_sealed_author_signature_message(
    scope_id: &str,
    stream_id: &str,
    epoch: u64,
    lane_sequence: u64,
    protection_profile: &str,
    kind: &str,
    author_participant_id: &str,
    author_device_id: &str,
    authority_frontier_id: &str,
    frontier_epoch: u64,
    plaintext_body_sha256: &[u8; 32],
) -> Vec<u8> {
    length_prefixed_relay_signed_header(
        b"facets.relay-sealed-author-signature.v2",
        &[
            scope_id.as_bytes(),
            stream_id.as_bytes(),
            &epoch.to_be_bytes(),
            &lane_sequence.to_be_bytes(),
            protection_profile.as_bytes(),
            kind.as_bytes(),
            author_participant_id.as_bytes(),
            author_device_id.as_bytes(),
            authority_frontier_id.as_bytes(),
            &frontier_epoch.to_be_bytes(),
            plaintext_body_sha256,
        ],
    )
}

fn length_prefixed_relay_signed_header(domain: &[u8], fields: &[&[u8]]) -> Vec<u8> {
    std::iter::once(domain)
        .chain(fields.iter().copied())
        .flat_map(|part| {
            let len = (part.len() as u64).to_be_bytes();
            len.into_iter().chain(part.iter().copied())
        })
        .collect()
}

pub struct RemovalManifestRelayHead<'a> {
    pub stream_id: &'a str,
    pub relay_sequence: u64,
}

pub fn removal_manifest_message(
    scope_id: &str,
    removal_epoch: u64,
    commit_identity: &str,
    remover_device_id: &str,
    frozen_heads: &[RemovalManifestRelayHead<'_>],
) -> Vec<u8> {
    let mut ordered = frozen_heads.iter().collect::<Vec<_>>();
    ordered.sort_by(|left, right| left.stream_id.cmp(right.stream_id));
    let mut parts: Vec<Vec<u8>> = vec![
        b"facets.removal-manifest.v1".to_vec(),
        scope_id.as_bytes().to_vec(),
        removal_epoch.to_be_bytes().to_vec(),
        commit_identity.as_bytes().to_vec(),
        remover_device_id.as_bytes().to_vec(),
        (ordered.len() as u64).to_be_bytes().to_vec(),
    ];
    for entry in ordered {
        parts.push(entry.stream_id.as_bytes().to_vec());
        parts.push(entry.relay_sequence.to_be_bytes().to_vec());
    }
    parts
        .into_iter()
        .flat_map(|part| {
            let len = (part.len() as u64).to_be_bytes();
            len.into_iter().chain(part)
        })
        .collect()
}

pub fn sign_openmls_device_authority(
    key_pair: &OpenMlsDeviceSigningKeyPair,
    message: &[u8],
) -> Result<Vec<u8>, EnvelopeCryptoError> {
    let provider = FacetsOpenMlsProvider::new()?;
    provider
        .crypto()
        .sign(
            SignatureScheme::ED25519,
            message,
            key_pair.private_key.as_slice(),
        )
        .map_err(|error| {
            EnvelopeCryptoError::MlsLifecycleFailure(
                crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningSign.rejection(error),
            )
        })
}

pub fn verify_openmls_device_authority(
    public_key: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), EnvelopeCryptoError> {
    let provider = FacetsOpenMlsProvider::new()?;
    provider
        .crypto()
        .verify_signature(SignatureScheme::ED25519, message, public_key, signature)
        .map_err(|error| {
            EnvelopeCryptoError::MlsSignatureMismatch(
                crate::OpenMlsCryptoFailureSite::CryptoDeviceSigningVerify.rejection(error),
            )
        })
}
