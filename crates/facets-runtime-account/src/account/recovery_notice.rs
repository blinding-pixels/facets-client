use facets_sync::relay::transport::account_recovery::AccountRecoveryConfirmationRequest;

use crate::RuntimeAccountRecoveryFailure;

const MAX_ACCOUNT_RECOVERY_NOTICE_PAGES: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeAccountRecoveryNoticeStatus {
    NotRequired,
    Confirmed,
    Retryable,
    FailedClosed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuntimeAccountRecoveryNoticeReport {
    pub status: RuntimeAccountRecoveryNoticeStatus,
    pub reason: Option<&'static str>,
}

impl<H: crate::account::AccountRuntimeHost + ?Sized> crate::account::RuntimeAccount<'_, H> {
    pub async fn confirm_account_recovery_notice_against_configured_relay(
        &self,
    ) -> RuntimeAccountRecoveryNoticeReport {
        let request = match self.account_recovery_confirmation_request() {
            Ok(Some(request)) => request,
            Ok(None) => {
                return RuntimeAccountRecoveryNoticeReport {
                    status: RuntimeAccountRecoveryNoticeStatus::NotRequired,
                    reason: None,
                }
            }
            Err(error) => return self.account_recovery_notice_denied(error, error.retryable()),
        };
        let config = match self.host.configured_account_recovery_relay_config() {
            Ok(Some(config)) => config,
            Ok(None) => {
                return self.account_recovery_notice_denied(
                    RuntimeAccountRecoveryFailure::ProviderUnavailable,
                    true,
                )
            }
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_NOTICE_RELAY_CONFIG,
                    crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()),
                    false,
                );

                return self.account_recovery_notice_denied(
                    RuntimeAccountRecoveryFailure::ProviderUnavailable,
                    false,
                );
            }
        };
        let client = match self.host.configured_relay_http_client(config) {
            Ok(client) => client,
            Err(error) => {
                let failure = RuntimeAccountRecoveryFailure::from_relay_awaiting_account_authority(
                    self.diagnostics,
                    &error,
                );
                return self.account_recovery_notice_denied(failure, failure.retryable());
            }
        };
        let response = match client.confirm_account_recovery_async(&request).await {
            Ok(response) => response,
            Err(error) => {
                let failure = RuntimeAccountRecoveryFailure::from_relay_awaiting_account_authority(
                    self.diagnostics,
                    &error,
                );
                return self.account_recovery_notice_denied(failure, failure.retryable());
            }
        };
        if !valid_account_recovery_notice_id(&response.notice.notice_id) {
            return self.account_recovery_notice_denied(
                RuntimeAccountRecoveryFailure::NoticeDenied,
                false,
            );
        }
        if self
            .host
            .background_enqueue_account_recovery_notification(response.notice.notice_id)
            .is_err()
        {
            return self.account_recovery_notice_denied(
                RuntimeAccountRecoveryFailure::NoticeUnavailable,
                true,
            );
        }
        RuntimeAccountRecoveryNoticeReport {
            status: RuntimeAccountRecoveryNoticeStatus::Confirmed,
            reason: None,
        }
    }

    pub async fn sync_account_recovery_notices_against_configured_relay(
        &self,
    ) -> Result<(), RuntimeAccountRecoveryFailure> {
        let result = self
            .try_sync_account_recovery_notices_against_configured_relay()
            .await;
        if let Err(error) = result {
            self.diagnostics.record_runtime_local_failure(
                "account-recovery",
                crate::RuntimeDiagnosticStage::NOTICE_SYNC,
                error.diagnostic_class(),
                error.retryable(),
            );
        }
        result
    }

    async fn try_sync_account_recovery_notices_against_configured_relay(
        &self,
    ) -> Result<(), RuntimeAccountRecoveryFailure> {
        let configured = self
            .host
            .configured_cloud_relay_config_with_fence()
            .await
            .map_err(|error| RuntimeAccountRecoveryFailure::Cloud(error.diagnostic_class()))?;
        let fence = configured.cloud_session_fence.clone();
        let client = self
            .host
            .configured_relay_http_client(configured.relay_config)
            .map_err(|error| {
                RuntimeAccountRecoveryFailure::from_relay_awaiting_account_authority(
                    self.diagnostics,
                    &error,
                )
            })?;
        let mut notices = Vec::new();
        let mut before_notice_id = None;
        let mut seen_cursors = std::collections::BTreeSet::new();
        loop {
            if seen_cursors.len() >= MAX_ACCOUNT_RECOVERY_NOTICE_PAGES {
                return Err(RuntimeAccountRecoveryFailure::NoticeDenied);
            }
            let page = client
                .list_account_recovery_notices_async(before_notice_id.as_deref())
                .await
                .map_err(|error| {
                    RuntimeAccountRecoveryFailure::from_relay_awaiting_account_authority(
                        self.diagnostics,
                        &error,
                    )
                })?;
            for notice in page.notices {
                if !valid_account_recovery_notice_id(&notice.notice_id) {
                    return Err(RuntimeAccountRecoveryFailure::NoticeDenied);
                }
                notices.push(notice.notice_id);
            }
            let Some(next) = page.next_before_notice_id else {
                break;
            };
            if !valid_account_recovery_notice_id(&next) || !seen_cursors.insert(next.clone()) {
                return Err(RuntimeAccountRecoveryFailure::NoticeDenied);
            }
            before_notice_id = Some(next);
        }
        self.host
            .ensure_cloud_session_request_fence_current(&fence)
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_NOTICE_REQUEST_FENCE,
                    crate::RuntimeDiagnosticErrorClass::files_cloud_session_fence_diagnostic_class(
                        error,
                    ),
                    false,
                );
                RuntimeAccountRecoveryFailure::CloudSessionStale
            })?;
        for notice_id in notices {
            self.host
                .background_enqueue_account_recovery_notification(notice_id)
                .map_err(|error| {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::ACCOUNT_AUTH,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_RECOVERY_NOTICE_ENQUEUE,
                        error.diagnostic_class(),
                        false,
                    );
                    RuntimeAccountRecoveryFailure::NoticeUnavailable
                })?;
        }
        Ok(())
    }

    #[cfg(feature = "test-support")]
    pub fn account_recovery_confirmation_request_for_test(
        &self,
    ) -> Result<Option<AccountRecoveryConfirmationRequest>, RuntimeAccountRecoveryFailure> {
        self.account_recovery_confirmation_request()
    }

    pub(crate) fn account_recovery_confirmation_request(
        &self,
    ) -> Result<Option<AccountRecoveryConfirmationRequest>, RuntimeAccountRecoveryFailure> {
        let record = self
            .query_account_bootstrap_record()
            .map_err(|error| RuntimeAccountRecoveryFailure::Store(error.diagnostic_class()))?
            .ok_or(RuntimeAccountRecoveryFailure::NoticeBootstrapMissing)?;
        if record.account_recovery_completed_at_unix_ms.is_none() {
            return Ok(None);
        }
        let account_public_key_base64 = record
            .binding_public_key_base64
            .ok_or(RuntimeAccountRecoveryFailure::NoticeBindingPublicKeyMissing)?;
        let binding_payload_base64 = record
            .binding_payload_base64
            .ok_or(RuntimeAccountRecoveryFailure::NoticeBindingPayloadMissing)?;
        let binding_signature_base64 = record
            .binding_signature_base64
            .ok_or(RuntimeAccountRecoveryFailure::NoticeBindingSignatureMissing)?;
        Ok(Some(AccountRecoveryConfirmationRequest {
            client_mutation_id: format!(
                "account-recovery-notice:v1:{}",
                facets_crypto::account_recovery_notice_client_mutation_id_sha256_hex(
                    &record.facets_account_id,
                    &binding_payload_base64,
                )
            ),
            account_public_key_base64,
            binding_payload_base64,
            binding_signature_base64,
        }))
    }

    pub(super) fn account_recovery_notice_key(&self) -> Option<(String, String)> {
        let Ok(Some(record)) = self.query_account_bootstrap_record() else {
            return None;
        };
        match self.account_recovery_confirmation_request() {
            Ok(Some(request)) => Some((record.facets_account_id, request.client_mutation_id)),
            Ok(None) => None,
            Err(error) => {
                self.account_recovery_notice_denied(error, error.retryable());
                None
            }
        }
    }

    fn account_recovery_notice_denied(
        &self,
        failure: RuntimeAccountRecoveryFailure,
        retryable: bool,
    ) -> RuntimeAccountRecoveryNoticeReport {
        let reason = failure.diagnostic_class();
        self.diagnostics.record_runtime_local_failure(
            "account-recovery",
            crate::RuntimeDiagnosticStage::NOTICE_CONFIRM,
            reason,
            retryable,
        );
        RuntimeAccountRecoveryNoticeReport {
            status: if retryable {
                RuntimeAccountRecoveryNoticeStatus::Retryable
            } else {
                RuntimeAccountRecoveryNoticeStatus::FailedClosed
            },
            reason: Some(failure.reason()),
        }
    }
}

fn valid_account_recovery_notice_id(value: &str) -> bool {
    value
        .strip_prefix("account-recovery:")
        .is_some_and(|suffix| {
            !suffix.is_empty()
                && value.len() <= 256
                && suffix
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}
