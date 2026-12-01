use crate::runtime_foundation::command_status::{LocalRuntimeState, RuntimeCommandReport};
use crate::runtime_foundation::local_authority_contracts::RuntimeMaterialHandle;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{FacetsRuntime, RuntimeSyncEnrollment};
use facets_runtime_foundation::runtime_authority::selection_lifecycle::record_space_runtime_projection;
use facets_runtime_foundation::runtime_authority::selection_lifecycle::reset_runtime_space_projections;
use facets_store::{
    FileAuthorityState, VaultLockState, FILE_AUTHORITY_CLEANUP_REASON_VAULT_LOCKED,
};

impl FacetsRuntime {
    fn run_locked_vault_transition(
        &self,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
        behind_lock: bool,
        transition: impl FnOnce(
            &crate::SecurityEngine,
            &crate::LocalStoreHandle,
            &crate::VaultBootstrapStoreHandle,
            &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
        ) -> Result<crate::SecurityUnlockOutcome, crate::SecurityFailure>,
    ) -> RuntimeCommandReport {
        let report = self.open_data_in_locked_vault_transition(lock_fence, behind_lock, transition);
        self.start_sync_service_while_data_open();
        report
    }

    fn open_data_in_locked_vault_transition(
        &self,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
        behind_lock: bool,
        transition: impl FnOnce(
            &crate::SecurityEngine,
            &crate::LocalStoreHandle,
            &crate::VaultBootstrapStoreHandle,
            &crate::bootstrap::main_store_access::MainStoreTransitionAccess,
        ) -> Result<crate::SecurityUnlockOutcome, crate::SecurityFailure>,
    ) -> RuntimeCommandReport {
        let _store_access = match self.authority.gate().enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                )
            }
        };
        let state_before = match self.authority.lock_transition_state() {
            Ok(state) if !self.authority.lock_fence_holds(&state, lock_fence) => {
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
        if let Err(reason) = self.restore_bootstrap_provider_context() {
            return RuntimeCommandReport::unavailable(LocalRuntimeState::Locked, reason);
        }
        let main_store_access =
            crate::bootstrap::main_store_access::MainStoreTransitionAccess::for_locked_transition(
                &self.store,
            );

        match transition(
            &self.security,
            &self.store,
            &self.vault_bootstrap_store,
            &main_store_access,
        ) {
            Ok(outcome) => {
                let recovery_session_reset_error = self
                    .account()
                    .reset_recovery_phrase_display_session_for_lifecycle()
                    .err();
                let manual_session_reset_error =
                    self.manual_verification_sessions.reset_sessions().err();
                if let Some(reason) = recovery_session_reset_error.or(manual_session_reset_error) {
                    return RuntimeCommandReport::unavailable(state_before, reason);
                }
                let open_completed_bootstrap_store = if outcome.restored_grant.is_none() {
                    let Ok(mut store) = self
                        .store
                        .main_store_handle_lock_or_record_failure(&self.diagnostics)
                    else {
                        return RuntimeCommandReport::unavailable(
                            state_before,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        );
                    };
                    store
                        .load_any_local_account_bootstrap_record()
                        .unwrap_or_else(|error| {
                            let error = crate::RuntimeStoreAccessError::Store(error);
                            self.diagnostics
                                .record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::SECURITY_VAULT_UNLOCK_ONBOARDING_LOAD, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, &error); error.diagnostic_class() }, error.diagnostic_retryable());
                            None
                        })
                        .is_some_and(|record| record.onboarding_completed_at_unix_ms.is_some())
                } else {
                    false
                };
                let unlock_state = {
                    let Ok(state) = self.authority.lock_transition_state() else {
                        return RuntimeCommandReport::unavailable(
                            LocalRuntimeState::Error,
                            crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
                        );
                    };
                    if *state != LocalRuntimeState::Locked {
                        return RuntimeCommandReport::unavailable(
                            *state,
                            crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID,
                        );
                    }
                    *state
                };
                if let Err(error) = self
                    .files()
                    .recover_file_materializations_during_unlock(&main_store_access)
                {
                    return RuntimeCommandReport::unavailable(
                        unlock_state,
                        error.diagnostic_class(),
                    );
                }
                if self
                    .reconcile_sync_outbox_restart_state_after_unlock()
                    .is_err()
                {
                    return RuntimeCommandReport::unavailable(
                        unlock_state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
                self.reread_billing_observed_before(u64::MAX);
                if self.background_kernel.reconcile_restart_state().is_err() {
                    return RuntimeCommandReport::unavailable(
                        unlock_state,
                        crate::RuntimeDiagnosticErrorClass::BACKGROUND_UNAVAILABLE,
                    );
                }
                let Ok(mut state) = self.authority.lock_transition_state() else {
                    return RuntimeCommandReport::unavailable(
                        LocalRuntimeState::Error,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
                    );
                };
                if *state != LocalRuntimeState::Locked {
                    return RuntimeCommandReport::unavailable(
                        *state,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID,
                    );
                }
                if !self.authority.lock_fence_holds(&state, lock_fence) {
                    return RuntimeCommandReport::unavailable(
                        *state,
                        crate::RuntimeDiagnosticErrorClass::LOCKED,
                    );
                }
                let Ok(mut binding) = self.authority.lock_transition_binding() else {
                    return RuntimeCommandReport::unavailable(
                        LocalRuntimeState::Error,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_ACCOUNT_BINDING_UNAVAILABLE,
                    );
                };
                let Ok(mut host_vault_material) = self.host_vault_material.lock() else {
                    return RuntimeCommandReport::unavailable(
                        LocalRuntimeState::Error,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_HOST_MATERIAL_UNAVAILABLE,
                    );
                };
                if self.recovery_phrase_sessions.reset_proof().is_err() {
                    return RuntimeCommandReport::unavailable(
                        LocalRuntimeState::Error,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_RECOVERY_PROOF_UNAVAILABLE,
                    );
                }
                let Ok(mut selection) = self.authority.lock_transition_selection() else {
                    return RuntimeCommandReport::unavailable(
                        LocalRuntimeState::Error,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
                    );
                };
                let next_state = if outcome.restored_grant.is_some() {
                    LocalRuntimeState::SpaceGranted
                } else if open_completed_bootstrap_store {
                    LocalRuntimeState::LocalStoreOpen
                } else {
                    LocalRuntimeState::Unlocked
                };
                let (outcome_binding, _, restored_grant, host_material, _) =
                    outcome.into_unlock_parts();
                *binding = Some(outcome_binding);
                *host_vault_material = Some(host_material.into_unlocked_local_root());
                selection.replace_space_grant(restored_grant.clone());
                selection.replace_sync_enrolled(None);
                selection.replace_runtime_material(None);
                selection.replace_space_runtime_projections(Default::default());
                if let Some(restored_grant) = restored_grant.as_ref() {
                    record_space_runtime_projection(&mut selection, restored_grant, None, None);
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
                    *binding = None;
                    *host_vault_material = None;
                    reset_runtime_space_projections(&mut selection);
                    return RuntimeCommandReport::unavailable(
                        LocalRuntimeState::Locked,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
                if behind_lock {
                    self.authority
                        .set_authority_state_behind_presentation_lock(&mut state, next_state);
                } else {
                    self.authority.set_authority_state(&mut state, next_state);
                }
                drop(selection);
                drop(host_vault_material);
                drop(binding);
                drop(state);
                if next_state == LocalRuntimeState::LocalStoreOpen {}
                if next_state == LocalRuntimeState::SpaceGranted {
                    if let Some(restored_grant) = restored_grant.as_ref() {
                        if let Err(reason) =
                            self.resume_existing_device_runtime_after_unlock(restored_grant)
                        {
                            return RuntimeCommandReport::unavailable(
                                self.authority.state(),
                                reason,
                            );
                        }
                    }
                }
                if self.authority.state() != LocalRuntimeState::Unlocked {
                    if let Err(error) = self.files().recover_file_upload_jobs_after_unlock() {
                        return RuntimeCommandReport::unavailable(
                            self.authority.state(),
                            error.diagnostic_class(),
                        );
                    }
                }
                drop(_store_access);
                self.background()
                    .request_background_reminder_reconciliation();
                self.search().mark_document_search_stale();
                RuntimeCommandReport::applied(self.authority.state())
            }
            Err(error) => RuntimeCommandReport::unavailable(
                state_before,
                error.security_failure_diagnostic_class(),
            ),
        }
    }

    fn resume_existing_device_runtime_after_unlock(
        &self,
        grant: &SpaceSyncGrant,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let Ok(mut state) = self.authority.lock_transition_state() else {
            return Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE);
        };
        if *state != LocalRuntimeState::SpaceGranted {
            return Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID);
        }
        *state = LocalRuntimeState::LocalStoreOpen;
        drop(state);

        if let Err(error) = self.background().resume_background_reminders_after_unlock() {
            self.authority
                .rollback_existing_device_resume_to_space_granted();
            self.diagnostics.record_runtime_operation_error(
                crate::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "existing-device-unlock",
                    crate::RuntimeDiagnosticStage::LOCAL_STORE,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::LOCAL_STORE,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                ),
            );
            return Err(error.public_parent().diagnostic_class());
        }

        let sync_ready = match self
            .runtime_authority()
            .stored_sync_authority_and_keying_ready_for_grant(grant)
        {
            Ok(sync_ready) => sync_ready,
            Err(error) => {
                self.authority
                    .rollback_existing_device_resume_to_space_granted();
                self.diagnostics.record_runtime_operation_error(
                    crate::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "existing-device-unlock",
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::LOCAL_STORE,
                                &error,
                            );
                            error.diagnostic_class()
                        },
                        error.diagnostic_retryable(),
                    ),
                );
                return Err(error.public_parent().diagnostic_class());
            }
        };
        if !sync_ready {
            return Ok(());
        }
        let Ok(mut state) = self.authority.lock_transition_state() else {
            self.authority
                .rollback_existing_device_resume_to_space_granted();
            return Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE);
        };
        if *state != LocalRuntimeState::LocalStoreOpen {
            return Err(crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID);
        }
        let mut selection = match self.authority.lock_transition_selection() {
            Ok(selection) => selection,
            Err(std::sync::PoisonError { .. }) => {
                *state = LocalRuntimeState::SpaceGranted;
                return Err(
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
                );
            }
        };
        selection.replace_sync_enrolled(Some(RuntimeSyncEnrollment::new(
            &grant.scope_id,
            &grant.stream_id,
        )));
        selection.replace_runtime_material(Some(RuntimeMaterialHandle {
            material_id: format!(
                "unlock-resume:{}:{}:{}",
                grant.scope_id, grant.stream_id, grant.accepted_epoch
            ),
            scope_id: grant.scope_id.clone(),
            stream_id: grant.stream_id.clone(),
            epoch: grant.accepted_epoch,
        }));
        let current_grant = selection.space_grant().clone();
        let current_enrollment = selection.sync_enrolled().clone();
        let current_material = selection.runtime_material().clone();
        if let Some(current_grant) = current_grant.as_ref() {
            record_space_runtime_projection(
                &mut selection,
                current_grant,
                current_enrollment,
                current_material,
            );
        }
        *state = LocalRuntimeState::RuntimeMaterialReady;
        drop(selection);
        drop(state);
        self.sync
            .record_existing_device_unlock_for_product_service()?;
        if let Err(error) = self
            .spaces()
            .reconcile_surface_bindings_for_space(&grant.space_id)
        {
            self.diagnostics.record_runtime_local_failure(
                "existing-device-unlock",
                crate::RuntimeDiagnosticStage::POST_GRANT_SURFACE_RECONCILE,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::LOCAL_STORE,
                        &error,
                    );
                    error.diagnostic_class()
                },
                true,
            );
        }
        self.files().refresh_file_read_models_for_readable_spaces();
        Ok(())
    }

    pub fn vault_unlock(&self) -> RuntimeCommandReport {
        self.vault_unlock_within_lock_fence(self.authority.runtime_lock_fence())
    }

    pub(crate) fn vault_unlock_within_lock_fence(
        &self,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> RuntimeCommandReport {
        let keychain = self.background_open_keychain();
        self.run_locked_vault_transition(
            lock_fence,
            false,
            |security, store, bootstrap_store, access| {
                security.unlock(
                    store,
                    bootstrap_store,
                    access,
                    keychain
                        .as_ref()
                        .map(|keychain| keychain as &dyn crate::BackgroundOpenKeyring),
                )
            },
        )
    }

    pub fn open_data_behind_presentation_lock(&self) -> bool {
        if self.main_store_is_open() {
            return true;
        }
        let Some(keychain) = self.background_open_keychain() else {
            return false;
        };
        let provider = match self
            .security
            .background_open_provider(&self.vault_bootstrap_store, &keychain)
        {
            Ok(Some(provider)) => provider,
            Ok(None) => return false,
            Err(failure) => {
                self.diagnostics.record_runtime_local_failure(
                    "background-wrap",
                    crate::RuntimeDiagnosticStage::BACKGROUND_WRAP,
                    failure.security_failure_diagnostic_class(),
                    false,
                );
                return false;
            }
        };
        let report = self.run_locked_vault_transition(
            self.authority.runtime_lock_fence(),
            true,
            |security, store, bootstrap_store, access| {
                security.open_behind_lock(store, bootstrap_store, &provider, access)
            },
        );
        let opened = report.status
            == crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied
            && self.main_store_is_open();
        if opened {
            let _ = self
                .account()
                .mark_remote_authority_verified_from_bootstrap_record();
        }
        opened
    }

    pub fn vault_recover_bootstrap(
        &self,
        input: crate::RuntimeRecoveryBootstrapInput,
    ) -> RuntimeCommandReport {
        let lock_fence = input.recovery_lock_fence();
        self.run_locked_vault_transition(
            lock_fence,
            false,
            move |security, store, bootstrap_store, access| {
                let (source, created_key, unlock_key_routing) = input.into_recovery_parts();
                security.recover_bootstrap(
                    store,
                    bootstrap_store,
                    source,
                    created_key,
                    unlock_key_routing,
                    access,
                )
            },
        )
    }

    pub fn vault_lock(&self) -> RuntimeCommandReport {
        self.close_data_with_sync_stopped(|| self.close_data_after_sync_stop())
    }

    pub(crate) fn close_data_with_sync_stopped(
        &self,
        close: impl FnOnce() -> RuntimeCommandReport,
    ) -> RuntimeCommandReport {
        let stop_and_close = || {
            self.stop_sync_service_before_data_close();
            let report = close();
            self.start_sync_service_while_data_open();
            report
        };
        let on_multi_thread_runtime = tokio::runtime::Handle::try_current().is_ok_and(|handle| {
            handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread
        });
        if on_multi_thread_runtime {
            tokio::task::block_in_place(stop_and_close)
        } else {
            stop_and_close()
        }
    }

    fn close_data_after_sync_stop(&self) -> RuntimeCommandReport {
        let _teardown_gate_closed = self.close_teardown_gate_for_data_close();

        let mut runtime_state_error;
        let state_before = {
            let (state, state_error) = self.authority.runtime_state_for_authority_teardown();
            let state_error = state_error.map(|refusal| refusal.diagnostic_class());
            runtime_state_error = state_error;
            if state_error.is_none() && self.main_store_transition_already_locked(*state) {
                return RuntimeCommandReport::applied(LocalRuntimeState::Locked);
            }
            *state
        };
        let mut account_binding_error = None;
        let mut checkpoint_authority_error = None;
        let vault_id = {
            let binding = match self.authority.lock_transition_binding() {
                Ok(binding) => binding,
                Err(poisoned) => {
                    account_binding_error = Some(
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_ACCOUNT_BINDING_UNAVAILABLE,
                    );
                    poisoned.into_inner()
                }
            };
            match binding.as_ref() {
                Some(binding) => Some(binding.vault_id.clone()),
                None if state_before == LocalRuntimeState::Locked => None,
                None => {
                    checkpoint_authority_error =
                        Some(crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED);
                    None
                }
            }
        };
        let checkpoint_error = vault_id.as_deref().and_then(|vault_id| {
            self.security
                .persist_checkpoint(
                    &self.store,
                    vault_id,
                    VaultLockState::Locked,
                    None,
                    Some("vault-locked"),
                )
                .err()
                .map(|error| error.security_failure_diagnostic_class())
        });
        let cleanup_result = self.files().cleanup_all_file_plaintext(
            FileAuthorityState::UnlockRequired,
            FILE_AUTHORITY_CLEANUP_REASON_VAULT_LOCKED,
        );
        self.cloud_session().clear_cloud_session();
        let removed_live_sync_session = {
            let mut live_sync_session = self.lock_live_sync_session();
            live_sync_session.retire_live_sync_generation()
        };
        let runtime_selection_cleanup_error = match self.authority.lock_transition_selection() {
            Ok(mut selection) => {
                reset_runtime_space_projections(&mut selection);
                None
            }
            Err(poisoned) => {
                reset_runtime_space_projections(&mut poisoned.into_inner());
                self.authority.clear_transition_selection_poison();
                Some(crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE)
            }
        };
        self.invites().clear_delivered_invite_discovery_snapshot();
        self.diagnostics.clear_runtime_document_lane_states();
        let host_authority_cleanup_error = self
            .clear_account_and_host_vault_authority()
            .map(|refusal| refusal.diagnostic_class());
        let recovery_proof_cleanup_error = self.recovery_phrase_sessions.reset_proof().err();
        let recovery_session_cleanup_error = self
            .account()
            .reset_recovery_phrase_display_session_for_lifecycle()
            .err();
        let manual_session_cleanup_error = self.manual_verification_sessions.reset_sessions().err();
        let native_secret_session_cleanup_error = recovery_proof_cleanup_error
            .or(recovery_session_cleanup_error)
            .or(manual_session_cleanup_error);
        let final_state = {
            let (mut state, final_state_error) =
                self.authority.runtime_state_for_authority_teardown();
            runtime_state_error =
                runtime_state_error.or(final_state_error.map(|refusal| refusal.diagnostic_class()));
            self.store.close();
            self.authority
                .set_authority_state(&mut state, LocalRuntimeState::Locked);
            *state
        };
        if let Some(removed_live_sync_session) = removed_live_sync_session {
            std::thread::spawn(move || drop(removed_live_sync_session));
        }
        if let Some(reason) = runtime_state_error
            .or(account_binding_error)
            .or(checkpoint_authority_error)
            .or(checkpoint_error)
            .or(runtime_selection_cleanup_error)
            .or(host_authority_cleanup_error)
            .or(native_secret_session_cleanup_error)
        {
            return RuntimeCommandReport::unavailable(final_state, reason);
        }
        match cleanup_result {
            Ok(()) => RuntimeCommandReport::applied(final_state),
            Err(error) => RuntimeCommandReport::unavailable(final_state, error.diagnostic_class()),
        }
    }
}
