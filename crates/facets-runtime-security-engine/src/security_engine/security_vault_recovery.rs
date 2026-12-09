use super::{
    status::is_recoverable_restored_grant_failure, status::map_main_store_open_failure,
    status::map_provider_failure, status::map_store_failure, vault::has_portable_recovery_wrap,
    vault::validate_bootstrap_metadata_binding, vault::validate_device_bootstrap_binding,
    vault::validate_main_store_bootstrap_binding,
    vault::validate_recovery_bootstrap_metadata_binding,
    vault::validate_transferred_main_store_binding, vault::validate_wrap_metadata_binding,
    SecurityEngine, SecurityFailure, SecurityUnlockOutcome,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::{HostVaultMaterial, LocalStoreHandle};
use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_crypto::{
    account_binding_public_key_bytes, compute_vault_lineage_id, derive_sqlcipher_database_key,
    sign_account_binding_statement, verify_recovery_root_binding_mac,
    wrap_local_root_for_platform_unlock_key, AccountBindingStatementPayload,
    PlatformUnlockKeyCreation, RecoveryPhraseVaultProvider, RecoveryPhraseWords,
    VaultPortabilityClass, VaultProviderKind, VaultWrapMetadata, VaultWrapProvider,
    RECOVERY_ROOT_BINDING_MAC_LEN,
};
use facets_store::{
    NewSpaceGrantRecord, NewVaultBootstrapManifest, NewVaultDeviceBinding,
    NewVaultSessionCheckpoint, SpaceGrantState, StoredLocalAccountBootstrapRecord,
    VaultBootstrapLifecycle, VaultLockState, VaultRecoveryAuthorityReplacement,
    VaultRecoveryDeviceReplacement,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum VaultAccessIntent {
    StandardUnlock,
    RecoveryBootstrap,
}

struct ValidatedRecoveryBootstrap {
    snapshot: StoredLocalAccountBootstrapRecord,
    expected_account_record: Option<StoredLocalAccountBootstrapRecord>,
    fresh_backup_import: bool,
    transfer: bool,
}

enum JoinedBy {
    Phrase {
        phrase_public_key: [u8; facets_crypto::RECOVERY_PHRASE_PUBLIC_KEY_BYTES],
        device_name: String,
    },
    Link {
        account: facets_crypto::DeviceLinkAccount,
        device_name: String,
    },
}

struct JoinedAccount {
    join: facets_store::AccountJoin,
    device_list_contents: Option<String>,
    retired_wake_address: Option<String>,
    recovery_phrase_public_key: Vec<u8>,
    clerk_key_history: Vec<facets_store::NewClerkKeyHistoryEntry>,
}

struct JoiningDevice<'a> {
    transfer: bool,
    device_id: &'a str,
    prior_device_id: &'a str,
    current_generation: u64,
    recovered_generation: u64,
    now_unix_ms: u64,
    derived_wake_address: String,
}

fn encoded_device_list(
    list: &facets_runtime_foundation::DeviceListContents,
) -> Result<String, SecurityFailure> {
    facets_runtime_foundation::AccountRecordContents::encoded_text(list).map_err(map_store_failure)
}

impl JoinedBy {
    fn into_account_join(
        self,
        joining: &JoiningDevice<'_>,
    ) -> Result<JoinedAccount, SecurityFailure> {
        let entry = |name: String, generation: u64| facets_runtime_foundation::DeviceListEntry {
            device_id: joining.device_id.to_string(),
            name,
            name_updated_at_unix_ms: joining.now_unix_ms,
            added_at_generation: generation,
            state: facets_runtime_foundation::AccountDeviceState::Active,
        };
        match self {
            Self::Phrase {
                phrase_public_key,
                device_name,
            } if joining.transfer => {
                let generation = joining.current_generation;
                let prior = facets_runtime_foundation::DeviceListEntry {
                    device_id: joining.prior_device_id.to_string(),
                    name: String::new(),
                    name_updated_at_unix_ms: 0,
                    added_at_generation: generation,
                    state: facets_runtime_foundation::AccountDeviceState::HandingOver,
                };
                let list = facets_runtime_foundation::DeviceListContents::from_parts(
                    0,
                    [entry(device_name, generation), prior],
                );
                Ok(JoinedAccount {
                    join: facets_store::AccountJoin::Transfer,
                    device_list_contents: Some(encoded_device_list(&list)?),
                    retired_wake_address: None,
                    recovery_phrase_public_key: phrase_public_key.to_vec(),
                    clerk_key_history: Vec::new(),
                })
            }
            Self::Phrase {
                phrase_public_key,
                device_name,
            } => {
                let generation = joining.recovered_generation;
                let list = facets_runtime_foundation::DeviceListContents::from_parts(
                    generation,
                    [entry(device_name, generation)],
                )
                .with_minted_wake_secret(
                    facets_runtime_foundation::MintedWakeSecret::mint(joining.now_unix_ms),
                );
                Ok(JoinedAccount {
                    join: facets_store::AccountJoin::Recovery {
                        authority_generation: generation,
                    },
                    device_list_contents: Some(encoded_device_list(&list)?),
                    retired_wake_address: Some(joining.derived_wake_address.clone()),
                    recovery_phrase_public_key: phrase_public_key.to_vec(),
                    clerk_key_history: Vec::new(),
                })
            }
            Self::Link {
                account,
                device_name,
            } => {
                let generation = account.account_authority_generation;
                let list = facets_runtime_foundation::DeviceListContents::from_parts(
                    generation,
                    [entry(device_name, generation)],
                );
                Ok(JoinedAccount {
                    join: facets_store::AccountJoin::Link {
                        authority_generation: generation,
                    },
                    device_list_contents: Some(encoded_device_list(&list)?),
                    retired_wake_address: None,
                    recovery_phrase_public_key: account.phrase_public_key.to_vec(),
                    clerk_key_history: account
                        .clerk_key_history
                        .into_iter()
                        .map(|key| facets_store::NewClerkKeyHistoryEntry {
                            entry_id: key.entry_id,
                            issuer_url: key.issuer_url,
                            jwks_snapshot_bytes: key.jwks_snapshot_bytes,
                            directly_fetched_jwks_snapshot_bytes: key.trusted_jwks_bytes,
                            captured_at_unix_ms: key.captured_at_unix_ms,
                        })
                        .collect(),
                })
            }
        }
    }
}

struct FreshBackupReplacement {
    prior_device_binding_id: String,
}

fn recovery_unlock_key_device_binding_id(
    snapshot: &StoredLocalAccountBootstrapRecord,
    fresh_backup_import: bool,
    transfer: bool,
    unlock_key_routing: Option<crate::RuntimeRecoveryUnlockKeyRouting>,
) -> Result<String, SecurityFailure> {
    let fresh_backup_import = fresh_backup_import || transfer;
    let Some(routing) = unlock_key_routing else {
        return if fresh_backup_import {
            Err(SecurityFailure::new(
                crate::SecurityFailureCode::ReplacementUnlockKeyUnavailable,
            ))
        } else {
            Ok(snapshot.device_id.clone())
        };
    };
    let registration_device_binding_id =
        routing.registration_device_binding_id().trim().to_string();
    if routing.account_subject() != snapshot.facets_account_id
        || (!transfer && routing.prior_device_binding_id() != snapshot.device_id)
        || registration_device_binding_id.is_empty()
        || registration_device_binding_id.len() > 200
    {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::ReplacementUnlockKeyUnavailable,
        ));
    }
    if fresh_backup_import {
        if registration_device_binding_id == snapshot.device_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::ReplacementUnlockKeyUnavailable,
            ));
        }
        Ok(registration_device_binding_id)
    } else if registration_device_binding_id == snapshot.device_id {
        Ok(snapshot.device_id.clone())
    } else {
        Err(SecurityFailure::new(
            crate::SecurityFailureCode::ReplacementUnlockKeyUnavailable,
        ))
    }
}

impl SecurityEngine {
    pub fn unlock(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
        background_keyring: Option<&dyn super::BackgroundOpenKeyring>,
    ) -> Result<SecurityUnlockOutcome, SecurityFailure> {
        self.unlock_with_provider(
            store,
            bootstrap_store,
            VaultAccessIntent::StandardUnlock,
            self.provider.as_ref(),
            true,
            main_store_access,
            background_keyring,
        )
    }

    pub fn open_behind_lock(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        provider: &facets_crypto::BackgroundOpenVaultProvider,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<SecurityUnlockOutcome, SecurityFailure> {
        self.unlock_with_provider(
            store,
            bootstrap_store,
            VaultAccessIntent::StandardUnlock,
            provider,
            true,
            main_store_access,
            None,
        )
    }

    pub fn recover_bootstrap(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        source: facets_runtime_foundation::RecoveryBootstrapSource,
        created_key: PlatformUnlockKeyCreation,
        unlock_key_routing: Option<crate::RuntimeRecoveryUnlockKeyRouting>,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<SecurityUnlockOutcome, SecurityFailure> {
        let context = self.current_context()?;
        let (provider, joined): (Box<dyn VaultWrapProvider>, JoinedBy) = match source {
            facets_runtime_foundation::RecoveryBootstrapSource::Phrase { words, device_name } => {
                let phrase_public_key = facets_crypto::recovery_phrase_public_key(&words)
                    .map_err(|error| map_provider_failure(self, error))?;
                (
                    Box::new(RecoveryPhraseVaultProvider::new(
                        context.account_subject,
                        context.device_binding_id,
                        words,
                    )),
                    JoinedBy::Phrase {
                        phrase_public_key,
                        device_name,
                    },
                )
            }
            facets_runtime_foundation::RecoveryBootstrapSource::LinkedDevice {
                payload,
                device_name,
            } => {
                let (account, provider) = payload.into_parts(&context.device_binding_id);
                (
                    Box::new(provider),
                    JoinedBy::Link {
                        account,
                        device_name,
                    },
                )
            }
        };
        let outcome = self
            .unlock_with_provider(
                store,
                bootstrap_store,
                VaultAccessIntent::RecoveryBootstrap,
                provider.as_ref(),
                true,
                main_store_access,
                None,
            )
            .map_err(canonical_verified_phrase_recovery_authority_failure)?;
        let (mut binding, _, _, host_material, platform_unlock_key_id) =
            outcome.into_unlock_parts();
        let local_root = host_material.into_unlocked_local_root();
        let validated = validate_recovery_bootstrap_record(
            self,
            store,
            bootstrap_store,
            provider.as_ref(),
            true,
        )?;
        let snapshot = &validated.snapshot;
        if let JoinedBy::Link { account, .. } = &joined {
            if validated.transfer
                || account.facets_account_id != snapshot.facets_account_id
                || account.vault_id != snapshot.vault_id
            {
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::AccountMismatch,
                ));
            }
        }
        let replacement_device_id = recovery_unlock_key_device_binding_id(
            snapshot,
            validated.fresh_backup_import,
            validated.transfer,
            unlock_key_routing,
        )?;
        let (next_device_root_generation, published_generation) = {
            let mut bootstrap_store = bootstrap_store.lock().map_err(|poisoned| {
                drop(poisoned.into_inner());
                SecurityFailure::new(
                    crate::SecurityFailureCode::VaultBootstrapRecoveryGenerationReadPoisoned,
                )
            })?;
            let next_device_root_generation = bootstrap_store
                .load_committed_vault_bootstrap_manifest()
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
                .ok_or_else(|| {
                    SecurityFailure::new(
                        crate::SecurityFailureCode::RecoveryGenerationManifestMissing,
                    )
                })?
                .wraps
                .into_iter()
                .filter(|wrap| wrap.provider_kind == VaultProviderKind::LocalDevice)
                .map(|wrap| wrap.root_generation)
                .max()
                .unwrap_or(0);
            let published_generation = bootstrap_store
                .load_recovery_published_identity_assertion(&snapshot.facets_account_id)
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
                .map(|published| {
                    facets_crypto::recovered_account_authority_generation(
                        &published,
                        &snapshot.facets_account_id,
                        &account_binding_public_key_bytes(&local_root),
                    )
                    .map_err(|refusal| {
                        SecurityFailure::new(
                            crate::SecurityFailureCode::RecoveredGenerationRefused(refusal),
                        )
                    })
                })
                .transpose()?;
            (next_device_root_generation, published_generation)
        };
        let next_device_root_generation = next_device_root_generation.saturating_add(1);
        let (device_wrapped_root, device_wrap_metadata) = wrap_local_root_for_platform_unlock_key(
            &created_key,
            &snapshot.facets_account_id,
            &replacement_device_id,
            &snapshot.vault_id,
            next_device_root_generation,
            &local_root,
        )
        .map_err(|error| map_provider_failure(self, error))?;
        let binding_created_at_unix_ms =
            facets_clock_entropy::positive_unix_time_ms().ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SystemTimeUnavailable)
            })?;
        let vault_lineage_id = snapshot.vault_lineage_id.clone().ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::RecoveryBindingLineageMissing)
        })?;
        let signed_binding = sign_account_binding_statement(
            &local_root,
            &AccountBindingStatementPayload {
                binding_version: facets_crypto::ACCOUNT_BINDING_STATEMENT_VERSION,
                facets_account_id: snapshot.facets_account_id.clone(),
                vault_lineage_id,
                device_id: replacement_device_id.clone(),
                created_at_unix_ms: binding_created_at_unix_ms,
                lineage_state: "active".to_string(),
                platform_unlock_key_fingerprint: created_key.public_key().fingerprint(),
            },
        )
        .map_err(|error| {
            SecurityFailure::new(match error.classify() {
                serde_json::error::Category::Io => {
                    crate::SecurityFailureCode::RecoveryBindingSerializationIo
                }
                serde_json::error::Category::Syntax => {
                    crate::SecurityFailureCode::RecoveryBindingSerializationSyntax
                }
                serde_json::error::Category::Data => {
                    crate::SecurityFailureCode::RecoveryBindingSerializationData
                }
                serde_json::error::Category::Eof => {
                    crate::SecurityFailureCode::RecoveryBindingSerializationEof
                }
            })
        })?;
        let fresh_backup_replacement =
            (validated.fresh_backup_import || validated.transfer).then(|| FreshBackupReplacement {
                prior_device_binding_id: snapshot.device_id.clone(),
            });
        let current_generation = store
            .main_store_handle_lock()
            .map_err(|error| {
                self.record_runtime_operation_error(error.diagnostic());
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?
            .load_account_authority_generation(&snapshot.facets_account_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        let joined = joined.into_account_join(&JoiningDevice {
            transfer: validated.transfer,
            device_id: &replacement_device_id,
            prior_device_id: &snapshot.device_id,
            recovered_generation: current_generation
                .saturating_add(1)
                .max(published_generation.unwrap_or(1)),
            current_generation,
            now_unix_ms: binding_created_at_unix_ms,
            derived_wake_address: facets_crypto::PushWakeSecret::of_account(&local_root).address(),
        })?;
        persist_recovered_unlock_key_binding(
            self,
            self.host.as_ref(),
            store,
            bootstrap_store,
            snapshot,
            validated.expected_account_record.as_ref(),
            device_wrapped_root,
            device_wrap_metadata,
            &created_key,
            signed_binding,
            binding_created_at_unix_ms,
            replacement_device_id.clone(),
            fresh_backup_replacement,
            joined,
        )?;
        self.set_bootstrap_context(&snapshot.facets_account_id, &replacement_device_id)?;
        binding.device_id = replacement_device_id.clone();
        Ok(SecurityUnlockOutcome::from_security_provision(
            binding,
            replacement_device_id,
            None,
            HostVaultMaterial::from_security_unlock(local_root),
            platform_unlock_key_id,
        ))
    }

    pub fn validate_recovery_bootstrap(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        provider: &RecoveryPhraseVaultProvider,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
    ) -> Result<(), SecurityFailure> {
        self.unlock_with_provider(
            store,
            bootstrap_store,
            VaultAccessIntent::RecoveryBootstrap,
            provider,
            false,
            main_store_access,
            None,
        )
        .map_err(canonical_verified_phrase_recovery_authority_failure)
        .and_then(|_| {
            validate_recovery_bootstrap_record(self, store, bootstrap_store, provider, false)
                .map(|_| ())
        })
    }

    fn unlock_with_provider(
        &self,
        store: &LocalStoreHandle,
        bootstrap_store: &crate::VaultBootstrapStoreHandle,
        intent: VaultAccessIntent,
        provider: &dyn VaultWrapProvider,
        persist_checkpoint: bool,
        main_store_access: &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
        background_keyring: Option<&dyn super::BackgroundOpenKeyring>,
    ) -> Result<SecurityUnlockOutcome, SecurityFailure> {
        let store_handle = store;
        let context = provider
            .current_context()
            .map_err(|error| map_provider_failure(self, error))?;
        let (bootstrap_manifest, mut pending_generation_to_commit, committed_manifest) = {
            let mut bootstrap_store = bootstrap_store.lock().map_err(|poisoned| {
                drop(poisoned.into_inner());
                SecurityFailure::new(
                    crate::SecurityFailureCode::VaultBootstrapUnlockManifestReadPoisoned,
                )
            })?;
            let pending = bootstrap_store
                .load_pending_vault_bootstrap_manifest()
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
            if pending.is_some() && !persist_checkpoint {
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::UnlockPendingManifestRequiresCheckpoint,
                ));
            }
            let committed = bootstrap_store
                .load_committed_vault_bootstrap_manifest()
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
            match pending {
                Some(pending) => {
                    let generation = pending.generation;
                    (Some(pending), Some(generation), committed)
                }
                None => (committed, None, None),
            }
        };
        let mut bootstrap_manifest = match bootstrap_manifest {
            Some(manifest) => manifest,
            None => {
                #[cfg(any(test, feature = "test-support"))]
                if intent == VaultAccessIntent::StandardUnlock {
                    return self.provision_test_fixture_vault(
                        store,
                        bootstrap_store,
                        context,
                        main_store_access,
                    );
                }
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::VaultBackupRequired,
                ));
            }
        };
        let fresh_recovery_target =
            bootstrap_manifest.lifecycle == VaultBootstrapLifecycle::RecoveryPending;
        let transfer_target =
            bootstrap_manifest.lifecycle == VaultBootstrapLifecycle::TransferPending;
        if bootstrap_manifest.revoked {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::UnlockManifestRevoked,
            ));
        }
        if bootstrap_manifest.account_subject != context.account_subject {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::AccountMismatch,
            ));
        }
        let wraps = &bootstrap_manifest.wraps;
        if wraps.is_empty() {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::UnlockManifestWrapsMissing,
            ));
        }
        let wrap_metadata = wraps
            .iter()
            .map(|wrap| VaultWrapMetadata {
                vault_id: wrap.vault_id.clone(),
                wrap_id: wrap.wrap_id.clone(),
                provider_kind: wrap.provider_kind,
                portability_class: wrap.portability_class,
                root_generation: wrap.root_generation,
                public_metadata_json: wrap.public_metadata_json.clone(),
            })
            .collect::<Vec<_>>();

        if bootstrap_manifest.device_binding_id != context.device_binding_id {
            match intent {
                VaultAccessIntent::StandardUnlock => {
                    if has_portable_recovery_wrap(&wrap_metadata, &context) {
                        return Err(SecurityFailure::new(
                            crate::SecurityFailureCode::PortableRecoveryRequired,
                        ));
                    }
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::DeviceMismatch,
                    ));
                }
                VaultAccessIntent::RecoveryBootstrap
                    if context.portability_class != VaultPortabilityClass::Portable =>
                {
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::DeviceMismatch,
                    ));
                }
                VaultAccessIntent::RecoveryBootstrap => {}
            }
        }

        let Some(selected_wrap_index) = wrap_metadata
            .iter()
            .enumerate()
            .filter(|(_, wrap)| {
                wrap.provider_kind == context.provider_kind
                    && wrap.portability_class == context.portability_class
            })
            .max_by_key(|(_, wrap)| wrap.root_generation)
            .map(|(index, _)| index)
        else {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::PortableRecoveryRequired,
            ));
        };
        let selected_wrap = &wraps[selected_wrap_index];
        let wrap_metadata = &wrap_metadata[selected_wrap_index];
        validate_wrap_metadata_binding(
            wrap_metadata,
            &context,
            &bootstrap_manifest.account_subject,
            intent == VaultAccessIntent::RecoveryBootstrap,
        )
        .map_err(|failure| self.record_deferred_security_failure(failure))?;
        match intent {
            VaultAccessIntent::StandardUnlock => validate_bootstrap_metadata_binding(
                wrap_metadata,
                &bootstrap_manifest,
                &bootstrap_manifest.account_subject,
            )
            .map_err(|failure| self.record_deferred_security_failure(failure))?,
            VaultAccessIntent::RecoveryBootstrap => validate_recovery_bootstrap_metadata_binding(
                wrap_metadata,
                &bootstrap_manifest,
                &bootstrap_manifest.account_subject,
            )
            .map_err(|failure| self.record_deferred_security_failure(failure))?,
        }
        let unwrapped = provider
            .unwrap_wrap(
                wrap_metadata,
                &selected_wrap.wrapped_root,
                &bootstrap_manifest.account_subject,
            )
            .map_err(|error| {
                if intent == VaultAccessIntent::RecoveryBootstrap
                    && error.diagnostic_class()
                        == facets_crypto::VaultProviderDiagnosticClass::WrapDecryptionFailed
                {
                    SecurityFailure::new(crate::SecurityFailureCode::RecoveryPhraseMismatch)
                } else {
                    map_provider_failure(self, error)
                }
            })?;
        if compute_vault_lineage_id(&unwrapped.local_root) != bootstrap_manifest.lineage_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::UnlockRootLineageMismatch,
            ));
        }
        verify_recovery_root_bindings(self, &unwrapped.local_root, wraps)?;
        let account_public_key_base64 =
            STANDARD.encode(account_binding_public_key_bytes(&unwrapped.local_root));
        if fresh_recovery_target && !persist_checkpoint {
            return Ok(SecurityUnlockOutcome::from_security_provision(
                RuntimeAccountBinding {
                    account_id: bootstrap_manifest.account_subject,
                    vault_id: bootstrap_manifest.vault_id,
                    device_id: context.device_binding_id.clone(),
                    account_public_key_base64: Some(account_public_key_base64),
                    verified_email_claim_handles: Vec::new(),
                },
                context.device_binding_id,
                None,
                HostVaultMaterial::from_security_unlock(unwrapped.local_root),
                None,
            ));
        }
        let database_key = derive_sqlcipher_database_key(&unwrapped.local_root);
        let open_mode = if fresh_recovery_target {
            crate::bootstrap::main_store_access::MainStoreOpenMode::CreateNew
        } else if persist_checkpoint {
            crate::bootstrap::main_store_access::MainStoreOpenMode::Existing
        } else {
            crate::bootstrap::main_store_access::MainStoreOpenMode::ExistingReadOnlyWithoutSchema
        };
        main_store_access
            .activate_after_root_unwrap(open_mode, database_key)
            .map_err(|error| {
                self.record_runtime_operation_error(error.diagnostic());
                map_main_store_open_failure(error)
            })?;

        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        if fresh_recovery_target {
            super::bootstrap::initialize_new_main_store_authority(
                store.as_mut(),
                &bootstrap_manifest.vault_id,
                &bootstrap_manifest.account_subject,
                &bootstrap_manifest.device_binding_id,
                VaultProviderKind::Recovery,
                VaultPortabilityClass::Portable,
                bootstrap_manifest.generation,
                bootstrap_manifest.lineage_id.clone(),
            )
            .map_err(|failure| self.record_deferred_security_failure(failure))?;
        }
        let metadata = store
            .load_any_vault_metadata()
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::UnlockMainStoreMetadataMissing)
            })?;
        store
            .load_vault_session_checkpoint(&metadata.vault_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        let account_binding = store
            .load_vault_account_binding(&metadata.vault_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(
                    crate::SecurityFailureCode::UnlockMainStoreAccountBindingMissing,
                )
            })?;
        if account_binding.account_subject != context.account_subject {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::AccountMismatch,
            ));
        }
        let device_binding = store
            .load_vault_device_binding(&metadata.vault_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(
                    crate::SecurityFailureCode::UnlockMainStoreDeviceBindingMissing,
                )
            })?;
        let bootstrap_manifest_state = store
            .load_vault_bootstrap_manifest_state(&metadata.vault_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(
                    crate::SecurityFailureCode::UnlockMainStoreManifestStateMissing,
                )
            })?;
        if let Some(committed) = committed_manifest.filter(|committed| {
            !fresh_recovery_target
                && !transfer_target
                && bootstrap_manifest_state.manifest_generation == committed.generation
        }) {
            self.discard_unapplied_manifest(bootstrap_store, bootstrap_manifest.generation)?;
            bootstrap_manifest = committed;
            pending_generation_to_commit = None;
        }
        if transfer_target {
            validate_transferred_main_store_binding(
                &bootstrap_manifest,
                &metadata,
                &account_binding,
                &device_binding,
                &bootstrap_manifest_state,
            )?;
        } else {
            validate_main_store_bootstrap_binding(
                &bootstrap_manifest,
                &metadata,
                &account_binding,
                &device_binding,
                &bootstrap_manifest_state,
            )?;
            validate_device_bootstrap_binding(&device_binding, &bootstrap_manifest)?;
        }
        let mut restored_grant = None;
        for grant in store
            .load_space_grant_records(&metadata.vault_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .into_iter()
            .filter(|_| !transfer_target)
        {
            if grant.account_subject != account_binding.account_subject
                || grant.grant_state != SpaceGrantState::Active
            {
                continue;
            }
            let runtime_grant = super::space_grants::runtime_grant_from_stored(grant.clone())?;
            match self.validate_space_capability_snapshot_for_grant(
                store.as_mut(),
                &RuntimeAccountBinding {
                    account_id: account_binding.account_subject.clone(),
                    vault_id: metadata.vault_id.clone(),
                    device_id: context.device_binding_id.clone(),
                    account_public_key_base64: Some(account_public_key_base64.clone()),
                    verified_email_claim_handles: Vec::new(),
                },
                &runtime_grant,
                &context.device_binding_id,
            ) {
                Ok(_) => match restored_grant.as_ref() {
                    Some((updated_at_unix_ms, _))
                        if *updated_at_unix_ms >= grant.updated_at_unix_ms => {}
                    _ => restored_grant = Some((grant.updated_at_unix_ms, runtime_grant)),
                },
                Err(error) if is_recoverable_restored_grant_failure(&error) => continue,
                Err(error) => return Err(error),
            }
        }
        let restored_grant = restored_grant.map(|(_, grant)| grant);
        if persist_checkpoint {
            store
                .save_vault_session_checkpoint(NewVaultSessionCheckpoint {
                    vault_id: metadata.vault_id.clone(),
                    lock_state: VaultLockState::Locked,
                    last_unlock_at_unix_ms: Some(
                        facets_clock_entropy::positive_unix_time_ms().ok_or_else(|| {
                            SecurityFailure::new(crate::SecurityFailureCode::SystemTimeUnavailable)
                        })?,
                    ),
                    last_lock_reason: None,
                })
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        }
        drop(store);
        if let Some(generation) = pending_generation_to_commit {
            let mut bootstrap_store = bootstrap_store.lock().map_err(|poisoned| {
                drop(poisoned.into_inner());
                SecurityFailure::new(
                    crate::SecurityFailureCode::VaultBootstrapUnlockGenerationCommitPoisoned,
                )
            })?;
            if bootstrap_store
                .load_vault_bootstrap_profile()
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
                .and_then(|profile| profile.main_store_applied_generation)
                != Some(generation)
            {
                bootstrap_store
                    .mark_pending_vault_bootstrap_manifest_main_store_applied(generation)
                    .map_err(|error| {
                        self.record_deferred_security_failure(map_store_failure(error))
                    })?;
            }
            bootstrap_store
                .commit_vault_bootstrap_manifest(generation)
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        }
        if let Some(keyring) =
            background_keyring.filter(|_| !fresh_recovery_target && !transfer_target)
        {
            if let Err(failure) = self.ensure_background_wrap(
                store_handle,
                bootstrap_store,
                &unwrapped.local_root,
                keyring,
            ) {
                self.record_runtime_local_failure(
                    "background-wrap",
                    crate::RuntimeDiagnosticStage::BACKGROUND_WRAP,
                    failure.security_failure_diagnostic_class(),
                    false,
                );
            }
        }

        Ok(SecurityUnlockOutcome::from_security_provision(
            RuntimeAccountBinding {
                account_id: account_binding.account_subject,
                vault_id: metadata.vault_id,
                device_id: context.device_binding_id.clone(),
                account_public_key_base64: Some(account_public_key_base64),
                verified_email_claim_handles: Vec::new(),
            },
            context.device_binding_id,
            restored_grant,
            HostVaultMaterial::from_security_unlock(unwrapped.local_root),
            None,
        ))
    }
}

fn validate_recovery_bootstrap_record(
    security: &SecurityEngine,
    store: &LocalStoreHandle,
    bootstrap_store: &crate::VaultBootstrapStoreHandle,
    provider: &dyn VaultWrapProvider,
    require_completed_onboarding: bool,
) -> Result<ValidatedRecoveryBootstrap, SecurityFailure> {
    let context = provider
        .current_context()
        .map_err(|error| map_provider_failure(security, error))?;
    let lifecycle = bootstrap_store
        .lock()
        .map_err(|poisoned| {
            drop(poisoned.into_inner());
            SecurityFailure::new(
                crate::SecurityFailureCode::VaultBootstrapRecoverySnapshotReadPoisoned,
            )
        })?
        .load_committed_vault_bootstrap_manifest()
        .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?
        .ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::RecoverySnapshotManifestMissing)
        })?;
    if lifecycle.lifecycle == VaultBootstrapLifecycle::RecoveryPending
        || (lifecycle.lifecycle == VaultBootstrapLifecycle::TransferPending
            && !require_completed_onboarding)
    {
        let transfer = lifecycle.lifecycle == VaultBootstrapLifecycle::TransferPending;
        validate_fresh_recovery_pending_identity(
            &lifecycle.account_subject,
            &lifecycle.device_binding_id,
            &context.account_subject,
            &context.device_binding_id,
        )?;
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::SystemTimeUnavailable)
        })?;
        return Ok(ValidatedRecoveryBootstrap {
            expected_account_record: None,
            snapshot: StoredLocalAccountBootstrapRecord {
                facets_account_id: lifecycle.account_subject,
                device_id: lifecycle.device_binding_id,
                vault_id: lifecycle.vault_id,
                bootstrap_state: facets_store::LocalBootstrapState::BootstrapComplete,
                profile_first_name: None,
                profile_last_name: None,
                profile_email: None,
                profile_picture_ref: None,
                vault_lineage_id: Some(lifecycle.lineage_id),
                platform_unlock_key_id: None,
                platform_unlock_public_key: None,
                binding_public_key_base64: None,
                binding_payload_base64: None,
                binding_signature_base64: None,
                binding_created_at_unix_ms: None,
                recovery_phrase_revealed_at_unix_ms: Some(now),
                recovery_phrase_confirmed_at_unix_ms: Some(now),
                onboarding_completed_at_unix_ms: Some(now),
                account_recovery_completed_at_unix_ms: None,
                device_transfer_completed_at_unix_ms: None,
                device_link_completed_at_unix_ms: None,
                first_run_step: None,
                created_at_unix_ms: now,
                updated_at_unix_ms: now,
            },
            fresh_backup_import: !transfer,
            transfer,
        });
    }
    let snapshot = store
        .main_store_handle_lock()
        .map_err(|error| {
            security.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?
        .load_any_local_account_bootstrap_record()
        .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?;
    let snapshot = snapshot
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::VaultBackupRequired))?;
    let transfer = lifecycle.lifecycle == VaultBootstrapLifecycle::TransferPending;
    if snapshot.facets_account_id != context.account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoverySnapshotAccountMismatch,
        ));
    }
    if snapshot.vault_id != lifecycle.vault_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoverySnapshotVaultMismatch,
        ));
    }
    if !transfer && snapshot.device_id != context.device_binding_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoverySnapshotDeviceMismatch,
        ));
    }
    if require_completed_onboarding && snapshot.onboarding_completed_at_unix_ms.is_none() {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::OnboardingCompleteRequired,
        ));
    }
    if require_completed_onboarding && snapshot.recovery_phrase_confirmed_at_unix_ms.is_none() {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryPhraseConfirmationRequired,
        ));
    }
    if snapshot.vault_lineage_id.is_none() {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::RecoveryPhraseUnavailable,
        ));
    }
    Ok(ValidatedRecoveryBootstrap {
        expected_account_record: Some(snapshot.clone()),
        snapshot,
        fresh_backup_import: false,
        transfer,
    })
}

pub fn recovery_phrase_words_public_key(
    words: &RecoveryPhraseWords,
) -> Result<
    [u8; facets_crypto::RECOVERY_PHRASE_PUBLIC_KEY_BYTES],
    facets_crypto::VaultProviderFailure,
> {
    facets_crypto::recovery_phrase_public_key(words)
}

pub fn verify_recovery_phrase_with_committed_wrap(
    security: &SecurityEngine,
    bootstrap_store: &crate::VaultBootstrapStoreHandle,
    words: RecoveryPhraseWords,
) -> Result<(), SecurityFailure> {
    let manifest = bootstrap_store
        .lock()
        .map_err(|poisoned| {
            drop(poisoned.into_inner());
            SecurityFailure::new(
                crate::SecurityFailureCode::VaultBootstrapPhraseVerificationReadPoisoned,
            )
        })?
        .load_committed_vault_bootstrap_manifest()
        .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?
        .ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::PhraseVerificationManifestMissing)
        })?;
    if manifest.revoked {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::PhraseVerificationManifestRevoked,
        ));
    }
    let wrap = manifest
        .wraps
        .iter()
        .filter(|wrap| {
            wrap.provider_kind == VaultProviderKind::Recovery
                && wrap.portability_class == VaultPortabilityClass::Portable
        })
        .max_by_key(|wrap| wrap.root_generation)
        .ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::RecoveryPhraseUnavailable)
        })?;
    let wrap_metadata = VaultWrapMetadata {
        vault_id: wrap.vault_id.clone(),
        wrap_id: wrap.wrap_id.clone(),
        provider_kind: wrap.provider_kind,
        portability_class: wrap.portability_class,
        root_generation: wrap.root_generation,
        public_metadata_json: wrap.public_metadata_json.clone(),
    };
    validate_recovery_bootstrap_metadata_binding(
        &wrap_metadata,
        &manifest,
        &manifest.account_subject,
    )
    .map_err(|failure| security.record_deferred_security_failure(failure))?;
    let provider = RecoveryPhraseVaultProvider::new(
        manifest.account_subject.clone(),
        manifest.device_binding_id.clone(),
        words,
    );
    let unwrapped = provider
        .unwrap_wrap(
            &wrap_metadata,
            &wrap.wrapped_root,
            &manifest.account_subject,
        )
        .map_err(|error| {
            if error.diagnostic_class()
                == facets_crypto::VaultProviderDiagnosticClass::WrapDecryptionFailed
            {
                SecurityFailure::new(crate::SecurityFailureCode::RecoveryPhraseMismatch)
            } else {
                map_provider_failure(security, error)
            }
        })?;
    if compute_vault_lineage_id(&unwrapped.local_root) != manifest.lineage_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::PhraseVerificationRootLineageMismatch,
        ));
    }
    verify_recovery_root_bindings(security, &unwrapped.local_root, &manifest.wraps)
}

fn validate_fresh_recovery_pending_identity(
    manifest_account_subject: &str,
    manifest_device_binding_id: &str,
    provider_account_subject: &str,
    provider_device_binding_id: &str,
) -> Result<(), SecurityFailure> {
    if manifest_account_subject != provider_account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::FreshRecoveryAccountMismatch,
        ));
    }
    if manifest_device_binding_id != provider_device_binding_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::FreshRecoveryDeviceMismatch,
        ));
    }
    Ok(())
}

fn canonical_verified_phrase_recovery_authority_failure(
    failure: SecurityFailure,
) -> SecurityFailure {
    match failure.reason() {
        "store-unavailable" | "vault-backup-required" | "recovery-phrase-mismatch" => failure,
        _ => SecurityFailure::new(crate::SecurityFailureCode::VerifiedPhraseRecoveryAuthority(
            failure.security_failure_diagnostic_class(),
        )),
    }
}

fn persist_recovered_unlock_key_binding(
    security: &SecurityEngine,
    host: &dyn super::SecurityEnginePolicyHost,
    store: &LocalStoreHandle,
    bootstrap_store: &crate::VaultBootstrapStoreHandle,
    snapshot: &StoredLocalAccountBootstrapRecord,
    expected_account_record: Option<&StoredLocalAccountBootstrapRecord>,
    device_wrapped_root: facets_crypto::WrappedLocalRoot,
    device_wrap_metadata: facets_crypto::VaultWrapMetadata,
    created_key: &PlatformUnlockKeyCreation,
    signed_binding: facets_crypto::SignedAccountBindingStatement,
    binding_created_at_unix_ms: u64,
    replacement_device_id: String,
    fresh_backup_replacement: Option<FreshBackupReplacement>,
    joined: JoinedAccount,
) -> Result<(), SecurityFailure> {
    let transfer = joined.join == facets_store::AccountJoin::Transfer;
    let device_replacement =
        fresh_backup_replacement
            .as_ref()
            .map(|replacement| VaultRecoveryDeviceReplacement {
                expected_device_binding_id: replacement.prior_device_binding_id.clone(),
                replacement: NewVaultDeviceBinding {
                    vault_id: snapshot.vault_id.clone(),
                    device_binding_id: replacement_device_id.clone(),
                    provider_kind: VaultProviderKind::LocalDevice,
                    portability_class: VaultPortabilityClass::DeviceBound,
                },
            });
    let (committed_generation, staged_generation) = {
        let mut bootstrap_store = bootstrap_store.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            SecurityFailure::new(
                crate::SecurityFailureCode::VaultBootstrapFreshRecoveryGenerationReadPoisoned,
            )
        })?;
        let committed = bootstrap_store
            .load_committed_vault_bootstrap_manifest()
            .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::RecoveryPersistenceManifestMissing)
            })?;
        if committed.vault_id != snapshot.vault_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::RecoveryPersistenceVaultMismatch,
            ));
        }
        let mut wraps = committed
            .wraps
            .iter()
            .filter(|wrap| wrap.provider_kind == VaultProviderKind::Recovery)
            .map(|wrap| new_wrap_from_stored(security, wrap))
            .collect::<Result<Vec<_>, _>>()?;
        wraps.push(host.vault_root_wrap_from_metadata(
            device_wrap_metadata,
            device_wrapped_root,
            None,
        ));
        let staged = bootstrap_store
            .stage_vault_bootstrap_manifest(NewVaultBootstrapManifest {
                lifecycle: VaultBootstrapLifecycle::Onboarded,
                vault_id: committed.vault_id,
                account_subject: committed.account_subject,
                device_binding_id: replacement_device_id.clone(),
                lineage_id: committed.lineage_id,
                revoked: committed.revoked,
                wraps,
            })
            .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?;
        (committed.generation, staged.generation)
    };

    let mut store = store.main_store_handle_lock().map_err(|error| {
        security.record_runtime_operation_error(error.diagnostic());
        {
            SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
        }
    })?;
    let main_store_generation = if transfer {
        store
            .load_vault_bootstrap_manifest_state(&snapshot.vault_id)
            .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(
                    crate::SecurityFailureCode::RecoveryTransferManifestStateMissing,
                )
            })?
            .manifest_generation
    } else {
        committed_generation
    };
    let paused_grants = store
        .load_space_grant_records(&snapshot.vault_id)
        .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?
        .into_iter()
        .filter(|grant| {
            grant.grant_state == SpaceGrantState::Active
                || (grant.grant_state == SpaceGrantState::Paused
                    && grant.local_device_id != replacement_device_id)
        })
        .map(|grant| NewSpaceGrantRecord {
            vault_id: grant.vault_id,
            space_id: grant.space_id,
            scope_id: grant.scope_id,
            stream_id: grant.stream_id,
            account_subject: grant.account_subject,
            participant_id: grant.participant_id,
            space_device_label: grant.space_device_label,
            local_device_id: grant.local_device_id,
            accepted_epoch: grant.accepted_epoch,
            grant_epoch: grant.grant_epoch,
            grant_state: SpaceGrantState::Paused,
        })
        .collect::<Vec<_>>();
    let account_binding_public_key =
        STANDARD
            .decode(&signed_binding.public_key_base64)
            .map_err(|error| {
                SecurityFailure::new(crate::SecurityFailureCode::RecoveryBindingPublicKeyBase64(
                    (&error).into(),
                ))
            })?;
    let mut account_record = host.bootstrap_record_from_snapshot(snapshot);
    account_record.device_id = replacement_device_id;
    match joined.join {
        facets_store::AccountJoin::Transfer => {
            account_record.account_recovery_completed_at_unix_ms = None;
            account_record.device_link_completed_at_unix_ms = None;
            account_record.device_transfer_completed_at_unix_ms = Some(binding_created_at_unix_ms);
        }
        facets_store::AccountJoin::Link { .. } => {
            account_record.account_recovery_completed_at_unix_ms = None;
            account_record.device_transfer_completed_at_unix_ms = None;
            account_record.device_link_completed_at_unix_ms = Some(binding_created_at_unix_ms);
        }
        facets_store::AccountJoin::Recovery { .. } if fresh_backup_replacement.is_some() => {
            account_record.account_recovery_completed_at_unix_ms = Some(binding_created_at_unix_ms);
        }
        facets_store::AccountJoin::Recovery { .. } => {}
    }
    if account_record.joined_existing_account() {
        account_record.first_run_step = Some(facets_store::FirstRunStep::Notifications);
    }
    host.set_unlock_key_binding_fields(
        &mut account_record,
        created_key,
        signed_binding,
        binding_created_at_unix_ms,
    );
    store
        .save_recovered_unlock_key_bootstrap(
            &snapshot.vault_id,
            main_store_generation,
            staged_generation,
            paused_grants,
            account_record,
            expected_account_record,
            Some(VaultRecoveryAuthorityReplacement {
                account_binding_public_key,
                device: device_replacement,
                join: joined.join,
                device_list_contents: joined.device_list_contents,
                retired_wake_address: joined.retired_wake_address,
                recovery_phrase_public_key: Some(joined.recovery_phrase_public_key),
                clerk_key_history: joined.clerk_key_history,
            }),
        )
        .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?;
    drop(store);
    let mut bootstrap_store = bootstrap_store.lock().map_err(|poisoned| {
        drop(poisoned.into_inner());
        SecurityFailure::new(crate::SecurityFailureCode::VaultBootstrapFreshRecoveryCommitPoisoned)
    })?;
    bootstrap_store
        .mark_pending_vault_bootstrap_manifest_main_store_applied(staged_generation)
        .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?;
    bootstrap_store
        .commit_vault_bootstrap_manifest(staged_generation)
        .map_err(|error| security.record_deferred_security_failure(map_store_failure(error)))?;
    Ok(())
}

pub(super) fn new_wrap_from_stored(
    security: &SecurityEngine,
    wrap: &facets_store::StoredVaultRootWrap,
) -> Result<facets_store::NewVaultRootWrap, SecurityFailure> {
    Ok(facets_store::NewVaultRootWrap {
        vault_id: wrap.vault_id.clone(),
        wrap_id: wrap.wrap_id.clone(),
        provider_kind: wrap.provider_kind,
        portability_class: wrap.portability_class,
        root_generation: wrap.root_generation,
        wrapped_root: wrap
            .wrapped_root
            .try_clone()
            .map_err(|error| map_provider_failure(security, error))?,
        recovery_root_binding_mac: wrap.recovery_root_binding_mac.clone(),
        public_metadata_json: wrap.public_metadata_json.clone(),
    })
}

fn verify_recovery_root_bindings(
    security: &SecurityEngine,
    local_root: &facets_crypto::LocalRootSecret,
    wraps: &[facets_store::StoredVaultRootWrap],
) -> Result<(), SecurityFailure> {
    for wrap in wraps
        .iter()
        .filter(|wrap| wrap.provider_kind == VaultProviderKind::Recovery)
    {
        let binding = wrap
            .recovery_root_binding_mac
            .as_deref()
            .filter(|binding| binding.len() == RECOVERY_ROOT_BINDING_MAC_LEN)
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::RecoveryWrapBindingInvalid)
            })?;
        let metadata = VaultWrapMetadata {
            vault_id: wrap.vault_id.clone(),
            wrap_id: wrap.wrap_id.clone(),
            provider_kind: wrap.provider_kind,
            portability_class: wrap.portability_class,
            root_generation: wrap.root_generation,
            public_metadata_json: wrap.public_metadata_json.clone(),
        };
        verify_recovery_root_binding_mac(local_root, &metadata, &wrap.wrapped_root, binding)
            .map_err(|error| {
                security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_ROOT_BINDING_VERIFY,
                    crate::diagnostics::runtime_vault_provider_diagnostic_class(
                        error.diagnostic_class(),
                    ),
                    false,
                );

                SecurityFailure::new(crate::SecurityFailureCode::RecoveryWrapBindingMismatch)
            })?;
    }
    Ok(())
}
