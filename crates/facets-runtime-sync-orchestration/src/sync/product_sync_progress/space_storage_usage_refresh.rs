use super::{SyncProgressCoordinator, SyncProgressTransportProvider};
use crate::AsyncMembershipReconciliationTransport;
use facets_runtime_foundation::SpaceSyncStep;

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub(crate) async fn observe_space_storage_usage<P: SyncProgressTransportProvider>(
        &self,
        provider: &P,
        membership: &crate::SpaceSyncGrant,
        now_unix_ms: u64,
        pass_deadline: tokio::time::Instant,
    ) -> Option<SpaceSyncStep> {
        match self
            .runtime
            .host
            .space_storage_usage_refresh_due(membership)
        {
            Ok(true) => {}
            Ok(false) => return None,
            Err(error) => return Some(self.space_storage_usage_store_failed(&error)),
        }
        if tokio::time::Instant::now() >= pass_deadline {
            return Some(SpaceSyncStep::Progressed { follow_up: true });
        }
        let Ok(mut provided) = provider.product_transport() else {
            return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
        };
        let usage = match provided
            .transport
            .space_storage_usage_async(&membership.scope_id)
            .await
        {
            Ok(usage) => usage,
            Err(error) => {
                crate::runtime_capabilities::RuntimeSyncProgressReportingAccess::record_runtime_operation_error(
                    &self.runtime,
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::SPACE_STORAGE_USAGE,
                        &error,
                    ),
                );
                return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
            }
        };
        Some(
            match self.runtime.host.record_space_storage_usage(
                &membership.space_id,
                &usage,
                now_unix_ms,
            ) {
                Ok(()) => SpaceSyncStep::Settled,
                Err(error) => self.space_storage_usage_store_failed(&error),
            },
        )
    }

    fn space_storage_usage_store_failed(
        &self,
        error: &crate::RuntimeStoreAccessError,
    ) -> SpaceSyncStep {
        crate::runtime_capabilities::RuntimeSyncProgressReportingAccess::record_runtime_operation_error(
            &self.runtime,
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "product-sync",
                crate::RuntimeDiagnosticStage::SPACE_STORAGE_USAGE,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            ),
        );
        SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
    }
}
