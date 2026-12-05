use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::{LocalRuntimeState, RuntimeCommandReport};
use crate::FacetsRuntime;
use facets_runtime_account::{AccountRuntimeHost, RuntimeAccount};

impl FacetsRuntime {
    pub fn account(&self) -> RuntimeAccount<'_, Self> {
        RuntimeAccount::new(
            &self.account_provider,
            self.authority.gate(),
            &self.diagnostics,
            &self.host_vault_material,
            &self.onboarding_sessions,
            &self.platform_unlock_staging,
            &self.device_link_sessions,
            &self.recovery_phrase_sessions,
            &self.store,
            &self.sync_link_callback_proof,
            &self.vault_bootstrap_store,
            self,
        )
    }
}

impl AccountRuntimeHost for FacetsRuntime {
    fn own_identity_assertion_bytes(
        &self,
        account_subject: &str,
    ) -> Result<
        Vec<u8>,
        crate::RuntimeIdentityAssertionPublicationError<facets_sync::RelayClientError>,
    > {
        crate::runtime_capabilities::RuntimeIdentityAssertionAccess::countersigned_identity_assertion_bytes_for_runtime(self, account_subject)
    }
    fn apply_bootstrap_unlock_outcome(
        &self,
        outcome: crate::SecurityUnlockOutcome,
        state_before: crate::runtime_foundation::command_status::LocalRuntimeState,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<(), crate::runtime_foundation::command_status::RuntimeCommandReport> {
        {
            let Ok(state) = self.authority.lock_transition_state() else {
                return Err(RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
                ));
            };
            let Ok(mut binding) = self.authority.lock_transition_binding() else {
                return Err(RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_ACCOUNT_BINDING_UNAVAILABLE,
                ));
            };
            let Ok(mut host_vault_material) = self.host_vault_material.lock() else {
                return Err(RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_HOST_MATERIAL_UNAVAILABLE,
                ));
            };
            let Ok(mut selection) = self.authority.lock_transition_selection() else {
                return Err(RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
                ));
            };
            if *state != state_before {
                return Err(RuntimeCommandReport::unavailable(
                    *state,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID,
                ));
            }
            if !self.authority.lock_fence_holds(&state, lock_fence) {
                return Err(RuntimeCommandReport::unavailable(
                    *state,
                    crate::RuntimeDiagnosticErrorClass::LOCKED,
                ));
            }
            let (outcome_binding, device_binding_id, _, host_material, _) =
                outcome.into_unlock_parts();
            *binding = Some(RuntimeAccountBinding {
                account_id: outcome_binding.account_id,
                vault_id: outcome_binding.vault_id,
                device_id: device_binding_id,
                account_public_key_base64: outcome_binding.account_public_key_base64,
                verified_email_claim_handles: outcome_binding.verified_email_claim_handles,
            });
            *host_vault_material = Some(host_material.into_unlocked_local_root());
            selection.replace_space_grant(None);
            selection.replace_sync_enrolled(None);
            selection.replace_runtime_material(None);
            selection.replace_space_runtime_projections(Default::default());
        }

        if main_store_access
            .publish_unlocked()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                error
            })
            .is_err()
        {
            let cleanup_error = self.cleanup_failed_bootstrap_publication();
            return Err(RuntimeCommandReport::unavailable(
                state_before,
                cleanup_error.unwrap_or(crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE),
            ));
        }

        let Ok(mut state) = self.authority.lock_transition_state() else {
            let cleanup_error = self.cleanup_failed_bootstrap_publication();
            self.store.close();
            return Err(RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                cleanup_error
                    .unwrap_or(crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE),
            ));
        };
        if *state != state_before || !self.authority.lock_fence_holds(&state, lock_fence) {
            let changed_state = *state;
            let refusal = if *state != state_before {
                crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID
            } else {
                crate::RuntimeDiagnosticErrorClass::LOCKED
            };
            drop(state);
            let cleanup_error = self.cleanup_failed_bootstrap_publication();
            self.store.close();
            return Err(RuntimeCommandReport::unavailable(
                changed_state,
                cleanup_error.unwrap_or(refusal),
            ));
        }
        self.authority
            .set_authority_state(&mut state, LocalRuntimeState::Unlocked);
        drop(state);
        self.start_sync_service_while_data_open();
        Ok(())
    }
    fn open_local_shell_for_completed_onboarding(
        &self,
    ) -> crate::runtime_foundation::command_status::RuntimeCommandReport {
        self.open_local_shell_after_onboarding()
    }
    fn verify_link_countersignature(
        &self,
        pending: &facets_store::PendingLinkCountersignature,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        facets_sync::run_blocking_in_place(|| {
            self.identity()
                .verify_link_countersignature_against_configured_relay(pending)
        })
        .map_err(|error| error.public_class())
    }
    fn vault_unlock_with_platform_unlock_derivation(
        &self,
        derivation: facets_crypto::PlatformUnlockDerivation,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> crate::runtime_foundation::command_status::RuntimeCommandReport {
        self.vault_unlock_with_platform_unlock_derivation(derivation, lock_fence)
    }
    fn background_enqueue_account_recovery_notification(
        &self,
        notification_id: String,
    ) -> Result<(), crate::BackgroundDenial> {
        self.background()
            .background_enqueue_account_recovery_notification(notification_id)
    }
    fn ensure_cloud_session_request_fence_current(
        &self,
        fence: &crate::cloud_session::RuntimeCloudSessionRequestFence,
    ) -> Result<(), crate::RuntimeCloudSessionError> {
        self.cloud_session()
            .ensure_cloud_session_request_fence_current(fence)
    }
    async fn configured_cloud_relay_config_with_fence(
        &self,
    ) -> Result<
        facets_runtime_foundation::cloud_session::types::RuntimeCloudRelayConfig,
        crate::RuntimeCloudRelayConfigError,
    > {
        crate::runtime_capabilities::RuntimeRelayAccess::configured_cloud_relay_config_with_fence(
            self,
        )
        .await
    }
    fn account_verify_recovery_phrase_with_committed_wrap(
        &self,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        words: facets_crypto::RecoveryPhraseWords,
    ) -> Result<(), crate::SecurityFailure> {
        facets_runtime_security_engine::verify_recovery_phrase_with_committed_wrap(
            &self.security,
            bootstrap_store,
            words,
        )
    }
    fn account_recovery_phrase_public_key(
        &self,
        words: &facets_crypto::RecoveryPhraseWords,
    ) -> Result<
        [u8; facets_crypto::RECOVERY_PHRASE_PUBLIC_KEY_BYTES],
        facets_crypto::VaultProviderFailure,
    > {
        facets_runtime_security_engine::recovery_phrase_words_public_key(words)
    }
    fn configured_account_recovery_relay_config(
        &self,
    ) -> Result<Option<facets_sync::RelayClientConfig>, facets_sync::RelayClientError> {
        crate::cloud_session::configured_account_recovery_relay_config()
    }
    fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError> {
        self.sync.configured_relay_http_client(config)
    }
    fn set_bootstrap_context(
        &self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<(), crate::SecurityFailure> {
        self.security
            .set_bootstrap_context(account_subject, device_binding_id)
    }
    fn current_context(
        &self,
    ) -> Result<facets_crypto::VaultProviderContext, crate::SecurityFailure> {
        self.security.current_context()
    }
    fn provision_vault_with_id(
        &self,
        store: &crate::LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        vault_id: String,
        context: facets_crypto::VaultProviderContext,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<crate::SecurityUnlockOutcome, crate::SecurityFailure> {
        self.security.provision_vault_with_id(
            store,
            bootstrap_store,
            vault_id,
            context,
            main_store_access,
        )
    }
}
