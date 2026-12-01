#[cfg(feature = "test-support")]
use crate::digest::Sha256Hasher;
#[cfg(feature = "test-support")]
use std::sync::{Arc, Mutex};

#[cfg(feature = "test-support")]
use super::wrap_cipher::{unwrap_local_root, wrap_local_root};
#[cfg(feature = "test-support")]
use super::{
    compute_vault_lineage_id, wrap_local_root_for_platform_unlock_key, LocalRootSecret,
    PlatformUnlockKeyCreation, PlatformUnlockMaterialSource, PlatformUnlockPeer,
    PlatformUnlockSecret, SoftwarePlatformUnlockKey, VaultPortabilityClass, VaultProviderKind,
};
use super::{
    ProvisionedVaultWrap, UnwrappedVaultRoot, VaultDenialCategory, VaultProviderContext,
    VaultProviderFailure, VaultWrapMetadata, VaultWrapProvider, VaultWrapRequest, WrappedLocalRoot,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct UnavailableVaultProvider;

impl VaultWrapProvider for UnavailableVaultProvider {
    fn current_context(&self) -> Result<VaultProviderContext, VaultProviderFailure> {
        Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::UnavailableProviderContext,
        ))
    }

    fn provision_wrap(
        &self,
        _request: &VaultWrapRequest,
    ) -> Result<ProvisionedVaultWrap, VaultProviderFailure> {
        Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::UnavailableProviderProvision,
        ))
    }

    fn unwrap_wrap(
        &self,
        _metadata: &VaultWrapMetadata,
        _wrapped_root: &WrappedLocalRoot,
        _account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
        Err(VaultProviderFailure::new(
            VaultDenialCategory::ProviderUnavailable,
            crate::VaultProviderDiagnosticClass::UnavailableProviderUnwrap,
        ))
    }
}

#[cfg(feature = "test-support")]
#[derive(Debug, Clone)]
pub struct TestVaultProvider {
    state: Arc<Mutex<TestVaultProviderState>>,
    consult_parking: Arc<std::sync::Condvar>,
}

#[cfg(feature = "test-support")]
#[derive(Clone)]
struct TestVaultProviderState {
    account_subject: String,
    device_binding_id: String,
    provider_kind: VaultProviderKind,
    portability_class: VaultPortabilityClass,
    available: bool,
    bootstrap_context_updates_enabled: bool,
    local_root_seed: Vec<u8>,
    context_consults: usize,
    consults_before_loss: Option<usize>,
    park_consults_after: Option<usize>,
    consult_parked: bool,
}

#[cfg(feature = "test-support")]
impl std::fmt::Debug for TestVaultProviderState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("TestVaultProviderState")
            .field("account_subject", &"redacted")
            .field("device_binding_id", &"redacted")
            .field("provider_kind", &self.provider_kind)
            .field("portability_class", &self.portability_class)
            .field("available", &self.available)
            .field("local_root_seed", &"redacted")
            .finish()
    }
}

#[cfg(feature = "test-support")]
impl Default for TestVaultProvider {
    fn default() -> Self {
        Self::new("account-a", "device-a")
    }
}

#[cfg(feature = "test-support")]
impl TestVaultProvider {
    pub fn new(account_subject: impl Into<String>, device_binding_id: impl Into<String>) -> Self {
        Self {
            state: Arc::new(Mutex::new(TestVaultProviderState {
                account_subject: account_subject.into(),
                device_binding_id: device_binding_id.into(),
                provider_kind: VaultProviderKind::LocalDevice,
                portability_class: VaultPortabilityClass::DeviceBound,
                available: true,
                bootstrap_context_updates_enabled: true,
                local_root_seed: vec![7; 32],
                context_consults: 0,
                consults_before_loss: None,
                park_consults_after: None,
                consult_parked: false,
            })),
            consult_parking: Arc::default(),
        }
    }

    pub fn set_account_subject(&self, account_subject: impl Into<String>) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.account_subject = account_subject.into();
    }

    pub fn set_device_binding_id(&self, device_binding_id: impl Into<String>) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.device_binding_id = device_binding_id.into();
    }

    pub fn set_portability_class(&self, portability_class: VaultPortabilityClass) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.portability_class = portability_class;
    }

    pub fn set_provider_kind(&self, provider_kind: VaultProviderKind) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.provider_kind = provider_kind;
    }

    pub fn set_available(&self, available: bool) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.available = available;
    }

    pub fn context_consults(&self) -> usize {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.context_consults
    }

    pub fn lose_availability_after_consults(&self, consults: usize) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.consults_before_loss = Some(consults);
    }

    pub fn park_context_consults_after(&self, consults: usize) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.park_consults_after = Some(consults);
    }

    pub fn wait_for_parked_context_consult(&self, timeout: std::time::Duration) -> bool {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let (state, _) = self
            .consult_parking
            .wait_timeout_while(state, timeout, |state| !state.consult_parked)
            .unwrap_or_else(|error| error.into_inner());
        state.consult_parked
    }

    pub fn stop_parking_context_consults(&self) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.park_consults_after = None;
        state.consult_parked = false;
        self.consult_parking.notify_all();
    }

    pub fn set_bootstrap_context_updates_enabled(&self, enabled: bool) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.bootstrap_context_updates_enabled = enabled;
    }

    pub fn platform_unlock_device(device_seed: &[u8]) -> Self {
        let device = Self::new("platform-unlock-device", "platform-unlock-device");
        device
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .local_root_seed = device_seed.to_vec();
        device
    }

    pub fn platform_unlock_public_key(&self) -> super::PlatformUnlockPublicKey {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        Self::test_platform_unlock_key(&state).public_key()
    }

    pub fn platform_unlock_secret(
        &self,
        peer: &super::PlatformUnlockPublicKey,
    ) -> Result<PlatformUnlockSecret, VaultProviderFailure> {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        Self::test_platform_unlock_key(&state).derive(peer)
    }

    pub fn platform_unlock_created_response(&self, key_id: &str) -> Vec<u8> {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        Self::test_platform_unlock_key(&state).created_response(key_id)
    }

    pub fn platform_unlock_unwrap_response(
        &self,
        wrap_peer: &super::PlatformUnlockPeer,
    ) -> Result<Vec<u8>, VaultProviderFailure> {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        Self::test_platform_unlock_key(&state).unwrap_response(wrap_peer)
    }

    pub fn platform_unlock_challenge_response(
        &self,
        challenge: &super::PlatformUnlockChallenge,
    ) -> Vec<u8> {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        Self::test_platform_unlock_key(&state)
            .challenge_response(challenge)
            .expect("the test platform unlock key answers a valid challenge")
    }

    pub fn platform_unlock_key_creation(&self) -> PlatformUnlockKeyCreation {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        Self::test_platform_unlock_key_creation(&state)
    }

    #[cfg(feature = "test-support")]
    pub fn fixture_local_root_for_vault(
        &self,
        vault_id: &str,
    ) -> Result<LocalRootSecret, VaultProviderFailure> {
        let state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::ProviderStateUnavailable,
            )
        })?;
        Self::stable_local_root(&state, vault_id)
    }

    fn test_platform_unlock_key(state: &TestVaultProviderState) -> SoftwarePlatformUnlockKey {
        SoftwarePlatformUnlockKey::from_seed(&state.local_root_seed)
    }

    fn test_platform_unlock_key_creation(
        state: &TestVaultProviderState,
    ) -> PlatformUnlockKeyCreation {
        PlatformUnlockKeyCreation::new(
            format!("test-platform-unlock-key::{}", state.device_binding_id),
            Self::test_platform_unlock_key(state).public_key(),
        )
        .expect("test platform unlock key id should be valid")
    }

    fn stable_local_root(
        state: &TestVaultProviderState,
        vault_id: &str,
    ) -> Result<LocalRootSecret, VaultProviderFailure> {
        let mut hasher = Sha256Hasher::default();
        hasher.update(&state.local_root_seed);
        hasher.update(vault_id.as_bytes());
        let digest = hasher.finalize();
        LocalRootSecret::from_bytes(digest.to_vec())
    }
}

#[cfg(feature = "test-support")]
impl VaultWrapProvider for TestVaultProvider {
    fn current_context(&self) -> Result<VaultProviderContext, VaultProviderFailure> {
        let mut state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::ProviderStateUnavailable,
            )
        })?;
        state.context_consults += 1;
        if state
            .park_consults_after
            .is_some_and(|consults| state.context_consults > consults)
        {
            state.consult_parked = true;
            self.consult_parking.notify_all();
            state = self
                .consult_parking
                .wait_while(state, |state| state.park_consults_after.is_some())
                .map_err(|std::sync::PoisonError { .. }| {
                    VaultProviderFailure::new(
                        VaultDenialCategory::ProviderUnavailable,
                        crate::VaultProviderDiagnosticClass::ProviderStateUnavailable,
                    )
                })?;
        }
        match state.consults_before_loss {
            Some(0) => state.available = false,
            Some(remaining) => state.consults_before_loss = Some(remaining - 1),
            None => {}
        }
        if !state.available {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::ProviderUnavailable,
            ));
        }

        Ok(VaultProviderContext {
            account_subject: state.account_subject.clone(),
            device_binding_id: state.device_binding_id.clone(),
            provider_kind: state.provider_kind,
            portability_class: state.portability_class,
        })
    }

    fn set_bootstrap_context(
        &self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<(), VaultProviderFailure> {
        let mut state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::ProviderStateUnavailable,
            )
        })?;
        if !state.bootstrap_context_updates_enabled {
            return Ok(());
        }
        state.account_subject = account_subject.to_string();
        state.device_binding_id = device_binding_id.to_string();
        Ok(())
    }

    fn provision_wrap(
        &self,
        request: &VaultWrapRequest,
    ) -> Result<ProvisionedVaultWrap, VaultProviderFailure> {
        let context = self.current_context()?;
        if context.account_subject != request.account_subject {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::AccountMismatch,
                crate::VaultProviderDiagnosticClass::ProviderAccountMismatch,
            ));
        }
        let state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::ProviderStateUnavailable,
            )
        })?;
        let local_root = Self::stable_local_root(&state, &request.vault_id)?;
        if context.provider_kind == VaultProviderKind::LocalDevice {
            let (wrapped_root, metadata) = wrap_local_root_for_platform_unlock_key(
                &Self::test_platform_unlock_key_creation(&state),
                &context.account_subject,
                &context.device_binding_id,
                &request.vault_id,
                1,
                &local_root,
            )?;
            return Ok(ProvisionedVaultWrap {
                local_root,
                wrapped_root,
                metadata,
            });
        }
        let public_metadata = serde_json::json!({
            "vaultId": request.vault_id,
            "accountSubject": context.account_subject,
            "deviceBindingId": context.device_binding_id,
            "lineageId": compute_vault_lineage_id(&local_root),
        });
        let metadata = VaultWrapMetadata {
            vault_id: request.vault_id.clone(),
            wrap_id: format!("{}::{}", request.vault_id, context.provider_kind.as_str()),
            provider_kind: context.provider_kind,
            portability_class: context.portability_class,
            root_generation: 1,
            public_metadata_json: public_metadata.to_string(),
        };
        let wrapped_root =
            wrap_local_root(&context, &state.local_root_seed, &local_root, &metadata)?;

        Ok(ProvisionedVaultWrap {
            local_root,
            wrapped_root,
            metadata,
        })
    }

    fn unwrap_wrap(
        &self,
        metadata: &VaultWrapMetadata,
        wrapped_root: &WrappedLocalRoot,
        account_subject: &str,
    ) -> Result<UnwrappedVaultRoot, VaultProviderFailure> {
        let context = self.current_context()?;
        if context.account_subject != account_subject {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::AccountMismatch,
                crate::VaultProviderDiagnosticClass::ProviderAccountMismatch,
            ));
        }
        if metadata.provider_kind != context.provider_kind {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::PortableRecoveryRequired,
                crate::VaultProviderDiagnosticClass::ProviderKindMismatch,
            ));
        }
        if metadata.portability_class != context.portability_class {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::PortableRecoveryRequired,
                crate::VaultProviderDiagnosticClass::ProviderPortabilityMismatch,
            ));
        }
        let public_metadata = serde_json::from_str::<serde_json::Value>(
            &metadata.public_metadata_json,
        )
        .map_err(|error| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                match error.classify() {
                    serde_json::error::Category::Io => {
                        crate::VaultProviderDiagnosticClass::TestWrapMetadataJsonIo
                    }
                    serde_json::error::Category::Syntax => {
                        crate::VaultProviderDiagnosticClass::TestWrapMetadataJsonSyntax
                    }
                    serde_json::error::Category::Data => {
                        crate::VaultProviderDiagnosticClass::TestWrapMetadataJsonData
                    }
                    serde_json::error::Category::Eof => {
                        crate::VaultProviderDiagnosticClass::TestWrapMetadataJsonEof
                    }
                },
            )
        })?;
        let bound_device_id = public_metadata
            .get("deviceBindingId")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let bound_vault_id = public_metadata
            .get("vaultId")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        let bound_account_subject = public_metadata
            .get("accountSubject")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        if bound_vault_id != metadata.vault_id {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::VaultBindingMismatch,
            ));
        }
        if bound_account_subject != account_subject {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::AccountMismatch,
                crate::VaultProviderDiagnosticClass::AccountBindingMismatch,
            ));
        }
        if context.portability_class == VaultPortabilityClass::DeviceBound
            && bound_device_id != context.device_binding_id
        {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::DeviceMismatch,
                crate::VaultProviderDiagnosticClass::DeviceBindingMismatch,
            ));
        }

        let state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::ProviderStateUnavailable,
            )
        })?;

        if context.provider_kind == VaultProviderKind::LocalDevice {
            let secret = Self::test_platform_unlock_key(&state)
                .derive(PlatformUnlockPeer::for_wrap(metadata)?.peer_public_key())?;
            return Ok(UnwrappedVaultRoot {
                local_root: unwrap_local_root(
                    &context,
                    secret.expose_bytes(),
                    metadata,
                    wrapped_root,
                )?,
            });
        }
        Ok(UnwrappedVaultRoot {
            local_root: unwrap_local_root(
                &context,
                &state.local_root_seed,
                metadata,
                wrapped_root,
            )?,
        })
    }
}

#[cfg(feature = "test-support")]
impl PlatformUnlockMaterialSource for TestVaultProvider {
    fn created_platform_unlock_key(
        &self,
    ) -> Result<PlatformUnlockKeyCreation, VaultProviderFailure> {
        Ok(self.platform_unlock_key_creation())
    }

    fn platform_unlock_secret(
        &self,
        peer: &PlatformUnlockPeer,
    ) -> Result<PlatformUnlockSecret, VaultProviderFailure> {
        let state = self.state.lock().map_err(|std::sync::PoisonError { .. }| {
            VaultProviderFailure::new(
                VaultDenialCategory::ProviderUnavailable,
                crate::VaultProviderDiagnosticClass::ProviderStateUnavailable,
            )
        })?;
        if peer.key_id() != Self::test_platform_unlock_key_creation(&state).key_id() {
            return Err(VaultProviderFailure::new(
                VaultDenialCategory::PlatformUnlockRequired,
                crate::VaultProviderDiagnosticClass::PlatformUnlockKeyMissing,
            ));
        }
        Self::test_platform_unlock_key(&state).derive(peer.peer_public_key())
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests {
    use super::super::LocalRootDerivation;
    use super::*;

    const LOCAL_ROOT_LEN: usize = 32;

    fn shares_any_local_root_derivation(left: &LocalRootSecret, right: &LocalRootSecret) -> bool {
        LocalRootDerivation::ALL
            .into_iter()
            .any(|purpose| *left.derive(purpose) == *right.derive(purpose))
    }

    #[test]
    fn unit_wrapped_root_ciphertext_is_not_raw_local_root_material() {
        let provider = TestVaultProvider::new("account-a", "device-a");
        let provisioned = provider
            .provision_wrap(&VaultWrapRequest {
                vault_id: "vault-wrapped-root".to_string(),
                account_subject: "account-a".to_string(),
            })
            .expect("wrap should provision");

        let wrapped_bytes = provisioned.wrapped_root.expose_bytes();
        assert!(wrapped_bytes.len() > LOCAL_ROOT_LEN);
        for (offset, window) in wrapped_bytes.windows(LOCAL_ROOT_LEN).enumerate() {
            let window_as_root = LocalRootSecret::from_bytes(window.to_vec())
                .expect("a root-sized window should build a root");
            assert!(
                !shares_any_local_root_derivation(&window_as_root, &provisioned.local_root),
                "wrapped bytes at offset {offset} must not act as the provisioned root"
            );
        }
    }
}
