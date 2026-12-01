use super::{AuthorityChecksRuntimeHost, RuntimeAuthorityChecks};

impl<H: AuthorityChecksRuntimeHost + ?Sized> RuntimeAuthorityChecks<'_, H> {
    pub fn stored_sync_authority_and_keying_ready_for_grant(
        &self,
        grant: &SpaceSyncGrant,
    ) -> Result<bool, crate::RuntimeStoreAccessError> {
        let state_for_sync_gate = self.authority.state();
        self.host
            .ensure_active_space_capability(&grant.scope_id, &grant.stream_id, grant.accepted_epoch)
            .map_err(|error| crate::RuntimeStoreAccessError::SyncGateFailed {
                state: state_for_sync_gate,
                reason: error.into(),
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let Some(authority) = store
            .load_sync_authority_state(&grant.scope_id, &grant.stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })?
        else {
            return Ok(false);
        };
        if authority.authority.accepted_epoch != grant.accepted_epoch {
            return Ok(false);
        }
        let Some(accepted_keying) = store.load_sync_keying_epoch(
            &grant.scope_id,
            &grant.stream_id,
            grant.accepted_epoch,
        )?
        else {
            return Ok(false);
        };
        let Some(latest_keying) =
            store.load_latest_sync_keying_epoch(&grant.scope_id, &grant.stream_id)?
        else {
            return Ok(false);
        };
        if latest_keying.epoch.epoch == grant.accepted_epoch.saturating_add(1) {
            if facets_crypto::validate_openmls_persisted_epoch(&accepted_keying.epoch).inspect_err(|error| { self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::KEYING_LOAD, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(error), false); }).is_err()
                || facets_crypto::validate_openmls_persisted_epoch(&latest_keying.epoch).inspect_err(|error| { self.diagnostics.record_runtime_local_failure("product-sync", crate::RuntimeDiagnosticStage::KEYING_LOAD, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(error), false); }).is_err()
            {
                return Err(crate::RuntimeStoreAccessError::SyncGateFailed {
                    state: state_for_sync_gate,
                    reason: crate::SyncGateRefusal::SyncKeyingStateMismatch,
                });
            }
            return Ok(false);
        }
        self.host
            .authority_checks_keying_epoch_alignment(
                &mut **store,
                &grant.scope_id,
                &grant.stream_id,
                grant.accepted_epoch,
            )
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::KEYING_LOAD, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_AUTHORITY_KEYING_ALIGNMENT, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::KEYING_LOAD, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false); crate::RuntimeStoreAccessError::SyncGateFailed {
                state: state_for_sync_gate,
                reason: crate::SyncGateRefusal::SyncKeyingStateMismatch,
            } })?;
        Ok(true)
    }

    pub fn validate_vault_recovery_bootstrap<W>(&self, words: &[(usize, W)]) -> RuntimeCommandReport
    where
        W: AsRef<str>,
    {
        let _store_access = match self.authority.enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                )
            }
        };
        let state_before = self.authority.state();
        if state_before != LocalRuntimeState::Locked {
            return RuntimeCommandReport::unavailable(
                state_before,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_UNLOCK_PATH_INVALID,
            );
        }
        if let Err(reason) = self.host.restore_bootstrap_provider_context() {
            return RuntimeCommandReport::unavailable(state_before, reason);
        }
        let phrase_words = match self.host.authority_checks_normalized_restore_phrase(words) {
            Ok(words) => words,
            Err(failure) => {
                self.diagnostics.record_runtime_local_failure(
                    "recovery-phrase-authority-bootstrap",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::diagnostics::runtime_vault_provider_diagnostic_class(
                        failure.diagnostic_class(),
                    ),
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    state_before,
                    crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_INCOMPLETE,
                );
            }
        };
        let context = match self.host.authority_checks_provider_context() {
            Ok(context) => context,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    state_before,
                    error.security_failure_diagnostic_class(),
                );
            }
        };
        let provider = facets_crypto::RecoveryPhraseVaultProvider::new(
            context.account_subject,
            context.device_binding_id,
            phrase_words,
        );
        let main_store_access =
            crate::bootstrap::main_store_access::MainStoreTransitionAccess::for_locked_transition(
                self.store,
            );
        match self.host.authority_checks_recovery_bootstrap(
            self.store,
            self.vault_bootstrap_store,
            &provider,
            &main_store_access,
        ) {
            Ok(()) => RuntimeCommandReport::applied(state_before),
            Err(error) => RuntimeCommandReport::unavailable(
                state_before,
                error.security_failure_diagnostic_class(),
            ),
        }
    }
}

use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
