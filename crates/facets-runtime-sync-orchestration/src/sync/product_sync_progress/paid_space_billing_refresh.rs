use super::{SyncProgressCoordinator, SyncProgressTransportProvider};
use crate::AsyncMembershipReconciliationTransport;
use facets_runtime_foundation::SpaceSyncStep;

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub(crate) async fn observe_paid_space_billing<P: SyncProgressTransportProvider>(
        &self,
        provider: &P,
        membership: &crate::SpaceSyncGrant,
        now_unix_ms: u64,
        pass_deadline: tokio::time::Instant,
    ) -> Option<SpaceSyncStep> {
        match self.runtime.host.paid_space_billing_refresh_due(membership) {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => {
                self.record_billing_store_failure(
                    crate::RuntimeDiagnosticStage::PAID_SPACE_BILLING_STATUS,
                    &error,
                );
                return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
            }
        }
        if tokio::time::Instant::now() >= pass_deadline {
            return Some(SpaceSyncStep::Progressed { follow_up: true });
        }
        let Ok(mut provided) = provider.product_transport() else {
            return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
        };
        let read = provided
            .transport
            .paid_space_billing_status_async(&membership.space_id)
            .await;
        match read {
            Ok(status) => match self.runtime.host.record_paid_space_billing_status(
                &membership.space_id,
                status.as_ref().and_then(|status| status.freeze_reason),
                status
                    .as_ref()
                    .and_then(|status| status.seat_limit)
                    .and_then(|seats| u64::try_from(seats).map_or(None, Some)),
                now_unix_ms,
            ) {
                Ok(true) => Some(SpaceSyncStep::Progressed { follow_up: true }),
                Ok(false) => Some(SpaceSyncStep::Settled),
                Err(error) => {
                    self.record_billing_store_failure(
                        crate::RuntimeDiagnosticStage::PAID_SPACE_BILLING_STATUS,
                        &error,
                    );
                    Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry))
                }
            },
            Err(error) => {
                crate::runtime_capabilities::RuntimeSyncProgressReportingAccess::record_runtime_operation_error(
                    &self.runtime,
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::PAID_SPACE_BILLING_STATUS,
                        &error,
                    ),
                );
                Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry))
            }
        }
    }

    pub(super) async fn observe_account_billing<P: SyncProgressTransportProvider>(
        &self,
        provider: &P,
        now_unix_ms: u64,
        remaining: std::time::Duration,
    ) -> Option<SpaceSyncStep> {
        let stage = crate::RuntimeDiagnosticStage::ACCOUNT_BILLING_STATUS;
        match self.runtime.host.account_billing_refresh_due() {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => {
                self.record_billing_store_failure(stage, &error);
                return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
            }
        }
        let provided = match provider.product_transport() {
            Ok(provided) => provided,
            Err(handoff) => return Some(SpaceSyncStep::Handoff(handoff)),
        };
        let mut transport = provided.transport;
        let read = match provided.cloud_session_fence {
            Some(fence) => {
                let mut fenced = crate::CloudSessionFencedTransport::new(
                    self.runtime.cloud_session_authority,
                    fence,
                    transport,
                );
                facets_clock_entropy::timeout(remaining, fenced.account_billing_status_async())
                    .await
            }
            None => {
                facets_clock_entropy::timeout(remaining, transport.account_billing_status_async())
                    .await
            }
        };
        let read = match read {
            Ok(read) => read,
            Err(facets_clock_entropy::Elapsed { .. }) => {
                super::record_sync_progress_fixed_cause(
                    &self.runtime,
                    stage,
                    crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                    true,
                );
                return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
            }
        };
        match read {
            Ok(status) => match self
                .runtime
                .host
                .record_account_billing_status(status, now_unix_ms)
            {
                Ok(true) => Some(SpaceSyncStep::Progressed { follow_up: true }),
                Ok(false) => Some(SpaceSyncStep::Settled),
                Err(error) => {
                    self.record_billing_store_failure(stage, &error);
                    Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry))
                }
            },
            Err(error) => {
                crate::runtime_capabilities::RuntimeSyncProgressReportingAccess::record_runtime_operation_error(
                    &self.runtime,
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                        "product-sync",
                        stage,
                        &error,
                    ),
                );
                Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry))
            }
        }
    }

    fn record_billing_store_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &crate::RuntimeStoreAccessError,
    ) {
        crate::runtime_capabilities::RuntimeSyncProgressReportingAccess::record_runtime_operation_error(
            &self.runtime,
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "product-sync",
                stage,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            ),
        );
    }
}
