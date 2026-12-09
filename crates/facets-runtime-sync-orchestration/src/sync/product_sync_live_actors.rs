use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex, MutexGuard},
};

use facets_sync::{
    AsyncRelayLiveTransport, CompositeRelayClient, RelayClientConfig, RelayClientError,
    RelayLivePushMessage, RelayPushEvent, RelaySubscription,
};
use tokio::sync::Notify;

use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::RuntimeCloudRelayConfigError;
use crate::RuntimeCloudSessionRequestFence;
use crate::RuntimeLiveSyncDrain;
use crate::RuntimeLiveSyncError;
use crate::RuntimeLiveSyncWakeHint;
use crate::RuntimeSyncStartError;
use facets_runtime_foundation::RuntimeSyncCycleError;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct RuntimeSyncScopeKey {
    pub(super) scope_id: facets_sync::ScopeId,
    pub(super) stream_id: String,
}

impl RuntimeSyncScopeKey {
    pub(super) fn new(scope_id: facets_sync::ScopeId, stream_id: impl Into<String>) -> Self {
        Self {
            scope_id,
            stream_id: stream_id.into(),
        }
    }

    pub(super) fn subscription(&self) -> RelaySubscription {
        RelaySubscription::new(self.scope_id.clone(), self.stream_id.clone())
    }
}

fn live_subscription_admission_key(
    grant: &SpaceSyncGrant,
) -> (String, String, u64, String, String, u64) {
    (
        grant.space_id.to_string(),
        grant.scope_id.to_string(),
        grant.accepted_epoch,
        grant.participant_id.clone(),
        grant.device_id.clone(),
        grant.grant_epoch,
    )
}

fn record_live_scope_subscription_started(
    runtime: &crate::sync::RuntimeCourierService<'_, impl crate::sync::CourierServiceRuntimeHost>,
    session: &RuntimeLiveSyncSession,
    key: RuntimeSyncScopeKey,
) {
    let changed = session
        .scopes
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .insert(key);
    if changed {
        runtime.diagnostics.record_runtime_operation_transition(
            crate::RuntimeOperationTransitionDiagnostic {
                operation: "live-sync",
                stage: crate::RuntimeDiagnosticStage::SCOPE_SUBSCRIBED,
                status: "started",
                scope_kind: "sync-scope",
                grant_epoch: None,
                accepted_epoch: None,
                base_epoch: None,
                target_epoch: None,
                relay_head_sequence: None,
                accepted_cursor_sequence: None,
                detail: None,
            },
        );
    }
}

fn record_live_scope_subscription_refused(
    runtime: &crate::sync::RuntimeCourierService<'_, impl crate::sync::CourierServiceRuntimeHost>,
) {
    runtime.diagnostics.record_runtime_operation_transition(
        crate::RuntimeOperationTransitionDiagnostic::stage(
            "live-sync",
            crate::RuntimeDiagnosticStage::SCOPE_SUBSCRIBED,
            "refused",
            "sync-scope",
        ),
    );
}

mod live_subscription_contract {
    use super::{AsyncRelayLiveTransport, RelayClientError};
    pub(crate) trait RuntimeLiveSubscriptionTransport:
        AsyncRelayLiveTransport<Error = RelayClientError> + Send
    {
    }
}
pub(crate) use live_subscription_contract::RuntimeLiveSubscriptionTransport;

impl<T> RuntimeLiveSubscriptionTransport for T where
    T: AsyncRelayLiveTransport<Error = RelayClientError> + Send + ?Sized
{
}

const PUSHED_DOCUMENT_ROWS_PER_LANE: usize = 100;

pub(crate) struct RuntimeLiveSyncSession {
    pub(super) transport: Mutex<Option<Box<dyn RuntimeLiveSubscriptionTransport>>>,
    transport_available: Notify,
    last_push_unix_ms_by_stream: Mutex<BTreeMap<RuntimeSyncScopeKey, u64>>,
    pushed_document_rows:
        Mutex<BTreeMap<RuntimeSyncScopeKey, BTreeMap<u64, facets_sync::SyncEnvelope>>>,
    pub(super) scopes: Mutex<BTreeSet<RuntimeSyncScopeKey>>,
    refused_scopes: Mutex<BTreeSet<RuntimeSyncScopeKey>>,
    cloud_session_fence: Option<RuntimeCloudSessionRequestFence>,
    spawn_handle: Result<tokio::runtime::Handle, crate::RuntimeDiagnosticErrorClass>,
}

impl RuntimeLiveSyncSession {
    pub(crate) fn spawn_handle(
        &self,
        diagnostics: &crate::RuntimeDiagnosticsRecorder,
    ) -> Option<tokio::runtime::Handle> {
        match &self.spawn_handle {
            Ok(handle) => Some(handle.clone()),
            Err(cause) => {
                diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_LIVE_SPAWN_HANDLE,
                    *cause,
                    false,
                );
                None
            }
        }
    }

    fn retain_pushed_document_row(
        &self,
        key: &RuntimeSyncScopeKey,
        relay_sequence: u64,
        envelope: facets_sync::SyncEnvelope,
    ) {
        let mut pushed = self
            .pushed_document_rows
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let lane = pushed.entry(key.clone()).or_default();
        if lane.len() < PUSHED_DOCUMENT_ROWS_PER_LANE || lane.contains_key(&relay_sequence) {
            lane.insert(relay_sequence, envelope);
        }
    }

    fn take_contiguous_pushed_document_rows(
        &self,
        key: &RuntimeSyncScopeKey,
        after_relay_sequence: u64,
        limit: usize,
    ) -> facets_sync::ReplayResponse {
        let mut pushed = self
            .pushed_document_rows
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let mut response = facets_sync::ReplayResponse {
            envelopes: Vec::new(),
            relay_sequences: Vec::new(),
            has_more: true,
            after_row_identity: None,
        };
        let Some(lane) = pushed.get_mut(key) else {
            return response;
        };
        lane.retain(|relay_sequence, _| *relay_sequence > after_relay_sequence);
        let mut next = after_relay_sequence.saturating_add(1);
        while response.envelopes.len() < limit {
            let Some(envelope) = lane.remove(&next) else {
                break;
            };
            response.envelopes.push(envelope);
            response.relay_sequences.push(next);
            next = next.saturating_add(1);
        }
        if lane.is_empty() {
            pushed.remove(key);
        }
        response
    }

    fn contains_scope(&self, key: &RuntimeSyncScopeKey) -> bool {
        self.scopes
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .contains(key)
    }

    pub(crate) async fn checkout_transport(&self) -> RuntimeLiveTransportCheckout<'_> {
        loop {
            let available = self.transport_available.notified();
            if let Some(transport) = self
                .transport
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .take()
            {
                return RuntimeLiveTransportCheckout {
                    slot: &self.transport,
                    available: &self.transport_available,
                    transport: Some(transport),
                };
            }
            available.await;
        }
    }
}

pub(crate) struct RuntimeLiveTransportCheckout<'a> {
    slot: &'a Mutex<Option<Box<dyn RuntimeLiveSubscriptionTransport>>>,
    available: &'a Notify,
    transport: Option<Box<dyn RuntimeLiveSubscriptionTransport>>,
}

impl RuntimeLiveTransportCheckout<'_> {
    pub(crate) fn transport_mut(&mut self) -> &mut dyn RuntimeLiveSubscriptionTransport {
        self.transport
            .as_deref_mut()
            .expect("checked-out live transport must remain owned until return")
    }
}

impl Drop for RuntimeLiveTransportCheckout<'_> {
    fn drop(&mut self) {
        let Some(transport) = self.transport.take() else {
            return;
        };
        let mut slot = self.slot.lock().unwrap_or_else(|error| error.into_inner());
        assert!(slot.is_none(), "live transport may have only one owner");
        *slot = Some(transport);
        self.available.notify_one();
    }
}

struct RuntimeLiveDesiredScope {
    key: RuntimeSyncScopeKey,
}

#[derive(Clone)]
pub struct RuntimeLiveSyncActorHandle {
    pub(super) generation: u64,
    pub(super) session: Arc<RuntimeLiveSyncSession>,
}

impl RuntimeLiveSyncActorHandle {
    fn new(
        generation: u64,
        transport: Box<dyn RuntimeLiveSubscriptionTransport>,
        cloud_session_fence: Option<RuntimeCloudSessionRequestFence>,
    ) -> Self {
        Self {
            generation,
            session: Arc::new(RuntimeLiveSyncSession {
                transport: Mutex::new(Some(transport)),
                transport_available: Notify::new(),
                last_push_unix_ms_by_stream: Mutex::new(BTreeMap::new()),
                pushed_document_rows: Mutex::new(BTreeMap::new()),
                scopes: Mutex::new(BTreeSet::new()),
                refused_scopes: Mutex::new(BTreeSet::new()),
                cloud_session_fence,
                spawn_handle: tokio::runtime::Handle::try_current().map_err(|error| {
                    if error.is_missing_context() {
                        crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_TOKIO_CONTEXT_MISSING
                    } else {
                        crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_TOKIO_THREAD_LOCAL_DESTROYED
                    }
                }),
            }),
        }
    }
}

#[derive(Default)]
pub struct RuntimeLiveSyncSessionSlot {
    pub(crate) generation: u64,
    pub(crate) actor: Option<RuntimeLiveSyncActorHandle>,
}

#[derive(Clone)]
pub struct RuntimeLiveSyncGenerationFence {
    session_slot: Arc<Mutex<RuntimeLiveSyncSessionSlot>>,
    cloud_session_authority: Arc<crate::CloudSessionAuthority>,
    generation: u64,
}

impl RuntimeLiveSyncGenerationFence {
    pub(crate) fn ensure_current(&self) -> Result<(), RuntimeLiveSyncError> {
        let live_sync_session = self
            .session_slot
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let cloud_session_fence = match live_sync_session.actor.as_ref() {
            Some(actor)
                if live_sync_session.generation == self.generation
                    && actor.generation == self.generation =>
            {
                actor.session.cloud_session_fence.clone()
            }
            _ => return Err(RuntimeLiveSyncError::SessionNotConnected),
        };
        drop(live_sync_session);
        if let Some(fence) = cloud_session_fence.as_ref() {
            self.cloud_session_authority
                .ensure_request_fence_current(fence)
                .map_err(RuntimeLiveSyncError::CloudSession)?;
        }
        Ok(())
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> crate::sync::RuntimeCourierService<'a, H> {
    pub fn lock_live_sync_session(&self) -> MutexGuard<'a, RuntimeLiveSyncSessionSlot> {
        self.live_sync_session
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    pub fn live_sync_actor_handle(
        &self,
    ) -> Result<RuntimeLiveSyncActorHandle, RuntimeLiveSyncError> {
        self.lock_live_sync_session()
            .actor
            .clone()
            .ok_or(RuntimeLiveSyncError::SessionNotConnected)
    }

    pub fn live_sync_generation_fence(&self, generation: u64) -> RuntimeLiveSyncGenerationFence {
        RuntimeLiveSyncGenerationFence {
            session_slot: Arc::clone(self.live_sync_session),
            cloud_session_authority: Arc::clone(self.cloud_session_authority),
            generation,
        }
    }

    pub fn ensure_live_sync_generation_current(
        &self,
        generation: u64,
    ) -> Result<(), RuntimeLiveSyncError> {
        self.live_sync_generation_fence(generation).ensure_current()
    }

    async fn connect_live_sync_session_with_relay_config_and_fence_async(
        &self,
        relay_config: RelayClientConfig,
        cloud_session_fence: RuntimeCloudSessionRequestFence,
        now_unix_ms: u64,
    ) -> Result<(), RuntimeLiveSyncError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| RuntimeLiveSyncError::Cycle(RuntimeSyncCycleError::Start(error)))?;
        let mut transport = CompositeRelayClient::new(
            relay_config.clone(),
            self.host
                .configured_relay_http_client(relay_config)
                .map_err(RuntimeLiveSyncError::RelayConfig)?,
        );
        transport
            .connect_live_async()
            .await
            .map_err(RuntimeLiveSyncError::Transport)?;
        self.host
            .ensure_cloud_session_request_fence_current(&cloud_session_fence)
            .map_err(RuntimeLiveSyncError::CloudSession)?;
        self.install_live_sync_session_with_fence(Box::new(transport), Some(cloud_session_fence))?;
        if let Err(error) = self
            .reconcile_connected_live_sync_subscriptions_async(now_unix_ms)
            .await
        {
            let _ = self.disconnect_live_sync_session();
            return Err(error);
        }
        if let Err(error) = self.subscribe_live_sync_inbox_async().await {
            let _ = self.disconnect_live_sync_session();
            return Err(error);
        }
        Ok(())
    }

    pub async fn connect_configured_live_sync_session_with_activity_callback_async(
        &self,
        activity_callback: Option<facets_sync::RelayActivityCallback>,
        now_unix_ms: u64,
    ) -> Result<(), RuntimeLiveSyncError> {
        let configured = self
            .host
            .configured_cloud_relay_config_with_fence()
            .await
            .map_err(runtime_live_sync_error_from_cloud_relay_config_error)?;
        let relay_config = match activity_callback {
            Some(callback) => configured.relay_config.with_activity_callback(callback),
            None => configured.relay_config,
        };
        let result = self
            .connect_live_sync_session_with_relay_config_and_fence_async(
                relay_config,
                configured.cloud_session_fence.clone(),
                now_unix_ms,
            )
            .await;
        if result
            .as_ref()
            .err()
            .is_some_and(runtime_live_sync_error_is_auth_rejection)
        {
            self.host
                .clear_cloud_session_if_fence_current(&configured.cloud_session_fence);
        }
        result
    }

    pub fn configured_live_sync_session_connected(&self) -> bool {
        let actor = self.lock_live_sync_session().actor.clone();
        actor.is_some_and(|actor| {
            self.ensure_live_sync_generation_current(actor.generation)
                .is_ok()
        })
    }

    pub fn take_pushed_document_lane_page(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_relay_sequence: u64,
        limit: usize,
    ) -> Option<facets_sync::ReplayResponse> {
        let actor = self.lock_live_sync_session().actor.clone()?;
        self.ensure_live_sync_generation_current(actor.generation)
            .map_or_else(
                |error| {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::OUTBOX_PUBLISH,
                        crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_LIVE_PAGE_GENERATION,
                        error.source_cause_diagnostic_class(),
                        false,
                    );
                    None
                },
                Some,
            )?;
        let page = actor.session.take_contiguous_pushed_document_rows(
            &RuntimeSyncScopeKey::new(scope_id.clone(), stream_id.to_string()),
            after_relay_sequence,
            limit,
        );
        (!page.envelopes.is_empty()).then_some(page)
    }

    fn install_live_sync_session_with_fence(
        &self,
        transport: Box<dyn RuntimeLiveSubscriptionTransport>,
        cloud_session_fence: Option<RuntimeCloudSessionRequestFence>,
    ) -> Result<(), RuntimeLiveSyncError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| RuntimeLiveSyncError::Cycle(RuntimeSyncCycleError::Start(error)))?;
        let mut live_sync_session = self.lock_live_sync_session();
        live_sync_session.generation = live_sync_session.generation.saturating_add(1);
        let actor = RuntimeLiveSyncActorHandle::new(
            live_sync_session.generation,
            transport,
            cloud_session_fence,
        );
        let replaced = live_sync_session.actor.replace(actor);
        drop(live_sync_session);
        if let Some(replaced) = replaced {
            std::thread::spawn(move || drop(replaced));
        }
        Ok(())
    }

    pub fn disconnect_live_sync_session(&self) -> Result<(), RuntimeLiveSyncError> {
        let mut live_sync_session = self.lock_live_sync_session();
        live_sync_session.generation = live_sync_session.generation.saturating_add(1);
        let removed = live_sync_session.actor.take();
        drop(live_sync_session);
        if let Some(removed) = removed {
            std::thread::spawn(move || drop(removed));
        }
        Ok(())
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn subscribe_live_sync_inbox(&self) -> Result<(), RuntimeLiveSyncError> {
        facets_runtime_foundation::test_support::block_on_async(
            self.subscribe_live_sync_inbox_async(),
        )
    }

    pub async fn subscribe_live_sync_inbox_async(&self) -> Result<(), RuntimeLiveSyncError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| RuntimeLiveSyncError::Cycle(RuntimeSyncCycleError::Start(error)))?;
        let actor = self.live_sync_actor_handle()?;
        self.ensure_live_sync_generation_current(actor.generation)?;
        let mut transport = actor.session.checkout_transport().await;
        self.ensure_live_sync_generation_current(actor.generation)?;
        transport
            .transport_mut()
            .subscribe_inbox_async()
            .await
            .map_err(RuntimeLiveSyncError::Transport)?;
        self.ensure_live_sync_generation_current(actor.generation)?;
        Ok(())
    }

    pub fn live_sync_scope_is_subscribed(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> bool {
        let key = RuntimeSyncScopeKey::new(scope_id.clone(), stream_id);
        let Some(actor) = self.lock_live_sync_session().actor.clone() else {
            return false;
        };
        let subscribed = actor
            .session
            .scopes
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .contains(&key);
        self.ensure_live_sync_generation_current(actor.generation)
            .is_ok()
            && subscribed
    }

    async fn reconcile_connected_live_sync_subscriptions_async(
        &self,
        now_unix_ms: u64,
    ) -> Result<(), RuntimeLiveSyncError> {
        let actor = self.live_sync_actor_handle()?;
        let desired_scopes = self.desired_live_sync_scopes()?;
        self.ensure_live_sync_generation_current(actor.generation)?;
        let mut transport = actor.session.checkout_transport().await;
        self.reconcile_live_sync_subscriptions_impl(
            &actor.session,
            actor.generation,
            desired_scopes,
            transport.transport_mut(),
            now_unix_ms,
        )
        .await
        .map(|_| ())
    }

    async fn reconcile_live_sync_subscriptions_impl(
        &self,
        session: &RuntimeLiveSyncSession,
        generation: u64,
        desired_scopes: Vec<RuntimeLiveDesiredScope>,
        transport: &mut dyn RuntimeLiveSubscriptionTransport,
        now_unix_ms: u64,
    ) -> Result<Vec<RuntimeLiveSyncWakeHint>, RuntimeLiveSyncError> {
        let desired_keys: BTreeSet<_> = desired_scopes
            .iter()
            .map(|desired| desired.key.clone())
            .collect();
        let current_keys: Vec<_> = session
            .scopes
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .iter()
            .cloned()
            .collect();

        for key in current_keys {
            if desired_keys.contains(&key) {
                continue;
            }
            self.ensure_live_sync_generation_current(generation)?;
            transport
                .unsubscribe_async(key.subscription())
                .await
                .map_err(RuntimeLiveSyncError::Transport)?;
            self.ensure_live_sync_generation_current(generation)?;
            session
                .scopes
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .remove(&key);
        }

        let mut newly_subscribed = Vec::new();
        for desired in desired_scopes {
            self.ensure_live_sync_generation_current(generation)?;
            if session
                .scopes
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .contains(&desired.key)
            {
                continue;
            }
            let subscribe_result = transport.subscribe_async(desired.key.subscription()).await;
            self.ensure_live_sync_generation_current(generation)?;
            match subscribe_result {
                Ok(()) => {
                    let key = desired.key;
                    record_live_scope_subscription_started(self, session, key.clone());
                    newly_subscribed.push(RuntimeLiveSyncWakeHint {
                        scope_id: key.scope_id,
                        stream_id: key.stream_id,
                        kind: None,
                        epoch: None,
                        relay_sequence: None,
                    });
                }
                Err(error)
                    if facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::relay_refusal_requires_removed_member_catchup(&error) =>
                {
                    let first_refusal = session
                        .refused_scopes
                        .lock()
                        .unwrap_or_else(|error| error.into_inner())
                        .insert(desired.key.clone());
                    if first_refusal {
                        record_live_scope_subscription_refused(self);
                        self.request_refused_live_stream_pull(
                            &desired.key.scope_id,
                            &desired.key.stream_id,
                            now_unix_ms,
                        );
                    }
                }
                Err(error) => {
                    return Err(RuntimeLiveSyncError::Transport(error));
                }
            }
        }

        self.request_live_subscribed_stream_catch_up(&newly_subscribed, now_unix_ms);
        Ok(newly_subscribed)
    }

    pub async fn drain_live_sync_push_messages_async(
        &self,
        now_unix_ms: u64,
    ) -> Result<RuntimeLiveSyncDrain, RuntimeLiveSyncError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| RuntimeLiveSyncError::Cycle(RuntimeSyncCycleError::Start(error)))?;
        let actor = self.live_sync_actor_handle()?;
        let desired_scopes = self.desired_live_sync_scopes()?;
        self.ensure_live_sync_generation_current(actor.generation)?;
        let mut transport = actor.session.checkout_transport().await;
        let newly_subscribed = match self
            .reconcile_live_sync_subscriptions_impl(
                &actor.session,
                actor.generation,
                desired_scopes,
                transport.transport_mut(),
                now_unix_ms,
            )
            .await
        {
            Ok(scopes) => scopes,
            Err(error) => {
                drop(transport);
                return Err(error);
            }
        };

        let mut recognized = BTreeSet::new();
        let mut inbox_activity = false;
        loop {
            self.ensure_live_sync_generation_current(actor.generation)?;
            let message = transport
                .transport_mut()
                .try_next_live_push_message_async()
                .await
                .map_err(RuntimeLiveSyncError::Transport)?;
            self.ensure_live_sync_generation_current(actor.generation)?;
            let Some(message) = message else {
                break;
            };
            match message {
                RelayLivePushMessage::InboxWake => {
                    inbox_activity = true;
                }
                RelayLivePushMessage::WakeHint(event) => {
                    if let Some(key) = self.session_key_for_event(&actor.session, event.clone()) {
                        recognized.insert(RuntimeLiveSyncWakeHint {
                            scope_id: key.scope_id,
                            stream_id: key.stream_id,
                            kind: Some(event.kind),
                            epoch: event.epoch,
                            relay_sequence: event.relay_sequence,
                        });
                    }
                }
                RelayLivePushMessage::DocumentCommitted(event) => {
                    let key = RuntimeSyncScopeKey::new(
                        event.envelope.scope_id.clone(),
                        event.envelope.stream_id.clone(),
                    );
                    if actor.session.contains_scope(&key) {
                        actor.session.retain_pushed_document_row(
                            &key,
                            event.relay_sequence,
                            event.envelope,
                        );
                        recognized.insert(RuntimeLiveSyncWakeHint {
                            scope_id: key.scope_id,
                            stream_id: key.stream_id,
                            kind: Some(facets_sync::RelayPushEventKind::HeadUpdated),
                            epoch: None,
                            relay_sequence: None,
                        });
                    }
                }
            }
        }
        if let (false, Some(now)) = (
            recognized.is_empty(),
            facets_clock_entropy::positive_unix_time_ms(),
        ) {
            let mut last_push = actor
                .session
                .last_push_unix_ms_by_stream
                .lock()
                .unwrap_or_else(|error| error.into_inner());
            for hint in &recognized {
                last_push.insert(
                    RuntimeSyncScopeKey::new(hint.scope_id.clone(), hint.stream_id.clone()),
                    now,
                );
            }
        }
        Ok(RuntimeLiveSyncDrain {
            inbox_activity,
            newly_subscribed,
            wake_hints: recognized.into_iter().collect(),
        })
    }

    pub(super) fn session_key_for_event(
        &self,
        session: &RuntimeLiveSyncSession,
        event: RelayPushEvent,
    ) -> Option<RuntimeSyncScopeKey> {
        let key = RuntimeSyncScopeKey::new(event.scope_id, event.stream_id);
        session
            .scopes
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .contains(&key)
            .then_some(key)
    }

    fn desired_live_sync_scopes(
        &self,
    ) -> Result<Vec<RuntimeLiveDesiredScope>, RuntimeLiveSyncError> {
        let grants = match self.locally_authorized_space_grants() {
            Ok(grants) => grants,
            Err(RuntimeSyncStartError::LocalStoreNotOpen {
                state: LocalRuntimeState::Paused,
            }) => Vec::new(),
            Err(error) => {
                return Err(RuntimeLiveSyncError::Cycle(RuntimeSyncCycleError::Start(
                    error,
                )));
            }
        };
        let grants_with_structure_flag: Vec<(SpaceSyncGrant, bool)> = grants
            .into_iter()
            .map(|grant| {
                self.space_grant_is_space_structure_grant(&grant)
                    .map(|is_structure_grant| (grant, is_structure_grant))
            })
            .collect::<Result<_, _>>()?;
        let active_structure_grants: BTreeSet<_> = grants_with_structure_flag
            .iter()
            .filter(|(_, is_structure_grant)| *is_structure_grant)
            .map(|(grant, _)| live_subscription_admission_key(grant))
            .collect();
        let structure_scope_keys: BTreeSet<_> = grants_with_structure_flag
            .iter()
            .filter(|(_, is_structure_grant)| *is_structure_grant)
            .map(|(grant, _)| {
                RuntimeSyncScopeKey::new(grant.scope_id.as_str().into(), &grant.stream_id)
            })
            .collect();
        let mut desired = Vec::new();
        for (grant, is_structure_grant) in grants_with_structure_flag {
            if !is_structure_grant
                && !active_structure_grants.contains(&live_subscription_admission_key(&grant))
            {
                continue;
            }
            let mut keys = vec![RuntimeSyncScopeKey::new(
                grant.scope_id.as_str().into(),
                &grant.stream_id,
            )];
            if is_structure_grant {
                keys.extend(self.live_document_lane_key_for_structure_grant(&grant)?);
            }
            for key in keys {
                if desired
                    .iter()
                    .any(|existing: &RuntimeLiveDesiredScope| existing.key == key)
                {
                    continue;
                }
                desired.push(RuntimeLiveDesiredScope { key });
            }
        }
        desired.sort_by_key(|scope| {
            (
                !structure_scope_keys.contains(&scope.key),
                scope.key.scope_id.clone(),
                scope.key.stream_id.clone(),
            )
        });
        Ok(desired)
    }

    fn live_document_lane_key_for_structure_grant(
        &self,
        structure_grant: &SpaceSyncGrant,
    ) -> Result<Option<RuntimeSyncScopeKey>, RuntimeLiveSyncError> {
        let lane_id = facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_id(&structure_grant.space_id);
        let document_grant = self
            .host
            .projected_document_lane_grant_for_sync_path(&structure_grant.scope_id, &lane_id)
            .map_err(|error| {
                RuntimeLiveSyncError::Cycle(RuntimeSyncCycleError::Start(error.into()))
            })?;
        Ok(document_grant.map(|grant| RuntimeSyncScopeKey::new(grant.scope_id, grant.stream_id)))
    }

    fn space_grant_is_space_structure_grant(
        &self,
        grant: &SpaceSyncGrant,
    ) -> Result<bool, RuntimeLiveSyncError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeLiveSyncError::Store)?;
        let snapshot = store
            .load_space_capability_snapshot(&grant.space_id)
            .map_err(RuntimeLiveSyncError::Store)?;
        Ok(snapshot.is_some_and(|snapshot| {
            snapshot.authority.sync_scope_id == grant.scope_id
                && snapshot.authority.sync_stream_id == grant.stream_id
        }))
    }
}

fn runtime_live_sync_error_from_cloud_relay_config_error(
    error: RuntimeCloudRelayConfigError,
) -> RuntimeLiveSyncError {
    match error {
        RuntimeCloudRelayConfigError::MissingRelayConfig => {
            RuntimeLiveSyncError::MissingRelayConfig
        }
        RuntimeCloudRelayConfigError::RelayConfig(error) => {
            RuntimeLiveSyncError::RelayConfig(error)
        }
        RuntimeCloudRelayConfigError::AccountVerification(error) => {
            RuntimeLiveSyncError::Cycle(RuntimeSyncCycleError::Start(error))
        }
        RuntimeCloudRelayConfigError::CloudSession(error) => {
            RuntimeLiveSyncError::CloudSession(error)
        }
    }
}

fn runtime_live_sync_error_is_auth_rejection(error: &RuntimeLiveSyncError) -> bool {
    match error {
        RuntimeLiveSyncError::RelayConfig(error) | RuntimeLiveSyncError::Transport(error) => {
            error.is_session_expired()
        }
        _ => false,
    }
}

impl RuntimeLiveSyncSessionSlot {
    pub fn retire_live_sync_generation(&mut self) -> Option<RuntimeLiveSyncActorHandle> {
        self.generation = self.generation.saturating_add(1);
        self.actor.take()
    }
}
