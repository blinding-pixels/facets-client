use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_crypto::Zeroize;
use facets_crypto::{
    validate_portable_recovery_wrap_metadata, VaultPortabilityClass, VaultProviderKind,
    VaultWrapMetadata, WrappedLocalRoot, RECOVERY_ROOT_BINDING_MAC_LEN,
};
use facets_store::{
    NewVaultBootstrapManifest, NewVaultRootWrap, RootWrapPublicMetadata, VaultBootstrapLifecycle,
};
use facets_sync::{
    relay::transport::{
        account_recovery::{
            AccountRecoveryWrapResponse, ACCOUNT_RECOVERY_METADATA_MAX_BYTES,
            ACCOUNT_RECOVERY_WRAP_MAX_BYTES,
        },
        vault_backups::{
            VAULT_BACKUP_RECOVERY_LINK_CALLBACK_URI, VAULT_BACKUP_RECOVERY_LINK_TTL_SECONDS,
        },
    },
    HttpRelayClient, RelayErrorCode,
};

use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{RuntimeAccountRecoveryFailure, RuntimeLockedBootstrapLifecycle};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeAccountRecoveryPrepareStatus {
    Pending,
    Prepared,
}

pub struct RuntimeAccountRecoveryLinkSession {
    pub(crate) challenge_id: String,
    pub(crate) short_code: String,
    pub(crate) challenge_nonce: String,
    website_url: String,
    expires_at_epoch_seconds: i64,
}

impl RuntimeAccountRecoveryLinkSession {
    pub fn create(website_base_url: Option<&str>) -> Result<Self, RuntimeAccountRecoveryFailure> {
        let now = facets_clock_entropy::positive_unix_time_ms()
            .and_then(|unix_ms| match i64::try_from(unix_ms / 1_000) {
                Ok(seconds) => Some(seconds),
                Err(std::num::TryFromIntError { .. }) => None,
            })
            .ok_or(RuntimeAccountRecoveryFailure::SystemTimeUnavailable)?;
        let challenge_id = format!("vbak_link_{}", uuid::Uuid::new_v4());
        let challenge_nonce = super::link::random_url_token(32);
        let mut random = [0_u8; 4];
        facets_clock_entropy::try_fill_bytes(&mut random).map_err(
            |facets_clock_entropy::EntropyUnavailable| {
                RuntimeAccountRecoveryFailure::EntropyUnavailable
            },
        )?;
        let short_code = format!("{:06}", u32::from_le_bytes(random) % 1_000_000);
        let expires_at_epoch_seconds = now + VAULT_BACKUP_RECOVERY_LINK_TTL_SECONDS;
        let expires_at = expires_at_epoch_seconds.to_string();
        let mut website_url = super::link::allowed_sync_link_base_url(website_base_url)
            .ok_or(RuntimeAccountRecoveryFailure::LinkUrlUntrusted)?;
        website_url.query_pairs_mut().extend_pairs([
            ("flow", "backup-recovery"),
            ("challenge", challenge_id.as_str()),
            ("code", short_code.as_str()),
            ("nonce", challenge_nonce.as_str()),
            ("callbackUri", VAULT_BACKUP_RECOVERY_LINK_CALLBACK_URI),
            ("expiresAt", expires_at.as_str()),
        ]);
        Ok(Self {
            challenge_id,
            short_code,
            challenge_nonce,
            website_url: website_url.to_string(),
            expires_at_epoch_seconds,
        })
    }

    pub fn website_url(&self) -> &str {
        &self.website_url
    }

    pub fn callback_uri(&self) -> &'static str {
        VAULT_BACKUP_RECOVERY_LINK_CALLBACK_URI
    }
}

impl Drop for RuntimeAccountRecoveryLinkSession {
    fn drop(&mut self) {
        self.challenge_id.zeroize();
        self.short_code.zeroize();
        self.challenge_nonce.zeroize();
        self.website_url.zeroize();
    }
}

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub async fn poll_account_recovery_link_and_prepare(
        &self,
        session: &RuntimeAccountRecoveryLinkSession,
    ) -> Result<RuntimeAccountRecoveryPrepareStatus, RuntimeAccountRecoveryFailure> {
        if self.authority.state() != LocalRuntimeState::Locked
            || !matches!(
                self.query_locked_bootstrap_status().lifecycle,
                RuntimeLockedBootstrapLifecycle::Uninitialized
                    | RuntimeLockedBootstrapLifecycle::TransferPending
            )
        {
            return Err(RuntimeAccountRecoveryFailure::UnlockPathInvalid);
        }
        let Some(client) = self.signed_in_recovery_link_relay(session).await? else {
            return Ok(RuntimeAccountRecoveryPrepareStatus::Pending);
        };
        let response = client
            .fetch_account_recovery_wrap_async(
                &session.challenge_id,
                &session.short_code,
                &session.challenge_nonce,
            )
            .await
            .map_err(
                |error| match error.relay_error().map(|response| response.code) {
                    Some(RelayErrorCode::RateLimited) => RuntimeAccountRecoveryFailure::CoolingDown,
                    _ => map_recovery_relay_error(self.diagnostics, &error),
                },
            )?;
        self.prepare_account_recovery_wrap(response)?;
        Ok(RuntimeAccountRecoveryPrepareStatus::Prepared)
    }

    pub async fn account_recovery_link_signed_in(
        &self,
        session: &RuntimeAccountRecoveryLinkSession,
    ) -> Result<bool, RuntimeAccountRecoveryFailure> {
        Ok(self.signed_in_recovery_link_relay(session).await?.is_some())
    }

    async fn signed_in_recovery_link_relay(
        &self,
        session: &RuntimeAccountRecoveryLinkSession,
    ) -> Result<Option<HttpRelayClient>, RuntimeAccountRecoveryFailure> {
        let now = facets_clock_entropy::positive_unix_time_ms()
            .and_then(|unix_ms| match i64::try_from(unix_ms / 1_000) {
                Ok(seconds) => Some(seconds),
                Err(std::num::TryFromIntError { .. }) => None,
            })
            .ok_or(RuntimeAccountRecoveryFailure::SystemTimeUnavailable)?;
        if now >= session.expires_at_epoch_seconds {
            return Err(RuntimeAccountRecoveryFailure::LinkExpired);
        }
        let config = self
            .host
            .configured_account_recovery_relay_config()
            .map_err(|error| map_recovery_relay_error(self.diagnostics, &error))?
            .ok_or(RuntimeAccountRecoveryFailure::ProviderUnavailable)?;
        let client = self
            .host
            .configured_relay_http_client(config)
            .map_err(|error| map_recovery_relay_error(self.diagnostics, &error))?;
        let status = client
            .account_recovery_link_status_async(
                &session.challenge_id,
                &session.short_code,
                &session.challenge_nonce,
            )
            .await
            .map_err(|error| map_recovery_relay_error(self.diagnostics, &error))?;
        match status.status.as_str() {
            "pending" if status.expires_at_epoch_seconds.is_none() => Ok(None),
            "acknowledged"
                if status.expires_at_epoch_seconds == Some(session.expires_at_epoch_seconds) =>
            {
                Ok(Some(client))
            }
            "consumed" => Err(RuntimeAccountRecoveryFailure::LinkConsumed),
            "pending" => Err(RuntimeAccountRecoveryFailure::RelayPendingExpiryUnexpected),
            "acknowledged" if status.expires_at_epoch_seconds.is_none() => {
                Err(RuntimeAccountRecoveryFailure::RelayAcknowledgementExpiryMissing)
            }
            "acknowledged" => {
                Err(RuntimeAccountRecoveryFailure::RelayAcknowledgementExpiryMismatch)
            }
            _ => Err(RuntimeAccountRecoveryFailure::RelayStatusUnsupported),
        }
    }

    pub fn discard_account_recovery_attempt(&self) -> Result<bool, RuntimeAccountRecoveryFailure> {
        let mut store = self.vault_bootstrap_store.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            RuntimeAccountRecoveryFailure::DiscardStorePoisoned
        })?;
        let profile = store
            .load_vault_bootstrap_profile()
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::LOCAL_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) }, crate::RuntimeStoreAccessError::Store(error.clone()).diagnostic_retryable());
                RuntimeAccountRecoveryFailure::Store(
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                )
            })?
            .ok_or(RuntimeAccountRecoveryFailure::DiscardProfileMissing)?;
        if profile.lifecycle != VaultBootstrapLifecycle::RecoveryPending {
            return Ok(false);
        }
        store.reset_interrupted_bootstrap().map_err(|error| {
            self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::LOCAL_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) }, crate::RuntimeStoreAccessError::Store(error.clone()).diagnostic_retryable());
            RuntimeAccountRecoveryFailure::Store(
                { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
            )
        })
    }

    #[cfg(feature = "test-support")]
    pub fn prepare_account_recovery_wrap_for_test(
        &self,
        response: AccountRecoveryWrapResponse,
    ) -> Result<(), RuntimeAccountRecoveryFailure> {
        self.prepare_account_recovery_wrap(response)
    }

    pub(crate) fn prepare_account_recovery_wrap(
        &self,
        response: AccountRecoveryWrapResponse,
    ) -> Result<(), RuntimeAccountRecoveryFailure> {
        let mut store = self.vault_bootstrap_store.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            RuntimeAccountRecoveryFailure::PrepareStorePoisoned
        })?;
        store
            .discard_unapplied_vault_bootstrap_transfer()
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::LOCAL_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) }, crate::RuntimeStoreAccessError::Store(error.clone()).diagnostic_retryable());
                RuntimeAccountRecoveryFailure::Store(
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                )
            })?;
        let profile = store
            .load_vault_bootstrap_profile()
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::LOCAL_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) }, crate::RuntimeStoreAccessError::Store(error.clone()).diagnostic_retryable());
                RuntimeAccountRecoveryFailure::Store(
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                )
            })?
            .ok_or(RuntimeAccountRecoveryFailure::PrepareProfileMissing)?;
        if !matches!(
            profile.lifecycle,
            VaultBootstrapLifecycle::Uninitialized | VaultBootstrapLifecycle::TransferPending
        ) {
            return Err(RuntimeAccountRecoveryFailure::PrepareLifecycleInvalid);
        }
        if profile.committed_generation != 0 {
            return Err(RuntimeAccountRecoveryFailure::PrepareCommittedGenerationInvalid);
        }
        if profile.pending_generation.is_some() {
            return Err(RuntimeAccountRecoveryFailure::PreparePendingGenerationPresent);
        }
        drop(store);
        let published_assertion = response
            .published_identity_assertion_base64
            .as_deref()
            .map(|published| STANDARD.decode(published))
            .transpose()
            .map_err(|error| {
                RuntimeAccountRecoveryFailure::WrapPublishedAssertionBase64((&error).into())
            })?;
        let account_subject = response.facets_account_id.clone();
        let manifest = recovery_pending_manifest(response, profile.lifecycle, self.diagnostics)?;
        self.host
            .set_bootstrap_context(&manifest.account_subject, &manifest.device_binding_id)
            .map_err(|error| {
                RuntimeAccountRecoveryFailure::Security(error.security_failure_diagnostic_class())
            })?;
        let mut store = self.vault_bootstrap_store.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            RuntimeAccountRecoveryFailure::PrepareStageStorePoisoned
        })?;
        store
            .keep_recovery_published_identity_assertion(
                &account_subject,
                published_assertion.as_deref(),
            )
            .map_err(|error| {
                RuntimeAccountRecoveryFailure::Store({
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        &error,
                    );
                    crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error)
                })
            })?;
        let staged = store
            .stage_vault_bootstrap_manifest(manifest)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::LOCAL_STORE, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) }, crate::RuntimeStoreAccessError::Store(error.clone()).diagnostic_retryable());
                RuntimeAccountRecoveryFailure::Store(
                    { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },
                )
            })?;
        if let Err(commit_error) = store.commit_vault_bootstrap_manifest(staged.generation) {
            self.diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::LOCAL_STORE,
                {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        &commit_error,
                    );
                    facets_runtime_foundation::runtime_sync_store_error_class(&commit_error)
                },
                crate::RuntimeStoreAccessError::Store(commit_error.clone()).diagnostic_retryable(),
            );
            let commit_failure = RuntimeAccountRecoveryFailure::Store({
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    &commit_error,
                );
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&commit_error)
            });
            if let Err(reset_error) = store.reset_interrupted_bootstrap() {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    {
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::LOCAL_STORE,
                            &reset_error,
                        );
                        facets_runtime_foundation::runtime_sync_store_error_class(&reset_error)
                    },
                    crate::RuntimeStoreAccessError::Store(reset_error.clone())
                        .diagnostic_retryable(),
                );
                return Err(RuntimeAccountRecoveryFailure::Store({
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        &reset_error,
                    );
                    crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&reset_error)
                }));
            }
            return Err(commit_failure);
        }
        Ok(())
    }
}

fn recovery_pending_manifest(
    response: AccountRecoveryWrapResponse,
    profile_lifecycle: VaultBootstrapLifecycle,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<NewVaultBootstrapManifest, RuntimeAccountRecoveryFailure> {
    if response.facets_account_id.trim().is_empty() {
        return Err(RuntimeAccountRecoveryFailure::WrapAccountRequired);
    }
    if response.public_metadata_json.len() > ACCOUNT_RECOVERY_METADATA_MAX_BYTES {
        return Err(RuntimeAccountRecoveryFailure::WrapMetadataTooLarge);
    }
    let metadata = VaultWrapMetadata {
        vault_id: response.vault_id.clone(),
        wrap_id: response.wrap_id.clone(),
        provider_kind: VaultProviderKind::Recovery,
        portability_class: VaultPortabilityClass::Portable,
        root_generation: response.root_generation,
        public_metadata_json: response.public_metadata_json.clone(),
    };
    validate_portable_recovery_wrap_metadata(&response.facets_account_id, &metadata).map_err(
        |failure| RuntimeAccountRecoveryFailure::WrapMetadataInvalid(failure.diagnostic_class()),
    )?;
    let public = RootWrapPublicMetadata::from_json(&response.public_metadata_json)
        .map_err(|error| {
            diagnostics.record_runtime_local_failure(
                "native-account-ceremony", crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) }, false,
            );
            match error {
                facets_store::StoreError::InvalidVaultAuthorityState { .. } => RuntimeAccountRecoveryFailure::WrapPublicMetadataInvalid,
                error => RuntimeAccountRecoveryFailure::WrapPublicMetadataStore({ diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }),
            }
        })?;
    let wrapped_root = STANDARD
        .decode(&response.wrapped_root_base64)
        .map_err(|error| RuntimeAccountRecoveryFailure::WrapRootBase64((&error).into()))?;
    let binding = STANDARD
        .decode(&response.recovery_root_binding_mac_base64)
        .map_err(|error| RuntimeAccountRecoveryFailure::WrapBindingBase64((&error).into()))?;
    if wrapped_root.is_empty() {
        return Err(RuntimeAccountRecoveryFailure::WrapRootEmpty);
    }
    if wrapped_root.len() > ACCOUNT_RECOVERY_WRAP_MAX_BYTES {
        return Err(RuntimeAccountRecoveryFailure::WrapRootTooLarge);
    }
    if binding.len() != RECOVERY_ROOT_BINDING_MAC_LEN {
        return Err(RuntimeAccountRecoveryFailure::WrapBindingLengthInvalid);
    }
    if STANDARD.encode(&wrapped_root) != response.wrapped_root_base64 {
        return Err(RuntimeAccountRecoveryFailure::WrapRootEncodingNoncanonical);
    }
    if STANDARD.encode(&binding) != response.recovery_root_binding_mac_base64 {
        return Err(RuntimeAccountRecoveryFailure::WrapBindingEncodingNoncanonical);
    }
    Ok(NewVaultBootstrapManifest {
        lifecycle: match profile_lifecycle {
            VaultBootstrapLifecycle::TransferPending => VaultBootstrapLifecycle::TransferPending,
            _ => VaultBootstrapLifecycle::RecoveryPending,
        },
        vault_id: response.vault_id.clone(),
        account_subject: response.facets_account_id,
        device_binding_id: public.device_binding_id,
        lineage_id: public.lineage_id,
        revoked: false,
        wraps: vec![NewVaultRootWrap {
            vault_id: response.vault_id,
            wrap_id: response.wrap_id,
            provider_kind: VaultProviderKind::Recovery,
            portability_class: VaultPortabilityClass::Portable,
            root_generation: response.root_generation,
            wrapped_root: WrappedLocalRoot::from_bytes(wrapped_root).map_err(|failure| {
                RuntimeAccountRecoveryFailure::WrapRootInvalid(failure.diagnostic_class())
            })?,
            recovery_root_binding_mac: Some(binding),
            public_metadata_json: response.public_metadata_json,
        }],
    })
}

fn map_recovery_relay_error(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    error: &facets_sync::RelayClientError,
) -> RuntimeAccountRecoveryFailure {
    match error.relay_error().map(|response| response.code) {
        Some(RelayErrorCode::SessionExpired | RelayErrorCode::VerificationRequired) => {
            RuntimeAccountRecoveryFailure::AuthenticationRequired
        }
        Some(RelayErrorCode::NotFound) => RuntimeAccountRecoveryFailure::WrapUnavailable,
        Some(RelayErrorCode::TemporarilyUnavailable | RelayErrorCode::RateLimited) => {
            RuntimeAccountRecoveryFailure::ProviderUnavailable
        }
        Some(_) | None => RuntimeAccountRecoveryFailure::from_relay(diagnostics, error, false),
    }
}
