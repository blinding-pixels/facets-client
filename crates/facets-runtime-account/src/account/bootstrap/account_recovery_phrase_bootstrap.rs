impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub fn reveal_recovery_phrase_for_native_display(
        &self,
        fresh_proof: crate::RuntimeRecoveryPhraseFreshProof,
    ) -> Result<crate::RuntimeRecoveryPhraseNativeDisplay, RuntimeCommandReport> {
        let _store_access = self.authority.enter_store_access().ok_or_else(|| {
            self.account_unavailable(crate::RuntimeDiagnosticErrorClass::RUNTIME_BUSY)
        })?;
        let snapshot = self.require_recovery_phrase_record()?;
        if snapshot.recovery_phrase_confirmed_at_unix_ms.is_some() {
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_UNAVAILABLE,
            ));
        }
        self.require_current_recovery_phrase_provider_authority()?;
        if !fresh_proof.authorizes(&crate::RuntimeFreshProofPurpose::RecoveryPhraseReveal)
            || !fresh_proof.is_current_for_epoch(self.recovery_phrase_sessions.reveal_proof_epoch())
        {
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::FRESH_PROOF_REQUIRED,
            ));
        }
        let revealed_at_unix_ms = facets_sync::positive_unix_time_ms().ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
            )
        })?;
        let words = generate_recovery_phrase();
        let phrase_public_key = self
            .host
            .account_recovery_phrase_public_key(&words)
            .map_err(|error| {
                RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::diagnostics::runtime_vault_provider_diagnostic_class(
                        error.diagnostic_class(),
                    ),
                )
            })?;
        let retained_words = retained_recovery_phrase_words(self.diagnostics, &words)?;
        let recovery_wrap = match self.with_host_local_root(|local_root| {
            onboarding_recovery_wrap(self.diagnostics, &snapshot, &words, local_root)
        }) {
            Ok(Ok(recovery_wrap)) => recovery_wrap,
            Ok(Err(reason)) => {
                return Err(RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    reason,
                ))
            }
            Err(report) => return Err(report.into()),
        };
        let display_session_id = self.recovery_phrase_sessions.allocate_display_id();
        let challenge_slots = recovery_phrase_challenge_slots(&words)?;
        #[cfg(feature = "test-support")]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "recovery-reveal-before-install",
            &display_session_id.to_string(),
        );
        self.recovery_phrase_sessions
            .install_display(
                display_session_id,
                retained_words,
                challenge_slots.clone(),
                revealed_at_unix_ms,
                &fresh_proof,
            )
            .map_err(|reason| RuntimeCommandReport::unavailable(self.authority.state(), reason))?;
        if let Err(reason) = self
            .replace_onboarding_recovery_wrap(&snapshot, recovery_wrap, revealed_at_unix_ms)
            .and_then(|()| self.save_recovery_phrase_public_key(&snapshot, &phrase_public_key))
        {
            if let Err(reason) = self
                .recovery_phrase_sessions
                .dismiss_display(display_session_id)
            {
                return Err(RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    reason,
                ));
            }
            return Err(RuntimeCommandReport::unavailable(
                self.authority.state(),
                reason,
            ));
        }
        Ok(crate::RuntimeRecoveryPhraseNativeDisplay {
            words,
            revealed_at_unix_ms,
            display_session_id,
            challenge_slots,
            replaces_earlier_phrase: snapshot.recovery_phrase_revealed_at_unix_ms.is_some(),
        })
    }

    fn save_recovery_phrase_public_key(
        &self,
        snapshot: &StoredLocalAccountBootstrapRecord,
        public_key: &[u8; 32],
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| {
                store.save_recovery_phrase_public_key(&snapshot.facets_account_id, public_key)
            })
            .map_err(|error| {
                self.diagnostics
                    .record_store_error_causes(crate::RuntimeDiagnosticStage::LOCAL_STORE, &error);
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(
                    &error,
                )
            })
    }

    fn replace_onboarding_recovery_wrap(
        &self,
        snapshot: &StoredLocalAccountBootstrapRecord,
        recovery_wrap: NewVaultRootWrap,
        revealed_at_unix_ms: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        let (committed_generation, staged_generation) = {
            let mut bootstrap_store = self
                .vault_bootstrap_store
                .lock()
                .map_err(|poisoned| { drop(poisoned.into_inner()); self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, crate::RuntimeDiagnosticErrorClass::ONBOARDING_RECOVERY_WRAP_BOOTSTRAP_LOCK_POISONED, true); crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE })?;
            let committed = bootstrap_store
                .load_committed_vault_bootstrap_manifest()
                .map_err(|error| { let error = crate::RuntimeStoreAccessError::Store(error); self.diagnostics.record_runtime_local_failure("native-account-ceremony",crate::RuntimeDiagnosticStage::RECOVERY_WRAP_MANIFEST_LOAD,{ if let Some(cause) = error.local_cause_class() { self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::RECOVERY_WRAP_MANIFEST_LOAD, cause, error.diagnostic_retryable()); } { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD, &error); error.diagnostic_class() } },error.diagnostic_retryable(),); crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE })?
                .ok_or_else(|| { self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::RECOVERY_WRAP_MANIFEST_LOAD, crate::RuntimeDiagnosticErrorClass::ONBOARDING_RECOVERY_WRAP_MANIFEST_MISSING, false); crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY })?;
            if committed.lifecycle != VaultBootstrapLifecycle::Onboarding {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_RECOVERY_WRAP_LIFECYCLE_INVALID,
                    false,
                );
                return Err(crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_UNAVAILABLE);
            }
            if committed.vault_id != snapshot.vault_id {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_RECOVERY_WRAP_VAULT_MISMATCH,
                    false,
                );
                return Err(crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY);
            }
            if committed.account_subject != snapshot.facets_account_id {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_RECOVERY_WRAP_ACCOUNT_MISMATCH,
                    false,
                );
                return Err(crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY);
            }
            if committed.device_binding_id != snapshot.device_id {
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                    crate::RuntimeDiagnosticErrorClass::ONBOARDING_RECOVERY_WRAP_DEVICE_MISMATCH,
                    false,
                );
                return Err(crate::RuntimeDiagnosticErrorClass::INVALID_VAULT_AUTHORITY);
            }
            let mut wraps = committed
                .wraps
                .iter()
                .filter(|wrap| wrap.provider_kind != VaultProviderKind::Recovery)
                .map(|wrap| new_wrap_from_stored(self.diagnostics, wrap))
                .collect::<Result<Vec<_>, _>>()?;
            wraps.push(recovery_wrap);
            let staged = bootstrap_store
                .stage_vault_bootstrap_manifest(NewVaultBootstrapManifest {
                    lifecycle: committed.lifecycle,
                    vault_id: committed.vault_id,
                    account_subject: committed.account_subject,
                    device_binding_id: committed.device_binding_id,
                    lineage_id: committed.lineage_id,
                    revoked: committed.revoked,
                    wraps,
                })
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.diagnostics.record_runtime_local_failure(
                        "native-account-ceremony",
                        crate::RuntimeDiagnosticStage::RECOVERY_WRAP_STAGE,
                        {
                            if let Some(cause) = error.local_cause_class() {
                                self.diagnostics.record_runtime_local_failure(
                                    "native-account-ceremony",
                                    crate::RuntimeDiagnosticStage::RECOVERY_WRAP_STAGE,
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
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                })?;
            (committed.generation, staged.generation)
        };
        let mut account_record = bootstrap_record_from_snapshot(snapshot);
        account_record.bootstrap_state = LocalBootstrapState::ConfirmingRecoveryPhrase;
        account_record.recovery_phrase_revealed_at_unix_ms = Some(revealed_at_unix_ms);
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?
            .save_recovered_unlock_key_bootstrap(
                &snapshot.vault_id,
                committed_generation,
                staged_generation,
                Vec::new(),
                account_record,
                Some(snapshot),
                None,
            )
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::RECOVERY_WRAP_ACCOUNT_SAVE,
                    {
                        if let Some(cause) = error.local_cause_class() {
                            self.diagnostics.record_runtime_local_failure(
                                "native-account-ceremony",
                                crate::RuntimeDiagnosticStage::RECOVERY_WRAP_ACCOUNT_SAVE,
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
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?;
        let mut bootstrap_store = self.vault_bootstrap_store.lock().map_err(|poisoned| {
            drop(poisoned.into_inner());
            self.diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                crate::RuntimeDiagnosticErrorClass::ONBOARDING_RECOVERY_WRAP_FINALIZE_LOCK_POISONED,
                true,
            );
            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
        })?;
        bootstrap_store
            .mark_pending_vault_bootstrap_manifest_main_store_applied(staged_generation)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::RECOVERY_WRAP_APPLIED,
                    {
                        if let Some(cause) = error.local_cause_class() {
                            self.diagnostics.record_runtime_local_failure(
                                "native-account-ceremony",
                                crate::RuntimeDiagnosticStage::RECOVERY_WRAP_APPLIED,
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
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?;
        bootstrap_store
            .commit_vault_bootstrap_manifest(staged_generation)
            .map(|_| ())
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.diagnostics.record_runtime_local_failure(
                    "native-account-ceremony",
                    crate::RuntimeDiagnosticStage::RECOVERY_WRAP_COMMIT,
                    {
                        if let Some(cause) = error.local_cause_class() {
                            self.diagnostics.record_runtime_local_failure(
                                "native-account-ceremony",
                                crate::RuntimeDiagnosticStage::RECOVERY_WRAP_COMMIT,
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
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })
    }

    pub fn verify_platform_unlock_proof(
        &self,
        request: crate::RuntimePlatformUnlockProofRequest,
        response: &[u8],
        purpose: crate::RuntimePlatformUnlockPurpose,
    ) -> Result<(), RuntimeCommandReport> {
        self.require_current_recovery_phrase_provider_authority()?;
        if request.purpose() != purpose {
            return Err(
                self.account_unavailable(crate::RuntimeDiagnosticErrorClass::FRESH_PROOF_REQUIRED)
            );
        }
        let snapshot = self.load_recovery_phrase_record_allowing_locked()?;
        let (Some(key_id), Some(public_key)) = (
            snapshot.platform_unlock_key_id.as_deref(),
            snapshot.platform_unlock_public_key.as_deref(),
        ) else {
            return Err(
                self.account_unavailable(crate::RuntimeDiagnosticErrorClass::FRESH_PROOF_REQUIRED)
            );
        };
        if key_id != request.challenge_key_id() {
            return Err(self.account_unavailable(
                crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_MISMATCH,
            ));
        }
        let public_key = PlatformUnlockPublicKey::from_base64(public_key).map_err(|failure| {
            self.diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                crate::diagnostics::runtime_vault_provider_diagnostic_class(
                    failure.diagnostic_class(),
                ),
                false,
            );
            self.account_unavailable(
                crate::RuntimeDiagnosticErrorClass::UNLOCK_KEY_BINDING_MISMATCH,
            )
        })?;
        let answer = platform_unlock_challenge_answer_from_response(response, request.challenge())
            .map_err(|failure| self.platform_unlock_failure_report(failure))?;
        request
            .into_challenge()
            .verify(&public_key, &answer)
            .map_err(|failure| self.platform_unlock_failure_report(failure))
    }

    fn require_current_recovery_phrase_provider_authority(
        &self,
    ) -> Result<(), RuntimeCommandReport> {
        let state = self
            .authority
            .lock_state()
            .map_err(|std::sync::PoisonError { .. }| {
                RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
                )
            })?;
        state
            .provider_available_or_lock_state(self.host)
            .map(|_| ())
            .map_err(|(state, reason)| {
                RuntimeCommandReport::unavailable(state, reason.diagnostic_class())
            })
    }

    pub fn dismiss_recovery_phrase_display_session(
        &self,
        display_session_id: u64,
    ) -> RuntimeCommandReport {
        if let Err(reason) = self
            .recovery_phrase_sessions
            .dismiss_display(display_session_id)
        {
            return RuntimeCommandReport::unavailable(self.authority.state(), reason);
        }
        RuntimeCommandReport::applied(self.authority.state())
    }

    pub fn recovery_phrase_display_session_is_active(&self, display_session_id: u64) -> bool {
        self.recovery_phrase_sessions
            .display_is_active(display_session_id)
    }

    pub fn confirm_native_recovery_phrase_display_session<W>(
        &self,
        display_session_id: u64,
        words: &[(usize, W)],
    ) -> RuntimeCommandReport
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
        let reservation = match self
            .recovery_phrase_sessions
            .reserve_display(display_session_id)
        {
            Ok(reservation) => reservation,
            Err(reason) => {
                return RuntimeCommandReport::unavailable(self.authority.state(), reason)
            }
        };
        #[cfg(feature = "test-support")]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "recovery-confirm-reserved",
            &display_session_id.to_string(),
        );
        let snapshot = match self.require_recovery_phrase_record() {
            Ok(snapshot) => snapshot,
            Err(report) => {
                return self.recovery_phrase_confirmation_failure(reservation, report);
            }
        };
        if words.is_empty() {
            return self.recovery_phrase_confirmation_failure(
                reservation,
                RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_MISMATCH,
                ),
            );
        }

        let matches = recovery_phrase_confirmation_matches(
            reservation.words(),
            reservation.challenge_slots(),
            words,
        );
        if !matches {
            return self.recovery_phrase_confirmation_failure(
                reservation,
                RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_MISMATCH,
                ),
            );
        }
        let Some(confirmed_at_unix_ms) = facets_sync::positive_unix_time_ms() else {
            return self.recovery_phrase_confirmation_failure(
                reservation,
                RuntimeCommandReport::unavailable(
                    self.authority.state(),
                    crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                ),
            );
        };
        #[cfg(feature = "test-support")]
        facets_runtime_foundation::test_support::native_secret_session_test_gates::pause_native_secret_session_for_test(
            "recovery-confirm-before-commit",
            &display_session_id.to_string(),
        );
        if let Err(reason) = self
            .recovery_phrase_sessions
            .validate_display_reservation(&reservation)
        {
            return RuntimeCommandReport::unavailable(self.authority.state(), reason);
        }
        if let Err(reason) = self.prepare_recovery_phrase_proof_session(
            &snapshot,
            display_session_id,
            confirmed_at_unix_ms,
        ) {
            return self.recovery_phrase_confirmation_failure(
                reservation,
                RuntimeCommandReport::unavailable(self.authority.state(), reason),
            );
        }
        if let Err(report) = self.persist_recovery_phrase_record(
            &snapshot,
            LocalBootstrapState::ConfirmingRecoveryPhrase,
            snapshot.recovery_phrase_revealed_at_unix_ms,
            Some(confirmed_at_unix_ms),
            snapshot.onboarding_completed_at_unix_ms,
        ) {
            self.recovery_phrase_sessions
                .clear_pending_proof_for_display(display_session_id);
            return self.recovery_phrase_confirmation_failure(reservation, report);
        }
        match self.recovery_phrase_sessions.consume_display(reservation) {
            Ok(()) => RuntimeCommandReport::applied(self.authority.state()),
            Err(reason) => RuntimeCommandReport::unavailable(self.authority.state(), reason),
        }
    }

    fn recovery_phrase_confirmation_failure(
        &self,
        reservation: crate::RecoveryPhraseDisplayReservation,
        report: RuntimeCommandReport,
    ) -> RuntimeCommandReport {
        match self.recovery_phrase_sessions.restore_display(reservation) {
            Ok(()) => report,
            Err(reason) => RuntimeCommandReport::unavailable(self.authority.state(), reason),
        }
    }

    pub fn reset_recovery_phrase_display_session_for_lifecycle(
        &self,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.recovery_phrase_sessions.reset_display()
    }

    fn load_recovery_phrase_record_allowing_locked(
        &self,
    ) -> Result<facets_store::StoredLocalAccountBootstrapRecord, RuntimeCommandReport> {
        let lock_error_state = self.authority.state();
        let snapshot = match self.onboarding_sessions.snapshot() {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => {
                if !self.store.is_unlocked() {
                    return Err(RuntimeCommandReport::unavailable(
                        lock_error_state,
                        crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN,
                    ));
                }
                let Ok(mut store) = self
                    .store
                    .main_store_handle_lock_or_record_failure(self.diagnostics)
                else {
                    return Err(RuntimeCommandReport::unavailable(
                        lock_error_state,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                    ));
                };
                store
                    .load_any_local_account_bootstrap_record()
                    .map_err(|error| {
                        let local_cause = crate::RuntimeStoreAccessError::Store(error.clone()).local_cause_class();
                        let diagnostic = { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) };
                        drop(store);
                        if let Some(cause) = local_cause {
                            self.diagnostics.record_runtime_local_failure("native-account-ceremony", crate::RuntimeDiagnosticStage::ACCOUNT_AUTH, cause, false);
                        }
                        self.diagnostics
                            .record_runtime_local_failure(
                                "native-account-ceremony",
                                crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                                diagnostic,
                                false,
                            );
                        RuntimeCommandReport::unavailable(
                            lock_error_state,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        )
                    })?
                    .ok_or_else(|| {
                        RuntimeCommandReport::unavailable(
                            lock_error_state,
                            crate::RuntimeDiagnosticErrorClass::LOCAL_ACCOUNT_BOOTSTRAP_REQUIRED,
                        )
                    })?
            }
            Err(reason) => {
                return Err(RuntimeCommandReport::unavailable(
                    lock_error_state,
                    reason.diagnostic_class(),
                ))
            }
        };
        if snapshot.bootstrap_state == LocalBootstrapState::BindingUnlockKey {
            return Err(RuntimeCommandReport::unavailable(
                lock_error_state,
                crate::RuntimeDiagnosticErrorClass::RECOVERYPHRASEREQUIRESCOMPLETEDUNLOCKKEY,
            ));
        }
        Ok(snapshot)
    }

    pub fn require_recovery_phrase_record(
        &self,
    ) -> Result<facets_store::StoredLocalAccountBootstrapRecord, RuntimeCommandReport> {
        if self.authority.state() == LocalRuntimeState::Locked {
            return Err(RuntimeCommandReport::unavailable(
                LocalRuntimeState::Locked,
                crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            ));
        }
        self.load_recovery_phrase_record_allowing_locked()
    }

    #[cfg(feature = "test-support")]
    pub fn persist_recovery_phrase_record_for_test(
        &self,
        snapshot: &facets_store::StoredLocalAccountBootstrapRecord,
        bootstrap_state: LocalBootstrapState,
        revealed_at_unix_ms: Option<u64>,
        confirmed_at_unix_ms: Option<u64>,
        onboarding_completed_at_unix_ms: Option<u64>,
    ) -> Result<(), RuntimeCommandReport> {
        self.persist_recovery_phrase_record(
            snapshot,
            bootstrap_state,
            revealed_at_unix_ms,
            confirmed_at_unix_ms,
            onboarding_completed_at_unix_ms,
        )
    }

    pub(crate) fn persist_recovery_phrase_record(
        &self,
        snapshot: &facets_store::StoredLocalAccountBootstrapRecord,
        bootstrap_state: LocalBootstrapState,
        revealed_at_unix_ms: Option<u64>,
        confirmed_at_unix_ms: Option<u64>,
        onboarding_completed_at_unix_ms: Option<u64>,
    ) -> Result<(), RuntimeCommandReport> {
        let lock_error_state = self.authority.state();
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(RuntimeCommandReport::unavailable(
                lock_error_state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            ));
        };
        let mut expected = snapshot.clone();
        let result = (|| {
            for attempt in 0..2 {
                let mut account_record = bootstrap_record_from_snapshot(&expected);
                account_record.bootstrap_state = bootstrap_state;
                account_record.recovery_phrase_revealed_at_unix_ms = revealed_at_unix_ms;
                account_record.recovery_phrase_confirmed_at_unix_ms = confirmed_at_unix_ms;
                account_record.onboarding_completed_at_unix_ms = onboarding_completed_at_unix_ms;
                match store.save_local_account_bootstrap_record(account_record, Some(&expected)) {
                    Ok(_) => return Ok(()),
                    Err(facets_store::StoreError::LocalAccountBootstrapConflict)
                        if attempt == 0 =>
                    {
                        expected = store
                            .load_local_account_bootstrap_record(&snapshot.facets_account_id)?
                            .ok_or(facets_store::StoreError::LocalAccountBootstrapConflict)?;
                        if expected.device_id != snapshot.device_id
                            || expected.vault_id != snapshot.vault_id
                        {
                            return Err(facets_store::StoreError::InvalidLocalAccountState);
                        }
                        if expected.recovery_phrase_revealed_at_unix_ms
                            != snapshot.recovery_phrase_revealed_at_unix_ms
                        {
                            return Err(facets_store::StoreError::InvalidLocalAccountState);
                        }
                        if expected.onboarding_completed_at_unix_ms.is_some()
                            || (confirmed_at_unix_ms.is_some()
                                && expected.recovery_phrase_confirmed_at_unix_ms.is_some())
                        {
                            return Ok(());
                        }
                    }
                    Err(error) => return Err(error),
                }
            }
            Err(facets_store::StoreError::LocalAccountBootstrapConflict)
        })();
        result.map_err(|error| {
            let error = crate::RuntimeStoreAccessError::Store(error);
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                crate::RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_BOOTSTRAP_RECORD_WRITE,
                {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::ACCOUNT_BOOTSTRAP_RECORD,
                        &error,
                    );
                    error.diagnostic_class()
                },
                error.diagnostic_retryable(),
            );

            RuntimeCommandReport::unavailable(
                lock_error_state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            )
        })
    }
}

pub fn normalized_restore_phrase<W>(
    words: &[(usize, W)],
) -> Result<RecoveryPhraseWords, facets_crypto::VaultProviderFailure>
where
    W: AsRef<str>,
{
    if words.is_empty() {
        return Err(facets_crypto::VaultProviderFailure::new(
            facets_crypto::VaultDenialCategory::ProviderUnavailable,
            facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseRestoreShapeInvalid,
        ));
    }
    let mut ordered = words
        .iter()
        .map(|(position, word)| {
            (
                *position,
                facets_crypto::Zeroizing::new(word.as_ref().trim().to_ascii_lowercase()),
            )
        })
        .collect::<Vec<_>>();
    ordered.sort_by_key(|(position, _)| *position);
    if ordered.len() != RECOVERY_PHRASE_RESTORE_WORD_COUNT
        || ordered
            .iter()
            .enumerate()
            .any(|(index, (position, word))| *position != index + 1 || word.is_empty())
    {
        return Err(facets_crypto::VaultProviderFailure::new(
            facets_crypto::VaultDenialCategory::ProviderUnavailable,
            facets_crypto::VaultProviderDiagnosticClass::RecoveryPhraseRestoreShapeInvalid,
        ));
    }

    RecoveryPhraseWords::from_ordered_words(ordered.into_iter().map(|(_, word)| word))
}

fn retained_recovery_phrase_words(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    words: &RecoveryPhraseWords,
) -> Result<RecoveryPhraseWords, RuntimeCommandReport> {
    (0..words.len())
        .map(|index| words.word_at(index))
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| {
            RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_CHALLENGE_UNAVAILABLE,
            )
        })
        .and_then(|ordered| {
            RecoveryPhraseWords::from_ordered_words(ordered).map_err(|failure| {
                diagnostics.record_runtime_local_failure(
                    "recovery-phrase-retain",
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::diagnostics::runtime_vault_provider_diagnostic_class(
                        failure.diagnostic_class(),
                    ),
                    false,
                );
                RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_CHALLENGE_UNAVAILABLE,
                )
            })
        })
}

fn recovery_phrase_challenge_slots(
    words: &facets_crypto::RecoveryPhraseWords,
) -> Result<Vec<crate::RuntimeRecoveryPhraseChallengeSlot>, RuntimeCommandReport> {
    RECOVERY_PHRASE_CHALLENGE_POSITIONS
        .iter()
        .map(|position| {
            let Some(word) = words.word_at(position.saturating_sub(1)) else {
                return Err(RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_CHALLENGE_UNAVAILABLE,
                ));
            };
            if word.is_empty() {
                return Err(RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RECOVERY_PHRASE_CHALLENGE_UNAVAILABLE,
                ));
            }
            Ok(crate::RuntimeRecoveryPhraseChallengeSlot {
                position: *position,
                expected_word_length: word.chars().count(),
            })
        })
        .collect()
}

fn recovery_phrase_confirmation_matches<W>(
    revealed_words: &facets_crypto::RecoveryPhraseWords,
    challenge_slots: &[crate::RuntimeRecoveryPhraseChallengeSlot],
    words: &[(usize, W)],
) -> bool
where
    W: AsRef<str>,
{
    if words.len() != challenge_slots.len() {
        return false;
    }
    let expected_positions = challenge_slots
        .iter()
        .map(|slot| slot.position)
        .collect::<BTreeSet<_>>();
    let submitted_positions = words
        .iter()
        .map(|(position, _)| *position)
        .collect::<BTreeSet<_>>();
    if submitted_positions.len() != words.len() || submitted_positions != expected_positions {
        return false;
    }
    words.iter().all(|(position, word)| {
        if *position == 0 || *position > revealed_words.len() {
            return false;
        }
        let Some(expected) = revealed_words.word_at(position - 1) else {
            return false;
        };
        if expected.is_empty() {
            return false;
        }
        expected.eq_ignore_ascii_case(word.as_ref().trim())
    })
}
use super::records::{bootstrap_record_from_snapshot, vault_root_wrap_from_metadata};
use super::unlock_key_binding::new_wrap_from_stored;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;

use facets_crypto::{
    compute_recovery_root_binding_mac, generate_recovery_phrase,
    platform_unlock_challenge_answer_from_response, wrap_local_root_with_recovery_phrase_words,
    LocalRootSecret, PlatformUnlockPublicKey, RecoveryPhraseWords, VaultProviderKind,
};
use facets_store::{
    LocalBootstrapState, NewVaultBootstrapManifest, NewVaultRootWrap,
    StoredLocalAccountBootstrapRecord, VaultBootstrapLifecycle,
};
use std::collections::BTreeSet;

const RECOVERY_PHRASE_CHALLENGE_POSITIONS: [usize; 12] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
const RECOVERY_PHRASE_RESTORE_WORD_COUNT: usize = 12;
const ONBOARDING_RECOVERY_ROOT_GENERATION: u64 = 1;

fn onboarding_recovery_wrap(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    snapshot: &StoredLocalAccountBootstrapRecord,
    words: &RecoveryPhraseWords,
    local_root: &LocalRootSecret,
) -> Result<NewVaultRootWrap, crate::RuntimeDiagnosticErrorClass> {
    let (wrapped_root, metadata) = wrap_local_root_with_recovery_phrase_words(
        words,
        &snapshot.facets_account_id,
        &snapshot.device_id,
        &snapshot.vault_id,
        ONBOARDING_RECOVERY_ROOT_GENERATION,
        local_root,
    )
    .map_err(|error| {
        diagnostics.record_runtime_local_failure(
            "native-account-ceremony",
            crate::RuntimeDiagnosticStage::RECOVERY_WRAP_STAGE,
            crate::diagnostics::runtime_vault_provider_diagnostic_class(error.diagnostic_class()),
            false,
        );
        crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE
    })?;
    let binding = compute_recovery_root_binding_mac(local_root, &metadata, &wrapped_root).map_err(
        |error| {
            diagnostics.record_runtime_local_failure(
                "native-account-ceremony",
                crate::RuntimeDiagnosticStage::RECOVERY_WRAP_STAGE,
                crate::diagnostics::runtime_vault_provider_diagnostic_class(
                    error.diagnostic_class(),
                ),
                false,
            );
            crate::RuntimeDiagnosticErrorClass::PROVIDER_UNAVAILABLE
        },
    )?;
    Ok(vault_root_wrap_from_metadata(
        metadata,
        wrapped_root,
        Some(binding.to_vec()),
    ))
}
