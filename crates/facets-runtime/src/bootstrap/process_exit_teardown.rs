use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::FacetsRuntime;
use facets_runtime_foundation::runtime_authority::selection_lifecycle::reset_runtime_space_projections;
use facets_store::{
    BackgroundCleanupMarkerKind, BackgroundNotificationState, FileAuthorityState,
    NewBackgroundCleanupMarker, VaultLockState, FILE_AUTHORITY_CLEANUP_REASON_PROCESS_EXIT,
};

impl FacetsRuntime {
    pub fn shut_down(&self) -> RuntimeCommandReport {
        self.detach_sync_service_hooks();
        let report = self.prepare_for_process_exit();
        self.files().stop_observing_file_upload_state_changes();
        *self
            .vault_bootstrap_store
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) =
            Box::new(facets_store::UnavailableVaultBootstrapAuthorityStore);
        report
    }

    pub fn prepare_for_process_exit(&self) -> RuntimeCommandReport {
        self.close_data_with_sync_stopped(|| self.close_data_for_process_exit_after_sync_stop())
    }

    fn close_data_for_process_exit_after_sync_stop(&self) -> RuntimeCommandReport {
        let _teardown_gate_closed = self.close_teardown_gate_for_data_close();
        let recovery_proof_cleanup_error = self.recovery_phrase_sessions.reset_proof().err();
        let recovery_display_cleanup_error = self
            .account()
            .reset_recovery_phrase_display_session_for_lifecycle()
            .err();
        let manual_session_cleanup_error = self.manual_verification_sessions.reset_sessions().err();
        let native_secret_session_cleanup_error = recovery_proof_cleanup_error
            .or(recovery_display_cleanup_error)
            .or(manual_session_cleanup_error);
        if self.authority.state() == LocalRuntimeState::Locked {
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
            let host_authority_cleanup_error = self
                .clear_account_and_host_vault_authority()
                .map(|refusal| refusal.diagnostic_class());
            self.background_kernel.reset_for_process_exit();
            self.store.close();
            if let Some(reason) = runtime_selection_cleanup_error
                .or(host_authority_cleanup_error)
                .or(native_secret_session_cleanup_error)
            {
                return RuntimeCommandReport::unavailable(LocalRuntimeState::Locked, reason);
            }
            return RuntimeCommandReport::applied(LocalRuntimeState::Locked);
        }
        self.stop_product_sync_service("process-exit");
        self.profile_avatar.clear_sessions();
        let cleanup_markers_result = self.persist_background_process_exit_cleanup_markers();
        self.background_kernel.reset_for_process_exit();

        let mut account_binding_error = None;
        let vault_id = match self.authority.lock_transition_binding() {
            Ok(binding) => binding.as_ref().map(|binding| binding.vault_id.clone()),
            Err(poisoned) => {
                account_binding_error =
                    Some(crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_UNAVAILABLE);
                poisoned
                    .into_inner()
                    .as_ref()
                    .map(|binding| binding.vault_id.clone())
            }
        };
        let checkpoint_error = if let Some(vault_id) = vault_id.as_deref() {
            self.security
                .persist_checkpoint(
                    &self.store,
                    vault_id,
                    VaultLockState::Locked,
                    None,
                    Some("process-exit"),
                )
                .err()
                .map(|error| error.security_failure_diagnostic_class())
        } else {
            None
        };
        let cleanup_result = self.files().cleanup_all_file_plaintext(
            FileAuthorityState::UnlockRequired,
            FILE_AUTHORITY_CLEANUP_REASON_PROCESS_EXIT,
        );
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
        let host_authority_cleanup_error = self
            .clear_account_and_host_vault_authority()
            .map(|refusal| refusal.diagnostic_class());
        let (final_state, runtime_state_error) = {
            let (mut state, runtime_state_error) =
                self.authority.runtime_state_for_authority_teardown();
            let runtime_state_error = runtime_state_error.map(|refusal| refusal.diagnostic_class());
            self.store.close();
            self.authority
                .set_authority_state(&mut state, LocalRuntimeState::Locked);
            (*state, runtime_state_error)
        };
        match (
            runtime_state_error,
            account_binding_error,
            runtime_selection_cleanup_error,
            host_authority_cleanup_error,
            checkpoint_error,
            cleanup_markers_result,
            cleanup_result,
            native_secret_session_cleanup_error,
        ) {
            (Some(reason), _, _, _, _, _, _, _)
            | (_, Some(reason), _, _, _, _, _, _)
            | (_, _, Some(reason), _, _, _, _, _)
            | (_, _, _, Some(reason), _, _, _, _)
            | (_, _, _, _, Some(reason), _, _, _) => {
                RuntimeCommandReport::unavailable(final_state, reason)
            }
            (_, _, _, _, _, Err(reason), _, _) => {
                RuntimeCommandReport::unavailable(final_state, reason)
            }
            (_, _, _, _, _, _, Err(error), _) => {
                RuntimeCommandReport::unavailable(final_state, error.diagnostic_class())
            }
            (_, _, _, _, _, _, _, Some(reason)) => {
                RuntimeCommandReport::unavailable(final_state, reason)
            }
            _ => RuntimeCommandReport::applied(final_state),
        }
    }

    fn persist_background_process_exit_cleanup_markers(
        &self,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
        })?;
        for notification in store
            .list_all_background_notification_records()
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_EXIT_NOTIFICATIONS_LOAD,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?
            .into_iter()
            .filter(|notification| {
                matches!(
                    notification.notification_state,
                    BackgroundNotificationState::Pending | BackgroundNotificationState::Delivered
                )
            })
        {
            store
                .upsert_background_cleanup_marker(NewBackgroundCleanupMarker {
                    marker_id: format!("notification:{}", notification.notification_id),
                    marker_kind: BackgroundCleanupMarkerKind::NotificationSession,
                    resource_id: notification.notification_id,
                    cleanup_reason: "process-exit".to_string(),
                })
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_EXIT_CLEANUP_MARKER_WRITE,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                                &error,
                            );
                            error.diagnostic_class()
                        },
                        error.diagnostic_retryable(),
                    );
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                })?;
        }
        Ok(())
    }
}
