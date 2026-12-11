use super::{
    transient_retry_delay_ms, BTreeMap, BTreeSet, ConfiguredSyncProgressScopeSelection, Instant,
    RuntimeSyncConfig, SyncProgressCoordinator, SyncProgressPassReport,
    LANE_FULL_CHECK_ATTENTION_MS, MAX_IMMEDIATE_SYNC_CONTINUATIONS,
    SYNC_PROGRESS_RETRY_ATTENTION_MS,
};
use crate::sync::service_owner::RuntimeSyncCycleKey;
use facets_runtime_foundation::RuntimeSyncCycleReport;

#[derive(Debug, Default)]
pub(crate) struct SyncProgressReconstructibleAttention {
    lanes: BTreeMap<RuntimeSyncCycleKey, LaneAttention>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LaneAttention {
    pull_deadline_unix_ms: Option<u64>,
    pull_completed_unix_ms: Option<u64>,
    read_through_unix_ms: Option<u64>,
    read_requested_unix_ms: Option<u64>,
    post_subscription_pull_unix_ms: Option<u64>,
    waiting_replay_attempts: u32,
    document_dependency_catchup: Option<DocumentDependencyCatchup>,
}

impl LaneAttention {
    fn request_pull(&mut self, now_unix_ms: u64) {
        self.pull_deadline_unix_ms = Some(
            self.pull_deadline_unix_ms
                .map_or(now_unix_ms, |due| due.min(now_unix_ms)),
        );
        self.waiting_replay_attempts = 0;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DocumentDependencyCatchup {
    observed_through_relay_sequence: u64,
    requested_at: Instant,
    native_head_confirmed: bool,
}

const POST_SUBSCRIPTION_PULL_DELAY_MS: u64 = 1_500;

const ACCOUNT_STEP_SCOPE: &str = "account";

fn space_step_key(step: super::space_reconcile::SpaceSyncStepKind, scope: &str) -> String {
    format!("{step:?}/{scope}")
}

fn lane_wait_wake_key(scope_id: &facets_sync::ScopeId, stream_id: &str) -> String {
    format!("{}/{stream_id}", scope_id.as_str())
}

fn lane_key(scope_id: &facets_sync::ScopeId, stream_id: &str) -> RuntimeSyncCycleKey {
    RuntimeSyncCycleKey::new(scope_id.clone(), stream_id)
}

impl<H: crate::sync::CourierServiceRuntimeHost> crate::sync::RuntimeCourierService<'_, H> {
    fn invite_wait_store(
        &self,
    ) -> Result<
        impl std::ops::DerefMut<Target = Box<dyn crate::LocalRuntimeStore>> + '_,
        facets_store::StoreError,
    > {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
    }

    pub fn courier_save_invite_space_read_wait(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<(), facets_store::StoreError> {
        let mut store = self.invite_wait_store()?;
        let attempts = store
            .load_sync_step_retry(
                facets_store::SyncStepKind::InviteDiscovery,
                space_id.as_str(),
            )?
            .map_or(0, |retry| retry.attempt_count);
        let next_attempt_unix_ms = facets_sync::settle_attempt(
            facets_sync::AttemptReport::Waiting(facets_sync::Wait::Data(
                facets_sync::DataWait::InviteAheadOfLocalSpace,
            )),
            attempts,
            now_unix_ms,
        )
        .and_then(|settlement| settlement.next_attempt_unix_ms);
        store.save_sync_step_retry(
            facets_store::SyncStepKind::InviteDiscovery,
            space_id.as_str(),
            attempts.saturating_add(1),
            next_attempt_unix_ms,
        )
    }

    pub fn courier_next_invite_space_read_wait_unix_ms(
        &self,
        now_unix_ms: u64,
    ) -> Result<Option<u64>, facets_store::StoreError> {
        self.invite_wait_store()?.next_sync_step_retry_due_unix_ms(
            facets_store::SyncStepKind::InviteDiscovery,
            now_unix_ms,
        )
    }

    pub fn courier_clear_answered_invite_space_read_waits(
        &self,
        attempted_at_unix_ms: u64,
    ) -> Result<(), facets_store::StoreError> {
        self.invite_wait_store()?.clear_due_sync_step_retries(
            facets_store::SyncStepKind::InviteDiscovery,
            attempted_at_unix_ms,
        )
    }

    pub fn owe_account_checks(&self, now_unix_ms: u64) {
        self.with_lane_exchange_attempts(|store| {
            store.mark_account_checks_owed(&facets_store::AccountCheck::ALL)?;
            store.owe_invite_relay_package_uploads_awaiting_recipient(now_unix_ms)?;
            store.owe_cloud_backup_listing(
                now_unix_ms.saturating_sub(facets_store::CLOUD_BACKUP_STATUS_FRESHNESS_MS),
                true,
            )?;
            store.mark_account_records_owed(&facets_crypto::AccountSealedRecordKind::ALL)
        });
    }

    pub fn account_check_due(
        &self,
        check: facets_store::AccountCheck,
        now_unix_ms: u64,
    ) -> Option<u64> {
        let kind = facets_store::SyncStepKind::AccountCheck;
        self.with_lane_exchange_attempts(|store| {
            match store.sync_step_retry_waiting(kind, check.key(), now_unix_ms)? {
                true => Ok(None),
                false => Ok(store
                    .load_sync_step_retry(kind, check.key())?
                    .map(|retry| retry.owed_mark)),
            }
        })
        .flatten()
    }

    pub fn settle_account_check(
        &self,
        check: facets_store::AccountCheck,
        owed_mark: u64,
        retry: bool,
        now_unix_ms: u64,
    ) {
        let kind = facets_store::SyncStepKind::AccountCheck;
        let settled = self.with_lane_exchange_attempts(|store| {
            if !retry {
                return store
                    .settle_owed_sync_step(
                        kind,
                        check.key(),
                        owed_mark,
                        check
                            .repeats_every_ms()
                            .map(|every| now_unix_ms.saturating_add(every)),
                    )
                    .map(|_| ());
            }
            let attempts = store
                .load_sync_step_retry(kind, check.key())?
                .map_or(0, |retry| retry.attempt_count);
            let next_attempt_unix_ms = facets_sync::settle_attempt(
                facets_sync::AttemptReport::RelayUnreachable,
                attempts,
                now_unix_ms,
            )
            .and_then(|settlement| settlement.next_attempt_unix_ms);
            store.save_sync_step_retry(
                kind,
                check.key(),
                attempts.saturating_add(1),
                next_attempt_unix_ms,
            )
        });
        if settled.is_some() {
            self.diagnostics.record_runtime_operation_transition(
                crate::diagnostics::RuntimeOperationTransitionDiagnostic::stage(
                    "account-check",
                    match check {
                        facets_store::AccountCheck::MemberReturn => {
                            crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST
                        }
                        facets_store::AccountCheck::InviteInbox => {
                            crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY
                        }
                        facets_store::AccountCheck::RecoveryNotices => {
                            crate::RuntimeDiagnosticStage::NOTICE_SYNC
                        }
                        facets_store::AccountCheck::MemberProfiles => {
                            crate::RuntimeDiagnosticStage::MEMBER_PROFILE_FETCH
                        }
                        facets_store::AccountCheck::CloudBackups => {
                            crate::RuntimeDiagnosticStage::CLOUD_BACKUP_LISTING
                        }
                    },
                    if retry {
                        "kept-with-backoff"
                    } else {
                        "cleared"
                    },
                    "account",
                ),
            );
        }
    }

    pub fn request_every_lane_pull(&self, now_unix_ms: u64) {
        for lane in self
            .sync
            .sync_progress_reconstructible_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .lanes
            .values_mut()
        {
            lane.request_pull(now_unix_ms);
        }
    }

    pub fn request_lane_pulls<'a>(
        &self,
        lanes: impl IntoIterator<Item = (&'a facets_sync::ScopeId, &'a str)>,
        now_unix_ms: u64,
    ) {
        for (scope_id, stream_id) in lanes {
            self.update_lane_attention(scope_id, stream_id, |lane| {
                lane.request_pull(now_unix_ms);
            });
        }
    }

    pub(super) fn with_lane_exchange_attempts<T>(
        &self,
        read: impl FnOnce(&mut dyn crate::LocalRuntimeStore) -> Result<T, facets_store::StoreError>,
    ) -> Option<T> {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return None;
        };
        match read(store.as_mut()) {
            Ok(value) => Some(value),
            Err(error) => {
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::CANONICAL_DURABLE_WORK,
                    &error,
                );
                None
            }
        }
    }

    fn update_lane_attention<T>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        update: impl FnOnce(&mut LaneAttention) -> T,
    ) -> T {
        let mut attention = self
            .sync
            .sync_progress_reconstructible_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        update(
            attention
                .lanes
                .entry(lane_key(scope_id, stream_id))
                .or_default(),
        )
    }

    fn document_dependency_catchup(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Option<DocumentDependencyCatchup> {
        self.sync
            .sync_progress_reconstructible_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .lanes
            .get(&lane_key(scope_id, lane_id))
            .and_then(|lane| lane.document_dependency_catchup)
    }

    pub fn request_document_dependency_catchup(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        observed_through_relay_sequence: u64,
    ) {
        self.update_lane_attention(scope_id, lane_id, |lane| {
            let observed_through_relay_sequence = lane.document_dependency_catchup.map_or(
                observed_through_relay_sequence,
                |existing| {
                    existing
                        .observed_through_relay_sequence
                        .max(observed_through_relay_sequence)
                },
            );
            lane.document_dependency_catchup = Some(DocumentDependencyCatchup {
                observed_through_relay_sequence,
                requested_at: facets_clock_entropy::monotonic_now(),
                native_head_confirmed: false,
            });
        });
    }

    pub(crate) fn document_dependency_catchup_awaits_native(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> bool {
        self.document_dependency_catchup(scope_id, lane_id)
            .is_some_and(|catchup| !catchup.native_head_confirmed)
    }

    pub fn document_dependency_absence_confirmed_through(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
    ) -> Option<u64> {
        self.document_dependency_catchup(scope_id, lane_id)
            .filter(|catchup| catchup.native_head_confirmed)
            .map(|catchup| catchup.observed_through_relay_sequence)
    }

    pub fn confirm_document_dependency_catchup_after_native_head(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        native_replay_started_at: Instant,
    ) {
        if self
            .document_dependency_catchup(scope_id, lane_id)
            .is_none()
        {
            return;
        }
        self.update_lane_attention(scope_id, lane_id, |lane| {
            if let Some(catchup) = lane
                .document_dependency_catchup
                .as_mut()
                .filter(|catchup| catchup.requested_at <= native_replay_started_at)
            {
                catchup.native_head_confirmed = true;
                lane.request_pull(0);
            }
        });
    }

    pub(super) fn request_waiting_lane_pulls(
        &self,
        scope_id: &facets_sync::ScopeId,
        progressed_stream_id: &str,
        now_unix_ms: u64,
    ) -> Vec<String> {
        let mut woken = Vec::new();
        for (key, lane) in self
            .sync
            .sync_progress_reconstructible_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .lanes
            .iter_mut()
        {
            if key.scope_id() == scope_id
                && key.stream_id() != progressed_stream_id
                && (lane.waiting_replay_attempts > 0 || lane.document_dependency_catchup.is_some())
            {
                lane.request_pull(now_unix_ms);
                woken.push(key.stream_id().to_string());
            }
        }
        woken
    }

    pub fn settle_document_dependency_catchup_through_cursor(
        &self,
        scope_id: &facets_sync::ScopeId,
        lane_id: &str,
        accepted_cursor_sequence: u64,
    ) {
        if self
            .document_dependency_catchup(scope_id, lane_id)
            .is_none()
        {
            return;
        }
        self.update_lane_attention(scope_id, lane_id, |lane| {
            if lane.document_dependency_catchup.is_some_and(|catchup| {
                catchup.observed_through_relay_sequence <= accepted_cursor_sequence
            }) {
                lane.document_dependency_catchup = None;
            }
        });
    }

    pub(crate) fn lane_read_through_unix_ms(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Option<u64> {
        self.sync
            .sync_progress_reconstructible_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .lanes
            .get(&lane_key(scope_id, stream_id))
            .and_then(|lane| lane.read_through_unix_ms)
    }

    pub fn request_space_frozen_head_catch_up_pulls(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Vec<(facets_sync::ScopeId, String)> {
        let Ok(grant) = self.host.current_local_surface_grant(space_id) else {
            return Vec::new();
        };
        [
            grant.stream_id.clone(),
            facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_id(space_id),
        ]
        .into_iter()
        .filter(|stream_id| {
            let backing_off = self
                .with_lane_exchange_attempts(|store| {
                    store.load_sync_lane_next_exchange_attempt_unix_ms(&grant.scope_id, stream_id)
                })
                .flatten()
                .is_some_and(|next_attempt_unix_ms| next_attempt_unix_ms > now_unix_ms);
            !backing_off
                && self.update_lane_attention(&grant.scope_id, stream_id, |lane| {
                    let read_since_last_request = lane.read_requested_unix_ms.is_some_and(
                        |requested| {
                            lane.read_through_unix_ms
                                .is_some_and(|read_through| read_through >= requested)
                        },
                    );
                    if read_since_last_request {
                        return false;
                    }
                    lane.request_pull(now_unix_ms);
                    lane.read_requested_unix_ms = Some(now_unix_ms);
                    true
                })
        })
        .map(|stream_id| (grant.scope_id.clone(), stream_id))
        .collect()
    }

    pub(crate) fn request_live_subscribed_stream_catch_up(
        &self,
        subscribed: &[crate::RuntimeLiveSyncWakeHint],
        now_unix_ms: u64,
    ) {
        for hint in subscribed {
            self.update_lane_attention(&hint.scope_id, &hint.stream_id, |lane| {
                lane.request_pull(now_unix_ms);
                lane.post_subscription_pull_unix_ms =
                    Some(now_unix_ms.saturating_add(POST_SUBSCRIPTION_PULL_DELAY_MS));
            });
            self.with_lane_exchange_attempts(|store| {
                store.clear_sync_lane_exchange_attempts(&hint.scope_id, None)
            });
        }
    }

    pub(crate) fn request_refused_live_stream_pull(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        now_unix_ms: u64,
    ) {
        self.update_lane_attention(scope_id, stream_id, |lane| {
            lane.request_pull(now_unix_ms);
        });
        self.with_lane_exchange_attempts(|store| {
            store.clear_sync_lane_exchange_attempts(scope_id, None)
        });
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub(super) fn space_step_backing_off(
        &self,
        step: super::space_reconcile::SpaceSyncStepKind,
        scope_id: &facets_sync::ScopeId,
        now_unix_ms: u64,
    ) -> bool {
        self.runtime
            .with_lane_exchange_attempts(|store| {
                store.sync_step_retry_waiting(
                    facets_store::SyncStepKind::SpaceStep,
                    &space_step_key(step, scope_id.as_str()),
                    now_unix_ms,
                )
            })
            .unwrap_or(false)
    }

    pub(super) fn store_space_step_states(
        &self,
        report: &super::space_reconcile::SpaceReconcileReport,
        now_unix_ms: u64,
    ) {
        for wait in &report.waits {
            self.store_step_wait(
                wait.step,
                wait.wake,
                report.scope_id.as_str(),
                Some(&report.space_id),
                now_unix_ms,
            );
        }
        for step in &report.ran {
            if !report.waits.iter().any(|wait| wait.step == *step) {
                self.clear_space_step_retry(*step, report.scope_id.as_str());
            }
        }
        if report.completed {
            self.clear_space_step_retries_not_waiting(report);
        }
    }

    fn clear_space_step_retries_not_waiting(
        &self,
        report: &super::space_reconcile::SpaceReconcileReport,
    ) {
        let waiting = report
            .waits
            .iter()
            .map(|wait| space_step_key(wait.step, report.scope_id.as_str()))
            .collect::<BTreeSet<_>>();
        let suffix = format!("/{}", report.scope_id.as_str());
        self.runtime.with_lane_exchange_attempts(|store| {
            for key in store.list_sync_step_retry_keys(facets_store::SyncStepKind::SpaceStep)? {
                if key.ends_with(&suffix) && !waiting.contains(&key) {
                    store.clear_sync_step_retry(facets_store::SyncStepKind::SpaceStep, &key)?;
                }
            }
            Ok(())
        });
    }

    pub(super) fn store_account_step_states(
        &self,
        steps: &[(
            super::space_reconcile::SpaceSyncStepKind,
            Option<facets_runtime_foundation::SpaceSyncStep>,
        )],
        now_unix_ms: u64,
    ) {
        use facets_runtime_foundation::{SpaceSyncStep, SyncProgressExecutorHandoff};
        for (step, outcome) in steps {
            let wake = match outcome {
                Some(SpaceSyncStep::Waiting(wake)) => Some(*wake),
                Some(SpaceSyncStep::Handoff(
                    SyncProgressExecutorHandoff::ScopeRetry
                    | SyncProgressExecutorHandoff::GlobalRetry
                    | SyncProgressExecutorHandoff::ScopeDenied,
                )) => Some(facets_sync::Wake::Retry),
                _ => None,
            };
            match wake {
                Some(wake) => {
                    self.store_step_wait(*step, wake, ACCOUNT_STEP_SCOPE, None, now_unix_ms)
                }
                None if outcome.is_some() => self.clear_space_step_retry(*step, ACCOUNT_STEP_SCOPE),
                None => {}
            }
        }
    }

    fn store_step_wait(
        &self,
        step: super::space_reconcile::SpaceSyncStepKind,
        wake: facets_sync::Wake,
        scope: &str,
        space_id: Option<&facets_sync::SpaceId>,
        now_unix_ms: u64,
    ) {
        match wake {
            facets_sync::Wake::Retry => self.save_space_step_retry(step, scope, now_unix_ms),
            facets_sync::Wake::LaneRead => {
                if let Some(space_id) = space_id {
                    self.runtime
                        .host
                        .request_space_catch_up_read(space_id, now_unix_ms);
                }
                self.save_space_step_retry(step, scope, now_unix_ms);
            }
            facets_sync::Wake::AccountInbox => self.runtime.host.request_account_inbox_check(),
            facets_sync::Wake::LocalChange | facets_sync::Wake::RelayData => {}
        }
    }

    fn save_space_step_retry(
        &self,
        step: super::space_reconcile::SpaceSyncStepKind,
        scope: &str,
        now_unix_ms: u64,
    ) {
        let key = space_step_key(step, scope);
        self.runtime.with_lane_exchange_attempts(|store| {
            if store.sync_step_retry_waiting(
                facets_store::SyncStepKind::SpaceStep,
                &key,
                now_unix_ms,
            )? {
                return Ok(());
            }
            let attempts = store
                .load_sync_step_retry(facets_store::SyncStepKind::SpaceStep, &key)?
                .map_or(0, |retry| retry.attempt_count);
            let next_attempt_unix_ms = facets_sync::settle_attempt(
                facets_sync::AttemptReport::NotPrepared(facets_sync::RetryReason::LocalPreparation),
                attempts,
                now_unix_ms,
            )
            .and_then(|settlement| settlement.next_attempt_unix_ms);
            store.save_sync_step_retry(
                facets_store::SyncStepKind::SpaceStep,
                &key,
                attempts.saturating_add(1),
                next_attempt_unix_ms,
            )
        });
    }

    fn clear_space_step_retry(&self, step: super::space_reconcile::SpaceSyncStepKind, scope: &str) {
        let key = space_step_key(step, scope);
        self.runtime.with_lane_exchange_attempts(|store| {
            if store
                .load_sync_step_retry(facets_store::SyncStepKind::SpaceStep, &key)?
                .is_some()
            {
                store.clear_sync_step_retry(facets_store::SyncStepKind::SpaceStep, &key)?;
            }
            Ok(())
        });
    }

    fn stored_lane_next_exchange_attempt_unix_ms(
        &self,
        (scope_id, stream_id): (&facets_sync::ScopeId, &str),
        now_unix_ms: u64,
    ) -> Option<u64> {
        self.runtime
            .with_lane_exchange_attempts(|store| {
                store.load_sync_lane_next_exchange_attempt_unix_ms(scope_id, stream_id)
            })
            .unwrap_or_else(|| Some(now_unix_ms.saturating_add(SYNC_PROGRESS_RETRY_ATTENTION_MS)))
    }

    pub(super) fn lane_exchange_retry_unix_ms(
        &self,
        lane: (&facets_sync::ScopeId, &str),
        now_unix_ms: u64,
    ) -> Option<u64> {
        self.stored_lane_next_exchange_attempt_unix_ms(lane, now_unix_ms)
            .filter(|retry_at| *retry_at > now_unix_ms)
    }

    pub(super) fn clear_lane_exchange_attempts(
        &self,
        (scope_id, stream_id): (&facets_sync::ScopeId, &str),
    ) {
        self.runtime.with_lane_exchange_attempts(|store| {
            store.clear_sync_lane_exchange_attempts(scope_id, Some(stream_id))
        });
    }

    pub(super) fn settle_lane_exchange_attempt(
        &self,
        (scope_id, stream_id): (&facets_sync::ScopeId, &str),
        report: facets_sync::AttemptReport,
        relay_retry_after_ms: Option<u64>,
        now_unix_ms: u64,
    ) {
        self.runtime.with_lane_exchange_attempts(|store| {
            store.record_sync_lane_exchange_failure(
                scope_id,
                stream_id,
                report,
                relay_retry_after_ms,
                now_unix_ms,
            )
        });
    }

    pub fn periodic_pull_deadline(&self, config: &RuntimeSyncConfig, now_unix_ms: u64) -> u64 {
        let interval = LANE_FULL_CHECK_ATTENTION_MS;
        let wait_key = lane_wait_wake_key(&config.scope_id, &config.stream_id);
        let (exchange_retry, lane_wait) = self
            .runtime
            .with_lane_exchange_attempts(|store| {
                let retry = store.load_sync_lane_next_exchange_attempt_unix_ms(
                    &config.scope_id,
                    &config.stream_id,
                )?;
                let wait = store
                    .load_sync_step_retry(facets_store::SyncStepKind::LaneWait, &wait_key)?
                    .and_then(|wake| wake.next_attempt_unix_ms);
                Ok((retry, wait))
            })
            .unwrap_or((
                Some(now_unix_ms.saturating_add(SYNC_PROGRESS_RETRY_ATTENTION_MS)),
                None,
            ));
        self.runtime
            .sync
            .sync_progress_reconstructible_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .lanes
            .get(&lane_key(&config.scope_id, &config.stream_id))
            .and_then(|lane| {
                let adaptive = lane
                    .pull_completed_unix_ms
                    .map(|completed| completed.saturating_add(interval));
                let due = [
                    lane.pull_deadline_unix_ms,
                    adaptive,
                    lane.post_subscription_pull_unix_ms,
                    lane_wait,
                ]
                .into_iter()
                .flatten()
                .min();
                match (due, exchange_retry) {
                    (due, Some(retry_at)) => Some(due.unwrap_or(retry_at).max(retry_at)),
                    (due, None) => due,
                }
            })
            .unwrap_or(now_unix_ms)
    }

    pub fn set_periodic_pull_deadline(&self, config: &RuntimeSyncConfig, deadline_unix_ms: u64) {
        self.runtime
            .update_lane_attention(&config.scope_id, &config.stream_id, |lane| {
                lane.request_pull(deadline_unix_ms);
            });
    }

    pub(super) fn settle_lane_pull(
        &self,
        config: &RuntimeSyncConfig,
        cycle: &RuntimeSyncCycleReport,
        catch_up_waiting: bool,
        catch_up_pull_again: bool,
        now_unix_ms: u64,
    ) -> bool {
        let woken_peers = if cycle.replay.accepted > 0 {
            self.runtime.request_waiting_lane_pulls(
                &config.scope_id,
                &config.stream_id,
                now_unix_ms,
            )
        } else {
            Vec::new()
        };
        for stream_id in &woken_peers {
            self.save_lane_wait_wake(&config.scope_id, stream_id, now_unix_ms, now_unix_ms);
        }
        if catch_up_waiting {
            self.schedule_waiting_lane_replay(
                &config.scope_id,
                [config.stream_id.as_str()],
                now_unix_ms,
            );
            return !woken_peers.is_empty();
        }
        if catch_up_pull_again
            || cycle.replay_continuation_required
            || (cycle.replay.accepted > 0 && cycle.replay.rejected > 0)
        {
            self.set_periodic_pull_deadline(config, now_unix_ms);
            self.save_lane_wait_wake(
                &config.scope_id,
                &config.stream_id,
                now_unix_ms,
                now_unix_ms,
            );
            return true;
        }
        let deadline = now_unix_ms.saturating_add(LANE_FULL_CHECK_ATTENTION_MS);
        let read_through = !self.runtime.sync.lane_history_gap_pending(&config.scope_id);
        self.runtime
            .update_lane_attention(&config.scope_id, &config.stream_id, |lane| {
                lane.pull_completed_unix_ms = Some(now_unix_ms);
                if read_through {
                    lane.read_through_unix_ms = Some(now_unix_ms);
                }
                lane.pull_deadline_unix_ms = Some(deadline);
                lane.waiting_replay_attempts = 0;
                lane.post_subscription_pull_unix_ms = lane
                    .post_subscription_pull_unix_ms
                    .filter(|post_subscription| *post_subscription > now_unix_ms);
            });
        self.clear_lane_wait_wake(&config.scope_id, &config.stream_id);
        !woken_peers.is_empty()
    }

    pub(super) fn schedule_waiting_lane_replay<'s>(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_ids: impl IntoIterator<Item = &'s str>,
        now_unix_ms: u64,
    ) -> u64 {
        let stream_ids = stream_ids.into_iter().collect::<Vec<_>>();
        let shared_attempts = {
            let attention = self
                .runtime
                .sync
                .sync_progress_reconstructible_attention
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            stream_ids
                .iter()
                .filter_map(|stream_id| attention.lanes.get(&lane_key(scope_id, stream_id)))
                .map(|lane| lane.waiting_replay_attempts)
                .max()
                .unwrap_or(0)
        };
        let mut earliest = None::<u64>;
        for stream_id in stream_ids {
            let deadline = self
                .runtime
                .update_lane_attention(scope_id, stream_id, |lane| {
                    if let Some(existing) = lane.pull_deadline_unix_ms {
                        if (lane.waiting_replay_attempts == 0 && existing <= now_unix_ms)
                            || (lane.waiting_replay_attempts > 0 && existing > now_unix_ms)
                        {
                            return existing;
                        }
                    }
                    let next_attempts = lane
                        .waiting_replay_attempts
                        .max(shared_attempts)
                        .saturating_add(1);
                    lane.waiting_replay_attempts = next_attempts;
                    let retry_at = now_unix_ms
                        .saturating_add(transient_retry_delay_ms(next_attempts, now_unix_ms));
                    let due = if next_attempts == 1 {
                        lane.pull_deadline_unix_ms
                            .map_or(retry_at, |existing| existing.min(retry_at))
                    } else {
                        retry_at
                    };
                    lane.pull_deadline_unix_ms = Some(due);
                    due
                });
            self.save_lane_wait_wake(scope_id, stream_id, deadline, now_unix_ms);
            earliest = Some(earliest.map_or(deadline, |current| current.min(deadline)));
        }
        earliest.unwrap_or(now_unix_ms)
    }

    pub(super) fn clear_lane_wait_wake(&self, scope_id: &facets_sync::ScopeId, stream_id: &str) {
        let key = lane_wait_wake_key(scope_id, stream_id);
        self.runtime.with_lane_exchange_attempts(|store| {
            store.clear_sync_step_retry(facets_store::SyncStepKind::LaneWait, &key)?;
            store.clear_sync_step_retry(facets_store::SyncStepKind::LaneWait, scope_id.as_str())
        });
    }

    fn save_lane_wait_wake(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        wake_unix_ms: u64,
        now_unix_ms: u64,
    ) {
        let key = lane_wait_wake_key(scope_id, stream_id);
        self.runtime.with_lane_exchange_attempts(|store| {
            let pending = store
                .load_sync_step_retry(facets_store::SyncStepKind::LaneWait, &key)?
                .and_then(|wake| wake.next_attempt_unix_ms)
                .filter(|pending| *pending > now_unix_ms);
            if pending.is_some_and(|pending| pending <= wake_unix_ms) {
                return Ok(());
            }
            store.save_sync_step_retry(
                facets_store::SyncStepKind::LaneWait,
                &key,
                0,
                Some(wake_unix_ms),
            )
        });
    }

    pub(super) fn retain_lane_attention(&self, scope_ids: &BTreeSet<facets_sync::ScopeId>) {
        self.runtime
            .sync
            .sync_progress_reconstructible_attention
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .lanes
            .retain(|key, _| scope_ids.contains(key.scope_id()));
        self.runtime.with_lane_exchange_attempts(|store| {
            for key in store.list_sync_step_retry_keys(facets_store::SyncStepKind::LaneWait)? {
                let scope_id = key.split('/').next().unwrap_or(key.as_str());
                if !scope_ids.iter().any(|active| active.as_str() == scope_id) {
                    store.clear_sync_step_retry(facets_store::SyncStepKind::LaneWait, &key)?;
                }
            }
            Ok(())
        });
    }

    pub(super) fn remove_satisfied_push_hints(
        &self,
        mut selection: ConfiguredSyncProgressScopeSelection,
    ) -> ConfiguredSyncProgressScopeSelection {
        let (ConfiguredSyncProgressScopeSelection::LiveHintScopes(hints)
        | ConfiguredSyncProgressScopeSelection::DueScopes(hints)) = &mut selection
        else {
            return selection;
        };
        let Ok(mut store) = self
            .runtime
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.runtime
                    .diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                error
            })
        else {
            return selection;
        };
        hints.retain(|hint| {
            if !matches!(
                hint.kind,
                Some(facets_sync::RelayPushEventKind::HeadUpdated)
            ) {
                return true;
            }
            let (Some(epoch), Some(sequence)) = (hint.epoch, hint.relay_sequence) else {
                return true;
            };
            let authority = store.load_sync_authority_state(&hint.scope_id, &hint.stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.runtime.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } });
            let cursor = store.load_sync_accepted_cursor_sequence(&hint.scope_id, &hint.stream_id);
            !matches!((authority, cursor), (Ok(Some(authority)), Ok(Some(cursor)))
                if authority.authority.accepted_epoch == epoch && cursor >= sequence)
        });
        selection
    }

    pub(super) fn mark_exact_hints_due(
        &self,
        scope_selection: &ConfiguredSyncProgressScopeSelection,
        only_scope_id: Option<&facets_sync::ScopeId>,
        now_unix_ms: u64,
    ) {
        let (ConfiguredSyncProgressScopeSelection::LiveHintScopes(hints)
        | ConfiguredSyncProgressScopeSelection::DueScopes(hints)) = scope_selection
        else {
            return;
        };
        for hint in hints
            .iter()
            .filter(|hint| only_scope_id.is_none_or(|scope_id| hint.scope_id == *scope_id))
        {
            self.runtime
                .update_lane_attention(&hint.scope_id, &hint.stream_id, |lane| {
                    lane.request_pull(now_unix_ms);
                });
        }
    }

    pub fn product_sync_follow_up(
        &self,
        pass: &SyncProgressPassReport,
        account_invite_obligations: facets_runtime_foundation::AccountInviteObligationsReport,
    ) -> ProductSyncFollowUp {
        let follow_up = self
            .runtime
            .sync
            .update_product_sync_attention_state(|state| {
                state.choose_follow_up(
                    account_invite_obligations.durable_work_created,
                    pass.follow_up_scheduled,
                    pass.work_progressed,
                )
            });
        debug_assert!(
            crate::diagnostics::RUNTIME_SYNC_ATTENTION_SOURCES.contains(&follow_up.source)
        );
        debug_assert!(follow_up.immediate_continuation_reason.is_none_or(|value| {
            crate::diagnostics::RUNTIME_SYNC_IMMEDIATE_REASONS.contains(&value)
        }));
        follow_up
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProductSyncTransportOutcome {
    Available,
    Unavailable,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ProductSyncAttentionState {
    consecutive_continuations: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProductSyncFollowUp {
    pub source: &'static str,
    pub immediate_continuation_reason: Option<&'static str>,
}

impl ProductSyncAttentionState {
    fn choose_follow_up(
        &mut self,
        durable_work_created: bool,
        follow_up_scheduled: bool,
        work_progressed: bool,
    ) -> ProductSyncFollowUp {
        let follow_up = |source, immediate_continuation_reason| ProductSyncFollowUp {
            source,
            immediate_continuation_reason,
        };
        if durable_work_created {
            self.consecutive_continuations = 0;
            return follow_up("account-invite-obligation", Some("durable-work-created"));
        }
        if !follow_up_scheduled {
            self.consecutive_continuations = 0;
            return follow_up("none", None);
        }
        if work_progressed {
            self.consecutive_continuations = 0;
            return follow_up("pass-follow-up", Some("follow-up-scheduled"));
        }
        self.consecutive_continuations = self.consecutive_continuations.saturating_add(1);
        if self.consecutive_continuations <= MAX_IMMEDIATE_SYNC_CONTINUATIONS {
            return follow_up("pass-follow-up", Some("bounded-no-progress"));
        }
        follow_up("no-progress-backoff", None)
    }
}
