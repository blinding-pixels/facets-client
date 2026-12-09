use facets_store::{AccountRecoveryRelayWorkKind, AccountRecoveryRelayWorkState};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecoveryRelayWorkOutcome {
    Delivered,
    Retryable,
    Refused,
}

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub async fn upload_account_recovery_wrap_when_owed(&self) {
        let Some((account, key)) = self.account_recovery_wrap_upload_key() else {
            return;
        };
        let Some(attempts) = self.recovery_relay_work_attempts(
            &account,
            AccountRecoveryRelayWorkKind::WrapUpload,
            &key,
        ) else {
            return;
        };
        let report = self
            .upload_account_recovery_wrap_against_configured_relay()
            .await;
        self.settle_recovery_relay_work(
            &account,
            AccountRecoveryRelayWorkKind::WrapUpload,
            &key,
            attempts,
            match report.status {
                crate::RuntimeAccountRecoveryWrapUploadStatus::Uploaded => {
                    RecoveryRelayWorkOutcome::Delivered
                }
                crate::RuntimeAccountRecoveryWrapUploadStatus::Retryable => {
                    RecoveryRelayWorkOutcome::Retryable
                }
                crate::RuntimeAccountRecoveryWrapUploadStatus::FailedClosed => {
                    RecoveryRelayWorkOutcome::Refused
                }
            },
        );
    }

    pub async fn confirm_account_recovery_notice_when_owed(&self) {
        let Some((account, key)) = self.account_recovery_notice_key() else {
            return;
        };
        let Some(attempts) = self.recovery_relay_work_attempts(
            &account,
            AccountRecoveryRelayWorkKind::NoticeConfirm,
            &key,
        ) else {
            return;
        };
        let report = self
            .confirm_account_recovery_notice_against_configured_relay()
            .await;
        self.settle_recovery_relay_work(
            &account,
            AccountRecoveryRelayWorkKind::NoticeConfirm,
            &key,
            attempts,
            match report.status {
                crate::RuntimeAccountRecoveryNoticeStatus::Confirmed
                | crate::RuntimeAccountRecoveryNoticeStatus::NotRequired => {
                    RecoveryRelayWorkOutcome::Delivered
                }
                crate::RuntimeAccountRecoveryNoticeStatus::Retryable => {
                    RecoveryRelayWorkOutcome::Retryable
                }
                crate::RuntimeAccountRecoveryNoticeStatus::FailedClosed => {
                    RecoveryRelayWorkOutcome::Refused
                }
            },
        );
    }

    pub fn reopen_refused_account_recovery_relay_work(&self) {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return;
        };
        if let Err(error) = store.reopen_refused_account_recovery_relay_work() {
            self.record_recovery_relay_work_store_failure(&error);
        }
    }

    fn recovery_relay_work_attempts(
        &self,
        account: &str,
        kind: AccountRecoveryRelayWorkKind,
        key: &str,
    ) -> Option<u64> {
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()?;
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Some(0);
        };
        let stored = match store
            .load_account_recovery_relay_work(account, kind)
            .and_then(|stored| {
                stored
                    .map(|work| {
                        store
                            .account_recovery_relay_work_due(account, kind, now_unix_ms)
                            .map(|due| (work, due))
                    })
                    .transpose()
            }) {
            Ok(stored) => stored,
            Err(error) => {
                self.record_recovery_relay_work_store_failure(&error);
                None
            }
        };
        match stored {
            Some((work, due)) if work.settled_for(key, due) => None,
            Some((work, _)) => Some(work.attempts_for(key)),
            None => Some(0),
        }
    }

    fn settle_recovery_relay_work(
        &self,
        account: &str,
        kind: AccountRecoveryRelayWorkKind,
        key: &str,
        attempts: u64,
        outcome: RecoveryRelayWorkOutcome,
    ) {
        let (state, attempt_count, next_retry_unix_ms) = match outcome {
            RecoveryRelayWorkOutcome::Delivered => {
                (AccountRecoveryRelayWorkState::Delivered, 0, None)
            }
            RecoveryRelayWorkOutcome::Refused => (AccountRecoveryRelayWorkState::Refused, 0, None),
            RecoveryRelayWorkOutcome::Retryable => (
                AccountRecoveryRelayWorkState::Owed,
                attempts.saturating_add(1),
                facets_clock_entropy::positive_unix_time_ms().and_then(|now_unix_ms| {
                    facets_sync::settle_attempt(
                        facets_sync::AttemptReport::RelayUnreachable,
                        attempts,
                        now_unix_ms,
                    )
                    .and_then(|settlement| settlement.next_attempt_unix_ms)
                }),
            ),
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return;
        };
        if let Err(error) = store.settle_account_recovery_relay_work(
            account,
            kind,
            key,
            state,
            attempt_count,
            next_retry_unix_ms,
        ) {
            self.record_recovery_relay_work_store_failure(&error);
        }
    }

    fn record_recovery_relay_work_store_failure(&self, error: &facets_store::StoreError) {
        self.diagnostics.record_runtime_local_failure(
            "account-recovery",
            crate::RuntimeDiagnosticStage::WRAP_UPLOAD,
            {
                self.diagnostics
                    .record_store_error_causes(crate::RuntimeDiagnosticStage::WRAP_UPLOAD, error);
                facets_runtime_foundation::runtime_sync_store_error_class(error)
            },
            true,
        );
    }
}
