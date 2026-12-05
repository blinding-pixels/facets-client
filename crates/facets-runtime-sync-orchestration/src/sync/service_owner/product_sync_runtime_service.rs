use super::{track_service_state, RuntimeSyncCycleKey};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductSyncCycleStart {
    Started { generation: u64 },
    CoalescedReconnect,
    DeferredByGate,
}

pub struct SyncRuntime {
    outbox_claim_owner_id: String,
    product_service: track_service_state::ProductSyncService,
    configured_product_full_sweep_next_scope_id: std::sync::Mutex<Option<String>>,
    pub(crate) sync_progress_reconstructible_attention:
        std::sync::Mutex<crate::sync::product_sync_progress::SyncProgressReconstructibleAttention>,
    product_sync_attention:
        std::sync::Mutex<crate::sync::product_sync_progress::ProductSyncAttentionState>,
    relay_http_connection_pool: std::sync::Mutex<Option<facets_sync::HttpRelayConnectionPool>>,
    relay_blocking_http_client: std::sync::Mutex<Option<std::sync::Arc<reqwest::blocking::Client>>>,
    completed_invite_acknowledgement_cursor: std::sync::Mutex<Option<String>>,
    remote_change_pending_presentation: std::sync::atomic::AtomicBool,
    account_settings_pending_presentation: std::sync::atomic::AtomicBool,
    identity_publication_pending_presentation: std::sync::atomic::AtomicBool,
    account_deletion_probe_backoff: std::sync::Mutex<(u64, u64)>,
    join_publication_unavailable_scopes:
        std::sync::Mutex<std::collections::BTreeMap<facets_sync::ScopeId, u64>>,
    pruned_history_snapshots: std::sync::Mutex<
        std::collections::BTreeMap<
            facets_sync::ScopeId,
            facets_runtime_foundation::PrunedHistorySnapshot,
        >,
    >,
    lane_history_gaps: std::sync::Mutex<std::collections::BTreeSet<facets_sync::ScopeId>>,
    space_reconciles_in_flight: crate::sync::product_sync_progress::DetachedSyncTasks<
        facets_sync::ScopeId,
        crate::sync::product_sync_progress::SpaceReconcileReport,
    >,
    account_sync_work_in_flight: crate::sync::product_sync_progress::DetachedSyncTasks<
        (),
        crate::sync::product_sync_progress::AccountSyncWorkOutcome,
    >,
    account_sync_work_owed:
        std::sync::Mutex<crate::sync::product_sync_progress::AccountSyncWorkPlan>,
}

impl SyncRuntime {
    pub fn new(outbox_claim_owner_id: String) -> Self {
        Self {
            outbox_claim_owner_id,
            product_service: track_service_state::ProductSyncService::default(),
            configured_product_full_sweep_next_scope_id: std::sync::Mutex::new(None),
            sync_progress_reconstructible_attention: std::sync::Mutex::new(Default::default()),
            product_sync_attention: std::sync::Mutex::new(Default::default()),
            relay_http_connection_pool: std::sync::Mutex::new(None),
            relay_blocking_http_client: std::sync::Mutex::new(None),
            completed_invite_acknowledgement_cursor: std::sync::Mutex::new(None),
            remote_change_pending_presentation: std::sync::atomic::AtomicBool::new(false),
            account_settings_pending_presentation: std::sync::atomic::AtomicBool::new(false),
            identity_publication_pending_presentation: std::sync::atomic::AtomicBool::new(false),
            account_deletion_probe_backoff: std::sync::Mutex::new((0, 0)),
            join_publication_unavailable_scopes: std::sync::Mutex::new(
                std::collections::BTreeMap::new(),
            ),
            pruned_history_snapshots: std::sync::Mutex::new(std::collections::BTreeMap::new()),
            lane_history_gaps: std::sync::Mutex::new(std::collections::BTreeSet::new()),
            space_reconciles_in_flight: Default::default(),
            account_sync_work_in_flight: Default::default(),
            account_sync_work_owed: Default::default(),
        }
    }

    fn account_sync_work_owed(
        &self,
    ) -> std::sync::MutexGuard<'_, crate::sync::product_sync_progress::AccountSyncWorkPlan> {
        self.account_sync_work_owed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn owe_account_sync_work(
        &self,
        plan: crate::sync::product_sync_progress::AccountSyncWorkPlan,
    ) {
        let mut owed = self.account_sync_work_owed();
        *owed = owed.merged_with(plan);
    }

    pub fn account_sync_work_is_owed(&self) -> bool {
        self.account_sync_work_owed().has_account_sync_work()
    }

    pub fn take_owed_account_sync_work(
        &self,
    ) -> crate::sync::product_sync_progress::AccountSyncWorkPlan {
        std::mem::take(&mut *self.account_sync_work_owed())
    }

    pub fn space_reconciles_in_flight(
        &self,
    ) -> &crate::sync::product_sync_progress::DetachedSyncTasks<
        facets_sync::ScopeId,
        crate::sync::product_sync_progress::SpaceReconcileReport,
    > {
        &self.space_reconciles_in_flight
    }

    pub fn account_sync_work_in_flight(
        &self,
    ) -> &crate::sync::product_sync_progress::DetachedSyncTasks<
        (),
        crate::sync::product_sync_progress::AccountSyncWorkOutcome,
    > {
        &self.account_sync_work_in_flight
    }

    pub fn abort_detached_sync_work(&self) {
        self.space_reconciles_in_flight.abort_detached_sync_tasks();
        self.account_sync_work_in_flight.abort_detached_sync_tasks();
    }

    pub(crate) fn record_join_publication_unavailable(
        &self,
        scope_id: &facets_sync::ScopeId,
        unavailable_since_unix_ms: Option<u64>,
    ) {
        let mut scopes = self
            .join_publication_unavailable_scopes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match unavailable_since_unix_ms {
            Some(unavailable_since_unix_ms) => {
                scopes
                    .entry(scope_id.clone())
                    .or_insert(unavailable_since_unix_ms);
            }
            None => {
                scopes.remove(scope_id);
            }
        }
    }

    pub(crate) fn record_pruned_history_snapshot(
        &self,
        scope_id: &facets_sync::ScopeId,
        snapshot: facets_runtime_foundation::PrunedHistorySnapshot,
    ) {
        self.pruned_history_snapshots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(scope_id.clone(), snapshot);
    }

    pub fn pruned_history_snapshot(
        &self,
        scope_id: &facets_sync::ScopeId,
    ) -> Option<facets_runtime_foundation::PrunedHistorySnapshot> {
        self.pruned_history_snapshots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(scope_id)
            .copied()
    }

    pub fn record_lane_history_gap(&self, scope_id: &facets_sync::ScopeId) {
        self.lane_history_gaps
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(scope_id.clone());
    }

    pub(crate) fn lane_history_gap_pending(&self, scope_id: &facets_sync::ScopeId) -> bool {
        self.lane_history_gaps
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .contains(scope_id)
    }

    pub(crate) fn take_lane_history_gap(&self, scope_id: &facets_sync::ScopeId) -> bool {
        self.lane_history_gaps
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(scope_id)
    }

    pub(crate) fn join_publication_unavailable_scopes(&self) -> Vec<(facets_sync::ScopeId, u64)> {
        self.join_publication_unavailable_scopes
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .iter()
            .map(|(scope_id, since_unix_ms)| (scope_id.clone(), *since_unix_ms))
            .collect()
    }

    pub fn note_remote_change_pending_presentation(&self) {
        self.remote_change_pending_presentation
            .store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn take_remote_change_pending_presentation(&self) -> bool {
        self.remote_change_pending_presentation
            .swap(false, std::sync::atomic::Ordering::AcqRel)
    }

    pub fn note_account_settings_pending_presentation(&self) {
        self.account_settings_pending_presentation
            .store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn account_deletion_probe_backoff(&self) -> Option<(u64, u64)> {
        Some(
            *self
                .account_deletion_probe_backoff
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        )
    }

    pub fn set_account_deletion_probe_backoff(&self, attempts: u64, due_at_unix_ms: u64) {
        *self
            .account_deletion_probe_backoff
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = (attempts, due_at_unix_ms);
    }

    pub fn take_account_settings_pending_presentation(&self) -> bool {
        self.account_settings_pending_presentation
            .swap(false, std::sync::atomic::Ordering::AcqRel)
    }

    pub fn note_identity_publication_pending_presentation(&self) {
        self.identity_publication_pending_presentation
            .store(true, std::sync::atomic::Ordering::Release);
    }

    pub fn take_identity_publication_pending_presentation(&self) -> bool {
        self.identity_publication_pending_presentation
            .swap(false, std::sync::atomic::Ordering::AcqRel)
    }

    pub fn rotate_completed_invite_acknowledgements(
        &self,
        mut invite_ids: Vec<String>,
        limit: usize,
    ) -> Vec<String> {
        if invite_ids.is_empty() || limit == 0 {
            return Vec::new();
        }
        invite_ids.sort();
        let mut cursor = self
            .completed_invite_acknowledgement_cursor
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let start = cursor
            .as_ref()
            .and_then(|last| invite_ids.iter().position(|invite_id| invite_id > last))
            .unwrap_or(0);
        let selected = (0..invite_ids.len().min(limit))
            .map(|offset| invite_ids[(start + offset) % invite_ids.len()].clone())
            .collect::<Vec<_>>();
        *cursor = selected.last().cloned();
        selected
    }

    pub fn configured_relay_http_client_factory(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClientFactory, facets_sync::RelayClientError> {
        let mut pool = self
            .relay_http_connection_pool
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if pool.is_none() {
            *pool = Some(facets_sync::HttpRelayConnectionPool::new()?);
        }
        facets_sync::HttpRelayClientFactory::with_connection_pool(
            config,
            pool.as_ref()
                .expect("initialized relay HTTP pool must exist"),
        )
    }

    pub fn configured_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
    ) -> Result<facets_sync::HttpRelayClient, facets_sync::RelayClientError> {
        Ok(self.configured_relay_http_client_factory(config)?.client())
    }

    pub fn relay_blocking_http_client(
        &self,
    ) -> Result<std::sync::Arc<reqwest::blocking::Client>, facets_sync::RelayClientError> {
        let mut client = self
            .relay_blocking_http_client
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if client.is_none() {
            let built = facets_sync::run_blocking_in_place(|| {
                reqwest::blocking::Client::builder()
                    .default_headers(facets_sync::relay_client_default_headers())
                    .timeout(facets_sync::RelayClientConfig::DEFAULT_TIMEOUT)
                    .build()
            })
            .map_err(facets_sync::RelayClientError::from_reqwest_transport)?;
            *client = Some(std::sync::Arc::new(built));
        }
        Ok(std::sync::Arc::clone(client.as_ref().expect(
            "initialized blocking relay HTTP client must exist",
        )))
    }

    pub fn configured_invite_relay_http_client(
        &self,
        config: facets_sync::RelayClientConfig,
        jwks_fetch: std::sync::Arc<dyn crate::sync::InviteRelayJwksFetch>,
        diagnostics: std::sync::Arc<crate::RuntimeDiagnosticsRecorder>,
    ) -> Result<crate::HttpInvitePackageRelayClient, facets_sync::RelayClientError> {
        crate::HttpInvitePackageRelayClient::new(
            config,
            self.relay_blocking_http_client()?,
            jwks_fetch,
            diagnostics,
        )
    }

    pub(crate) fn update_product_sync_attention_state<T>(
        &self,
        update: impl FnOnce(&mut crate::sync::product_sync_progress::ProductSyncAttentionState) -> T,
    ) -> T {
        let mut guard = self
            .product_sync_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let mut state = *guard;
        let result = update(&mut state);
        *guard = state;
        result
    }

    pub fn outbox_claim_owner_id(&self) -> &str {
        &self.outbox_claim_owner_id
    }

    pub(crate) fn configured_product_full_sweep_scope_order(
        &self,
        mut scope_ids: Vec<facets_sync::ScopeId>,
        selection_limit: usize,
    ) -> Vec<String> {
        scope_ids.sort();
        scope_ids.dedup();
        let mut next_scope_id = self
            .configured_product_full_sweep_next_scope_id
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(index) = next_scope_id
            .as_ref()
            .and_then(|cursor| scope_ids.iter().position(|scope_id| scope_id == cursor))
        {
            scope_ids.rotate_left(index);
        }
        *next_scope_id = ((selection_limit > 0 && scope_ids.len() > 1)
            .then(|| scope_ids[1].clone()))
        .map(Into::into);
        scope_ids.into_iter().map(Into::into).collect()
    }

    pub(crate) fn product_service_status(&self) -> crate::RuntimeSyncServiceStatus {
        self.product_service.status()
    }

    pub(crate) fn product_service_authority_catchup_scopes(
        &self,
    ) -> Vec<(facets_sync::ScopeId, u64)> {
        self.product_service.authority_catchup_scopes()
    }

    pub fn forget_authority_catchup_for_scope(&self, scope_id: &facets_sync::ScopeId) {
        self.product_service
            .forget_authority_catchup_for_scope(scope_id);
    }

    pub(crate) fn record_product_service_unsent_work(
        &self,
        unsent_work: crate::RuntimeUnsentWorkCounts,
    ) {
        self.product_service.record_unsent_work(unsent_work);
    }

    pub(crate) fn stop_product_service(
        &self,
        reason: &'static str,
    ) -> crate::RuntimeSyncServiceStatus {
        self.product_service.stop(reason)
    }

    pub(crate) fn resume_product_service_after_cancelled_exit(
        &self,
        live_session_connected: bool,
    ) -> crate::RuntimeSyncServiceStatus {
        self.product_service
            .resume_after_cancelled_exit(live_session_connected)
    }

    pub(crate) fn product_service_generation_matches(&self, generation: u64) -> bool {
        self.product_service.generation_matches(generation)
    }

    pub(crate) fn record_product_service_waiting_for_relay(
        &self,
        reason: &'static str,
    ) -> crate::RuntimeSyncServiceStatus {
        self.product_service.record_waiting_for_relay(reason)
    }

    pub(crate) fn record_product_service_retrying(
        &self,
        reason: &'static str,
    ) -> crate::RuntimeSyncServiceStatus {
        self.product_service.record_retrying(reason)
    }

    pub(crate) fn settle_product_service_ready_pass(&self) -> crate::RuntimeSyncServiceStatus {
        self.product_service.settle_ready_pass()
    }

    pub fn product_service_is_stopped(&self) -> bool {
        self.product_service.is_stopped()
    }

    pub(crate) fn begin_product_service_cycle_after_gate(
        &self,
        key: RuntimeSyncCycleKey,
    ) -> ProductSyncCycleStart {
        self.product_service.begin_after_gate(key)
    }

    pub(crate) fn finish_product_service_cycle(
        &self,
        generation: u64,
        outcome: super::track_service_state::ProductSyncCycleOutcome<'_>,
    ) {
        self.product_service.finish(generation, outcome)
    }

    pub(crate) fn discard_product_service_cycle_for_stale_cloud_session(&self, generation: u64) {
        self.product_service.discard_stale_cloud_result(generation)
    }

    pub(crate) fn abort_product_service_cycle_after_unwind(&self, generation: u64) {
        self.product_service.abort_after_unwind(generation);
    }

    pub(crate) fn set_product_service_waiting_for_scope(
        &self,
        key: &RuntimeSyncCycleKey,
        error: &crate::RuntimeSyncStartError,
        handoff: &facets_runtime_foundation::SyncProgressExecutorHandoff,
    ) {
        self.product_service
            .set_waiting_for_scope(key, error, handoff);
    }

    pub fn record_existing_device_unlock_for_product_service(
        &self,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass> {
        self.product_service.record_existing_device_unlock()
    }
}
