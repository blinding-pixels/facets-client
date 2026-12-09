use super::{
    status::map_main_store_open_failure, status::map_provider_failure, status::map_store_failure,
    vault::validate_provisioned_wrap, SecurityEngine, SecurityFailure, SecurityUnlockOutcome,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::HostVaultMaterial;
use base64::{engine::general_purpose::STANDARD, Engine as _};
#[cfg(any(test, feature = "test-support"))]
use facets_crypto::generate_vault_id;
use facets_crypto::{
    account_binding_public_key_bytes, compute_recovery_root_binding_mac, compute_vault_lineage_id,
    derive_sqlcipher_database_key, VaultProviderContext, VaultProviderKind, VaultWrapRequest,
};
use facets_store::{
    NewVaultAccountBinding, NewVaultAuthorityBootstrap, NewVaultBootstrapManifest,
    NewVaultDeviceBinding, NewVaultMetadata, NewVaultRootWrap, NewVaultSessionCheckpoint,
    RootWrapPublicMetadata, VaultBootstrapLifecycle, VaultLockState,
};

const SECURITY_ENGINE_SCHEMA_VERSION: u64 = 1;

impl SecurityEngine {
    #[cfg(any(test, feature = "test-support"))]
    pub(super) fn provision_test_fixture_vault(
        &self,
        store: &crate::LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        context: VaultProviderContext,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<SecurityUnlockOutcome, SecurityFailure> {
        self.provision_vault_with_id(
            store,
            bootstrap_store,
            generate_vault_id(),
            context,
            main_store_access,
        )
    }

    pub fn provision_vault_with_id(
        &self,
        store: &crate::LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        vault_id: String,
        context: VaultProviderContext,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<SecurityUnlockOutcome, SecurityFailure> {
        let provisioned = self
            .provider
            .provision_wrap(&VaultWrapRequest {
                vault_id: vault_id.clone(),
                account_subject: context.account_subject.clone(),
            })
            .map_err(|error| map_provider_failure(self, error))?;
        if provisioned.metadata.vault_id != vault_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::ProvisionedVaultMismatch,
            ));
        }
        validate_provisioned_wrap(&provisioned.metadata, &context)
            .map_err(|failure| self.record_deferred_security_failure(failure))?;
        let lineage_id = compute_vault_lineage_id(&provisioned.local_root);
        let public_metadata =
            RootWrapPublicMetadata::from_json(&provisioned.metadata.public_metadata_json)
                .map_err(|error| {
                    SecurityFailure::with_deferred_diagnostic(
                        crate::SecurityFailureCode::ProvisionedVaultMetadataInvalid,
                        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                            "native-account-ceremony",
                            crate::RuntimeDiagnosticStage::LOCAL_STORE,
                            {
                                if let Some(diagnostics) = self.diagnostics_recorder_handle() {
                                    diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                                        &error,
                                    );
                                }
                                facets_runtime_foundation::runtime_sync_store_error_class(&error)
                            },
                            false,
                        ),
                    )
                    .with_store_error_cause(error.clone())
                })
                .map_err(|failure| self.record_deferred_security_failure(failure))?;
        if public_metadata.lineage_id != lineage_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::ProvisionedVaultRootLineageMismatch,
            ));
        }
        let platform_unlock_key_id =
            serde_json::from_str::<serde_json::Value>(&provisioned.metadata.public_metadata_json)
                .map(Some)
                .unwrap_or_else(|error| {
                    self.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_PROVISIONED_PLATFORM_KEY_FIELD,
                        crate::JsonFailureSite::SecurityJson.class(error.classify()),
                        false,
                    );
                    None
                })
                .and_then(|value| {
                    value
                        .get("platformUnlockKeyId")
                        .and_then(serde_json::Value::as_str)
                        .map(str::to_string)
                });
        let provider_kind = provisioned.metadata.provider_kind;
        let portability_class = provisioned.metadata.portability_class;
        let root_generation = provisioned.metadata.root_generation;
        let recovery_root_binding_mac = if provider_kind == VaultProviderKind::Recovery {
            Some(
                compute_recovery_root_binding_mac(
                    &provisioned.local_root,
                    &provisioned.metadata,
                    &provisioned.wrapped_root,
                )
                .map_err(|error| map_provider_failure(self, error))?
                .to_vec(),
            )
        } else {
            None
        };
        let account_public_key_base64 =
            STANDARD.encode(account_binding_public_key_bytes(&provisioned.local_root));
        let staged_manifest = bootstrap_store
            .lock()
            .map_err(|poisoned| {
                drop(poisoned.into_inner());
                SecurityFailure::new(
                    crate::SecurityFailureCode::VaultBootstrapProvisionStagePoisoned,
                )
            })?
            .stage_vault_bootstrap_manifest(NewVaultBootstrapManifest {
                lifecycle: VaultBootstrapLifecycle::Onboarding,
                vault_id: vault_id.clone(),
                account_subject: context.account_subject.clone(),
                device_binding_id: context.device_binding_id.clone(),
                lineage_id: lineage_id.clone(),
                revoked: false,
                wraps: vec![NewVaultRootWrap {
                    vault_id: vault_id.clone(),
                    wrap_id: provisioned.metadata.wrap_id,
                    provider_kind,
                    portability_class,
                    root_generation,
                    wrapped_root: provisioned.wrapped_root,
                    recovery_root_binding_mac,
                    public_metadata_json: provisioned.metadata.public_metadata_json,
                }],
            })
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        let database_key = derive_sqlcipher_database_key(&provisioned.local_root);
        if let Err(error) = main_store_access.activate_after_root_unwrap(
            crate::bootstrap::main_store_access::MainStoreOpenMode::CreateNew,
            database_key,
        ) {
            self.record_runtime_operation_error(error.diagnostic());
            return Err(map_main_store_open_failure(error));
        }

        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        initialize_new_main_store_authority(
            store.as_mut(),
            &vault_id,
            &context.account_subject,
            &context.device_binding_id,
            context.provider_kind,
            context.portability_class,
            staged_manifest.generation,
            lineage_id,
        )
        .map_err(|failure| self.record_deferred_security_failure(failure))?;
        drop(store);
        let mut bootstrap_store = bootstrap_store.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            SecurityFailure::new(crate::SecurityFailureCode::VaultBootstrapProvisionCommitPoisoned)
        })?;
        bootstrap_store
            .mark_pending_vault_bootstrap_manifest_main_store_applied(staged_manifest.generation)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        bootstrap_store
            .commit_vault_bootstrap_manifest(staged_manifest.generation)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;

        Ok(SecurityUnlockOutcome::from_security_provision(
            RuntimeAccountBinding {
                account_id: context.account_subject,
                vault_id,
                device_id: context.device_binding_id.clone(),
                account_public_key_base64: Some(account_public_key_base64),
                verified_email_claim_handles: Vec::new(),
            },
            context.device_binding_id,
            None,
            HostVaultMaterial::from_security_unlock(provisioned.local_root),
            platform_unlock_key_id,
        ))
    }
}

pub(super) fn initialize_new_main_store_authority(
    store: &mut dyn crate::LocalRuntimeStore,
    vault_id: &str,
    account_subject: &str,
    device_binding_id: &str,
    provider_kind: VaultProviderKind,
    portability_class: facets_crypto::VaultPortabilityClass,
    bootstrap_manifest_generation: u64,
    lineage_id: String,
) -> Result<(), SecurityFailure> {
    store
        .save_vault_authority_bootstrap(NewVaultAuthorityBootstrap {
            metadata: NewVaultMetadata {
                vault_id: vault_id.to_string(),
                schema_version: SECURITY_ENGINE_SCHEMA_VERSION,
            },
            account_binding: NewVaultAccountBinding {
                vault_id: vault_id.to_string(),
                account_subject: account_subject.to_string(),
            },
            device_binding: NewVaultDeviceBinding {
                vault_id: vault_id.to_string(),
                device_binding_id: device_binding_id.to_string(),
                provider_kind,
                portability_class,
            },
            bootstrap_manifest_generation,
            bootstrap_lineage_id: lineage_id,
            session_checkpoint: NewVaultSessionCheckpoint {
                vault_id: vault_id.to_string(),
                lock_state: VaultLockState::Locked,
                last_unlock_at_unix_ms: Some(
                    facets_clock_entropy::positive_unix_time_ms().ok_or_else(|| {
                        SecurityFailure::new(crate::SecurityFailureCode::SystemTimeUnavailable)
                    })?,
                ),
                last_lock_reason: None,
            },
        })
        .map_err(map_store_failure)
}
