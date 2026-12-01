use facets_sync::{AsyncRelayTransport, RelayClientError};

use crate::runtime_sync_cycle_error_to_sync_progress_handoff;
use crate::sync::product_sync_progress::SyncProgressExecutorHandoff;
use crate::sync::protocol_cycle::LaneExchangePlan;
use crate::sync::service_owner::ProductSyncCycleStart;
use crate::sync::service_owner::RuntimeSyncCycleKey;
use crate::sync::service_owner::SyncRuntime;
use crate::sync::service_owner::{ProductSyncCycleFailure, ProductSyncCycleOutcome};
use crate::RuntimeCloudSessionRequestFence;
use crate::RuntimeSyncConfig;
use crate::RuntimeSyncStartError;
use facets_runtime_foundation::RuntimeSyncCycleError;
use facets_runtime_foundation::RuntimeSyncCycleReport;

pub(crate) const PRODUCT_SYNC_MAX_DRAIN_BATCH_ENVELOPES: usize = 100;
pub(crate) const PRODUCT_SYNC_MAX_DRAIN_BATCH_BYTES: usize = facets_sync::RELAY_MAX_RESPONSE_BYTES;
mod service_drain_limit_contract {
    pub(crate) const PRODUCT_SYNC_MAX_CONSECUTIVE_DRAIN_BATCHES: usize = 3;
}
pub(crate) use service_drain_limit_contract::PRODUCT_SYNC_MAX_CONSECUTIVE_DRAIN_BATCHES;
pub const PRODUCT_SYNC_MAX_CONCURRENT_SCOPES: usize = 4;

#[derive(Debug)]
pub(crate) enum LaneExchangeOutcome {
    Skipped,
    Exchanged(RuntimeSyncCycleReport),
    AuthorityCatchupRequired(RuntimeSyncCycleReport),
    ScopeDenied(RuntimeSyncCycleError<RelayClientError>),
    Failed {
        error: RuntimeSyncCycleError<RelayClientError>,
        handoff: SyncProgressExecutorHandoff,
    },
}

struct RuntimeSyncServiceCycleGuard<'a> {
    sync: &'a SyncRuntime,
    generation: u64,
    active: bool,
}

impl<'a> RuntimeSyncServiceCycleGuard<'a> {
    fn new(sync: &'a SyncRuntime, generation: u64) -> Self {
        Self {
            sync,
            generation,
            active: true,
        }
    }

    fn finish(mut self, outcome: ProductSyncCycleOutcome<'_>) {
        self.sync
            .finish_product_service_cycle(self.generation, outcome);
        self.active = false;
    }

    fn discard_stale_cloud_result(mut self) {
        self.sync
            .discard_product_service_cycle_for_stale_cloud_session(self.generation);
        self.active = false;
    }
}

impl Drop for RuntimeSyncServiceCycleGuard<'_> {
    fn drop(&mut self) {
        if self.active {
            self.sync
                .abort_product_service_cycle_after_unwind(self.generation);
        }
    }
}

impl<H: crate::sync::CourierServiceRuntimeHost> crate::sync::RuntimeCourierService<'_, H> {
    pub(crate) async fn exchange_lane_with_relay_async<T>(
        &self,
        transport: &mut T,
        config: RuntimeSyncConfig,
        now_unix_ms: u64,
        plan: LaneExchangePlan,
        cloud_session_fence: Option<&RuntimeCloudSessionRequestFence>,
    ) -> LaneExchangeOutcome
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        if self.sync.product_service_is_stopped() {
            return LaneExchangeOutcome::Skipped;
        }
        let error = match self
            .run_lane_exchange_async(transport, config, now_unix_ms, plan, cloud_session_fence)
            .await
        {
            Ok(cycle) if cycle.replay.authority_catchup_required => {
                return LaneExchangeOutcome::AuthorityCatchupRequired(cycle)
            }
            Ok(cycle) => return LaneExchangeOutcome::Exchanged(cycle),
            Err(error) => error,
        };
        match runtime_sync_cycle_error_to_sync_progress_handoff(self, error.clone()) {
            SyncProgressExecutorHandoff::ScopeDenied => LaneExchangeOutcome::ScopeDenied(error),
            handoff => LaneExchangeOutcome::Failed { error, handoff },
        }
    }

    pub async fn run_lane_exchange_async<T>(
        &self,
        transport: &mut T,
        mut config: RuntimeSyncConfig,
        now_unix_ms: u64,
        plan: LaneExchangePlan,
        cloud_session_fence: Option<&RuntimeCloudSessionRequestFence>,
    ) -> Result<RuntimeSyncCycleReport, RuntimeSyncCycleError<RelayClientError>>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized,
    {
        clamp_product_sync_drain_config(&mut config);
        let generation = match self.begin_product_sync_cycle(&config) {
            Ok(ProductSyncCycleStart::Started { generation }) => generation,
            Ok(ProductSyncCycleStart::CoalescedReconnect) => {
                return Err(RuntimeSyncCycleError::Start(
                    RuntimeSyncStartError::ScopeSyncBusy,
                ))
            }
            Ok(ProductSyncCycleStart::DeferredByGate) => {
                return Err(RuntimeSyncCycleError::Start(
                    RuntimeSyncStartError::RuntimePaused,
                ))
            }
            Err(error) => return Err(RuntimeSyncCycleError::Start(error)),
        };
        let service_guard = RuntimeSyncServiceCycleGuard::new(self.sync, generation);
        let cycle = self
            .host
            .run_sync_cycle_for_service_generation_async(
                transport,
                config,
                now_unix_ms,
                generation,
                PRODUCT_SYNC_MAX_CONSECUTIVE_DRAIN_BATCHES,
                plan,
            )
            .await;
        let stale_cloud_result = cloud_session_fence.is_some_and(|fence| {
            self.host
                .ensure_cloud_session_request_fence_current(fence)
                .is_err()
        });
        if stale_cloud_result {
            service_guard.discard_stale_cloud_result();
            return cycle;
        }
        let handoff;
        let outcome = match &cycle {
            Ok(report) => ProductSyncCycleOutcome::for_completed_cycle(report, now_unix_ms),
            Err(error) => {
                handoff = facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::runtime_sync_cycle_error_sync_progress_handoff_and_cause(
                    error
                )
                .0;
                ProductSyncCycleOutcome::Failed(ProductSyncCycleFailure {
                    error,
                    handoff: &handoff,
                })
            }
        };
        service_guard.finish(outcome);
        cycle
    }

    fn begin_product_sync_cycle(
        &self,
        config: &RuntimeSyncConfig,
    ) -> Result<ProductSyncCycleStart, RuntimeSyncStartError> {
        let key = RuntimeSyncCycleKey::new(config.scope_id.clone(), config.stream_id.clone());
        if self.sync.product_service_is_stopped() {
            return Ok(ProductSyncCycleStart::DeferredByGate);
        }

        if let Err(error) = self.host.ensure_product_service_sync_can_start(config) {
            if let Some(retryable) = error.sync_progress_diagnostic_retryable() {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::SYNC_CONTEXT_UNAVAILABLE,
                        crate::runtime_sync_start_error_class(&error),
                        retryable,
                    ),
                );
            }
            let (handoff, _) = error.clone().sync_progress_executor_handoff_and_cause(
                crate::RuntimeDiagnosticStage::SYNC_CONTEXT_UNAVAILABLE,
            );
            self.sync
                .set_product_service_waiting_for_scope(&key, &error, &handoff);
            return Err(error);
        }

        Ok(self.sync.begin_product_service_cycle_after_gate(key))
    }
}

fn clamp_product_sync_drain_config(config: &mut RuntimeSyncConfig) {
    config.drain.batch_limit =
        if config.drain.batch_limit == facets_sync::DrainConfig::default().batch_limit {
            PRODUCT_SYNC_MAX_DRAIN_BATCH_ENVELOPES
        } else {
            config
                .drain
                .batch_limit
                .min(PRODUCT_SYNC_MAX_DRAIN_BATCH_ENVELOPES)
        };
    config.drain.max_serialized_payload_bytes = config
        .drain
        .max_serialized_payload_bytes
        .min(PRODUCT_SYNC_MAX_DRAIN_BATCH_BYTES);
}
