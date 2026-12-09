impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn query_locked_bootstrap_status(&self) -> crate::RuntimeLockedBootstrapStatus {
        let Ok(mut store) = self
            .vault_bootstrap_store
            .lock()
            .map_err(|std::sync::PoisonError { .. }| ())
        else {
            return crate::RuntimeLockedBootstrapStatus::unavailable();
        };
        let profile = match store.load_vault_bootstrap_profile() {
            Ok(Some(profile)) => profile,
            Ok(None) => return crate::RuntimeLockedBootstrapStatus::uninitialized(),
            Err(error) => {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_LOCKED_BOOTSTRAP_PROFILE_LOAD,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );
                return crate::RuntimeLockedBootstrapStatus::unavailable();
            }
        };
        let manifest = match store
            .load_pending_vault_bootstrap_manifest()
            .inspect_err(|error| {
                self.diagnostics
                    .record_runtime_local_failure(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                        crate::RuntimeStoreAccessError::Store((*error).clone())
                            .diagnostic_retryable(),
                    );
                let error = crate::RuntimeStoreAccessError::Store(error.clone());
                self.diagnostics
                    .record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::SECURITY_LOCKED_BOOTSTRAP_PENDING_MANIFEST_LOAD, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, &error); error.diagnostic_class() }, error.diagnostic_retryable());
            }) {
            Ok(Some(pending)) if profile.main_store_applied_generation == Some(pending.generation) => {
                Some(pending)
            }
            _ => match store.load_committed_vault_bootstrap_manifest() {
                Ok(manifest) => manifest,
                Err(error) => {
                    self.diagnostics
                        .record_runtime_local_failure(
                            "native-account-ceremony",
                            crate::RuntimeDiagnosticStage::LOCAL_STORE,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error); facets_runtime_foundation::runtime_sync_store_error_class(&error) },
                            crate::RuntimeStoreAccessError::Store(error.clone())
                                .diagnostic_retryable(),
                        );
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.diagnostics
                        .record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::SECURITY_LOCKED_BOOTSTRAP_MANIFEST_LOAD, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, &error); error.diagnostic_class() }, error.diagnostic_retryable());
                    None
                }
            },
        };
        let retirement = match self.query_device_retirement() {
            Ok(retirement) => retirement,
            Err(RuntimeCommandReport { .. }) => {
                return crate::RuntimeLockedBootstrapStatus::unavailable();
            }
        };
        let usable_manifest = manifest.filter(|manifest| !manifest.revoked);
        crate::RuntimeLockedBootstrapStatus {
            lifecycle: match profile.lifecycle {
                facets_store::VaultBootstrapLifecycle::Uninitialized => {
                    crate::RuntimeLockedBootstrapLifecycle::Uninitialized
                }
                facets_store::VaultBootstrapLifecycle::Onboarding => {
                    crate::RuntimeLockedBootstrapLifecycle::Onboarding
                }
                facets_store::VaultBootstrapLifecycle::RecoveryPending => {
                    crate::RuntimeLockedBootstrapLifecycle::RecoveryPending
                }
                facets_store::VaultBootstrapLifecycle::TransferPending => {
                    crate::RuntimeLockedBootstrapLifecycle::TransferPending
                }
                facets_store::VaultBootstrapLifecycle::Onboarded => {
                    crate::RuntimeLockedBootstrapLifecycle::Onboarded
                }
            },
            onboarding_complete: profile.lifecycle
                == facets_store::VaultBootstrapLifecycle::Onboarded,
            unlock_key_available: matches!(
                profile.lifecycle,
                facets_store::VaultBootstrapLifecycle::Onboarding
                    | facets_store::VaultBootstrapLifecycle::Onboarded
            ) && usable_manifest.as_ref().is_some_and(|manifest| {
                manifest
                    .wraps
                    .iter()
                    .any(|wrap| wrap.provider_kind == VaultProviderKind::LocalDevice)
            }),
            recovery_available: usable_manifest.as_ref().is_some_and(|manifest| {
                manifest
                    .wraps
                    .iter()
                    .any(|wrap| wrap.provider_kind == VaultProviderKind::Recovery)
            }),
            retirement,
        }
    }

    pub fn query_device_retirement(
        &self,
    ) -> Result<Option<crate::RuntimeDeviceRetirement>, RuntimeCommandReport> {
        if !self.store.is_unlocked() {
            return Ok(None);
        }
        let retirement: Result<_, crate::RuntimeStoreAccessError> = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(Into::into)
            .and_then(|mut store| Ok(store.device_retirement_in_effect()?));
        let retirement = retirement.map_err(|error| self.account_store_unavailable(error))?;
        Ok(retirement.map(crate::RuntimeDeviceRetirement::from_store_retirement))
    }

    pub fn has_persisted_vault_authority(&self) -> Result<bool, facets_store::StoreError> {
        let Ok(mut store) = self
            .vault_bootstrap_store
            .lock()
            .map_err(|std::sync::PoisonError { .. }| ())
        else {
            return Err(facets_store::StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            });
        };
        Ok(store
            .load_vault_bootstrap_profile()?
            .is_some_and(|profile| {
                profile.committed_generation > 0 || profile.pending_generation.is_some()
            }))
    }

    pub(crate) fn query_vault_unlock_routing(
        &self,
    ) -> Result<Option<crate::RuntimeVaultUnlockRouting>, RuntimeStoreAccessError> {
        Ok(self
            .stable_bootstrap_manifest_for_unlock_routing()?
            .filter(|manifest| !manifest.revoked)
            .map(|manifest| crate::RuntimeVaultUnlockRouting {
                account_subject: manifest.account_subject,
                device_binding_id: manifest.device_binding_id,
            }))
    }

    #[cfg(feature = "test-support")]
    pub fn prepare_recovery_unlock_key_for_test(
        &self,
    ) -> Result<crate::RuntimeRecoveryUnlockKeyRouting, crate::RuntimeDiagnosticErrorClass> {
        self.prepare_recovery_unlock_key()
    }

    pub(crate) fn prepare_recovery_unlock_key(
        &self,
    ) -> Result<crate::RuntimeRecoveryUnlockKeyRouting, crate::RuntimeDiagnosticErrorClass> {
        let routing = self
            .query_vault_unlock_routing()
            .map_err(|error| error.diagnostic_class())?
            .ok_or(crate::RuntimeDiagnosticErrorClass::VAULT_BACKUP_REQUIRED)?;
        let lifecycle = self.query_locked_bootstrap_status().lifecycle;
        let registration_device_binding_id = match lifecycle {
            crate::RuntimeLockedBootstrapLifecycle::RecoveryPending
            | crate::RuntimeLockedBootstrapLifecycle::TransferPending => {
                format!("device-{}", uuid::Uuid::new_v4())
            }
            crate::RuntimeLockedBootstrapLifecycle::Onboarded => routing.device_binding_id.clone(),
            _ => return Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID),
        };
        Ok(
            crate::RuntimeRecoveryUnlockKeyRouting::from_account_recovery(
                routing.account_subject,
                routing.device_binding_id,
                registration_device_binding_id,
            ),
        )
    }

    pub(crate) fn stable_bootstrap_manifest_for_unlock_routing(
        &self,
    ) -> Result<Option<facets_store::StoredVaultBootstrapManifest>, RuntimeStoreAccessError> {
        self.read_stable_bootstrap_manifest().inspect_err(|error| {
            self.record_native_account_store_failure(
                crate::RuntimeDiagnosticStage::VAULT_UNLOCK_ROUTING,
                error,
            );
        })
    }

    pub fn read_stable_bootstrap_manifest(
        &self,
    ) -> Result<Option<facets_store::StoredVaultBootstrapManifest>, RuntimeStoreAccessError> {
        let Ok(mut bootstrap_store) = self
            .vault_bootstrap_store
            .lock()
            .map_err(|std::sync::PoisonError { .. }| ())
        else {
            return Err(RuntimeStoreAccessError::Store(
                facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
            ));
        };
        let Some(pending) = bootstrap_store.load_pending_vault_bootstrap_manifest()? else {
            return Ok(bootstrap_store.load_committed_vault_bootstrap_manifest()?);
        };
        let profile = bootstrap_store.load_vault_bootstrap_profile()?.ok_or(
            RuntimeStoreAccessError::Store(facets_store::StoreError::InvalidVaultAuthorityState {
                cause: facets_store::StoreVaultAuthorityCause::Direct,
            }),
        )?;
        if profile.main_store_applied_generation == Some(pending.generation) {
            return Ok(Some(pending));
        }
        Ok(bootstrap_store.load_committed_vault_bootstrap_manifest()?)
    }

    pub fn complete_local_account_unlock_key_binding(&self) -> RuntimeCommandReport {
        let state = self.authority.state();
        match self.query_account_bootstrap_record() {
            Ok(Some(_)) => {}
            Ok(None) => {
                return RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::NOACCOUNTFORUNLOCKKEY,
                )
            }
            Err(error) => {
                return RuntimeCommandReport::unavailable(state, error.diagnostic_class())
            }
        }
        RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_KEY_REQUIRED,
        )
    }

    pub fn complete_local_account_unlock_key_binding_with_created_key(
        &self,
        created_key: facets_crypto::PlatformUnlockKeyCreation,
    ) -> RuntimeCommandReport {
        self.complete_local_account_unlock_key_binding_within_lock_fence(
            created_key,
            self.authority.lock_fence(),
        )
    }

    pub(crate) fn complete_local_account_unlock_key_binding_within_lock_fence(
        &self,
        created_key: facets_crypto::PlatformUnlockKeyCreation,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> RuntimeCommandReport {
        self.platform_unlock_staging
            .with_created_key(created_key.clone(), || {
                self.complete_local_account_unlock_key_binding_with_material(
                    created_key,
                    lock_fence,
                )
            })
            .unwrap_or_else(|failure| self.platform_unlock_failure_report(failure))
    }

    fn complete_local_account_unlock_key_binding_with_material(
        &self,
        created_key: facets_crypto::PlatformUnlockKeyCreation,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> RuntimeCommandReport {
        let _store_access = match self.authority.enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                )
            }
        };
        let state_before = match self.authority.lock_state() {
            Ok(state) if self.authority.lock_fence() != lock_fence => {
                return RuntimeCommandReport::unavailable(
                    *state,
                    crate::RuntimeDiagnosticErrorClass::LOCKED,
                );
            }
            Ok(state) => *state,
            Err(std::sync::PoisonError { .. }) => {
                return RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
                );
            }
        };
        if state_before != LocalRuntimeState::Locked {
            return RuntimeCommandReport::unavailable(
                state_before,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID,
            );
        }

        let pending = match self.onboarding_sessions.snapshot() {
            Ok(Some(record)) => record,
            Ok(None) => {
                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::NOACCOUNTFORUNLOCKKEY,
                );
            }
            Err(reason) => {
                return RuntimeCommandReport::unavailable(state_before, reason.diagnostic_class())
            }
        };
        if pending.bootstrap_state != LocalBootstrapState::BindingUnlockKey {
            return RuntimeCommandReport::unavailable(
                state_before,
                crate::RuntimeDiagnosticErrorClass::INVALIDBOOTSTRAPSTATEFORUNLOCKKEY,
            );
        }
        if self
            .host
            .set_bootstrap_context(&pending.facets_account_id, &pending.device_id)
            .is_err()
        {
            return RuntimeCommandReport::unavailable(
                state_before,
                crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE,
            );
        }
        let context = match self.host.current_context() {
            Ok(context) => context,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    state_before,
                    self.account_security_failure_public_class(error),
                )
            }
        };
        let main_store_access =
            crate::bootstrap::main_store_access::MainStoreTransitionAccess::for_locked_transition(
                self.store,
            );
        let outcome = match self.host.provision_vault_with_id(
            self.store,
            self.vault_bootstrap_store,
            pending.vault_id.clone(),
            context,
            &main_store_access,
        ) {
            Ok(outcome) => outcome,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    state_before,
                    self.account_security_failure_public_class(error),
                )
            }
        };
        let (binding, device_binding_id, restored_grant, host_material, platform_unlock_key_id) =
            outcome.into_unlock_parts();
        let local_root = host_material.into_unlocked_local_root();
        let lineage_id = facets_crypto::compute_vault_lineage_id(&local_root);
        if platform_unlock_key_id.as_deref() != Some(created_key.key_id()) {
            return RuntimeCommandReport::unavailable(
                state_before,
                crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_MISMATCH,
            );
        }
        let binding_created_at_unix_ms = match facets_clock_entropy::positive_unix_time_ms() {
            Some(value) => value,
            None => {
                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                );
            }
        };
        let signed_binding = match sign_account_binding_statement(
            &local_root,
            &AccountBindingStatementPayload {
                binding_version: facets_crypto::ACCOUNT_BINDING_STATEMENT_VERSION,
                facets_account_id: pending.facets_account_id.clone(),
                vault_lineage_id: lineage_id.clone(),
                device_id: pending.device_id.clone(),
                created_at_unix_ms: binding_created_at_unix_ms,
                lineage_state: "active".to_string(),
                platform_unlock_key_fingerprint: created_key.public_key().fingerprint(),
            },
        ) {
            Ok(statement) => statement,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_STATEMENT,
                    crate::JsonFailureSite::SecurityJson.class(error.classify()),
                    false,
                );

                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE,
                );
            }
        };
        let (committed_generation, staged_generation) = {
            let mut bootstrap_store = match self.vault_bootstrap_store.lock() {
                Ok(store) => store,
                Err(poisoned) => {
                    drop(poisoned.into_inner());
                    self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_BOOTSTRAP_LOCK_POISONED, true);
                    return RuntimeCommandReport::unavailable(
                        state_before,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            };
            let committed = match bootstrap_store.load_committed_vault_bootstrap_manifest() {
                Ok(Some(manifest)) => manifest,
                Ok(None) => {
                    drop(bootstrap_store);
                    self.diagnostics.record_runtime_local_failure(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::UNLOCK_KEY_BINDING_MANIFEST_LOAD,
                        crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_MANIFEST_MISSING,
                        false,
                    );
                    return RuntimeCommandReport::unavailable(
                        state_before,
                        crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                    );
                }
                Err(error) => {
                    drop(bootstrap_store);
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.diagnostics.record_runtime_local_failure(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::UNLOCK_KEY_BINDING_MANIFEST_LOAD,
                        {
                            if let Some(cause) = error.local_cause_class() {
                                self.diagnostics.record_runtime_local_failure(
                                    "native-account-ceremony",
                                    crate::RuntimeDiagnosticStage::UNLOCK_KEY_BINDING_MANIFEST_LOAD,
                                    cause,
                                    error.diagnostic_retryable(),
                                );
                            }
                            {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                                    &error,
                                );
                                error.diagnostic_class()
                            }
                        },
                        error.diagnostic_retryable(),
                    );
                    return RuntimeCommandReport::unavailable(
                        state_before,
                        crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                    );
                }
            };
            if committed.vault_id != pending.vault_id {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_VAULT_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                );
            }
            if committed.account_subject != pending.facets_account_id {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_ACCOUNT_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                );
            }
            if committed.device_binding_id != pending.device_id {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_DEVICE_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                );
            }
            if committed.lineage_id != lineage_id {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_LINEAGE_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                );
            }
            let wraps = match committed
                .wraps
                .iter()
                .map(|wrap| new_wrap_from_stored(self.diagnostics, wrap))
                .collect::<Result<Vec<_>, _>>()
            {
                Ok(wraps) => wraps,
                Err(reason) => return RuntimeCommandReport::unavailable(state_before, reason),
            };
            let staged = match bootstrap_store.stage_vault_bootstrap_manifest(
                facets_store::NewVaultBootstrapManifest {
                    lifecycle: facets_store::VaultBootstrapLifecycle::Onboarding,
                    vault_id: committed.vault_id,
                    account_subject: committed.account_subject,
                    device_binding_id: committed.device_binding_id,
                    lineage_id: committed.lineage_id,
                    revoked: committed.revoked,
                    wraps,
                },
            ) {
                Ok(staged) => staged,
                Err(error) => {
                    drop(bootstrap_store);
                    self.diagnostics.record_runtime_local_failure(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        {
                            self.diagnostics.record_store_error_causes(
                                crate::RuntimeDiagnosticStage::LOCAL_STORE,
                                &error,
                            );
                            facets_runtime_foundation::runtime_sync_store_error_class(&error)
                        },
                        crate::RuntimeStoreAccessError::Store(error.clone()).diagnostic_retryable(),
                    );
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_MANIFEST_STAGE,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                                &error,
                            );
                            error.diagnostic_class()
                        },
                        error.diagnostic_retryable(),
                    );

                    return RuntimeCommandReport::unavailable(
                        state_before,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            };
            (committed.generation, staged.generation)
        };

        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        };
        let account_subject = pending.facets_account_id.clone();
        let account_binding_public_key = account_binding_public_key_bytes(&local_root);
        if store
            .save_account_authority_binding_public_key(&account_subject, account_binding_public_key)
            .is_err()
        {
            return RuntimeCommandReport::unavailable(
                state_before,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        }
        let mut account_record = bootstrap_record_from_snapshot(&pending);
        account_record.bootstrap_state = LocalBootstrapState::GeneratingRecoveryPhrase;
        account_record.vault_lineage_id = Some(lineage_id);
        set_unlock_key_binding_fields(
            &mut account_record,
            &created_key,
            signed_binding,
            binding_created_at_unix_ms,
        );
        account_record.recovery_phrase_revealed_at_unix_ms = None;
        account_record.recovery_phrase_confirmed_at_unix_ms = None;
        account_record.onboarding_completed_at_unix_ms = None;

        let mut expected_account_record = None;
        for attempt in 0..2 {
            match store.save_recovered_unlock_key_bootstrap(
                &pending.vault_id,
                committed_generation,
                staged_generation,
                Vec::new(),
                account_record.clone(),
                expected_account_record.as_ref(),
                None,
            ) {
                Ok(()) => break,
                Err(facets_store::StoreError::LocalAccountBootstrapConflict) if attempt == 0 => {
                    let current = match store
                        .load_local_account_bootstrap_record(&pending.facets_account_id)
                    {
                        Ok(Some(record)) => record,
                        Ok(None) => {
                            return RuntimeCommandReport::unavailable(
                                state_before,
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                            )
                        }
                        Err(error) => {
                            self.diagnostics.record_store_error_causes(
                                crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                                &error,
                            );
                            return RuntimeCommandReport::unavailable(
                                state_before,
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                            );
                        }
                    };
                    if current.device_id != pending.device_id
                        || current.vault_id != pending.vault_id
                        || current.platform_unlock_key_id.as_deref() != Some(created_key.key_id())
                    {
                        return RuntimeCommandReport::unavailable(
                            state_before,
                            crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_MISMATCH,
                        );
                    }
                    account_record = bootstrap_record_from_snapshot(&current);
                    expected_account_record = Some(current);
                }
                Err(error) => {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                        &error,
                    );
                    return RuntimeCommandReport::unavailable(
                        state_before,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            }
        }
        drop(store);
        if self
            .vault_bootstrap_store
            .lock()
            .map_err(|std::sync::PoisonError { .. }| ())
            .and_then(|mut bootstrap_store| {
                bootstrap_store
                    .mark_pending_vault_bootstrap_manifest_main_store_applied(staged_generation)
                    .map_err(|error| {
                        let error = crate::RuntimeStoreAccessError::Store(error);
                        self.diagnostics
                            .record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_MANIFEST_APPLY, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, &error); error.diagnostic_class() }, error.diagnostic_retryable());
                    })?;
                bootstrap_store
                    .commit_vault_bootstrap_manifest(staged_generation)
                    .map(|_| ())
                    .map_err(|error| {
                        let error = crate::RuntimeStoreAccessError::Store(error);
                        self.diagnostics
                            .record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::SECURITY_UNLOCK_BINDING_MANIFEST_COMMIT, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, &error); error.diagnostic_class() }, error.diagnostic_retryable());
                    })
            })
            .is_err()
        {
            return RuntimeCommandReport::unavailable(
                state_before,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        }

        let outcome = crate::SecurityUnlockOutcome::from_security_provision(
            binding,
            device_binding_id,
            restored_grant,
            crate::HostVaultMaterial::from_security_unlock(local_root),
            platform_unlock_key_id,
        );
        if let Err(report) = self.host.apply_bootstrap_unlock_outcome(
            outcome,
            state_before,
            lock_fence,
            &main_store_access,
        ) {
            return report;
        }
        if let Err(reason) = self.onboarding_sessions.clear() {
            return RuntimeCommandReport::unavailable(self.authority.state(), reason);
        }
        RuntimeCommandReport::applied(self.authority.state())
    }
}

pub(super) fn new_wrap_from_stored(
    diagnostics: &facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder,
    wrap: &facets_store::StoredVaultRootWrap,
) -> Result<NewVaultRootWrap, crate::RuntimeDiagnosticErrorClass> {
    Ok(NewVaultRootWrap {
        vault_id: wrap.vault_id.clone(),
        wrap_id: wrap.wrap_id.clone(),
        provider_kind: wrap.provider_kind,
        portability_class: wrap.portability_class,
        root_generation: wrap.root_generation,
        wrapped_root: facets_crypto::WrappedLocalRoot::from_bytes(
            wrap.wrapped_root.expose_bytes().to_vec(),
        )
        .map_err(|failure| {
            diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                crate::diagnostics::runtime_vault_provider_diagnostic_class(
                    failure.diagnostic_class(),
                ),
                false,
            );
            crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY
        })?,
        recovery_root_binding_mac: wrap.recovery_root_binding_mac.clone(),
        public_metadata_json: wrap.public_metadata_json.clone(),
    })
}

pub fn set_unlock_key_binding_fields(
    record: &mut NewLocalAccountBootstrapRecord,
    created_key: &facets_crypto::PlatformUnlockKeyCreation,
    signed_binding: facets_crypto::SignedAccountBindingStatement,
    binding_created_at_unix_ms: u64,
) {
    record.platform_unlock_key_id = Some(created_key.key_id().to_string());
    record.platform_unlock_public_key = Some(created_key.public_key().to_base64());
    record.binding_public_key_base64 = Some(signed_binding.public_key_base64);
    record.binding_payload_base64 = Some(signed_binding.payload_base64);
    record.binding_signature_base64 = Some(signed_binding.signature_base64);
    record.binding_created_at_unix_ms = Some(binding_created_at_unix_ms);
}
use super::records::bootstrap_record_from_snapshot;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::RuntimeStoreAccessError;
use facets_crypto::{
    account_binding_public_key_bytes, sign_account_binding_statement,
    AccountBindingStatementPayload, VaultProviderKind,
};
use facets_store::{LocalBootstrapState, NewLocalAccountBootstrapRecord, NewVaultRootWrap};
