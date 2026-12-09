use crate::runtime_foundation::local_authority_contracts::HostLocalRootReason;
use crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable;
impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn query_account_bootstrap(
        &self,
    ) -> Result<Option<RuntimeAccountBootstrapSnapshot>, RuntimeStoreAccessError> {
        Ok(self
            .query_account_bootstrap_record()?
            .map(RuntimeAccountBootstrapSnapshot::from))
    }

    pub fn query_account_bootstrap_record(
        &self,
    ) -> Result<Option<facets_store::StoredLocalAccountBootstrapRecord>, RuntimeStoreAccessError>
    {
        self.read_account_bootstrap_record().inspect_err(|error| {
            self.record_native_account_store_failure(
                crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                error,
            );
        })
    }

    pub fn finish_first_run_step(&self, step: facets_store::FirstRunStep) -> RuntimeCommandReport {
        let state = self.authority.state();
        let Ok(binding) = self.authority.required_account_binding() else {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING,
            );
        };
        match self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| store.finish_first_run_step(&binding.account_id, step))
        {
            Ok(()) => RuntimeCommandReport::applied(state),
            Err(error) => RuntimeCommandReport::unavailable(
                state,
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error),
            ),
        }
    }

    pub(super) fn record_native_account_store_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &RuntimeStoreAccessError,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "native-account-ceremony",
            stage,
            {
                if let Some(cause) = error.local_cause_class() {
                    self.diagnostics.record_runtime_local_failure(
                        "native-account-ceremony",
                        stage,
                        cause,
                        error.diagnostic_retryable(),
                    );
                }
                {
                    self.diagnostics
                        .record_store_access_error_causes(stage, error);
                    error.diagnostic_class()
                }
            },
            error.diagnostic_retryable(),
        );
    }

    fn read_account_bootstrap_record(
        &self,
    ) -> Result<Option<facets_store::StoredLocalAccountBootstrapRecord>, RuntimeStoreAccessError>
    {
        let session = self.onboarding_sessions.snapshot().map_err(|reason| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason,
            }
        })?;
        if session.is_some() || self.authority.state() == LocalRuntimeState::Locked {
            return Ok(session);
        }
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(RuntimeStoreAccessError::from)?;
        store
            .load_any_local_account_bootstrap_record()
            .map_err(RuntimeStoreAccessError::Store)
    }

    pub fn begin_local_account_bootstrap(&self) -> RuntimeCommandReport {
        self.begin_local_account_bootstrap_with_profile(None)
    }

    pub fn begin_local_account_bootstrap_with_profile(
        &self,
        profile: Option<&crate::RuntimeProfileRegistrationIntent>,
    ) -> RuntimeCommandReport {
        if profile.is_some_and(|profile| !profile.has_valid_name()) {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::PROFILE_NAME_INVALID,
            );
        }
        let _store_access = match self.authority.enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                )
            }
        };
        let Ok(state_guard) = self.authority.lock_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        let state = *state_guard;
        drop(state_guard);
        if state != LocalRuntimeState::Locked {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID,
            );
        }
        match self.onboarding_sessions.snapshot() {
            Ok(None) => {}
            Ok(Some(_)) => {
                return RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::LOCAL_ACCOUNT_BOOTSTRAP_EXISTS,
                )
            }
            Err(reason) => {
                return RuntimeCommandReport::unavailable(state, reason.diagnostic_class())
            }
        }
        let Ok(mut bootstrap_store) = self.vault_bootstrap_store.lock() else {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        };
        let bootstrap_profile = match bootstrap_store.load_vault_bootstrap_profile() {
            Ok(profile) => profile,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    state,
                    RuntimeStoreAccessError::Store(error).diagnostic_class(),
                )
            }
        };
        drop(bootstrap_store);
        if bootstrap_profile.is_none_or(|profile| {
            profile.lifecycle != facets_store::VaultBootstrapLifecycle::Uninitialized
                || profile.committed_generation != 0
                || profile.pending_generation.is_some()
        }) {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::LOCAL_ACCOUNT_BOOTSTRAP_EXISTS,
            );
        }

        let facets_account_id = generate_prefixed_id("account");
        let device_id = generate_prefixed_id("device");
        let vault_id = generate_vault_id();
        let Some(now) = facets_clock_entropy::positive_unix_time_ms() else {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            );
        };
        let initial_record = facets_store::StoredLocalAccountBootstrapRecord {
            facets_account_id: facets_account_id.clone(),
            device_id: device_id.clone(),
            vault_id: vault_id.clone(),
            bootstrap_state: LocalBootstrapState::BindingUnlockKey,
            profile_first_name: profile.map(|profile| profile.first_name.clone()),
            profile_last_name: profile
                .and_then(|profile| optional_profile_metadata(Some(&profile.last_name))),
            profile_email: profile
                .and_then(|profile| optional_profile_metadata(profile.email.as_deref())),
            profile_picture_ref: profile
                .and_then(|profile| optional_profile_reference(&profile.profile_picture_ref)),
            vault_lineage_id: None,
            platform_unlock_key_id: None,
            platform_unlock_public_key: None,
            binding_public_key_base64: None,
            binding_payload_base64: None,
            binding_signature_base64: None,
            binding_created_at_unix_ms: None,
            recovery_phrase_revealed_at_unix_ms: None,
            recovery_phrase_confirmed_at_unix_ms: None,
            onboarding_completed_at_unix_ms: None,
            account_recovery_completed_at_unix_ms: None,
            device_transfer_completed_at_unix_ms: None,
            device_link_completed_at_unix_ms: None,
            first_run_step: None,
            created_at_unix_ms: now,
            updated_at_unix_ms: now,
        };
        if let Err(reason) = self.onboarding_sessions.begin(initial_record) {
            return RuntimeCommandReport::unavailable(state, reason);
        }
        RuntimeCommandReport::applied(state)
    }

    pub fn save_profile_registration_intent(
        &self,
        request: &crate::RuntimeProfileRegistrationIntent,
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
        let mut snapshot = match self.require_recovery_phrase_record() {
            Ok(snapshot) => snapshot,
            Err(report) => return report,
        };
        if snapshot.onboarding_completed_at_unix_ms.is_some() {
            drop(_store_access);
            return self.host.open_local_shell_for_completed_onboarding();
        }
        let persistence_state = self.authority.state();
        let mut account_record = match Self::completed_profile_registration_record(
            &snapshot,
            request,
            persistence_state,
        ) {
            Ok(record) => record,
            Err(report) => return report,
        };
        let (committed_generation, staged_generation) = {
            let mut bootstrap_store = match self.vault_bootstrap_store.lock() {
                Ok(store) => store,
                Err(poisoned) => {
                    drop(poisoned.into_inner());
                    self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::ONBOARDING_PROFILE_BOOTSTRAP_LOCK_POISONED, true);
                    return RuntimeCommandReport::unavailable(
                        persistence_state,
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
                        crate::RuntimeDiagnosticStage::ONBOARDING_PROFILE_MANIFEST_LOAD,
                        crate::RuntimeDiagnosticErrorClass::ONBOARDING_PROFILE_MANIFEST_MISSING,
                        false,
                    );
                    return RuntimeCommandReport::unavailable(
                        persistence_state,
                        crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                    );
                }
                Err(error) => {
                    drop(bootstrap_store);
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.diagnostics.record_runtime_local_failure(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::ONBOARDING_PROFILE_MANIFEST_LOAD,
                        {
                            if let Some(cause) = error.local_cause_class() {
                                self.diagnostics.record_runtime_local_failure(
                                    "native-account-ceremony",
                                    crate::RuntimeDiagnosticStage::ONBOARDING_PROFILE_MANIFEST_LOAD,
                                    cause,
                                    error.diagnostic_retryable(),
                                );
                            }
                            {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                                    &error,
                                );
                                error.diagnostic_class()
                            }
                        },
                        error.diagnostic_retryable(),
                    );
                    return RuntimeCommandReport::unavailable(
                        persistence_state,
                        crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                    );
                }
            };
            if committed.vault_id != snapshot.vault_id {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_PROFILE_VAULT_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    persistence_state,
                    crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                );
            }
            if committed.account_subject != snapshot.facets_account_id {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_PROFILE_ACCOUNT_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    persistence_state,
                    crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                );
            }
            if committed.device_binding_id != snapshot.device_id {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_PROFILE_DEVICE_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    persistence_state,
                    crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY,
                );
            }
            if snapshot.vault_lineage_id.as_deref() != Some(committed.lineage_id.as_str()) {
                drop(bootstrap_store);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_PROFILE_LINEAGE_MISMATCH,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    persistence_state,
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
                Err(reason) => return RuntimeCommandReport::unavailable(persistence_state, reason),
            };
            let staged = match bootstrap_store.stage_vault_bootstrap_manifest(
                facets_store::NewVaultBootstrapManifest {
                    lifecycle: facets_store::VaultBootstrapLifecycle::Onboarded,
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
                        crate::RuntimeDiagnosticErrorClass::SECURITY_PROFILE_MANIFEST_STAGE,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                                &error,
                            );
                            error.diagnostic_class()
                        },
                        error.diagnostic_retryable(),
                    );

                    return RuntimeCommandReport::unavailable(
                        persistence_state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            };
            (committed.generation, staged.generation)
        };
        {
            let Ok(mut store) = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
            else {
                return RuntimeCommandReport::unavailable(
                    persistence_state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                );
            };
            for attempt in 0..2 {
                match store.save_account_bootstrap_manifest_transition(
                    &snapshot.vault_id,
                    committed_generation,
                    staged_generation,
                    account_record.clone(),
                    Some(&snapshot),
                ) {
                    Ok(()) => break,
                    Err(facets_store::StoreError::LocalAccountBootstrapConflict)
                        if attempt == 0 =>
                    {
                        snapshot = match store
                            .load_local_account_bootstrap_record(&snapshot.facets_account_id)
                        {
                            Ok(Some(record)) => record,
                            Ok(None) => {
                                return RuntimeCommandReport::unavailable(
                                    persistence_state,
                                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                )
                            }
                            Err(error) => {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                                    &error,
                                );
                                return RuntimeCommandReport::unavailable(
                                    persistence_state,
                                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                );
                            }
                        };
                        account_record = match Self::completed_profile_registration_record(
                            &snapshot,
                            request,
                            persistence_state,
                        ) {
                            Ok(record) => record,
                            Err(report) => return report,
                        };
                    }
                    Err(error) => {
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                            &error,
                        );
                        return RuntimeCommandReport::unavailable(
                            persistence_state,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        );
                    }
                }
            }
        }
        if self
            .vault_bootstrap_store
            .lock()
            .map_err(|std::sync::PoisonError { .. }| ())
            .and_then(|mut bootstrap_store| {
                bootstrap_store
                    .mark_pending_vault_bootstrap_manifest_main_store_applied(staged_generation)
                    .map_err(|error| {
                        let error = crate::RuntimeStoreAccessError::Store(error);
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                            crate::RuntimeDiagnosticErrorClass::SECURITY_PROFILE_MANIFEST_APPLY,
                            {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                                    &error,
                                );
                                error.diagnostic_class()
                            },
                            error.diagnostic_retryable(),
                        );
                    })?;
                bootstrap_store
                    .commit_vault_bootstrap_manifest(staged_generation)
                    .map(|_| ())
                    .map_err(|error| {
                        let error = crate::RuntimeStoreAccessError::Store(error);
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                            crate::RuntimeDiagnosticErrorClass::SECURITY_PROFILE_MANIFEST_COMMIT,
                            {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                                    &error,
                                );
                                error.diagnostic_class()
                            },
                            error.diagnostic_retryable(),
                        );
                    })
            })
            .is_err()
        {
            return RuntimeCommandReport::unavailable(
                persistence_state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        }
        drop(_store_access);
        self.host.open_local_shell_for_completed_onboarding()
    }

    fn completed_profile_registration_record(
        snapshot: &facets_store::StoredLocalAccountBootstrapRecord,
        request: &crate::RuntimeProfileRegistrationIntent,
        state: LocalRuntimeState,
    ) -> Result<facets_store::NewLocalAccountBootstrapRecord, RuntimeCommandReport> {
        if snapshot.onboarding_completed_at_unix_ms.is_some() {
            return Ok(bootstrap_record_from_snapshot(snapshot));
        }
        if !request.has_valid_name() {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::PROFILE_NAME_INVALID,
            ));
        }
        if snapshot.recovery_phrase_confirmed_at_unix_ms.is_none() {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_CONFIRMATION_REQUIRED,
            ));
        }
        if snapshot.binding_payload_base64.is_none()
            || snapshot.binding_signature_base64.is_none()
            || snapshot.binding_public_key_base64.is_none()
        {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::BINDING_STATEMENT_REQUIRED,
            ));
        }
        let Some(completed_at_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            ));
        };
        let mut account_record = bootstrap_record_from_snapshot(snapshot);
        account_record.bootstrap_state = LocalBootstrapState::BootstrapComplete;
        account_record.profile_first_name = Some(request.first_name.clone());
        account_record.profile_last_name = optional_profile_metadata(Some(&request.last_name));
        account_record.profile_email = optional_profile_metadata(request.email.as_deref())
            .or_else(|| snapshot.profile_email.clone());
        account_record.profile_picture_ref = snapshot
            .profile_picture_ref
            .clone()
            .or_else(|| optional_profile_reference(&request.profile_picture_ref));
        account_record.onboarding_completed_at_unix_ms = Some(completed_at_unix_ms);
        account_record.first_run_step = Some(facets_store::FirstRunStep::Notifications);
        Ok(account_record)
    }

    pub fn with_host_local_root<T>(
        &self,
        operation: impl FnOnce(&facets_crypto::LocalRootSecret) -> T,
    ) -> Result<T, HostLocalRootUnavailable> {
        let state = self.authority.state();
        let unavailable = |reason| HostLocalRootUnavailable { state, reason };
        if matches!(state, LocalRuntimeState::Locked | LocalRuntimeState::Error) {
            return Err(unavailable(HostLocalRootReason::LocalUnlockRequired));
        }
        let guard =
            self.host_vault_material
                .lock()
                .map_err(|std::sync::PoisonError { .. }| {
                    unavailable(HostLocalRootReason::HostMaterialUnavailable)
                })?;
        let root = guard
            .as_ref()
            .ok_or_else(|| unavailable(HostLocalRootReason::LocalUnlockRequired))?;
        Ok(operation(root))
    }
}

fn optional_profile_metadata(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

fn optional_profile_reference(value: &Option<String>) -> Option<String> {
    optional_profile_metadata(value.as_deref())
}

pub fn vault_root_wrap_from_metadata(
    metadata: facets_crypto::VaultWrapMetadata,
    wrapped_root: facets_crypto::WrappedLocalRoot,
    recovery_root_binding_mac: Option<Vec<u8>>,
) -> NewVaultRootWrap {
    NewVaultRootWrap {
        vault_id: metadata.vault_id,
        wrap_id: metadata.wrap_id,
        provider_kind: metadata.provider_kind,
        portability_class: metadata.portability_class,
        root_generation: metadata.root_generation,
        wrapped_root,
        recovery_root_binding_mac,
        public_metadata_json: metadata.public_metadata_json,
    }
}

pub fn bootstrap_record_from_snapshot(
    snapshot: &StoredLocalAccountBootstrapRecord,
) -> NewLocalAccountBootstrapRecord {
    NewLocalAccountBootstrapRecord {
        facets_account_id: snapshot.facets_account_id.clone(),
        device_id: snapshot.device_id.clone(),
        vault_id: snapshot.vault_id.clone(),
        bootstrap_state: snapshot.bootstrap_state,
        profile_first_name: snapshot.profile_first_name.clone(),
        profile_last_name: snapshot.profile_last_name.clone(),
        profile_email: snapshot.profile_email.clone(),
        profile_picture_ref: snapshot.profile_picture_ref.clone(),
        vault_lineage_id: snapshot.vault_lineage_id.clone(),
        platform_unlock_key_id: snapshot.platform_unlock_key_id.clone(),
        platform_unlock_public_key: snapshot.platform_unlock_public_key.clone(),
        binding_public_key_base64: snapshot.binding_public_key_base64.clone(),
        binding_payload_base64: snapshot.binding_payload_base64.clone(),
        binding_signature_base64: snapshot.binding_signature_base64.clone(),
        binding_created_at_unix_ms: snapshot.binding_created_at_unix_ms,
        recovery_phrase_revealed_at_unix_ms: snapshot.recovery_phrase_revealed_at_unix_ms,
        recovery_phrase_confirmed_at_unix_ms: snapshot.recovery_phrase_confirmed_at_unix_ms,
        onboarding_completed_at_unix_ms: snapshot.onboarding_completed_at_unix_ms,
        account_recovery_completed_at_unix_ms: snapshot.account_recovery_completed_at_unix_ms,
        device_transfer_completed_at_unix_ms: snapshot.device_transfer_completed_at_unix_ms,
        device_link_completed_at_unix_ms: snapshot.device_link_completed_at_unix_ms,
        first_run_step: snapshot.first_run_step,
    }
}

use super::unlock_key_binding::new_wrap_from_stored;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::{account::RuntimeAccountBootstrapSnapshot, RuntimeStoreAccessError};
use facets_crypto::{generate_prefixed_id, generate_vault_id};
use facets_store::{
    LocalBootstrapState, NewLocalAccountBootstrapRecord, NewVaultRootWrap,
    StoredLocalAccountBootstrapRecord,
};
