use super::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::{ScopeClosedNoticeSettlement, StoreError, StoredScopeClosedNotice};

use crate::{AsyncMembershipReconciliationTransport, RuntimeSyncStartError};

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn due_scope_closed_notice(
        &self,
        now_unix_ms: u64,
    ) -> Result<Option<StoredScopeClosedNotice>, NoticeDeliveryError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(NoticeDeliveryError::Start)?;
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_NOTICE_PENDING_BINDING_POISONED;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                NoticeDeliveryError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?
            .clone()
            .ok_or(NoticeDeliveryError::Start(
                RuntimeSyncStartError::AccountBindingRequired,
            ))?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(NoticeDeliveryError::Store)?
            .next_due_scope_closed_notice(&binding.account_id, now_unix_ms)
            .map_err(NoticeDeliveryError::Store)
    }

    pub async fn drain_scope_closed_notice_with_transport_async<
        T: AsyncMembershipReconciliationTransport + ?Sized,
    >(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<bool, NoticeDeliveryError> {
        let Some(notice) = self.due_scope_closed_notice(now_unix_ms)? else {
            return Ok(false);
        };
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_NOTICE_DELIVERY_BINDING_POISONED;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                NoticeDeliveryError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?
            .clone()
            .ok_or(NoticeDeliveryError::Start(
                RuntimeSyncStartError::AccountBindingRequired,
            ))?;
        let bytes = match notice.signed_bytes {
            Some(bytes) => bytes,
            None => {
                let signed =
                    self.host
                        .sign_account_scope_closed_notice(notice.envelope.clone())
                        .map_err(|diagnostic_discard_error| {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::SPACES_NOTICE_LOCAL_ROOT;
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_error.reason.diagnostic_class(),
                                false,
                            );
                            NoticeDeliveryError::Store(StoreError::StoreUnavailable {
                                cause: facets_store::StoreUnavailableCause::Direct,
                                prior_cause: None,
                            })
                        })?
                        .map_err(|error| {
                            self.diagnostics.record_runtime_operation_error(
crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
crate::RuntimeDiagnosticStage::SCOPE_CLOSED_NOTICE_SUBMIT,
facets_runtime_foundation::runtime_scope_closed_notice_error_class(&error),true));
                            NoticeDeliveryError::Store(StoreError::InvalidSpaceAuthorityState {
                                cause: facets_store::StoreSpaceAuthorityCause::Direct,
                            })
                        })?;
                let bytes = serde_json::to_vec(&signed).map_err(|diagnostic_discard_error| {
                    let diagnostic_discard_cause = crate::JsonFailureSite::SpacesNoticeEncodeJson
                        .class(diagnostic_discard_error.classify());
                    self.diagnostics.record_runtime_local_failure(
                        diagnostic_discard_cause.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_cause,
                        false,
                    );
                    {
                        NoticeDeliveryError::Store(StoreError::InvalidSpaceAuthorityState {
                            cause: facets_store::StoreSpaceAuthorityCause::Direct,
                        })
                    }
                })?;
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                    .map_err(NoticeDeliveryError::Store)?
                    .store_scope_closed_notice(&binding.account_id, &notice.space_id, &bytes)
                    .map_err(NoticeDeliveryError::Store)?;
                bytes
            }
        };
        let retry_unix_ms = facets_sync::settle_attempt(
            facets_sync::AttemptReport::RelayUnreachable,
            notice.attempt_count,
            now_unix_ms,
        )
        .and_then(|settlement| settlement.next_attempt_unix_ms)
        .ok_or_else(|| { self.diagnostics.record_runtime_local_failure("scope-closed-notice-retry", crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::NUMERIC_RANGE, false); NoticeDeliveryError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::SpacesScopeClosedNoticeDeliveryRuntimeSpacesDrainScopeClosedNoticeWithTransportAsyncCheckRange, prior_cause: None }) })?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(NoticeDeliveryError::Store)?
            .settle_scope_closed_notice(
                &notice.space_id,
                &bytes,
                ScopeClosedNoticeSettlement::RetryAt(retry_unix_ms),
            )
            .map_err(NoticeDeliveryError::Store)?;
        if let Err(error) = transport
            .submit_scope_closed_notice_async(
                &facets_sync::ScopeId::from(notice.envelope.scope_id.as_str()),
                &bytes,
            )
            .await
        {
            let failure_class = transport.classify_reconciliation_error(&error);
            if matches!(
                failure_class,
                facets_sync::RelayFailureClass::RequestInvalid(_)
            ) {
                self.diagnostics.record_runtime_local_failure(
                    "sync-own-request-invalid",
                    crate::RuntimeDiagnosticStage::SCOPE_CLOSED_NOTICE_SUBMIT,
                    crate::RuntimeDiagnosticErrorClass::SYNC_OWN_REQUEST_INVALID,
                    true,
                );
            }
            return Err(NoticeDeliveryError::Submit {
                error,
                failure_class,
            });
        }
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(NoticeDeliveryError::Start)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(NoticeDeliveryError::Store)?
            .settle_scope_closed_notice(
                &notice.space_id,
                &bytes,
                ScopeClosedNoticeSettlement::Delivered,
            )
            .map_err(NoticeDeliveryError::Store)?;
        Ok(true)
    }
}

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::NoticeDeliveryError;
