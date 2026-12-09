use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::{
    BeginManualVerificationReport, BeginManualVerificationRequest, ConfirmManualVerificationReport,
    ConfirmManualVerificationRequest, ManualVerificationNativeDisplay,
    ManualVerificationUserPresenceChallenge,
};
use facets_crypto::{
    account_binding_public_key_bytes, derive_manual_verification_fingerprint,
    ManualVerificationPartyKey,
};
use facets_store::{
    StoredTrustPinEntry, TrustDependentOperationsRefusal, TrustPinProvenance, TrustPinSource,
};

use crate::native_secret_sessions::{
    ManualVerificationReservation, ManualVerificationReserveError,
};

use super::{RuntimeSecurityEngine, SecurityEngineRuntimeHost};

impl<H: SecurityEngineRuntimeHost + ?Sized> RuntimeSecurityEngine<'_, H> {
    pub fn begin_manual_verification(
        &self,
        request: BeginManualVerificationRequest,
    ) -> BeginManualVerificationReport {
        if request.peer_account_id.trim().is_empty() {
            return BeginManualVerificationReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
            );
        }
        #[cfg(any(test, feature = "test-support"))]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "manual-begin-before-authority-reserve",
            &request.peer_account_id,
        );
        let _store_access = match self.authority.enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return BeginManualVerificationReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                )
            }
        };
        let state = self.authority.state();
        if let Err(report) = require_runtime_unlocked_for_manual_verification(self, state) {
            return BeginManualVerificationReport::unavailable(
                report.state,
                report
                    .reason
                    .unwrap_or(crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_UNAVAILABLE),
            );
        }
        let binding = match current_binding(self, state) {
            Ok(binding) => binding,
            Err(report) => {
                return BeginManualVerificationReport::unavailable(
                    report.state,
                    report
                        .reason
                        .unwrap_or(crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED),
                )
            }
        };
        if binding.account_id == request.peer_account_id {
            return BeginManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
            );
        }
        let local_binding_public_key = match self
            .host
            .with_host_local_root(account_binding_public_key_bytes)
        {
            Ok(key) => key,
            Err(report) => {
                return BeginManualVerificationReport::unavailable(
                    report.state,
                    report.reason.diagnostic_class(),
                )
            }
        };
        let peer_pin = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return BeginManualVerificationReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            };
            match store.ensure_trust_dependent_operations_allowed(
                &binding.account_id,
                &request.peer_account_id,
            ) {
                Ok(()) => {}
                Err(TrustDependentOperationsRefusal::PinQuarantined) => {
                    return BeginManualVerificationReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::TRUST_PIN_QUARANTINED,
                    )
                }
                Err(TrustDependentOperationsRefusal::PinHistoryUnreadable(_)) => {
                    return BeginManualVerificationReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    )
                }
            }
            match store.load_active_trust_pin(&binding.account_id, &request.peer_account_id) {
                Ok(Some(pin)) => pin,
                Ok(None) => {
                    return BeginManualVerificationReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::TRUST_PIN_REQUIRED,
                    )
                }
                Err(error) => {
                    let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_BEGIN_PIN_LOAD,
                        {
                            if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                                diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                    &diagnostic_error,
                                );
                            }
                            diagnostic_error.diagnostic_class()
                        },
                        diagnostic_error.diagnostic_retryable(),
                    );

                    return BeginManualVerificationReport::unavailable(
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            }
        };
        let fingerprint = match derive_manual_verification_fingerprint(
            ManualVerificationPartyKey {
                account_id: binding.account_id.clone(),
                account_binding_public_key: local_binding_public_key.clone(),
            },
            ManualVerificationPartyKey {
                account_id: peer_pin.subject_account_id.clone(),
                account_binding_public_key: peer_pin.account_binding_public_key.clone(),
            },
        ) {
            Ok(fingerprint) => fingerprint,
            Err(error) => {
                self.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_BEGIN_FINGERPRINT,
                    crate::RuntimeDiagnosticErrorClass::security_fingerprint_diagnostic_class(
                        error,
                    ),
                    false,
                );

                return BeginManualVerificationReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
                );
            }
        };
        let Some(now) = facets_clock_entropy::positive_unix_time_ms() else {
            return BeginManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            );
        };
        let peer_account_id = peer_pin.subject_account_id.clone();
        let algorithm_id = fingerprint.algorithm_id.to_string();
        let session_id = self
            .manual_verification_sessions
            .allocate_session_id_within_security_engine(&binding.account_id, &peer_account_id);
        #[cfg(any(test, feature = "test-support"))]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "manual-begin-before-install",
            &session_id,
        );
        let (session_id, expires_at_unix_ms) = match self
            .manual_verification_sessions
            .install_session_within_security_engine(
                session_id,
                binding.account_id,
                peer_pin.subject_account_id,
                peer_pin.entry_id,
                peer_pin.account_binding_public_key,
                local_binding_public_key,
                fingerprint.digest_sha256,
                now,
            ) {
            Ok(installed) => installed,
            Err(reason) => {
                return BeginManualVerificationReport::unavailable(LocalRuntimeState::Error, reason)
            }
        };
        let native_display = ManualVerificationNativeDisplay {
            session_id: session_id.clone(),
            peer_account_id,
            peer_display_name: request.peer_display_name,
            algorithm_id,
            words: fingerprint.words,
            checksum_word: fingerprint.checksum_word,
            expires_at_unix_ms,
        };
        BeginManualVerificationReport::applied(state, native_display)
    }

    pub fn prepare_manual_verification_user_presence_challenge(
        &self,
        session_id: &str,
    ) -> Result<ManualVerificationUserPresenceChallenge, RuntimeCommandReport> {
        let state = self.authority.state();
        if session_id.trim().is_empty() {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
            ));
        }
        require_runtime_unlocked_for_manual_verification(self, state)?;
        let now = facets_clock_entropy::positive_unix_time_ms().ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            )
        })?;
        let mut reservation = self
            .manual_verification_sessions
            .reserve_session(session_id)
            .map_err(|error| manual_verification_reservation_error(state, error))?;
        #[cfg(any(test, feature = "test-support"))]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "manual-prepare-reserved",
            session_id,
        );
        let validated =
            match validate_manual_verification_session_for_commit(self, state, &reservation, now) {
                Ok(validated) => validated,
                Err(report) => {
                    let reason = report.reason.unwrap_or(
                        crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_UNAVAILABLE,
                    );
                    return match self.settle_manual_verification_failure(reservation, reason) {
                        Ok(()) => Err(report),
                        Err(stale_reason) => {
                            Err(RuntimeCommandReport::unavailable(state, stale_reason))
                        }
                    };
                }
            };
        let challenge_sha256_hex = manual_verification_commit_challenge_hex_for_session(
            &reservation,
            &validated.active_pin.entry_id,
            now,
        );
        reservation.set_pending_user_presence(
            challenge_sha256_hex.clone(),
            validated.active_pin.entry_id.clone(),
        );
        let challenge_id = reservation.session_id().to_string();
        self.manual_verification_sessions
            .restore_session(reservation)
            .map_err(|reason| RuntimeCommandReport::unavailable(state, reason))?;
        Ok(ManualVerificationUserPresenceChallenge {
            challenge_id,
            challenge_sha256_hex,
        })
    }

    pub fn manual_verification_user_presence_receipt_from_platform_unlock_response(
        &self,
        challenge: &ManualVerificationUserPresenceChallenge,
        request: crate::RuntimePlatformUnlockProofRequest,
        response: &[u8],
    ) -> Result<crate::ManualVerificationUserPresenceReceipt, RuntimeCommandReport> {
        self.host.verify_platform_unlock_proof(
            request,
            response,
            crate::RuntimePlatformUnlockPurpose::ConfirmVerification,
        )?;
        Ok(crate::ManualVerificationUserPresenceReceipt {
            method_class: "platform-unlock-key-proof".to_string(),
            challenge_sha256_hex: challenge.challenge_sha256_hex.clone(),
        })
    }

    pub fn dismiss_manual_verification_session(&self, session_id: &str) -> RuntimeCommandReport {
        let state = self.authority.state();
        if session_id.trim().is_empty() {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
            );
        }
        match self
            .manual_verification_sessions
            .dismiss_session(session_id)
        {
            Ok(()) => RuntimeCommandReport::applied(state),
            Err(error) => {
                self.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_SESSION_DISMISS,
                    error,
                    false,
                );
                RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_UNAVAILABLE,
                )
            }
        }
    }

    pub fn confirm_manual_verification(
        &self,
        request: ConfirmManualVerificationRequest,
    ) -> ConfirmManualVerificationReport {
        let _store_access = match self.authority.enter_store_access() {
            Some(ticket) => ticket,
            None => {
                return ConfirmManualVerificationReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY,
                )
            }
        };
        let state = self.authority.state();
        if request.session_id.trim().is_empty() {
            return ConfirmManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
            );
        }
        if let Err(report) = require_runtime_unlocked_for_manual_verification(self, state) {
            return ConfirmManualVerificationReport::unavailable(
                report.state,
                report
                    .reason
                    .unwrap_or(crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_UNAVAILABLE),
            );
        }
        let reservation = match self
            .manual_verification_sessions
            .reserve_session(&request.session_id)
        {
            Ok(reservation) => reservation,
            Err(error) => {
                let report = manual_verification_reservation_error(state, error);
                return ConfirmManualVerificationReport::unavailable(
                    report.state,
                    report.reason.unwrap_or(
                        crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_UNAVAILABLE,
                    ),
                );
            }
        };
        #[cfg(any(test, feature = "test-support"))]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "manual-confirm-reserved",
            &request.session_id,
        );
        let now = match facets_clock_entropy::positive_unix_time_ms() {
            Some(now) => now,
            None => {
                return self.manual_verification_confirmation_failure(
                    reservation,
                    state,
                    crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                )
            }
        };
        if now > reservation.expires_at_unix_ms() {
            return self.manual_verification_confirmation_failure(
                reservation,
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_EXPIRED,
            );
        }
        let validated =
            match validate_manual_verification_session_for_commit(self, state, &reservation, now) {
                Ok(validated) => validated,
                Err(report) => {
                    return self.manual_verification_confirmation_failure(
                        reservation,
                        report.state,
                        report.reason.unwrap_or(
                            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_UNAVAILABLE,
                        ),
                    )
                }
            };
        let active_pin = validated.active_pin;
        let binding = validated.binding;
        let fingerprint = validated.fingerprint;
        let challenge_sha256_hex = match (
            reservation
                .pending_user_presence_challenge_sha256_hex()
                .map(str::to_string),
            reservation
                .pending_user_presence_active_pin_entry_id()
                .map(str::to_string),
        ) {
            (Some(challenge_sha256_hex), Some(active_pin_entry_id))
                if active_pin_entry_id == active_pin.entry_id =>
            {
                challenge_sha256_hex
            }
            (Some(_), Some(_)) => {
                return self.manual_verification_confirmation_failure(
                    reservation,
                    state,
                    crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_STALE,
                )
            }
            _ => manual_verification_commit_challenge_hex_for_session(
                &reservation,
                &active_pin.entry_id,
                now,
            ),
        };
        let user_presence = match self.host.confirm_manual_verification_user_presence(
            ManualVerificationUserPresenceChallenge {
                challenge_id: reservation.session_id().to_string(),
                challenge_sha256_hex: challenge_sha256_hex.clone(),
            },
        ) {
            Ok(receipt) if receipt.challenge_sha256_hex == challenge_sha256_hex => receipt,
            Ok(_) => return self.manual_verification_confirmation_failure(
                reservation,
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_USER_PRESENCE_UNAVAILABLE,
            ),
            Err(error) => {
                self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_VERIFICATION_PRESENCE_CONFIRM, error.reason, false);
                return self.manual_verification_confirmation_failure(
                reservation,
                state,
                crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_USER_PRESENCE_UNAVAILABLE,
            );
            }
        };
        let evidence = manual_verification_evidence_bytes(
            &reservation,
            &fingerprint,
            &active_pin.entry_id,
            now,
            &user_presence.method_class,
        );
        let entry_id = format!(
            "manual-verification::{}::{}::{now}",
            binding.account_id,
            reservation.peer_account_id()
        );
        if let Err(reason) = self
            .manual_verification_sessions
            .consume_session(&reservation)
        {
            return ConfirmManualVerificationReport::unavailable(state, reason);
        }
        #[cfg(any(test, feature = "test-support"))]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "manual-confirm-session-consumed",
            reservation.session_id(),
        );
        let entry = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return self.manual_verification_consumed_confirmation_failure(
                        reservation,
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            };
            match store.record_manual_verification_trust_pin(
                &binding.account_id,
                reservation.peer_account_id(),
                entry_id,
                &active_pin.entry_id,
                &active_pin.account_binding_public_key,
                TrustPinProvenance {
                    timestamp_unix_ms: now,
                    originating_flow: "manual-verification".to_string(),
                    evidence_artifact: evidence,
                },
            ) {
                Ok(entry) => entry,
                Err(error) => {
                    let (diagnostic_cause, diagnostic_retryable) =
                        crate::diagnostics::security_trust_pin_store_diagnostic(&error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_CONSUMED_PIN_WRITE,
                        diagnostic_cause,
                        diagnostic_retryable,
                    );

                    drop(store);
                    return self.manual_verification_consumed_confirmation_failure(
                        reservation,
                        state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    );
                }
            }
        };
        ConfirmManualVerificationReport::applied(
            state,
            entry.entry_id,
            entry.trust_source,
            user_presence.method_class,
        )
    }

    fn manual_verification_confirmation_failure(
        &self,
        reservation: ManualVerificationReservation,
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> ConfirmManualVerificationReport {
        match self.settle_manual_verification_failure(reservation, reason) {
            Ok(()) => ConfirmManualVerificationReport::unavailable(state, reason),
            Err(stale_reason) => ConfirmManualVerificationReport::unavailable(state, stale_reason),
        }
    }

    fn settle_manual_verification_failure(
        &self,
        reservation: ManualVerificationReservation,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        if matches!(
            reason,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_EXPIRED
                | crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_STALE
                | crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID
        ) {
            self.manual_verification_sessions
                .consume_session(&reservation)
        } else {
            self.manual_verification_sessions
                .restore_session(reservation)
        }
    }

    fn manual_verification_consumed_confirmation_failure(
        &self,
        reservation: ManualVerificationReservation,
        state: LocalRuntimeState,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> ConfirmManualVerificationReport {
        let Some(now) = facets_clock_entropy::positive_unix_time_ms() else {
            return ConfirmManualVerificationReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            );
        };
        match self
            .manual_verification_sessions
            .restore_consumed_session(reservation, now)
        {
            Ok(()) => ConfirmManualVerificationReport::unavailable(state, reason),
            Err(stale_reason) => ConfirmManualVerificationReport::unavailable(state, stale_reason),
        }
    }
}

fn manual_verification_reservation_error(
    state: LocalRuntimeState,
    error: ManualVerificationReserveError,
) -> RuntimeCommandReport {
    match error {
        ManualVerificationReserveError::Poisoned => RuntimeCommandReport::unavailable(
            LocalRuntimeState::Error,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_UNAVAILABLE,
        ),
        ManualVerificationReserveError::Missing => RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_MISSING,
        ),
        ManualVerificationReserveError::Unavailable => RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_UNAVAILABLE,
        ),
    }
}

fn require_runtime_unlocked_for_manual_verification<H: SecurityEngineRuntimeHost + ?Sized>(
    runtime: &RuntimeSecurityEngine<'_, H>,
    state: LocalRuntimeState,
) -> Result<(), RuntimeCommandReport> {
    runtime.host.ensure_local_store_open().map_err(|error| {
        runtime.security.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
            crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_VERIFICATION_STORE_OPEN,
            {
                if let Some(diagnostics) = runtime.security.diagnostics_recorder_handle() {
                    diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                        &error,
                    );
                }
                error.diagnostic_class()
            },
            error.diagnostic_retryable(),
        );

        RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
        )
    })?;
    runtime.security.current_context().map_err(|error| {
        RuntimeCommandReport::unavailable(state, error.security_failure_diagnostic_class())
    })?;
    if matches!(state, LocalRuntimeState::Locked | LocalRuntimeState::Error) {
        return Err(RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
        ));
    }
    Ok(())
}

fn current_binding<H: SecurityEngineRuntimeHost + ?Sized>(
    runtime: &RuntimeSecurityEngine<'_, H>,
    state: LocalRuntimeState,
) -> Result<crate::runtime_foundation::account_contracts::RuntimeAccountBinding, RuntimeCommandReport>
{
    runtime
        .authority
        .lock_account_binding()
        .map_err(|std::sync::PoisonError { .. }| {
            RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_ACCOUNT_BINDING_UNAVAILABLE,
            )
        })?
        .clone()
        .ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
            )
        })
}

struct ValidatedManualVerificationSession {
    binding: crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
    active_pin: StoredTrustPinEntry,
    fingerprint: facets_crypto::ManualVerificationFingerprint,
}

fn validate_manual_verification_session_for_commit<H: SecurityEngineRuntimeHost + ?Sized>(
    runtime: &RuntimeSecurityEngine<'_, H>,
    state: LocalRuntimeState,
    session: &ManualVerificationReservation,
    now: u64,
) -> Result<ValidatedManualVerificationSession, RuntimeCommandReport> {
    if now > session.expires_at_unix_ms() {
        return Err(RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_SESSION_EXPIRED,
        ));
    }
    let binding = current_binding(runtime, state)?;
    if binding.account_id != session.local_account_id() {
        return Err(RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
        ));
    }
    let local_binding_public_key = runtime
        .host
        .with_host_local_root(account_binding_public_key_bytes)
        .map_err(|report| {
            RuntimeCommandReport::unavailable(report.state, report.reason.diagnostic_class())
        })?;
    if local_binding_public_key != session.local_binding_public_key() {
        return Err(RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_STALE,
        ));
    }
    let active_pin = {
        let mut store = runtime.store.main_store_handle_lock().map_err(|error| {
            runtime
                .security
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            }
        })?;
        match store.ensure_trust_dependent_operations_allowed(
            &binding.account_id,
            session.peer_account_id(),
        ) {
            Ok(()) => {}
            Err(TrustDependentOperationsRefusal::PinQuarantined) => {
                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::TRUST_PIN_QUARANTINED,
                ))
            }
            Err(TrustDependentOperationsRefusal::PinHistoryUnreadable(_)) => {
                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                ))
            }
        }
        match store.load_active_trust_pin(&binding.account_id, session.peer_account_id()) {
            Ok(Some(pin)) => pin,
            Ok(None) => {
                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::TRUST_PIN_REQUIRED,
                ))
            }
            Err(error) => {
                let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                runtime.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_CONFIRM_PIN_LOAD,
                    {
                        if let Some(diagnostics) = runtime.security.diagnostics_recorder_handle() {
                            diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                &diagnostic_error,
                            );
                        }
                        diagnostic_error.diagnostic_class()
                    },
                    diagnostic_error.diagnostic_retryable(),
                );

                return Err(RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                ));
            }
        }
    };
    if active_pin.account_binding_public_key != session.peer_binding_public_key() {
        return Err(RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_STALE,
        ));
    }
    let fingerprint = derive_manual_verification_fingerprint(
        ManualVerificationPartyKey {
            account_id: binding.account_id.clone(),
            account_binding_public_key: local_binding_public_key,
        },
        ManualVerificationPartyKey {
            account_id: active_pin.subject_account_id.clone(),
            account_binding_public_key: active_pin.account_binding_public_key.clone(),
        },
    )
    .map_err(|error| {
        runtime.security.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::SECURITY_MANUAL_CONFIRM_FINGERPRINT,
            crate::RuntimeDiagnosticErrorClass::security_fingerprint_diagnostic_class(error),
            false,
        );

        RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_INVALID,
        )
    })?;
    if fingerprint.digest_sha256 != *session.fingerprint_digest_sha256() {
        return Err(RuntimeCommandReport::unavailable(
            state,
            crate::RuntimeDiagnosticErrorClass::MANUAL_VERIFICATION_STALE,
        ));
    }
    Ok(ValidatedManualVerificationSession {
        binding,
        active_pin,
        fingerprint,
    })
}

fn manual_verification_commit_challenge_hex_for_session(
    session: &ManualVerificationReservation,
    active_pin_entry_id: &str,
    issued_at_unix_ms: u64,
) -> String {
    let bytes = serde_json::to_vec(&serde_json::json!({
        "challenge": "facets.manual-verification.commit.v1",
        "sessionId": session.session_id(),
        "localAccountId": session.local_account_id(),
        "peerAccountId": session.peer_account_id(),
        "activePeerPinEntryId": active_pin_entry_id,
        "displayedFingerprintDigestSha256": hex_string(session.fingerprint_digest_sha256()),
        "issuedAtUnixMs": issued_at_unix_ms,
    }))
    .unwrap_or_else(|_| session.session_id().as_bytes().to_vec());
    facets_crypto::manual_verification_commit_challenge_sha256_hex(&bytes)
}

fn manual_verification_evidence_bytes(
    session: &ManualVerificationReservation,
    fingerprint: &facets_crypto::ManualVerificationFingerprint,
    active_pin_entry_id: &str,
    confirmed_at_unix_ms: u64,
    user_presence_method_class: &str,
) -> Vec<u8> {
    serde_json::to_vec(&serde_json::json!({
        "type": "facets.manual-verification.provenance.v1",
        "localAccountId": session.local_account_id(),
        "peerAccountId": session.peer_account_id(),
        "previousPinEntryId": session.peer_pin_entry_id(),
        "activePinEntryIdAtCommit": active_pin_entry_id,
        "trustSource": trust_source_label(TrustPinSource::ManuallyVerified),
        "algorithmId": fingerprint.algorithm_id,
        "fingerprintDigestSha256": hex_string(&fingerprint.digest_sha256),
        "wordCount": fingerprint.words.len(),
        "checksumPresent": !fingerprint.checksum_word.is_empty(),
        "userPresenceMethodClass": user_presence_method_class,
        "confirmedAtUnixMs": confirmed_at_unix_ms,
    }))
    .unwrap_or_else(|_| b"manual-verification-provenance".to_vec())
}

fn trust_source_label(source: TrustPinSource) -> &'static str {
    match source {
        TrustPinSource::ProviderAsserted => "provider-asserted",
        TrustPinSource::ManuallyVerified => "manually-verified",
    }
}

fn hex_string(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
