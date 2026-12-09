use super::publish_outbox::merge_drain_reports;
use super::run_blocking_sync_phase;
use super::space_document_lane_id;
use super::space_document_lane_space_id;
use super::sync_authority_from_store;
use super::validate_persisted_sync_keying_epoch_alignment;
use super::AsyncRelayTransport;
use super::DrainConfig;
use super::DrainError;
use super::DrainReport;
use super::ReplayApplicationReport;
use super::ReplayApplyError;
use super::RuntimeSyncAuthorityGrantSource;
use super::RuntimeSyncConfig;
use super::RuntimeSyncStartError;
use super::StoreError;
use super::SyncAuthorityState;
use super::SYNC_OUTBOX_COMPACTION_BATCH_SIZE;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use facets_runtime_foundation::RuntimeSyncCycleError;
use facets_runtime_foundation::RuntimeSyncCycleReport;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LaneExchangePlan {
    pub initialize_document_route: bool,
    pub send: bool,
}

impl LaneExchangePlan {
    pub const RECEIVE_AND_SEND: Self = Self {
        initialize_document_route: false,
        send: true,
    };
}

#[derive(Clone, Copy, Debug)]
struct RuntimeOrderedSyncCycleEntry {
    generation: u64,
    max_consecutive_drain_batches: usize,
    plan: LaneExchangePlan,
}

impl RuntimeOrderedSyncCycleEntry {
    fn service_generation(self) -> Option<u64> {
        Some(self.generation)
    }

    fn max_drain_batches(self) -> usize {
        self.max_consecutive_drain_batches.max(1)
    }
}

impl<H: crate::sync::OrderedLaneRuntimeHost> crate::sync::RuntimeOrderedLaneEngine<'_, H> {
    pub fn reconcile_sync_outbox_restart_state(&self) -> Result<u64, StoreError> {
        if self.authority.state()
            == crate::runtime_foundation::command_status::LocalRuntimeState::Locked
        {
            return Ok(0);
        }
        self.reconcile_sync_outbox_restart_state_after_unlock()
    }

    pub fn reconcile_sync_outbox_restart_state_after_unlock(&self) -> Result<u64, StoreError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: facets_store::StoreNumericField::SyncProtocolCycleRunOrderedCycleRuntimeOrderedLaneEngineReconcileSyncOutboxRestartStateAfterUnlockCheckClock, prior_cause: None })?;
        let reset = store
            .reset_sync_outbox_claims_for_owner(self.sync.outbox_claim_owner_id(), now_unix_ms)?;
        store.prune_settled_sync_outbox_rows(now_unix_ms, SYNC_OUTBOX_COMPACTION_BATCH_SIZE)?;
        Ok(reset)
    }

    pub async fn run_sync_cycle_for_service_generation_async<T>(
        &self,
        transport: &mut T,
        config: RuntimeSyncConfig,
        now_unix_ms: u64,
        generation: u64,
        max_consecutive_drain_batches: usize,
        plan: LaneExchangePlan,
    ) -> Result<RuntimeSyncCycleReport, RuntimeSyncCycleError<T::Error>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        self.run_ordered_sync_cycle_async(
            transport,
            config,
            now_unix_ms,
            RuntimeOrderedSyncCycleEntry {
                generation,
                max_consecutive_drain_batches,
                plan,
            },
        )
        .await
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the first Control publishes with the same coordinates as the lane exchange"
    )]
    async fn drain_single_scope_control_async<T>(
        &self,
        transport: &mut T,
        mut drain_config: DrainConfig,
        now_unix_ms: u64,
        authority: &SyncAuthorityState,
        generation: Option<u64>,
        live_generation: Option<u64>,
        authority_grant_source: RuntimeSyncAuthorityGrantSource,
    ) -> Result<Option<DrainReport>, RuntimeSyncCycleError<T::Error>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let first_control_awaits_delivery =
            run_blocking_sync_phase(|| -> Result<bool, RuntimeSyncCycleError<T::Error>> {
                let mut store = self
                    .store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                    .map_err(|error| {
                        RuntimeSyncCycleError::Drain(DrainError::Outbox(
                            facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                        ))
                    })?;
                store
                    .load_sync_outbox_stream_state(&authority.scope_id, &authority.stream_id)
                    .map(|stream_state| stream_state.first_control_awaits_delivery())
                    .map_err(|error| RuntimeSyncCycleError::Drain(DrainError::Outbox(error.into())))
            })?;
        if !first_control_awaits_delivery {
            return Ok(None);
        }

        drain_config.batch_limit = 1;
        let report = self
            .drain_sync_outbox_for_authority_generation_async(
                transport,
                drain_config,
                now_unix_ms,
                authority,
                generation,
                live_generation,
                authority_grant_source,
                None,
            )
            .await
            .map_err(RuntimeSyncCycleError::Drain)?;
        Ok(Some(report))
    }

    async fn run_ordered_sync_cycle_async<T>(
        &self,
        transport: &mut T,
        config: RuntimeSyncConfig,
        now_unix_ms: u64,
        entry: RuntimeOrderedSyncCycleEntry,
    ) -> Result<RuntimeSyncCycleReport, RuntimeSyncCycleError<T::Error>>
    where
        T: AsyncRelayTransport + ?Sized,
    {
        let authority = run_blocking_sync_phase(
            || -> Result<SyncAuthorityState, RuntimeSyncCycleError<T::Error>> {
                self.ensure_ordered_sync_cycle_can_continue(&config, entry)
                    .map_err(RuntimeSyncCycleError::Start)?;
                self.host
                    .ensure_local_store_open()
                    .map_err(RuntimeSyncStartError::from)
                    .map_err(RuntimeSyncCycleError::Start)?;
                let authority = self
                    .load_sync_authority_from_store(
                        &config.scope_id,
                        &config.stream_id,
                        Some(config.accepted_epoch),
                    )
                    .map_err(RuntimeSyncCycleError::Start)?;
                self.ensure_ordered_sync_cycle_authority(&authority)
                    .map_err(RuntimeSyncCycleError::Start)?;
                Ok(authority)
            },
        )?;

        let plan = entry.plan;
        let mut drain = DrainReport::default();
        let space_stopped = self
            .relay_history_space_stopped(&config.scope_id, &config.stream_id)
            .map_err(|error| RuntimeSyncCycleError::Replay(ReplayApplyError::Sink(error.into())))?;
        if !space_stopped {
            if let Some(control_drain) = self
                .drain_single_scope_control_async(
                    transport,
                    config.drain,
                    now_unix_ms,
                    &authority,
                    entry.service_generation(),
                    None,
                    RuntimeSyncAuthorityGrantSource::Persisted,
                )
                .await?
            {
                let replay_continuation_required = control_drain.claimed > 0;
                return Ok(RuntimeSyncCycleReport {
                    drain: control_drain,
                    replay: ReplayApplicationReport::default(),
                    replay_continuation_required,
                });
            }
        }
        if plan.initialize_document_route {
            self.establish_relay_history_generation_async(
                transport,
                &authority.scope_id,
                &space_document_lane_id(&authority.space_id),
                true,
                entry.service_generation(),
                None,
                None,
                facets_sync::RelayHeadAccess::Served,
            )
            .await
            .map_err(RuntimeSyncCycleError::Replay)?;
            return Ok(RuntimeSyncCycleReport {
                drain,
                replay: ReplayApplicationReport::default(),
                replay_continuation_required: true,
            });
        }
        if let Err(error) = self
            .establish_relay_history_generation_async(
                transport,
                &config.scope_id,
                &config.stream_id,
                false,
                entry.service_generation(),
                None,
                None,
                facets_sync::RelayHeadAccess::Served,
            )
            .await
        {
            return Err(self.note_relay_history_check(
                &config,
                now_unix_ms,
                RuntimeSyncCycleError::Replay(error),
            ));
        }
        self.ensure_space_relay_history_running(&config.scope_id, &config.stream_id)
            .map_err(|error| RuntimeSyncCycleError::Replay(ReplayApplyError::Sink(error)))?;
        run_blocking_sync_phase(|| -> Result<(), RuntimeSyncCycleError<T::Error>> {
            self.ensure_ordered_sync_cycle_can_continue(&config, entry)
                .map_err(RuntimeSyncCycleError::Start)
        })?;
        let native_outer_stream_id = run_blocking_sync_phase(|| {
            self.host
                .native_outer_stream_id_for_space(&authority.space_id)
                .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_CYCLE_RUN_ORDERED_SYNC_CYCLE_IN_SCOPE_ASYNC_OUTER_STREAM_LOOKUP_1, { self.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, &error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&error) }, false);
crate::RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::SpaceGrantMismatch,
                }
})
        })
        .map_err(ReplayApplyError::Sink)
        .map_err(RuntimeSyncCycleError::Replay)?;
        let native_lane_pass = config.stream_id == native_outer_stream_id;
        let replay_result = if native_lane_pass {
            self.replay_native_lane_for_generation_async(
                transport,
                config.replay_config(authority.clone()),
                &authority,
                entry.service_generation(),
                None,
                now_unix_ms,
                RuntimeSyncAuthorityGrantSource::Persisted,
            )
            .await
        } else if config.stream_id == space_document_lane_id(&authority.space_id) {
            self.host
                .replay_document_lane_for_generation_async(
                    transport,
                    config.replay_config(authority.clone()),
                    &authority,
                    entry.service_generation(),
                    None,
                    RuntimeSyncAuthorityGrantSource::Persisted,
                    None,
                )
                .await
        } else {
            Err(ReplayApplyError::Sink(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                }
                .into(),
            ))
        };
        let replay = match replay_result {
            Ok(report) => report,
            Err(error) => {
                return Err(self.note_relay_history_check(
                    &config,
                    now_unix_ms,
                    RuntimeSyncCycleError::Replay(error),
                ));
            }
        };
        let replay_continuation_required =
            replay.pass_incomplete || (!replay.reached_relay_head && replay.relay_has_more);
        let document_lane_pass = config.stream_id == space_document_lane_id(&authority.space_id);
        if replay.authority_catchup_required
            || (replay_continuation_required && !document_lane_pass)
        {
            return Ok(RuntimeSyncCycleReport {
                drain,
                replay,
                replay_continuation_required,
            });
        }

        run_blocking_sync_phase(|| -> Result<(), RuntimeSyncCycleError<T::Error>> {
            self.ensure_ordered_sync_cycle_can_continue(&config, entry)
                .map_err(RuntimeSyncCycleError::Start)
        })?;
        if !plan.send {
            return Ok(RuntimeSyncCycleReport {
                drain,
                replay,
                replay_continuation_required,
            });
        }
        let lane_read_through_relay_head =
            (replay.reached_relay_head && !replay.pass_incomplete && replay.held == 0).then(|| {
                replay
                    .highest_accepted_cursor_sequence
                    .max(replay.highest_skipped_cursor_sequence)
                    .unwrap_or(0)
            });
        if lane_read_through_relay_head.is_some() {
            run_blocking_sync_phase(|| {
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .wake_sent_sync_outbox_rows_awaiting_lane_read_through(
                        &config.scope_id,
                        &config.stream_id,
                        now_unix_ms,
                    )
            })
            .map_err(|error| RuntimeSyncCycleError::Drain(DrainError::Outbox(error.into())))?;
        }
        for _ in 0..entry.max_drain_batches() {
            run_blocking_sync_phase(|| -> Result<(), RuntimeSyncCycleError<T::Error>> {
                self.ensure_ordered_sync_cycle_can_continue(&config, entry)
                    .map_err(RuntimeSyncCycleError::Start)
            })?;
            let batch = self
                .drain_sync_outbox_for_authority_generation_async(
                    transport,
                    config.drain,
                    now_unix_ms,
                    &authority,
                    entry.service_generation(),
                    None,
                    RuntimeSyncAuthorityGrantSource::Persisted,
                    lane_read_through_relay_head,
                )
                .await
                .map_err(RuntimeSyncCycleError::Drain)?;
            let claimed = batch.claimed;
            merge_drain_reports(&mut drain, batch);
            if claimed < config.drain.batch_limit || config.drain.batch_limit == 0 {
                break;
            }
        }
        Ok(RuntimeSyncCycleReport {
            drain,
            replay,
            replay_continuation_required,
        })
    }

    fn note_relay_history_check<E>(
        &self,
        config: &RuntimeSyncConfig,
        now_unix_ms: u64,
        error: RuntimeSyncCycleError<E>,
    ) -> RuntimeSyncCycleError<E> {
        if facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::runtime_sync_cycle_error_breaks_relay_history(&error) {
            let recorded = run_blocking_sync_phase(|| {
                self.store
                    .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                    .record_relay_history_stop(
                        &config.scope_id,
                        &config.stream_id,
                        facets_store::RelayHistoryStopKind::Behind,
                        now_unix_ms,
                    )
            });
            if let Err(store_error) = recorded {
                return RuntimeSyncCycleError::Replay(ReplayApplyError::Sink(store_error.into()));
            }
        }
        error
    }

    pub fn ensure_sync_generations_current(
        &self,
        generation: Option<u64>,
        live_generation: Option<u64>,
    ) -> Result<(), StoreError> {
        if generation.is_some_and(|generation| {
            !self
                .host
                .product_sync_service_generation_matches(generation)
        }) {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        if live_generation.is_some_and(|generation| {
            self.host
                .ensure_live_sync_generation_current(generation)
                .is_err()
        }) {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }

        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn save_sync_authority_state(
        &self,
        authority: facets_store::NewSyncAuthorityState,
    ) -> Result<facets_store::StoredSyncAuthorityState, StoreError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .save_sync_authority_state(authority)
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
            })
    }

    pub fn ensure_product_service_sync_can_start(
        &self,
        config: &RuntimeSyncConfig,
    ) -> Result<(), RuntimeSyncStartError> {
        self.host.ensure_product_service_sync_gates(
            &config.scope_id,
            &config.stream_id,
            config.accepted_epoch,
        )
    }

    fn ensure_ordered_sync_cycle_can_continue(
        &self,
        config: &RuntimeSyncConfig,
        entry: RuntimeOrderedSyncCycleEntry,
    ) -> Result<(), RuntimeSyncStartError> {
        if !self
            .host
            .product_sync_service_generation_matches(entry.generation)
        {
            return Err(RuntimeSyncStartError::RuntimePaused);
        }
        self.ensure_product_service_sync_can_start(config)
    }

    fn ensure_ordered_sync_cycle_authority(
        &self,
        authority: &SyncAuthorityState,
    ) -> Result<(), RuntimeSyncStartError> {
        if space_document_lane_space_id(&authority.stream_id).is_some() {
            self.host
                .validated_projected_document_lane_grant_for_authority(
                    authority,
                    facets_store::DocumentLaneEntitlement::ActiveMember,
                )?;
            return Ok(());
        }
        self.host
            .ensure_stream_authority_by_authority(
                authority,
                facets_runtime_foundation::StreamAuthorityCheck::PersistedRelay,
            )
            .map_err(facets_runtime_foundation::StreamAuthorityRefusal::into_start_error)
    }

    pub fn load_sync_authority_from_store(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<SyncAuthorityState, RuntimeSyncStartError> {
        let authority = self
            .load_sync_authority(scope_id, stream_id, None)
            .map_err(|error| match error {
                StoreError::InvalidAuthorityState { .. } => {
                    RuntimeSyncStartError::SyncAuthorityRequired
                }
                StoreError::InvalidKeyingStateCrypto(error) => {
                    self.diagnostics.record_runtime_local_failure(
                        "product-sync",
                        crate::RuntimeDiagnosticStage::KEYING_LOAD,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &error,
                        ),
                        false,
                    );
                    RuntimeSyncStartError::SyncKeyingStateMismatch
                }
                StoreError::InvalidKeyingState => RuntimeSyncStartError::SyncKeyingStateMismatch,
                _ => RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                },
            })?;
        if let Some(expected_epoch) = expected_epoch {
            if authority.accepted_epoch != expected_epoch {
                return Err(RuntimeSyncStartError::AcceptedEpochMismatch {
                    configured: expected_epoch,
                    authority: authority.accepted_epoch,
                });
            }
        }

        Ok(authority)
    }

    pub fn load_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
    ) -> Result<SyncAuthorityState, StoreError> {
        if space_document_lane_space_id(stream_id).is_some() {
            return self.load_document_lane_sync_authority(
                scope_id,
                stream_id,
                expected_epoch,
                facets_store::DocumentLaneEntitlement::ActiveMember,
            );
        }
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let stored = store
            .load_sync_authority_state(scope_id, stream_id)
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
            .ok_or(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            })?;
        let authority = sync_authority_from_store(stored).inspect_err(|error| {
            if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                    self.diagnostics
                        .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                }
            }
        })?;
        if expected_epoch.is_some_and(|expected_epoch| authority.accepted_epoch != expected_epoch) {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        validate_persisted_sync_keying_epoch_alignment(
            store.as_mut(),
            &authority.scope_id,
            &authority.stream_id,
            authority.accepted_epoch,
        )?;

        Ok(authority)
    }

    pub fn load_document_lane_sync_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        expected_epoch: Option<u64>,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<SyncAuthorityState, StoreError> {
        let gap = StoreError::DocumentLaneAuthorityGap;
        let space_id = space_document_lane_space_id(stream_id)
            .ok_or(gap(facets_store::DocumentLaneAuthorityGap::LaneMismatch))?;
        let (binding, _) = self.host.space_grant_authority_context().map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_DOCUMENT_LANE_BINDING_CONTEXT,
                crate::RuntimeDiagnosticErrorClass::sync_gate_source_cause_diagnostic_class(
                    &crate::SyncGateRefusal::from(error),
                ),
                false,
            );
            gap(facets_store::DocumentLaneAuthorityGap::AccountBindingUnavailable)
        })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let view = store
            .load_document_lane_authority_view(&binding.vault_id, &space_id)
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
            .ok_or(gap(
                facets_store::DocumentLaneAuthorityGap::SpaceAuthorityMissing,
            ))?;
        view.require_document_authority(entitlement)?;
        if view.scope_id != *scope_id || view.document_lane_id != stream_id {
            return Err(gap(facets_store::DocumentLaneAuthorityGap::LaneMismatch));
        }
        validate_persisted_sync_keying_epoch_alignment(
            store.as_mut(),
            &view.scope_id,
            &view.native_stream_id,
            view.native_epoch,
        )?;
        let mut authority = sync_authority_from_store(facets_store::StoredSyncAuthorityState {
            authority: view.native_authority,
            updated_at_unix_ms: 1,
        })
        .inspect_err(|error| {
            if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                    self.diagnostics
                        .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                }
            }
        })?;
        authority.stream_id = stream_id.to_string();
        if expected_epoch.is_some_and(|epoch| authority.accepted_epoch != epoch) {
            return Err(StoreError::InvalidAuthorityState {
                cause: facets_store::StoreSyncAuthorityCause::Direct,
            });
        }
        Ok(authority)
    }
}
