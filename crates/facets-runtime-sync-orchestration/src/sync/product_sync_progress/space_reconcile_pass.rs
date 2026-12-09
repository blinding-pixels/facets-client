use super::detached_sync_work::{DetachedSyncTask, DetachedSyncWork};
use super::space_reconcile::{SpaceReconcileReport, SpaceSyncStepKind, SpaceToReconcile};
use super::{
    stream, BTreeMap, BTreeSet, ConfiguredSyncProgressScopeSelection, Duration, StreamExt,
    SyncProgressBudget, SyncProgressCoordinator, SyncProgressTransportProvider,
    PRODUCT_SYNC_MAX_CONCURRENT_SCOPES,
};
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use facets_runtime_foundation::SpaceSyncStep;

pub trait SpaceReconcileSpawner {
    fn spawn_space_reconcile(
        &self,
        space: SpaceToReconcile,
        now_unix_ms: u64,
        pass_deadline: tokio::time::Instant,
    ) -> DetachedSyncTask<SpaceReconcileReport>;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AccountSyncWorkPlan {
    pub run_account_invite_obligations: Option<u64>,
    pub run_member_return: Option<u64>,
    pub run_recovery_notices: Option<u64>,
    pub run_member_profiles: Option<u64>,
    pub run_cloud_backups: Option<u64>,
    pub run_pending_join: bool,
    pub run_global_invite_uploads: bool,
}

impl AccountSyncWorkPlan {
    pub fn has_account_sync_work(&self) -> bool {
        self.run_account_invite_obligations.is_some()
            || self.run_member_return.is_some()
            || self.run_recovery_notices.is_some()
            || self.run_member_profiles.is_some()
            || self.run_cloud_backups.is_some()
            || self.run_pending_join
            || self.run_global_invite_uploads
    }

    pub fn merged_with(self, other: Self) -> Self {
        Self {
            run_account_invite_obligations: self
                .run_account_invite_obligations
                .max(other.run_account_invite_obligations),
            run_member_return: self.run_member_return.max(other.run_member_return),
            run_recovery_notices: self.run_recovery_notices.max(other.run_recovery_notices),
            run_member_profiles: self.run_member_profiles.max(other.run_member_profiles),
            run_cloud_backups: self.run_cloud_backups.max(other.run_cloud_backups),
            run_pending_join: self.run_pending_join || other.run_pending_join,
            run_global_invite_uploads: self.run_global_invite_uploads
                || other.run_global_invite_uploads,
        }
    }
}

#[derive(Debug, Default)]
pub struct AccountSyncWorkOutcome {
    pub ran_account_invite_obligations: bool,
    pub invite_obligations: facets_runtime_foundation::AccountInviteObligationsReport,
    pub unexpected_join_reason: Option<crate::RuntimeDiagnosticErrorClass>,
    pub steps: Vec<SpaceSyncStep>,
}

#[derive(Debug, Default)]
pub struct SyncProgressPassReport {
    pub spaces: Vec<SpaceReconcileReport>,
    pub follow_up_scheduled: bool,
    pub work_progressed: bool,
}

impl SyncProgressPassReport {
    fn merge_step(&mut self, step: &SpaceSyncStep) {
        if let SpaceSyncStep::Progressed { follow_up } = step {
            self.work_progressed = true;
            self.follow_up_scheduled |= follow_up;
        }
    }

    fn merge_space(&mut self, space: SpaceReconcileReport) {
        self.work_progressed |= space.progressed;
        self.follow_up_scheduled |= space.follow_up;
        self.spaces.push(space);
    }

    pub fn merge_account_sync_work(&mut self, outcome: &AccountSyncWorkOutcome) {
        for step in &outcome.steps {
            self.merge_step(step);
        }
    }

    pub fn global_retry(&self) -> bool {
        self.spaces.iter().any(|space| space.global_retry)
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub async fn reconcile_configured_pass_once<S: SpaceReconcileSpawner>(
        &self,
        scope_selection: ConfiguredSyncProgressScopeSelection,
        now_unix_ms: u64,
        spawner: &S,
        budget: SyncProgressBudget,
    ) -> SyncProgressPassReport {
        let scope_selection = self.remove_satisfied_push_hints(scope_selection);
        self.mark_exact_hints_due(&scope_selection, None, now_unix_ms);
        let pass_deadline = tokio::time::Instant::now() + budget.max_elapsed;
        let mut pass = SyncProgressPassReport::default();
        let cleanup = match self.runtime.host.retry_revoked_scope_plaintext_cleanup() {
            Ok(()) => SpaceSyncStep::Settled,
            Err(error) => {
                crate::runtime_capabilities::RuntimeSyncProgressReportingAccess::record_runtime_operation_error(
                    &self.runtime,
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::REVOKED_SCOPE_PLAINTEXT_CLEANUP,
                        error.diagnostic_class(),
                        true,
                    ),
                );
                SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
            }
        };
        self.store_account_step_states(
            &[(SpaceSyncStepKind::RevokedScopeCleanup, Some(cleanup))],
            now_unix_ms,
        );
        if self.runtime.host.account_over_device_limit() {
            self.store_account_step_states(
                &[(
                    SpaceSyncStepKind::DeviceLimit,
                    Some(SpaceSyncStep::Waiting(facets_sync::Wake::LocalChange)),
                )],
                now_unix_ms,
            );
            return pass;
        }
        let spaces = match self.spaces_to_reconcile(&scope_selection) {
            Ok(spaces) => spaces,
            Err(error) => {
                super::record_sync_progress_start_cause(
                    &self.runtime,
                    crate::RuntimeDiagnosticStage::ATTENTION_MEMBERSHIP_INVENTORY,
                    &error,
                );
                self.store_account_step_states(
                    &[(
                        SpaceSyncStepKind::SpaceInventory,
                        Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry)),
                    )],
                    now_unix_ms,
                );
                return pass;
            }
        };
        let in_flight = self.runtime.sync.space_reconciles_in_flight();
        let scope_selection = &scope_selection;
        let hinted_scopes = &scope_selection.hinted_scopes();
        let starts = &tokio::sync::Semaphore::new(PRODUCT_SYNC_MAX_CONCURRENT_SCOPES.max(1));
        let space_count = spaces.len().max(1);
        let reports = stream::iter(spaces)
            .map(|space| async move {
                let membership = space.membership.clone();
                let running_wait_deadline = if hinted_scopes
                    .as_ref()
                    .is_some_and(|hinted| hinted.contains(&membership.scope_id))
                {
                    pass_deadline
                } else {
                    tokio::time::Instant::now()
                };
                match in_flight
                    .await_detached_sync_work_until(&membership.scope_id, running_wait_deadline)
                    .await
                {
                    DetachedSyncWork::Running => {
                        return SpaceReconcileReport::for_space(&membership, true);
                    }
                    DetachedSyncWork::Finished(mut report) => {
                        self.mark_exact_hints_due(
                            scope_selection,
                            Some(&membership.scope_id),
                            now_unix_ms,
                        );
                        report.follow_up = true;
                        return report;
                    }
                    DetachedSyncWork::Idle => {}
                }
                let _start = starts.acquire().await;
                if tokio::time::Instant::now() >= pass_deadline {
                    return SpaceReconcileReport::for_space(&membership, false);
                }
                in_flight.start_detached_sync_work(
                    membership.scope_id.clone(),
                    spawner.spawn_space_reconcile(space, now_unix_ms, pass_deadline),
                );
                match in_flight
                    .await_detached_sync_work_until(&membership.scope_id, pass_deadline)
                    .await
                {
                    DetachedSyncWork::Finished(report) => report,
                    DetachedSyncWork::Running => SpaceReconcileReport::for_space(&membership, true),
                    DetachedSyncWork::Idle => SpaceReconcileReport::for_space(&membership, false),
                }
            })
            .buffer_unordered(space_count)
            .collect::<Vec<_>>()
            .await;
        if scope_selection.hinted_scopes().is_none() {
            self.retain_lane_attention(
                &reports
                    .iter()
                    .map(|report| report.scope_id.clone())
                    .collect::<BTreeSet<_>>(),
            );
        }
        for report in reports {
            self.store_space_step_states(&report, now_unix_ms);
            pass.merge_space(report);
        }
        pass
    }

    pub async fn reconcile_space_within_scoped_bound<P: SyncProgressTransportProvider>(
        &self,
        space: SpaceToReconcile,
        now_unix_ms: u64,
        provider: &P,
        pass_deadline: tokio::time::Instant,
    ) -> SpaceReconcileReport {
        let membership = space.membership.clone();
        match facets_clock_entropy::timeout(
            crate::SCOPED_SYNC_TIMEOUT,
            self.reconcile_space(space, now_unix_ms, provider, pass_deadline),
        )
        .await
        {
            Ok(report) => report,
            Err(facets_clock_entropy::Elapsed { .. }) => {
                super::record_sync_progress_fixed_cause(
                    &self.runtime,
                    crate::RuntimeDiagnosticStage::SYNC_ORDERED_PRODUCT_CYCLE_TIMEOUT,
                    crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                    true,
                );
                let mut report = SpaceReconcileReport::for_space(&membership, true);
                report.timed_out();
                report
            }
        }
    }

    pub async fn reconcile_account_relay_work<P: SyncProgressTransportProvider>(
        &self,
        now_unix_ms: u64,
        provider: &P,
        budget: SyncProgressBudget,
    ) -> Vec<SpaceSyncStep> {
        if self.runtime.host.account_over_device_limit() {
            return self
                .reconcile_device_limit_work(now_unix_ms, provider, budget)
                .await;
        }
        let identity_publication = self.drive_identity_assertion_publication(now_unix_ms);
        let closed_notice = self
            .deliver_global_control(
                GlobalControlDelivery::ScopeClosedNotice,
                now_unix_ms,
                provider,
                facets_runtime_foundation::RecoveryWallBudget::wall_budget(),
            )
            .await;
        let account_deletion = self
            .deliver_global_control(
                GlobalControlDelivery::AccountDeletion,
                now_unix_ms,
                provider,
                facets_runtime_foundation::RecoveryWallBudget::wall_budget(),
            )
            .await;
        let grantless_invite = self
            .runtime
            .host
            .upload_invite_without_active_space_grant(now_unix_ms, provider)
            .await;
        let space_directory = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::SpaceDirectory,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let quick_thoughts = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::QuickThoughts,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let notices = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::Notices,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let device_list = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::DeviceList,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let trust_decisions = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::TrustDecisions,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let account_invites = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::Invites,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let profile = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::Profile,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let account_billing = self
            .observe_account_billing(provider, now_unix_ms, budget.max_elapsed)
            .await;
        let steps = [
            (SpaceSyncStepKind::IdentityPublication, identity_publication),
            (SpaceSyncStepKind::ClosedNotice, closed_notice),
            (SpaceSyncStepKind::AccountDeletion, account_deletion),
            (SpaceSyncStepKind::GrantlessInvite, grantless_invite),
            (SpaceSyncStepKind::SpaceDirectory, space_directory),
            (SpaceSyncStepKind::QuickThoughts, quick_thoughts),
            (SpaceSyncStepKind::Notices, notices),
            (SpaceSyncStepKind::DeviceList, device_list),
            (SpaceSyncStepKind::TrustDecisions, trust_decisions),
            (SpaceSyncStepKind::AccountInvites, account_invites),
            (SpaceSyncStepKind::Profile, profile),
            (SpaceSyncStepKind::AccountBilling, account_billing),
        ];
        self.store_account_step_states(&steps, now_unix_ms);
        steps.into_iter().filter_map(|(_, step)| step).collect()
    }

    async fn reconcile_device_limit_work<P: SyncProgressTransportProvider>(
        &self,
        now_unix_ms: u64,
        provider: &P,
        budget: SyncProgressBudget,
    ) -> Vec<SpaceSyncStep> {
        let device_list = self
            .publish_account_sealed_record(
                facets_crypto::AccountSealedRecordKind::DeviceList,
                now_unix_ms,
                provider,
                budget.max_elapsed,
            )
            .await;
        let account_billing = self
            .observe_account_billing(provider, now_unix_ms, budget.max_elapsed)
            .await;
        let steps = [
            (SpaceSyncStepKind::DeviceList, device_list),
            (SpaceSyncStepKind::AccountBilling, account_billing),
            (
                SpaceSyncStepKind::DeviceLimit,
                Some(SpaceSyncStep::Waiting(facets_sync::Wake::LocalChange)),
            ),
        ];
        self.store_account_step_states(&steps, now_unix_ms);
        steps.into_iter().filter_map(|(_, step)| step).collect()
    }

    fn spaces_to_reconcile(
        &self,
        scope_selection: &ConfiguredSyncProgressScopeSelection,
    ) -> Result<Vec<SpaceToReconcile>, crate::RuntimeSyncStartError> {
        let mut document_lanes = BTreeMap::<facets_sync::SpaceId, SpaceSyncGrant>::new();
        for grant in self.runtime.locally_authorized_outer_route_space_grants() {
            match grant {
                Ok(grant) if super::configured_product_grant_is_document_lane(&grant) => {
                    document_lanes.insert(grant.space_id.clone(), grant);
                }
                Ok(_) => {}
                Err(error) => {
                    super::record_configured_product_grant_inventory_failure(&self.runtime, &error)
                }
            }
        }
        let hinted = scope_selection.hinted_scopes();
        let mut spaces = Vec::new();
        for (space_id, membership) in self.runtime.host.membership_lifecycle_spaces()? {
            let membership = match membership {
                Ok(membership) => membership,
                Err(error) => {
                    super::record_sync_progress_start_cause(
                        &self.runtime,
                        crate::RuntimeDiagnosticStage::ATTENTION_MEMBERSHIP_GRANT,
                        &error,
                    );
                    continue;
                }
            };
            if hinted
                .as_ref()
                .is_some_and(|hinted| !hinted.contains(&membership.scope_id))
            {
                continue;
            }
            spaces.push(SpaceToReconcile {
                document: document_lanes.remove(&space_id),
                membership,
            });
        }
        let order = self.runtime.sync.configured_product_full_sweep_scope_order(
            spaces
                .iter()
                .map(|space| space.membership.scope_id.clone())
                .collect(),
            spaces.len(),
        );
        spaces.sort_by_key(|space| {
            order
                .iter()
                .position(|scope_id| scope_id.as_str() == space.membership.scope_id.as_str())
                .unwrap_or(usize::MAX)
        });
        Ok(spaces)
    }

    pub(super) async fn deliver_global_control<P: SyncProgressTransportProvider>(
        &self,
        delivery: GlobalControlDelivery,
        now_unix_ms: u64,
        provider: &P,
        remaining: Duration,
    ) -> Option<SpaceSyncStep> {
        let (read_stage, submit_stage, timeout_stage) = delivery.stages();
        let pending = match delivery {
            GlobalControlDelivery::ScopeClosedNotice => self
                .runtime
                .host
                .due_scope_closed_notice(now_unix_ms)
                .map(|notice| notice.map(|_| true)),
            GlobalControlDelivery::AccountDeletion => self
                .runtime
                .host
                .pending_account_deletion_relay_step(now_unix_ms)
                .map(|request| request.map(|(_, due)| due)),
        };
        match pending {
            Ok(Some(true)) => {}
            Ok(Some(false)) => return Some(SpaceSyncStep::Settled),
            Ok(None) if delivery == GlobalControlDelivery::AccountDeletion => {
                return self
                    .probe_account_deleted_elsewhere(now_unix_ms, provider, remaining)
                    .await;
            }
            Ok(None) => return None,
            Err(error) => {
                error.record_diagnostic(&self.runtime, read_stage);
                return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
            }
        }
        let provided = match provider.product_transport() {
            Ok(provided) => provided,
            Err(handoff) => {
                if delivery != GlobalControlDelivery::AccountDeletion {
                    return Some(SpaceSyncStep::Handoff(handoff));
                }
                let mut sessionless = match provider.sessionless_control_transport() {
                    Ok(Some(sessionless)) => sessionless,
                    Ok(None) => return Some(SpaceSyncStep::Handoff(handoff)),
                    Err(error) => {
                        self.record_sessionless_transport_unavailable(error, submit_stage);
                        return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
                    }
                };
                let outcome = facets_clock_entropy::timeout(
                    remaining,
                    self.drain_global_control(delivery, &mut sessionless, now_unix_ms),
                )
                .await;
                return Some(self.global_control_step(outcome, submit_stage, timeout_stage));
            }
        };
        let mut transport = provided.transport;
        let outcome = match provided.cloud_session_fence {
            Some(fence) => {
                let mut fenced = crate::CloudSessionFencedTransport::new(
                    self.runtime.cloud_session_authority,
                    fence,
                    transport,
                );
                facets_clock_entropy::timeout(
                    remaining,
                    self.drain_global_control(delivery, &mut fenced, now_unix_ms),
                )
                .await
            }
            None => {
                facets_clock_entropy::timeout(
                    remaining,
                    self.drain_global_control(delivery, &mut transport, now_unix_ms),
                )
                .await
            }
        };
        Some(self.global_control_step(outcome, submit_stage, timeout_stage))
    }

    fn drive_identity_assertion_publication(&self, now_unix_ms: u64) -> Option<SpaceSyncStep> {
        let host = &self.runtime.host;
        facets_sync::run_blocking_in_place(|| {
            host.process_identity_assertion_publication(now_unix_ms)
        })
        .map(|_| SpaceSyncStep::Settled)
    }

    fn record_sessionless_transport_unavailable(
        &self,
        error: facets_sync::RelayClientError,
        stage: crate::RuntimeDiagnosticStage,
    ) {
        let failure_class = facets_sync::classify_relay_client_error(&error);
        facets_runtime_foundation::NoticeDeliveryError::Submit {
            error,
            failure_class,
        }
        .record_diagnostic(&self.runtime, stage);
    }

    fn global_control_step(
        &self,
        outcome: Result<
            Result<bool, facets_runtime_foundation::NoticeDeliveryError>,
            facets_clock_entropy::Elapsed,
        >,
        submit_stage: crate::RuntimeDiagnosticStage,
        timeout_stage: crate::RuntimeDiagnosticStage,
    ) -> SpaceSyncStep {
        match outcome {
            Ok(Ok(_)) => SpaceSyncStep::Progressed { follow_up: true },
            Ok(Err(error)) => {
                error.record_diagnostic(&self.runtime, submit_stage);
                SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
            }
            Err(elapsed) => {
                self.record_global_control_timeout(elapsed, timeout_stage);
                SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
            }
        }
    }

    fn record_global_control_timeout(
        &self,
        _: facets_clock_entropy::Elapsed,
        timeout_stage: crate::RuntimeDiagnosticStage,
    ) {
        super::record_sync_progress_fixed_cause(
            &self.runtime,
            timeout_stage,
            crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
            true,
        );
    }

    async fn drain_global_control<T: crate::AsyncMembershipReconciliationTransport + ?Sized>(
        &self,
        delivery: GlobalControlDelivery,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<bool, facets_runtime_foundation::NoticeDeliveryError> {
        match delivery {
            GlobalControlDelivery::ScopeClosedNotice => {
                self.runtime
                    .host
                    .drain_scope_closed_notice_with_transport_async(transport, now_unix_ms)
                    .await
            }
            GlobalControlDelivery::AccountDeletion => {
                self.deliver_account_deletion(transport, now_unix_ms).await
            }
        }
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    async fn probe_account_deleted_elsewhere<P: SyncProgressTransportProvider>(
        &self,
        now_unix_ms: u64,
        provider: &P,
        remaining: Duration,
    ) -> Option<SpaceSyncStep> {
        use crate::AsyncMembershipReconciliationTransport as _;
        use facets_sync::relay::transport::account_deletion::{
            AccountDeletionRequest, AccountDeletionStep,
        };
        let host = &self.runtime.host;
        let (facets_account_id, due_at_unix_ms) = match host.account_deletion_probe_due() {
            Ok(Some(probe)) => probe,
            Ok(None) => return None,
            Err(error) => {
                error.record_diagnostic(
                    &self.runtime,
                    crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_READ,
                );
                return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
            }
        };
        if due_at_unix_ms > now_unix_ms {
            return Some(SpaceSyncStep::Settled);
        }
        let mut transport = match provider.sessionless_control_transport() {
            Ok(Some(transport)) => transport,
            Ok(None) => return None,
            Err(error) => {
                self.record_sessionless_transport_unavailable(
                    error,
                    crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_SUBMIT,
                );
                return Some(SpaceSyncStep::Waiting(facets_sync::Wake::Retry));
            }
        };
        let probe = async {
            let headers = host.account_deletion_control_plane_headers(&facets_account_id)?;
            let wire = AccountDeletionRequest {
                facets_account_id: facets_account_id.clone(),
                client_mutation_id: facets_crypto::generate_prefixed_id("account-deletion-status"),
                step: AccountDeletionStep::Status,
            };
            let outcome = transport
                .delete_account_async(&headers, &wire)
                .await
                .map_err(|error| transport.classify_reconciliation_error(&error));
            host.record_account_deletion_probe(&facets_account_id, outcome, now_unix_ms)
                .map(|()| true)
        };
        Some(self.global_control_step(
            facets_clock_entropy::timeout(remaining, probe).await,
            crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_SUBMIT,
            crate::RuntimeDiagnosticStage::ACCOUNT_DELETION_TIMEOUT,
        ))
    }

    async fn deliver_account_deletion<T: crate::AsyncMembershipReconciliationTransport + ?Sized>(
        &self,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<bool, facets_runtime_foundation::NoticeDeliveryError> {
        use facets_sync::relay::transport::account_deletion::{
            AccountDeletionOutcome, AccountDeletionRequest, AccountDeletionStep,
        };
        let host = &self.runtime.host;
        let Some((request, true)) = host.pending_account_deletion_relay_step(now_unix_ms)? else {
            return Ok(false);
        };
        if request.state == facets_store::AccountDeletionState::RelayDeleted {
            host.record_account_deletion_relay_outcome(
                &request,
                Ok(AccountDeletionOutcome::Deleted),
                now_unix_ms,
            )?;
            return Ok(true);
        }
        let headers = host.account_deletion_control_plane_headers(&request.facets_account_id)?;
        let status = AccountDeletionRequest {
            facets_account_id: request.facets_account_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
            step: AccountDeletionStep::Status,
        };
        let status = transport.delete_account_async(&headers, &status).await;
        if let Ok(outcome @ (AccountDeletionOutcome::Deleted | AccountDeletionOutcome::NoAccount)) =
            status
        {
            host.record_account_deletion_relay_outcome(&request, Ok(outcome), now_unix_ms)?;
            return Ok(true);
        }
        if request.state == facets_store::AccountDeletionState::Requested {
            let closed = match status {
                Ok(_) => {
                    self.close_solo_owned_spaces(transport, &headers, &request.facets_account_id)
                        .await
                }
                Err(error) => Err(error),
            };
            let closed = match closed {
                Ok(closed) => closed?,
                Err(error) => {
                    let failure_class = transport.classify_reconciliation_error(&error);
                    host.record_account_deletion_relay_outcome(
                        &request,
                        Err(failure_class.clone()),
                        now_unix_ms,
                    )?;
                    return Err(facets_runtime_foundation::NoticeDeliveryError::Submit {
                        error,
                        failure_class,
                    });
                }
            };
            if !closed {
                host.record_account_deletion_relay_outcome(
                    &request,
                    Ok(AccountDeletionOutcome::InOpenSpaces),
                    now_unix_ms,
                )?;
                return Ok(true);
            }
        }
        let wire = AccountDeletionRequest {
            facets_account_id: request.facets_account_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
            step: if request.state == facets_store::AccountDeletionState::Requested {
                AccountDeletionStep::Start
            } else {
                AccountDeletionStep::Delete
            },
        };
        match transport.delete_account_async(&headers, &wire).await {
            Ok(outcome) => {
                host.record_account_deletion_relay_outcome(&request, Ok(outcome), now_unix_ms)?;
                Ok(true)
            }
            Err(error) => {
                let failure_class = transport.classify_reconciliation_error(&error);
                host.record_account_deletion_relay_outcome(
                    &request,
                    Err(failure_class.clone()),
                    now_unix_ms,
                )?;
                Err(facets_runtime_foundation::NoticeDeliveryError::Submit {
                    error,
                    failure_class,
                })
            }
        }
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    async fn close_solo_owned_spaces<T: crate::AsyncMembershipReconciliationTransport + ?Sized>(
        &self,
        transport: &mut T,
        headers: &facets_sync::RelayControlPlaneHeaders,
        facets_account_id: &str,
    ) -> Result<
        Result<bool, facets_runtime_foundation::NoticeDeliveryError>,
        facets_sync::RelayClientError,
    > {
        use facets_sync::relay::transport::account_deletion::CloseSoloOwnedSpaceRequest;
        let host = &self.runtime.host;
        let listed = transport.solo_owned_spaces_async(headers).await?.spaces;
        let closures = match host.prepare_owned_space_closures(facets_account_id, &listed) {
            Ok(closures) => closures,
            Err(error) => return Ok(Err(error)),
        };
        let mut closed_scopes = Vec::new();
        for closure in &closures {
            if closure.closed {
                closed_scopes.push(closure.scope_id.as_str());
                continue;
            }
            let Ok(notice) = serde_json::from_slice(&closure.signed_closure_notice) else {
                continue;
            };
            match transport
                .close_solo_owned_space_async(headers, &CloseSoloOwnedSpaceRequest { notice })
                .await
            {
                Ok(response) if response.closed => {
                    if let Err(error) = host.mark_owned_space_closed(&closure.scope_id) {
                        return Ok(Err(error));
                    }
                    closed_scopes.push(closure.scope_id.as_str());
                }
                Ok(_) => {}
                Err(error) => {
                    if matches!(
                        transport.classify_reconciliation_error(&error),
                        facets_sync::RelayFailureClass::Retryable(_)
                    ) {
                        return Err(error);
                    }
                }
            }
        }
        Ok(Ok(listed.iter().all(|space| {
            closed_scopes.contains(&space.scope_id.as_str())
        })))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GlobalControlDelivery {
    ScopeClosedNotice,
    AccountDeletion,
}

impl GlobalControlDelivery {
    fn stages(
        self,
    ) -> (
        crate::RuntimeDiagnosticStage,
        crate::RuntimeDiagnosticStage,
        crate::RuntimeDiagnosticStage,
    ) {
        use crate::RuntimeDiagnosticStage as Stage;
        match self {
            Self::ScopeClosedNotice => (
                Stage::SCOPE_CLOSED_NOTICE_READ,
                Stage::SCOPE_CLOSED_NOTICE_SUBMIT,
                Stage::SCOPE_CLOSED_NOTICE_TIMEOUT,
            ),
            Self::AccountDeletion => (
                Stage::ACCOUNT_DELETION_READ,
                Stage::ACCOUNT_DELETION_SUBMIT,
                Stage::ACCOUNT_DELETION_TIMEOUT,
            ),
        }
    }
}
