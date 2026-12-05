use crate::digest::Sha256Hkdf;
use serde::Deserialize;
use zeroize::{Zeroize, Zeroizing};

use super::wrap_cipher::{unwrap_local_root, wrap_local_root};
use super::{
    compute_vault_lineage_id, LocalRootSecret, ProvisionedVaultWrap, UnwrappedVaultRoot,
    VaultDenialCategory, VaultPortabilityClass, VaultProviderContext, VaultProviderFailure,
    VaultProviderKind, VaultWrapMetadata, VaultWrapProvider, VaultWrapRequest, WrappedLocalRoot,
};
use crate::RecoveryPhraseWords;

const RECOVERY_PHRASE_PROVIDER_SEED_HKDF_SALT: &[u8] = b"facets-recovery-root-wrap-seed-v2";
const RECOVERY_PHRASE_PROVIDER_SEED_HKDF_INFO: &[u8] =
    b"facets-recovery-root-wrap-provider-seed-v2";

pub struct RecoveryPhraseVaultProvider {
    context: VaultProviderContext,
    words: RecoveryPhraseWords,
}

impl RecoveryPhraseVaultProvider {
    pub fn new(
        account_subject: impl Into<String>,
        device_binding_id: impl Into<String>,
        words: RecoveryPhraseWords,
    ) -> Self {
        Self {
            context: recovery_context(account_subject.into(), device_binding_id.into()),
            words,
        }
    }
}

impl std::fmt::Debug for RecoveryPhraseVaultProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RecoveryPhraseVaultProvider")
            .field("context", &self.context)
            .field("words", &"redacted")
            .finish()
    }
}

impl VaultWrapProvider for RecoveryPhraseVaultProvider {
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
        wrapped_root: &WrappedLocalRoot,
        account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
        if account_subject != self.context.account_subject {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::AccountMismatch,
                crate::VaultProviderDiagnosticClass::ProviderAccountMismatch,
            ));
        }
        validate_recovery_metadata_binding(account_subject, None, metadata)?;
        let phrase = self.words.to_zeroizing_phrase();
        let seed = recovery_phrase_provider_seed(phrase.as_str())?;
        let local_root = unwrap_local_root(&self.context, seed.as_ref(), metadata, wrapped_root)?;
        Ok(UnwrappedVaultRoot { local_root })
    }
}

pub fn wrap_local_root_with_recovery_phrase(
    phrase: &str,
    account_subject: &str,
    device_binding_id: &str,
    vault_id: &str,
    root_generation: u64,
    local_root: &LocalRootSecret,
) -> Result<(WrappedLocalRoot, VaultWrapMetadata), VaultProviderFailure> {
    let context = recovery_context(account_subject, device_binding_id);
    let metadata = recovery_wrap_metadata(
        vault_id,
        account_subject,
        device_binding_id,
        &compute_vault_lineage_id(local_root),
        root_generation,
    );
    let mut seed = recovery_phrase_provider_seed(phrase)?;
    let wrapped = wrap_local_root(&context, seed.as_ref(), local_root, &metadata);
    seed.zeroize();
    wrapped.map(|wrapped| (wrapped, metadata))
}

pub fn wrap_local_root_with_recovery_phrase_words(
    words: &RecoveryPhraseWords,
    account_subject: &str,
    device_binding_id: &str,
    vault_id: &str,
    root_generation: u64,
    local_root: &LocalRootSecret,
) -> Result<(WrappedLocalRoot, VaultWrapMetadata), VaultProviderFailure> {
    let phrase = words.to_zeroizing_phrase();
    wrap_local_root_with_recovery_phrase(
        phrase.as_str(),
        account_subject,
        device_binding_id,
        vault_id,
        root_generation,
        local_root,
    )
}

pub fn unwrap_local_root_with_recovery_phrase(
    phrase: &str,
    account_subject: &str,
    device_binding_id: &str,
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
    validate_recovery_metadata_binding(account_subject, Some(device_binding_id), metadata)?;
    let context = recovery_context(account_subject, device_binding_id);
    let mut seed = recovery_phrase_provider_seed(phrase)?;
    let local_root = unwrap_local_root(&context, seed.as_ref(), metadata, wrapped_root);
    seed.zeroize();
    local_root.map(|local_root| UnwrappedVaultRoot { local_root })
}

pub fn unwrap_local_root_with_recovery_phrase_words(
    words: &RecoveryPhraseWords,
    account_subject: &str,
    device_binding_id: &str,
    metadata: &VaultWrapMetadata,
    wrapped_root: &WrappedLocalRoot,
) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
    let phrase = words.to_zeroizing_phrase();
    unwrap_local_root_with_recovery_phrase(
        phrase.as_str(),
        account_subject,
        device_binding_id,
        metadata,
        wrapped_root,
    )
}

pub fn validate_portable_recovery_wrap_metadata(
    account_subject: &str,
    metadata: &VaultWrapMetadata,
) -> Result<(), VaultProviderFailure> {
    if metadata.vault_id.trim().is_empty() {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryMetadataVaultIdBlank,
        ));
    }
    if metadata.wrap_id
        != format!(
            "{}::recovery::generation-{}",
            metadata.vault_id, metadata.root_generation
        )
    {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryMetadataWrapIdMismatch,
        ));
    }
    if metadata.root_generation == 0 {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryMetadataGenerationZero,
        ));
    }
    validate_recovery_metadata_binding(account_subject, None, metadata)
}

pub(super) fn recovery_context(
    account_subject: impl Into<String>,
    device_binding_id: impl Into<String>,
) -> VaultProviderContext {
    VaultProviderContext {
        account_subject: account_subject.into(),
        device_binding_id: device_binding_id.into(),
        provider_kind: VaultProviderKind::Recovery,
        portability_class: VaultPortabilityClass::Portable,
    }
}

fn recovery_wrap_metadata(
    vault_id: &str,
    account_subject: &str,
    device_binding_id: &str,
    lineage_id: &str,
    root_generation: u64,
) -> VaultWrapMetadata {
    VaultWrapMetadata {
        wrap_id: format!("{vault_id}::recovery::generation-{root_generation}"),
        vault_id: vault_id.to_string(),
        provider_kind: VaultProviderKind::Recovery,
        portability_class: VaultPortabilityClass::Portable,
        root_generation,
        public_metadata_json: serde_json::json!({
            "vaultId": vault_id,
            "accountSubject": account_subject,
            "deviceBindingId": device_binding_id,
            "lineageId": lineage_id,
        })
        .to_string(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RecoveryPublicMetadataView {
    vault_id: String,
    account_subject: String,
    device_binding_id: String,
    lineage_id: String,
}

pub(super) fn validate_recovery_metadata_binding(
    account_subject: &str,
    expected_device_binding_id: Option<&str>,
    metadata: &VaultWrapMetadata,
) -> Result<(), VaultProviderFailure> {
    if metadata.provider_kind != VaultProviderKind::Recovery {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::PortableRecoveryRequired,
            crate::VaultProviderDiagnosticClass::ProviderKindMismatch,
        ));
    }
    if metadata.portability_class != VaultPortabilityClass::Portable {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::PortableRecoveryRequired,
            crate::VaultProviderDiagnosticClass::ProviderPortabilityMismatch,
        ));
    }
    let public_metadata =
        serde_json::from_str::<RecoveryPublicMetadataView>(&metadata.public_metadata_json)
            .map_err(|error| {
                let diagnostic = match error.classify() {
                    serde_json::error::Category::Io => {
                        crate::VaultProviderDiagnosticClass::RecoveryMetadataJsonIo
                    }
                    serde_json::error::Category::Syntax => {
                        crate::VaultProviderDiagnosticClass::RecoveryMetadataJsonSyntax
                    }
                    serde_json::error::Category::Data => {
                        crate::VaultProviderDiagnosticClass::RecoveryMetadataJsonData
                    }
                    serde_json::error::Category::Eof => {
                        crate::VaultProviderDiagnosticClass::RecoveryMetadataJsonEof
                    }
                };
                VaultProviderFailure::new(VaultDenialCategory::ProviderUnavailable, diagnostic)
            })?;
    if public_metadata.vault_id != metadata.vault_id {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::VaultBindingMismatch,
        ));
    }
    if public_metadata.lineage_id.trim().is_empty() {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryMetadataLineageMissing,
        ));
    }
    if public_metadata.account_subject != account_subject {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::AccountMismatch,
            crate::VaultProviderDiagnosticClass::AccountBindingMismatch,
        ));
    }
    if expected_device_binding_id
        .is_some_and(|device_binding_id| public_metadata.device_binding_id != device_binding_id)
    {
        return Err(VaultProviderFailure::new(
            VaultDenialCategory::DeviceMismatch,
            crate::VaultProviderDiagnosticClass::DeviceBindingMismatch,
        ));
    }
    Ok(())
}

const RECOVERY_PHRASE_PUBLIC_KEY_HKDF_SALT: &[u8] = b"facets-recovery-phrase-public-key-salt-v1";
const RECOVERY_PHRASE_PUBLIC_KEY_HKDF_INFO: &[u8] = b"facets-recovery-phrase-xwing-seed-v1";
pub const RECOVERY_PHRASE_PUBLIC_KEY_BYTES: usize =
    crate::mls::openmls_group_state::FACETS_HPKE_PUBLIC_KEY_BYTES;

pub fn recovery_phrase_public_key(
    words: &super::recovery_phrase::RecoveryPhraseWords,
) -> Result<[u8; RECOVERY_PHRASE_PUBLIC_KEY_BYTES], VaultProviderFailure> {
    let phrase = words.to_zeroizing_phrase();
    let mnemonic = super::recovery_phrase::parse_bip39_phrase(&phrase)?;
    let bip39_seed = Zeroizing::new(mnemonic.to_seed_normalized(""));
    let mut secret = Zeroizing::new([0_u8; 32]);
    Sha256Hkdf::new(
        Some(RECOVERY_PHRASE_PUBLIC_KEY_HKDF_SALT),
        bip39_seed.as_ref(),
    )
    .expand(RECOVERY_PHRASE_PUBLIC_KEY_HKDF_INFO, secret.as_mut())
    .map_err(|hkdf::InvalidLength| {
        VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::RecoveryPhrasePublicKeyUnavailable,
        )
    })?;
    crate::mls::openmls_group_state::facets_hpke_key_pair(secret.as_slice())
        .map_err(recovery_phrase_x_wing_key_unavailable)?
        .public
        .try_into()
        .map_err(recovery_phrase_x_wing_key_unavailable)
}

fn recovery_phrase_x_wing_key_unavailable<Cause>(_: Cause) -> VaultProviderFailure {
    VaultProviderFailure::new(
        VaultDenialCategory::ProviderUnavailable,
        crate::VaultProviderDiagnosticClass::RecoveryPhraseXWingKeyUnavailable,
    )
}

fn recovery_phrase_provider_seed(
    phrase: &str,
) -> Result<Zeroizing<[u8; 32]>, VaultProviderFailure> {
    let mnemonic = super::recovery_phrase::parse_bip39_phrase(phrase)?;
    let bip39_seed = Zeroizing::new(mnemonic.to_seed_normalized(""));
    let hkdf = Sha256Hkdf::new(
        Some(RECOVERY_PHRASE_PROVIDER_SEED_HKDF_SALT),
        bip39_seed.as_ref(),
    );
    let mut provider_seed = [0_u8; 32];
    hkdf.expand(RECOVERY_PHRASE_PROVIDER_SEED_HKDF_INFO, &mut provider_seed)
        .map_err(|hkdf::InvalidLength| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::RecoveryProviderSeedUnavailable,
            )
        })?;
    Ok(Zeroizing::new(provider_seed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_recovery_phrase;

    #[test]
    fn the_phrase_public_key_is_fixed_by_the_phrase_and_differs_per_phrase() {
        let words = |phrase: &str| {
            super::super::recovery_phrase::RecoveryPhraseWords::from_ordered_words(
                phrase.split_whitespace(),
            )
            .expect("words")
        };
        let known = words("abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art");
        assert_eq!(
            recovery_phrase_public_key(&known).expect("key"),
            recovery_phrase_public_key(&known).expect("same key"),
            "the phrase key is a function of the phrase"
        );
        let other = generate_recovery_phrase();
        assert_ne!(
            recovery_phrase_public_key(&known).expect("key"),
            recovery_phrase_public_key(&other).expect("other key")
        );
    }

    #[test]
    fn recovery_phrase_wrap_recovers_root_and_rejects_wrong_phrase() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let recovery_phrase = generate_recovery_phrase().to_zeroizing_phrase();
        let wrong_phrase = generate_recovery_phrase().to_zeroizing_phrase();

        let (wrapped, metadata) = wrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            "vault-a",
            1,
            &local_root,
        )
        .expect("recovery phrase should wrap local root");
        let recovered = unwrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            &metadata,
            &wrapped,
        )
        .expect("matching phrase should unwrap local root");
        let denied = unwrap_local_root_with_recovery_phrase(
            &wrong_phrase,
            "account-a",
            "device-a",
            &metadata,
            &wrapped,
        );

        assert_eq!(
            recovered.local_root.expose_bytes(),
            local_root.expose_bytes()
        );
        assert!(denied.is_err());
    }

    #[test]
    fn recovery_phrase_provider_exposes_portable_recovery_context_and_unwraps_suite_two() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let words = generate_recovery_phrase();
        let wrong_words = generate_recovery_phrase();
        let (wrapped, metadata) = wrap_local_root_with_recovery_phrase_words(
            &words,
            "account-a",
            "device-a",
            "vault-a",
            1,
            &local_root,
        )
        .expect("recovery phrase should wrap local root");
        let provider = RecoveryPhraseVaultProvider::new("account-a", "device-a", words);
        let context = provider
            .current_context()
            .expect("recovery provider context should be available");

        let recovered = provider
            .unwrap_wrap(&metadata, &wrapped, "account-a")
            .expect("matching recovery provider should unwrap local root");
        let wrong_provider = RecoveryPhraseVaultProvider::new("account-a", "device-a", wrong_words);
        let denied = wrong_provider.unwrap_wrap(&metadata, &wrapped, "account-a");

        assert_eq!(context.provider_kind, VaultProviderKind::Recovery);
        assert_eq!(context.portability_class, VaultPortabilityClass::Portable);
        assert_eq!(
            recovered.local_root.expose_bytes(),
            local_root.expose_bytes()
        );
        assert!(denied.is_err());
    }

    #[test]
    fn portable_recovery_metadata_validation_rejects_authority_tuple_drift() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let recovery_phrase = generate_recovery_phrase().to_zeroizing_phrase();
        let (_, metadata) = wrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            "vault-a",
            1,
            &local_root,
        )
        .expect("recovery phrase should wrap local root");

        let mut cases = Vec::new();
        cases.push(("account-b", metadata.clone()));
        let mut wrong_vault = metadata.clone();
        wrong_vault.vault_id = "vault-b".to_string();
        cases.push(("account-a", wrong_vault));
        let mut wrong_wrap_id = metadata.clone();
        wrong_wrap_id.wrap_id = "vault-a::recovery::generation-2".to_string();
        cases.push(("account-a", wrong_wrap_id));
        let mut device_key_shaped = metadata.clone();
        let mut public_metadata =
            serde_json::from_str::<serde_json::Value>(&device_key_shaped.public_metadata_json)
                .expect("metadata should parse");
        public_metadata
            .as_object_mut()
            .expect("metadata should be an object")
            .insert(
                "platformUnlockKeyId".to_string(),
                serde_json::json!("platform-unlock-key-a"),
            );
        device_key_shaped.public_metadata_json = public_metadata.to_string();
        cases.push(("account-a", device_key_shaped));

        assert!(validate_portable_recovery_wrap_metadata("account-a", &metadata).is_ok());
        for (account_subject, candidate) in cases {
            assert!(validate_portable_recovery_wrap_metadata(account_subject, &candidate).is_err());
        }
    }

    #[test]
    fn recovery_phrase_unwrap_rejects_device_key_bound_recovery_metadata() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let recovery_phrase = generate_recovery_phrase().to_zeroizing_phrase();
        let (wrapped, metadata) = wrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            "vault-a",
            1,
            &local_root,
        )
        .expect("recovery phrase should wrap local root");
        let mut public_metadata =
            serde_json::from_str::<serde_json::Value>(&metadata.public_metadata_json)
                .expect("metadata should parse");
        public_metadata["platformUnlockKeyId"] =
            serde_json::Value::String("not-recovery-metadata".to_string());
        let mut device_key_bound_metadata = metadata;
        device_key_bound_metadata.public_metadata_json = public_metadata.to_string();

        let denied = unwrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            &device_key_bound_metadata,
            &wrapped,
        )
        .err()
        .expect("recovery wrap metadata must not carry a device unlock key binding");

        assert_eq!(
            denied.diagnostic_class(),
            crate::VaultProviderDiagnosticClass::RecoveryMetadataJsonData
        );
    }

    #[test]
    fn recovery_phrase_provider_seed_uses_bip39_seed_derivation() {
        let phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
        let spaced_phrase = "  ABANDON abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon ART  ";
        let expected_seed = [
            0xb2, 0x35, 0xc4, 0x3b, 0x36, 0xaa, 0xd3, 0xf1, 0xf4, 0xbc, 0xb6, 0xe6, 0x6e, 0x02,
            0x48, 0x62, 0xdc, 0x39, 0x3d, 0xd6, 0x95, 0x53, 0xad, 0x7c, 0x3f, 0x39, 0xeb, 0x8b,
            0xcf, 0x4d, 0xab, 0x56,
        ];
        let seed = recovery_phrase_provider_seed(phrase).expect("phrase should derive seed");
        let spaced_seed = recovery_phrase_provider_seed(spaced_phrase)
            .expect("normalized phrase should derive seed");

        assert_eq!(seed.as_ref(), &expected_seed);
        assert_eq!(spaced_seed.as_ref(), seed.as_ref());
    }

    #[test]
    fn malformed_recovery_phrase_is_rejected_before_wrap_or_unwrap() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let recovery_phrase = generate_recovery_phrase().to_zeroizing_phrase();
        let (wrapped, metadata) = wrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            "vault-a",
            1,
            &local_root,
        )
        .expect("valid phrase should wrap local root");

        let wrap_denial = wrap_local_root_with_recovery_phrase(
            "not a valid recovery phrase",
            "account-a",
            "device-a",
            "vault-a",
            1,
            &local_root,
        );
        let unwrap_denial = unwrap_local_root_with_recovery_phrase(
            "not a valid recovery phrase",
            "account-a",
            "device-a",
            &metadata,
            &wrapped,
        );

        assert!(wrap_denial.is_err());
        assert!(unwrap_denial.is_err());
    }

    #[test]
    fn recovery_phrase_unwrap_requires_matching_account_and_device_context() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let recovery_phrase = generate_recovery_phrase().to_zeroizing_phrase();
        let (wrapped, metadata) = wrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            "vault-a",
            1,
            &local_root,
        )
        .expect("valid phrase should wrap local root");

        let wrong_account = unwrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-b",
            "device-a",
            &metadata,
            &wrapped,
        );
        let wrong_device = unwrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-b",
            &metadata,
            &wrapped,
        );

        assert!(wrong_account.is_err());
        assert!(wrong_device.is_err());
    }

    #[test]
    fn recovery_phrase_generation_changes_metadata_without_breaking_valid_unwrap() {
        let local_root =
            LocalRootSecret::from_bytes(vec![7_u8; 32]).expect("test local root should build");
        let recovery_phrase = generate_recovery_phrase().to_zeroizing_phrase();

        let (generation_one_wrapped, generation_one_metadata) =
            wrap_local_root_with_recovery_phrase(
                &recovery_phrase,
                "account-a",
                "device-a",
                "vault-a",
                1,
                &local_root,
            )
            .expect("first generation should wrap");
        let (generation_two_wrapped, generation_two_metadata) =
            wrap_local_root_with_recovery_phrase(
                &recovery_phrase,
                "account-a",
                "device-a",
                "vault-a",
                2,
                &local_root,
            )
            .expect("second generation should wrap");

        assert_ne!(
            generation_one_metadata.wrap_id,
            generation_two_metadata.wrap_id
        );
        assert_ne!(
            generation_one_metadata.root_generation,
            generation_two_metadata.root_generation
        );

        let recovered_one = unwrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            &generation_one_metadata,
            &generation_one_wrapped,
        )
        .expect("first generation should unwrap");
        let recovered_two = unwrap_local_root_with_recovery_phrase(
            &recovery_phrase,
            "account-a",
            "device-a",
            &generation_two_metadata,
            &generation_two_wrapped,
        )
        .expect("second generation should unwrap");

        assert_eq!(
            recovered_one.local_root.expose_bytes(),
            local_root.expose_bytes()
        );
        assert_eq!(
            recovered_two.local_root.expose_bytes(),
            local_root.expose_bytes()
        );
    }
}
