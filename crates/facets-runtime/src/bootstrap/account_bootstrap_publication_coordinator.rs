use crate::runtime_foundation::command_status::{LocalRuntimeState, RuntimeCommandReport};
use crate::FacetsRuntime;
use crate::ManualVerificationUserPresenceChallenge;
use facets_crypto::PlatformUnlockDerivation;

struct StagedUserPresenceEviction<'a>(&'a FacetsRuntime);

impl Drop for StagedUserPresenceEviction<'_> {
    fn drop(&mut self) {
        let _cleared = self
            .0
            .account_provider
            .stage_manual_verification_user_presence(None);
    }
}

impl FacetsRuntime {
    pub(super) fn open_local_shell_after_onboarding(&self) -> RuntimeCommandReport {
        let next_state = {
            let Ok(state) = self.authority.lock_transition_state() else {
                return RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
                );
            };
            if matches!(*state, LocalRuntimeState::Locked) {
                return RuntimeCommandReport::unavailable(
                    *state,
                    crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
                );
            }
            if *state == LocalRuntimeState::Error {
                return RuntimeCommandReport::unavailable(
                    *state,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR,
                );
            }
            if let Err(error) = self.authority.required_account_binding() {
                return RuntimeCommandReport::unavailable(*state, error.diagnostic_class());
            }
            if !matches!(self.host_vault_material.lock().as_deref(), Ok(Some(_))) {
                return RuntimeCommandReport::unavailable(
                    *state,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_HOST_MATERIAL_UNAVAILABLE,
                );
            }

            match *state {
                LocalRuntimeState::Unlocked
                | LocalRuntimeState::AccountBound
                | LocalRuntimeState::SpaceGranted => LocalRuntimeState::LocalStoreOpen,
                LocalRuntimeState::LocalStoreOpen
                | LocalRuntimeState::SyncEnrolled
                | LocalRuntimeState::RuntimeMaterialReady
                | LocalRuntimeState::Paused => *state,
                LocalRuntimeState::Locked
                | LocalRuntimeState::Offline
                | LocalRuntimeState::Error => {
                    return RuntimeCommandReport::unavailable(
                        *state,
                        crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                    );
                }
            }
        };
        let Ok(mut state) = self.authority.lock_transition_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        *state = next_state;
        drop(state);
        let _ = self
            .account()
            .mark_remote_authority_verified_from_bootstrap_record();
        RuntimeCommandReport::applied(next_state)
    }

    pub(super) fn cleanup_failed_bootstrap_publication(
        &self,
    ) -> Option<crate::RuntimeDiagnosticErrorClass> {
        let host_authority_error = self
            .clear_account_and_host_vault_authority()
            .map(|refusal| refusal.diagnostic_class());
        let proof_error = self.recovery_phrase_sessions.reset_proof().err();
        let display_error = self
            .account()
            .reset_recovery_phrase_display_session_for_lifecycle()
            .err();
        host_authority_error.or(proof_error).or(display_error)
    }

    pub fn confirm_manual_verification_with_platform_unlock_response<R>(
        &self,
        challenge: &ManualVerificationUserPresenceChallenge,
        request: crate::RuntimePlatformUnlockProofRequest,
        response: &[u8],
        confirm: impl FnOnce(&Self) -> R,
    ) -> Result<R, RuntimeCommandReport> {
        let receipt = self
            .security_engine()
            .manual_verification_user_presence_receipt_from_platform_unlock_response(
                challenge, request, response,
            )?;
        let _eviction = StagedUserPresenceEviction(self);
        self.account_provider
            .stage_manual_verification_user_presence(Some(receipt))
            .map_err(|error| self.account().account_unavailable(error.reason))?;
        Ok(confirm(self))
    }

    pub(crate) fn vault_unlock_with_platform_unlock_derivation(
        &self,
        derivation: PlatformUnlockDerivation,
        lock_fence: crate::runtime_authority::RuntimeLockFence,
    ) -> crate::runtime_foundation::command_status::RuntimeCommandReport {
        self.platform_unlock_staging
            .with_unwrap(derivation, || {
                self.vault_unlock_within_lock_fence(lock_fence)
            })
            .unwrap_or_else(|failure| {
                self.runtime_diagnostics_recorder()
                    .record_runtime_local_failure(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                        crate::diagnostics::runtime_vault_provider_diagnostic_class(
                            failure.diagnostic_class(),
                        ),
                        false,
                    );
                crate::runtime_foundation::command_status::RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::PLATFORM_UNLOCK_STAGING_UNAVAILABLE,
                )
            })
    }
}
