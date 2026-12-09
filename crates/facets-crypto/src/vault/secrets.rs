use super::{VaultDenialCategory, VaultProviderFailure};
use crate::digest::hkdf_sha256_32;
use zeroize::{Zeroize, Zeroizing};

const LOCAL_ROOT_DERIVED_KEY_LEN: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalRootDerivation {
    SqlcipherPassphrase,
    VaultLineageId,
    AccountBindingSigningKey,
    InviteInboxSeed,
    RecoveryRootBindingKey,
    BackupEncryptionKey,
    SpaceMemberSigningKey,
    SpaceDirectoryKey,
    QuickThoughtsKey,
    DeviceListKey,
    TrustDecisionsKey,
    AccountInvitesKey,
    ProfileKey,
    NoticesKey,
    SpaceMemberRegistrationToken,
    SpaceDeviceLabelSeed,
    InviteEnvelopeOwnerSecret,
    PushWake,
}

impl LocalRootDerivation {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 18] = [
        Self::SqlcipherPassphrase,
        Self::VaultLineageId,
        Self::AccountBindingSigningKey,
        Self::InviteInboxSeed,
        Self::RecoveryRootBindingKey,
        Self::BackupEncryptionKey,
        Self::SpaceMemberSigningKey,
        Self::SpaceDirectoryKey,
        Self::QuickThoughtsKey,
        Self::DeviceListKey,
        Self::TrustDecisionsKey,
        Self::AccountInvitesKey,
        Self::ProfileKey,
        Self::NoticesKey,
        Self::SpaceMemberRegistrationToken,
        Self::SpaceDeviceLabelSeed,
        Self::InviteEnvelopeOwnerSecret,
        Self::PushWake,
    ];

    fn hkdf_salt_and_info(self) -> (Option<&'static [u8]>, &'static [u8]) {
        match self {
            Self::SqlcipherPassphrase => (
                Some(b"facets.sqlcipher-passphrase.v1"),
                b"facets.sqlcipher-passphrase.v1",
            ),
            Self::VaultLineageId => (Some(b"facets.vault-lineage.v1"), b"facets.vault-lineage.v1"),
            Self::AccountBindingSigningKey => (None, b"facets-account-binding-signing-key-v1"),
            Self::InviteInboxSeed => (None, b"facets-invite-inbox-xwing-seed-v1"),
            Self::RecoveryRootBindingKey => {
                (None, super::wrap_cipher::RECOVERY_ROOT_BINDING_DOMAIN)
            }
            Self::BackupEncryptionKey => (None, b"facets-backup-encryption-key-v1"),
            Self::SpaceMemberSigningKey => (None, b"facets-space-member-key-v1"),
            Self::SpaceDirectoryKey => (None, b"facets-space-directory-v1"),
            Self::QuickThoughtsKey => (None, b"facets-quick-thoughts-v1"),
            Self::DeviceListKey => (None, b"facets-device-list-v1"),
            Self::TrustDecisionsKey => (None, b"facets-trust-decisions-v1"),
            Self::AccountInvitesKey => (None, b"facets-account-invites-v1"),
            Self::ProfileKey => (None, b"facets-profile-key-v1"),
            Self::NoticesKey => (None, b"facets-notices-v1"),
            Self::SpaceMemberRegistrationToken => {
                (None, b"facets-space-member-registration-token-v1")
            }
            Self::SpaceDeviceLabelSeed => (None, b"facets-space-device-label-seed-v1"),
            Self::InviteEnvelopeOwnerSecret => (None, b"facets-invite-envelope-owner-secret-v1"),
            Self::PushWake => (None, b"facets-push-wake-secret-v1"),
        }
    }
}

pub struct LocalRootSecret {
    bytes: Vec<u8>,
}

impl LocalRootSecret {
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Self, VaultProviderFailure> {
        let mut bytes = bytes.into();
        if bytes.is_empty() {
            bytes.zeroize();
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::EmptyLocalRoot,
            ));
        }
        Ok(Self { bytes })
    }

    pub(crate) fn derive(
        &self,
        purpose: LocalRootDerivation,
    ) -> Zeroizing<[u8; LOCAL_ROOT_DERIVED_KEY_LEN]> {
        let (salt, info) = purpose.hkdf_salt_and_info();
        hkdf_sha256_32(salt, &self.bytes, info)
    }

    pub(crate) fn derive_for(
        &self,
        purpose: LocalRootDerivation,
        context: &[u8],
    ) -> Zeroizing<[u8; LOCAL_ROOT_DERIVED_KEY_LEN]> {
        let (salt, info) = purpose.hkdf_salt_and_info();
        let mut contextual_info = Zeroizing::new(info.to_vec());
        crate::length_prefixed::append_length_prefixed(&mut contextual_info, context);
        hkdf_sha256_32(salt, &self.bytes, &contextual_info)
    }

    pub(in crate::vault) fn expose_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

impl std::fmt::Debug for LocalRootSecret {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LocalRootSecret")
            .field("bytes", &"redacted")
            .finish()
    }
}

impl Drop for LocalRootSecret {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
}

#[derive(PartialEq, Eq)]
pub struct WrappedLocalRoot {
    bytes: Vec<u8>,
}

impl WrappedLocalRoot {
    pub fn from_bytes(bytes: impl Into<Vec<u8>>) -> Result<Self, VaultProviderFailure> {
        let mut bytes = bytes.into();
        if bytes.is_empty() {
            bytes.zeroize();
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::EmptyWrappedRoot,
            ));
        }
        Ok(Self { bytes })
    }

    pub fn expose_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn try_clone(&self) -> Result<Self, VaultProviderFailure> {
        Self::from_bytes(self.bytes.clone())
    }
}

impl std::fmt::Debug for WrappedLocalRoot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WrappedLocalRoot")
            .field("bytes", &"redacted")
            .finish()
    }
}

impl Drop for WrappedLocalRoot {
    fn drop(&mut self) {
        self.bytes.zeroize();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    fn expected_output(purpose: LocalRootDerivation) -> &'static str {
        match purpose {
            LocalRootDerivation::SqlcipherPassphrase => {
                "9753ed3637a5f7d7d9d3b5498d6f4695573a1ff20eb17cec30e368e52d57f7e6"
            }
            LocalRootDerivation::VaultLineageId => {
                "6a606429a5415a3ec6bb1dc491afc94523c7c494673282468ed2bd7f5f5ac228"
            }
            LocalRootDerivation::AccountBindingSigningKey => {
                "ec72c3ccf5bb48b5dfbbcaa6c6f66d3d066ca63ebef2dfae843bb4bc583418a1"
            }
            LocalRootDerivation::InviteInboxSeed => {
                "f386373723843fb382f35902b93cc3b4326354cdba6a3bef00debc933a5962f7"
            }
            LocalRootDerivation::RecoveryRootBindingKey => {
                "2bfb87a610ce8fc31281983047df7cb31e7964bed90f9e51b707e33ec00c8922"
            }
            LocalRootDerivation::BackupEncryptionKey => {
                "82c5f544c4bde226e7bbdf2b75e9cce2c4787d25a649826874ade5ab68bdccb1"
            }
            LocalRootDerivation::SpaceMemberSigningKey => {
                "2d137d7c87f036bf442b57cf589a700452981da7121e4ee03c0374ceb7590f49"
            }
            LocalRootDerivation::SpaceDirectoryKey => {
                "9883c9767460cd5562c30d601ff8ca5e70143d4c1c179b89ce5004d8cdcf2ad4"
            }
            LocalRootDerivation::QuickThoughtsKey => {
                "9e4938d7e3e70f7273e3e13c7c1e03dfe938e783b008c9f3106ffb6dcdd70366"
            }
            LocalRootDerivation::DeviceListKey => {
                "14e6684dad0511a16531315bc121f95b201aab53d06ed741e69c100f709f08b4"
            }
            LocalRootDerivation::TrustDecisionsKey => {
                "5a191c80cc13cf82a55b22642e14ce41a2b520918f4f9da689ba7fe636cc272a"
            }
            LocalRootDerivation::AccountInvitesKey => {
                "5e763a6fdfdc632562ef88434bc6d9857df88777a927a13dbfcca330b957b2cd"
            }
            LocalRootDerivation::ProfileKey => {
                "e2a30c15c803553fd5ff64647aa2bf1d8ed5ef2db8142289803efa1ed3f770a7"
            }
            LocalRootDerivation::NoticesKey => {
                "355ffd18f0412af75ff2786bbf106015083232e86febe1c6e92e80a3f4cadff2"
            }
            LocalRootDerivation::SpaceMemberRegistrationToken => {
                "269d2349a2e4471e55c52cce80a66ba4c727beb3b451f17ef6ee896eb0146410"
            }
            LocalRootDerivation::SpaceDeviceLabelSeed => {
                "e49cfec6ab95e9fe7fff4b6fa2be143c76ea456770ee70150dd87ab9edc74537"
            }
            LocalRootDerivation::InviteEnvelopeOwnerSecret => {
                "231e14babd737cce913fd379335af231c68339ce058207eae02062eb54195769"
            }
            LocalRootDerivation::PushWake => {
                "9f55aaecfd1221d96dce546080b4267c9d37b2d350ce6d90d6bb5fddefd88b3d"
            }
        }
    }

    #[test]
    fn root_secrets_debug_never_renders_their_bytes() {
        let known = [0x5a_u8; 32];
        let known_rendering = format!("{:?}", known.to_vec());
        let root = LocalRootSecret::from_bytes(known.to_vec()).expect("root from known bytes");
        let wrapped =
            WrappedLocalRoot::from_bytes(known.to_vec()).expect("wrapped from known bytes");
        for rendering in [format!("{root:?}"), format!("{wrapped:?}")] {
            assert!(!rendering.contains(&known_rendering), "{rendering}");
            assert!(!rendering.contains("90, 90"), "{rendering}");
            assert!(rendering.contains("redacted"), "{rendering}");
        }
    }

    #[test]
    fn every_purpose_derives_its_known_answer_and_no_two_purposes_collide() {
        let root = LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test root");
        let outputs: Vec<_> = LocalRootDerivation::ALL
            .iter()
            .map(|purpose| (*purpose, hex(root.derive(*purpose).as_ref())))
            .collect();

        for (purpose, output) in &outputs {
            assert_eq!(output, expected_output(*purpose), "{purpose:?}");
            assert_ne!(
                output,
                "4bb06f8e4e3a7715d201d573d0aa423762e55dabd61a2c02278fa56cc6d294e0"
            );
        }
        for (index, (left_purpose, left)) in outputs.iter().enumerate() {
            for (right_purpose, right) in &outputs[index + 1..] {
                assert_ne!(
                    left, right,
                    "{left_purpose:?} collides with {right_purpose:?}"
                );
                assert_ne!(
                    left_purpose.hkdf_salt_and_info(),
                    right_purpose.hkdf_salt_and_info()
                );
            }
        }
    }

    #[test]
    fn derivations_are_bound_to_the_root() {
        let first = LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test root");
        let second = LocalRootSecret::from_bytes(vec![8_u8; 32]).expect("test root");
        for purpose in LocalRootDerivation::ALL {
            assert_ne!(first.derive(purpose), second.derive(purpose), "{purpose:?}");
        }
    }
}
