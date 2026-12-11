use super::space_reconcile_facts::SpaceSyncFacts;
use super::{RuntimeSyncConfig, SyncProgressCoordinator, SyncProgressTransportProvider};
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::sync::membership_authority_catchup::{
    MembershipSyncProgressGrantFact, RequiredAuthorityCatchupOutcome,
};
use crate::sync::protocol_cycle::LaneExchangePlan;
use crate::sync::service_runner::LaneExchangeOutcome;
use facets_runtime_foundation::{
    DocumentLaneAdmissionPhase, ExpiredInviteSettlementOutcome, RecoveryWallBudget,
    RuntimeSyncCycleError, RuntimeSyncCycleReport, SpaceSyncStep, SyncProgressExecutorHandoff,
};
use facets_sync::RelayClientError;

pub struct SpaceToReconcile {
    pub membership: SpaceSyncGrant,
    pub document: Option<SpaceSyncGrant>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceSyncStepKind {
    SpaceFacts,
    RemovedMemberCatchUp,
    AuthorityCatchUp,
    MembershipCommitReupload,
    MembershipChange,
    InviteUpload,
    InviteAdmission,
    MemberReturnAdmission,
    InviteExpiry,
    PaidSpaceBilling,
    SpaceStorage,
    RevokedScopeCleanup,
    SpaceInventory,
    IdentityPublication,
    ClosedNotice,
    AccountDeletion,
    GrantlessInvite,
    SpaceDirectory,
    QuickThoughts,
    Notices,
    DeviceList,
    TrustDecisions,
    AccountInvites,
    Profile,
    AccountBilling,
    DeviceLimit,
    JoinBundleInstall,
    NativeLane,
    DocumentLane,
}

impl SpaceSyncStepKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::SpaceFacts => "space-facts",
            Self::RemovedMemberCatchUp => "removed-member-catch-up",
            Self::AuthorityCatchUp => "authority-catch-up",
            Self::MembershipCommitReupload => "membership-commit-reupload",
            Self::MembershipChange => "membership-change",
            Self::InviteUpload => "invite-upload",
            Self::InviteAdmission => "invite-admission",
            Self::MemberReturnAdmission => "member-return-admission",
            Self::InviteExpiry => "invite-expiry",
            Self::PaidSpaceBilling => "paid-space-billing",
            Self::SpaceStorage => "space-storage",
            Self::RevokedScopeCleanup => "revoked-scope-cleanup",
            Self::SpaceInventory => "space-inventory",
            Self::IdentityPublication => "identity-publication",
            Self::ClosedNotice => "closed-notice",
            Self::AccountDeletion => "account-deletion",
            Self::GrantlessInvite => "grantless-invite",
            Self::SpaceDirectory => "space-directory",
            Self::QuickThoughts => "quick-thoughts",
            Self::Notices => "notices",
            Self::DeviceList => "device-list",
            Self::TrustDecisions => "trust-decisions",
            Self::AccountInvites => "account-invites",
            Self::Profile => "profile",
            Self::AccountBilling => "account-billing",
            Self::DeviceLimit => "device-limit",
            Self::JoinBundleInstall => "join-bundle-install",
            Self::NativeLane => "native-lane",
            Self::DocumentLane => "document-lane",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpaceSyncWait {
    pub step: SpaceSyncStepKind,
    pub wake: facets_sync::Wake,
}

pub struct LaneExchangeReport {
    pub stream_id: String,
    pub cycle: Result<RuntimeSyncCycleReport, RuntimeSyncCycleError<RelayClientError>>,
}

impl std::fmt::Debug for LaneExchangeReport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("LaneExchangeReport")
            .field("stream", &"redacted")
            .field("cycle", &self.cycle)
            .finish()
    }
}

pub struct SpaceReconcileReport {
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub waits: Vec<SpaceSyncWait>,
    pub lanes: Vec<LaneExchangeReport>,
    pub progressed: bool,
    pub follow_up: bool,
    pub removed: bool,
    pub global_retry: bool,
    pub ran: Vec<SpaceSyncStepKind>,
    pub progressed_steps: Vec<SpaceSyncStepKind>,
    pub completed: bool,
}

impl std::fmt::Debug for SpaceReconcileReport {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpaceReconcileReport")
            .field("space", &"redacted")
            .field("waits", &self.waits)
            .field("lanes", &self.lanes)
            .field("progressed", &self.progressed)
            .field("follow_up", &self.follow_up)
            .field("removed", &self.removed)
            .field("global_retry", &self.global_retry)
            .field("ran", &self.ran)
            .field("progressed_steps", &self.progressed_steps)
            .field("completed", &self.completed)
            .finish()
    }
}

impl SpaceReconcileReport {
    pub(super) fn for_space(grant: &SpaceSyncGrant, reached: bool) -> Self {
        Self {
            space_id: grant.space_id.clone(),
            scope_id: grant.scope_id.clone(),
            waits: Vec::new(),
            lanes: Vec::new(),
            progressed: false,
            follow_up: !reached,
            removed: false,
            global_retry: false,
            ran: Vec::new(),
            progressed_steps: Vec::new(),
            completed: false,
        }
    }

    fn wait_for_wake(&mut self, step: SpaceSyncStepKind, wake: facets_sync::Wake) {
        self.waits.push(SpaceSyncWait { step, wake });
    }

    fn continue_now(&mut self) {
        self.follow_up = true;
    }

    pub(super) fn timed_out(&mut self) {
        self.wait_for_wake(SpaceSyncStepKind::SpaceFacts, facets_sync::Wake::Retry);
    }

    fn waits_on(&self, step: SpaceSyncStepKind) -> bool {
        self.waits.iter().any(|wait| wait.step == step)
    }

    fn record_step(&mut self, step: SpaceSyncStepKind, outcome: SpaceSyncStep) {
        self.ran.push(step);
        match outcome {
            SpaceSyncStep::Progressed { follow_up } => {
                self.progressed = true;
                self.follow_up |= follow_up;
                self.progressed_steps.push(step);
            }
            SpaceSyncStep::Waiting(wake) => self.wait_for_wake(step, wake),
            SpaceSyncStep::Settled => {}
            SpaceSyncStep::Removed => self.removed = true,
            SpaceSyncStep::Handoff(handoff) => self.hand_off(step, handoff),
        }
    }

    fn hand_off(&mut self, step: SpaceSyncStepKind, handoff: SyncProgressExecutorHandoff) {
        self.ran.push(step);
        match handoff {
            SyncProgressExecutorHandoff::ReclassifyDurableState => {}
            SyncProgressExecutorHandoff::ScopeDenied | SyncProgressExecutorHandoff::ScopeRetry => {
                self.wait_for_wake(step, facets_sync::Wake::Retry)
            }
            SyncProgressExecutorHandoff::GlobalRetry => {
                self.wait_for_wake(step, facets_sync::Wake::Retry);
                self.global_retry = true;
            }
        }
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    pub async fn reconcile_space<P: SyncProgressTransportProvider>(
        &self,
        mut space: SpaceToReconcile,
        now_unix_ms: u64,
        provider: &P,
        pass_deadline: tokio::time::Instant,
    ) -> SpaceReconcileReport {
        let mut membership = RuntimeSyncConfig::for_space_grant(&space.membership);
        let mut report = SpaceReconcileReport::for_space(&space.membership, true);
        let Some(facts) = self.read_space_facts(&mut report, &membership, now_unix_ms) else {
            return report;
        };
        space.membership = facts.observed_grant.clone();
        membership = RuntimeSyncConfig::for_space_grant(&space.membership);

        match facts.grant {
            MembershipSyncProgressGrantFact::Removed => {
                report.removed = true;
                return report;
            }
            MembershipSyncProgressGrantFact::RemovalPending => {
                if self.space_step_backing_off(
                    SpaceSyncStepKind::RemovedMemberCatchUp,
                    &membership.scope_id,
                    now_unix_ms,
                ) {
                    report.wait_for_wake(
                        SpaceSyncStepKind::RemovedMemberCatchUp,
                        facets_sync::Wake::Retry,
                    );
                    return report;
                }
                let step = match provider.product_transport() {
                    Ok(mut provided) => {
                        self.runtime
                            .host
                            .catch_up_removed_member(
                                &mut provided.transport,
                                &membership,
                                now_unix_ms,
                            )
                            .await
                    }
                    Err(handoff) => SpaceSyncStep::Handoff(handoff),
                };
                report.record_step(SpaceSyncStepKind::RemovedMemberCatchUp, step);
                return report;
            }
            MembershipSyncProgressGrantFact::Active => {}
        }
        let epoch_at_start = self
            .runtime
            .host
            .load_sync_authority(&membership.scope_id, &membership.stream_id, None)
            .map(|authority| authority.accepted_epoch);
        if facts.authority_transition_pending {
            let step = match provider.product_transport() {
                Ok(mut provided) => {
                    self.runtime
                        .host
                        .advance_space_authority(&mut provided.transport, &membership, now_unix_ms)
                        .await
                }
                Err(handoff) => SpaceSyncStep::Handoff(handoff),
            };
            report.record_step(SpaceSyncStepKind::AuthorityCatchUp, step);
        }
        let space_stopped = match crate::sync::protocol_cycle::load_relay_history_token(
            self.runtime.store,
            self.runtime.diagnostics,
            &membership.scope_id,
            &membership.stream_id,
        ) {
            Ok(token) => token.space_stopped,
            Err(error) => {
                report.hand_off(
                    SpaceSyncStepKind::MembershipChange,
                    facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::sync_progress_store_executor_handoff(
                        &self.runtime,
                        crate::RuntimeDiagnosticStage::REPLAY_GENERATION_CHECK,
                        &error.into(),
                    ),
                );
                true
            }
        };
        if space_stopped {
            let step = match provider.product_transport() {
                Ok(mut provided) => {
                    self.runtime
                        .host
                        .step_membership_commit_reupload(&mut provided.transport, &membership)
                        .await
                }
                Err(handoff) => SpaceSyncStep::Handoff(handoff),
            };
            report.record_step(SpaceSyncStepKind::MembershipCommitReupload, step);
        }
        if space_stopped && facts.membership_change_due(now_unix_ms) {
            report.wait_for_wake(
                SpaceSyncStepKind::MembershipChange,
                facets_sync::Wake::LocalChange,
            );
        } else if facts.membership_change_due(now_unix_ms) {
            let step = match provider.product_transport() {
                Ok(mut provided) => {
                    self.runtime
                        .host
                        .step_space_membership_change(
                            &mut provided.transport,
                            &membership,
                            now_unix_ms,
                        )
                        .await
                }
                Err(handoff) => SpaceSyncStep::Handoff(handoff),
            };
            report.record_step(SpaceSyncStepKind::MembershipChange, step);
        }
        let mut invite_delivered = false;
        if facts.invite_upload_due(now_unix_ms) && (space_stopped || facts.work.control.is_some()) {
            report.wait_for_wake(
                SpaceSyncStepKind::InviteUpload,
                facets_sync::Wake::LocalChange,
            );
        } else if facts.invite_upload_due(now_unix_ms) {
            let delivered = self
                .runtime
                .host
                .deliver_unsent_space_invites(&space.membership.space_id, now_unix_ms);
            invite_delivered = matches!(delivered, SpaceSyncStep::Progressed { follow_up: true });
            report.record_step(SpaceSyncStepKind::InviteUpload, delivered);
            let step = self
                .runtime
                .host
                .upload_space_invite(provider, &space.membership.space_id, now_unix_ms)
                .await;
            report.record_step(SpaceSyncStepKind::InviteUpload, step);
        }
        if space_stopped && facts.invite_admission_due(now_unix_ms) {
            report.wait_for_wake(
                SpaceSyncStepKind::InviteAdmission,
                facets_sync::Wake::LocalChange,
            );
        } else if facts.invite_admission_due(now_unix_ms) || invite_delivered {
            let step = self
                .runtime
                .host
                .admit_claimed_space_invites(&space.membership.space_id, now_unix_ms);
            report.record_step(SpaceSyncStepKind::InviteAdmission, step);
        }
        if facts.pre_admitted_invite_expiry_pending {
            let step = self.expire_one_pre_admitted_invite(
                &space.membership,
                facts.document_join_install_attempt_unix_ms.is_none(),
                now_unix_ms,
            );
            report.record_step(SpaceSyncStepKind::InviteExpiry, step);
        }
        let probe_retry = self
            .runtime
            .with_lane_exchange_attempts(|store| {
                store.load_sync_step_retry(
                    facets_store::SyncStepKind::PrunedHistoryProbe,
                    space.membership.scope_id.as_str(),
                )
            })
            .flatten();
        let probe_owed = self
            .runtime
            .sync
            .take_lane_history_gap(&space.membership.scope_id)
            || probe_retry.is_some();
        let probe_waiting = probe_retry.is_some()
            && self
                .runtime
                .with_lane_exchange_attempts(|store| {
                    store.sync_step_retry_waiting(
                        facets_store::SyncStepKind::PrunedHistoryProbe,
                        space.membership.scope_id.as_str(),
                        now_unix_ms,
                    )
                })
                .unwrap_or(true);
        if probe_owed && probe_waiting {
            self.runtime
                .sync
                .record_lane_history_gap(&space.membership.scope_id);
        } else if probe_owed {
            let step = match provider.product_transport() {
                Ok(mut provided) => {
                    let outcome = facets_clock_entropy::timeout(
                        RecoveryWallBudget::wall_budget(),
                        self.runtime.host.probe_pruned_history_snapshot_async(
                            &mut provided.transport,
                            &space.membership.space_id,
                        ),
                    )
                    .await
                    .inspect_err(|facets_clock_entropy::Elapsed { .. }| {
                        self.runtime.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::PRUNED_HISTORY_PROBE,
                            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PRUNED_PROBE_TIMEOUT,
                            crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                            true,
                        );
                    })
                    .map(|result| {
                        result.inspect_err(|error| {
                            self.runtime.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::PRUNED_HISTORY_PROBE,
                                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PRUNED_PROBE_ERROR,
                                error.document_join_bundle_install_source_cause_diagnostic_class(),
                                true,
                            );
                        })
                    });
                    let (status, covered) = match &outcome {
                        Ok(Ok(Some(snapshot))) => ("covered", Some(*snapshot)),
                        Ok(Ok(None)) => ("current", None),
                        Ok(Err(..)) | Err(facets_clock_entropy::Elapsed { .. }) => {
                            ("retrying", None)
                        }
                    };
                    self.runtime
                        .diagnostics
                        .record_runtime_operation_transition(
                            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                                operation: "product-sync",
                                stage: crate::RuntimeDiagnosticStage::PRUNED_HISTORY_PROBE,
                                status,
                                scope_kind: "sync-scope",
                                grant_epoch: None,
                                accepted_epoch: None,
                                base_epoch: None,
                                target_epoch: covered.map(|snapshot| snapshot.publication_epoch),
                                relay_head_sequence: covered
                                    .map(|snapshot| snapshot.covers.native_relay_sequence),
                                accepted_cursor_sequence: covered
                                    .map(|snapshot| snapshot.covers.document_relay_sequence),
                                detail: None,
                            },
                        );
                    match outcome {
                        Ok(Ok(Some(snapshot))) => {
                            self.clear_pruned_history_probe_retry(&space.membership.scope_id);
                            self.runtime.sync.record_pruned_history_snapshot(
                                &space.membership.scope_id,
                                snapshot,
                            );
                            SpaceSyncStep::Progressed { follow_up: false }
                        }
                        Ok(Ok(None)) => {
                            self.clear_pruned_history_probe_retry(&space.membership.scope_id);
                            SpaceSyncStep::Progressed { follow_up: false }
                        }
                        Ok(Err(..)) | Err(facets_clock_entropy::Elapsed { .. }) => {
                            self.runtime
                                .sync
                                .record_lane_history_gap(&space.membership.scope_id);
                            self.save_pruned_history_probe_retry(
                                &space.membership.scope_id,
                                probe_retry.map_or(0, |retry| retry.attempt_count),
                                now_unix_ms,
                            );
                            SpaceSyncStep::Settled
                        }
                    }
                }
                Err(handoff) => {
                    self.runtime
                        .sync
                        .record_lane_history_gap(&space.membership.scope_id);
                    SpaceSyncStep::Handoff(handoff)
                }
            };
            report.record_step(SpaceSyncStepKind::JoinBundleInstall, step);
        }
        if facts.join_bundle_install_due(now_unix_ms) {
            let step = match provider.product_transport() {
                Ok(mut provided) => {
                    let installed = facets_clock_entropy::timeout(
                        RecoveryWallBudget::wall_budget(),
                        self.runtime.host.install_document_join_bundles_async(
                            &mut provided.transport,
                            &space.membership.space_id,
                            now_unix_ms,
                        ),
                    )
                    .await
                    .inspect_err(|facets_clock_entropy::Elapsed { .. }| {
                        self.runtime.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::DOCUMENT_ADMISSION_PHASE,
                            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_JOIN_INSTALL_TIMEOUT,
                            crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                            true,
                        );
                    })
                    .map(|result| {
                        result.inspect_err(|error| {
                            self.runtime.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::DOCUMENT_ADMISSION_PHASE,
                                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_JOIN_INSTALL_ERROR,
                                error.document_join_bundle_install_source_cause_diagnostic_class(),
                                true,
                            );
                        })
                    });
                    let install_pending = self.runtime.host.document_join_install_attempt_unix_ms(
                        &space.membership.space_id,
                        now_unix_ms,
                    ).inspect_err(|error| { self.runtime.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DOCUMENT_ADMISSION_PHASE, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_JOIN_INSTALL_ATTEMPT, { self.runtime.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::DOCUMENT_ADMISSION_PHASE, error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(error) }, true); });
                    let publication_unavailable = match (install_pending, installed) {
                        (Ok(None), _) => Some(false),
                        (_, Ok(Ok(report))) => Some(report.publication_unavailable),
                        (_, Ok(Err(..))) => None,
                        (_, Err(facets_clock_entropy::Elapsed { .. })) => self
                            .runtime
                            .host
                            .document_join_publication_overdue(
                                &space.membership.space_id,
                                now_unix_ms,
                            )
                            .map_or_else(|error| { self.runtime.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::DOCUMENT_ADMISSION_PHASE, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_JOIN_PUBLICATION_OVERDUE, { self.runtime.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::DOCUMENT_ADMISSION_PHASE, &error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&error) }, true); None }, Some)
                            .filter(|overdue| *overdue),
                    };
                    if let Some(unavailable) = publication_unavailable {
                        self.runtime.sync.record_join_publication_unavailable(
                            &space.membership.scope_id,
                            unavailable.then_some(now_unix_ms),
                        );
                    }
                    SpaceSyncStep::Progressed { follow_up: false }
                }
                Err(handoff) => SpaceSyncStep::Handoff(handoff),
            };
            report.record_step(SpaceSyncStepKind::JoinBundleInstall, step);
        }
        if report.removed || report.global_retry {
            return report;
        }

        let Some(facts) = self.read_space_facts(&mut report, &membership, now_unix_ms) else {
            return report;
        };
        space.membership = facts.observed_grant.clone();
        membership = RuntimeSyncConfig::for_space_grant(&space.membership);
        if facts.space_closing || facts.authority_transition_pending {
            report.wait_for_wake(
                SpaceSyncStepKind::NativeLane,
                facets_sync::Wake::LocalChange,
            );
        } else if facts.first_control_waits(now_unix_ms) {
            report.wait_for_wake(
                SpaceSyncStepKind::NativeLane,
                facets_sync::Wake::LocalChange,
            );
            if space.document.is_some() {
                report.wait_for_wake(
                    SpaceSyncStepKind::DocumentLane,
                    facets_sync::Wake::LocalChange,
                );
            }
        } else {
            let native_plan = facts.native_lane_plan();
            let native_retry = self.lane_exchange_retry_unix_ms(
                (&space.membership.scope_id, &space.membership.stream_id),
                now_unix_ms,
            );
            let native_due = native_retry.is_none()
                && (native_plan.initialize_document_route
                    || facts.native_send_due(now_unix_ms)
                    || self.periodic_pull_deadline(&membership, now_unix_ms) <= now_unix_ms
                    || self.runtime.host.device_key_refresh_due(
                        &space.membership.scope_id,
                        &space.membership.stream_id,
                        now_unix_ms,
                    )
                    || self.runtime.host.own_entry_reconcile_due(
                        &space.membership.scope_id,
                        &space.membership.stream_id,
                    ));
            let native_pulled = if native_due {
                self.exchange_lane(
                    &mut report,
                    provider,
                    &space.membership,
                    SpaceSyncStepKind::NativeLane,
                    (&space.membership.scope_id, &space.membership.stream_id),
                    native_plan,
                    now_unix_ms,
                    pass_deadline,
                )
                .await
            } else {
                false
            };
            if report.removed
                || report.global_retry
                || report.waits_on(SpaceSyncStepKind::RemovedMemberCatchUp)
            {
                return report;
            }
            if native_pulled
                && (self.runtime.host.refresh_device_key_when_due(
                    &space.membership.scope_id,
                    &space.membership.stream_id,
                    now_unix_ms,
                ) || self.runtime.host.reconcile_own_entry_when_due(
                    &space.membership.scope_id,
                    &space.membership.stream_id,
                ))
            {
                report.progressed = true;
            }
            if let Some(document) = space.document.as_ref() {
                if native_plan.send && !facts.first_control_awaits_delivery {
                    self.reconcile_document_lane(
                        &mut report,
                        provider,
                        &space.membership,
                        document,
                        &facts,
                        now_unix_ms,
                        pass_deadline,
                    )
                    .await;
                } else {
                    report.wait_for_wake(
                        SpaceSyncStepKind::DocumentLane,
                        facets_sync::Wake::LocalChange,
                    );
                }
            }
        }
        let epoch_advanced = epoch_at_start.is_ok_and(|before| {
            self.runtime
                .host
                .load_sync_authority(&membership.scope_id, &membership.stream_id, None)
                .is_ok_and(|authority| authority.accepted_epoch > before)
        });
        let member_return_step = match (!space_stopped && epoch_advanced).then(|| {
            self.runtime
                .host
                .member_return_awaits_admission(&space.membership.space_id)
        }) {
            Some(Ok(true)) => Some(
                match self.runtime.with_lane_exchange_attempts(|store| {
                    store.mark_account_checks_owed(&[facets_store::AccountCheck::MemberReturn])
                }) {
                    Some(()) => SpaceSyncStep::Progressed { follow_up: true },
                    None => SpaceSyncStep::Waiting(facets_sync::Wake::Retry),
                },
            ),
            Some(Err(step)) => Some(step),
            Some(Ok(false)) | None => None,
        };
        if let Some(step) = member_return_step {
            report.record_step(SpaceSyncStepKind::MemberReturnAdmission, step);
        }
        if let Some(step) = self
            .observe_paid_space_billing(provider, &space.membership, now_unix_ms, pass_deadline)
            .await
        {
            report.record_step(SpaceSyncStepKind::PaidSpaceBilling, step);
        }
        if let Some(step) = self
            .observe_space_storage_usage(provider, &space.membership, now_unix_ms, pass_deadline)
            .await
        {
            report.record_step(SpaceSyncStepKind::SpaceStorage, step);
        }
        report.completed = true;
        report
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "the document lane step reads the native lane outcome of the same pass"
    )]
    async fn reconcile_document_lane<P: SyncProgressTransportProvider>(
        &self,
        report: &mut SpaceReconcileReport,
        provider: &P,
        membership: &SpaceSyncGrant,
        document: &SpaceSyncGrant,
        facts: &SpaceSyncFacts,
        now_unix_ms: u64,
        pass_deadline: tokio::time::Instant,
    ) {
        match self.document_lane_admission_phase(&membership.space_id) {
            Ok(DocumentLaneAdmissionPhase::Runnable) => {}
            Ok(phase @ DocumentLaneAdmissionPhase::AwaitingNativeStructure) => {
                self.runtime.diagnostics.record_runtime_document_lane_state(
                    &membership.space_id,
                    phase.privacy_safe_diagnostic(),
                );
                self.schedule_waiting_lane_replay(
                    &document.scope_id,
                    [document.stream_id.as_str(), membership.stream_id.as_str()],
                    now_unix_ms,
                );
                report.wait_for_wake(
                    SpaceSyncStepKind::DocumentLane,
                    facets_sync::Wake::RelayData,
                );
                return;
            }
            Err(error) => {
                let handoff = crate::RuntimeSyncStartError::from(error)
                    .into_sync_progress_executor_handoff(
                        &self.runtime,
                        crate::RuntimeDiagnosticStage::DOCUMENT_ADMISSION_PHASE,
                    );
                report.hand_off(SpaceSyncStepKind::DocumentLane, handoff);
                return;
            }
        }
        if self
            .lane_exchange_retry_unix_ms((&document.scope_id, &document.stream_id), now_unix_ms)
            .is_some()
        {
            return;
        }
        let document_config = RuntimeSyncConfig::for_space_grant(document);
        let due = self.periodic_pull_deadline(&document_config, now_unix_ms) <= now_unix_ms
            || facts.document_send_due(now_unix_ms);
        if due {
            self.exchange_lane(
                report,
                provider,
                membership,
                SpaceSyncStepKind::DocumentLane,
                (&document.scope_id, &document.stream_id),
                LaneExchangePlan::RECEIVE_AND_SEND,
                now_unix_ms,
                pass_deadline,
            )
            .await;
        }
        if self
            .runtime
            .document_dependency_catchup_awaits_native(&document.scope_id, &document.stream_id)
        {
            self.schedule_waiting_lane_replay(
                &document.scope_id,
                [document.stream_id.as_str(), membership.stream_id.as_str()],
                now_unix_ms,
            );
        }
    }

    async fn exchange_lane<P: SyncProgressTransportProvider>(
        &self,
        report: &mut SpaceReconcileReport,
        provider: &P,
        membership: &SpaceSyncGrant,
        step: SpaceSyncStepKind,
        (scope_id, stream_id): (&facets_sync::ScopeId, &str),
        plan: LaneExchangePlan,
        now_unix_ms: u64,
        pass_deadline: tokio::time::Instant,
    ) -> bool {
        if tokio::time::Instant::now() >= pass_deadline {
            report.continue_now();
            return false;
        }
        let grant = match self
            .runtime
            .configured_sync_progress_active_grant_for_stream(scope_id, stream_id)
        {
            Ok(Some(grant)) => grant,
            Ok(None) => return false,
            Err(handoff) => {
                self.fail_lane_exchange(report, step, (scope_id, stream_id), handoff, now_unix_ms);
                return false;
            }
        };
        let context = match self
            .runtime
            .configured_sync_progress_context_for_grant(grant)
        {
            Ok(context) => context,
            Err(handoff) => {
                self.fail_lane_exchange(report, step, (scope_id, stream_id), handoff, now_unix_ms);
                return false;
            }
        };
        let mut provided = match provider.product_transport() {
            Ok(provided) => provided,
            Err(handoff) => {
                self.fail_lane_exchange(report, step, (scope_id, stream_id), handoff, now_unix_ms);
                return false;
            }
        };
        let fence = provided.cloud_session_fence.clone();
        let held_commit_disputed = match self.held_commit_disputed(scope_id, stream_id) {
            Ok(disputed) => disputed,
            Err(error) => {
                let handoff = facets_runtime_foundation::runtime_foundation::spaces_runtime_sync_contracts::sync_progress_store_executor_handoff(
                    &self.runtime,
                    crate::RuntimeDiagnosticStage::REPLAY_GENERATION_CHECK,
                    &error.into(),
                );
                self.fail_lane_exchange(report, step, (scope_id, stream_id), handoff, now_unix_ms);
                return false;
            }
        };
        if held_commit_disputed {
            match self
                .runtime
                .host
                .complete_required_authority_catchup_for_sync_progress_with_transport_within_async(
                    &mut provided.transport,
                    &context.config,
                    &mut RuntimeSyncCycleReport::default(),
                    &mut RecoveryWallBudget::new(),
                )
                .await
            {
                Ok(RequiredAuthorityCatchupOutcome::Advanced { follow_up_required }) => {
                    report.progressed = true;
                    report.follow_up |= follow_up_required;
                }
                Ok(RequiredAuthorityCatchupOutcome::Waiting) => {}
                Err(handoff) => {
                    self.fail_lane_exchange(
                        report,
                        step,
                        (scope_id, stream_id),
                        handoff,
                        now_unix_ms,
                    );
                    return false;
                }
            }
        }
        let mut outcome = self
            .runtime
            .exchange_lane_with_relay_async(
                &mut provided.transport,
                context.config.clone(),
                now_unix_ms,
                plan,
                fence.as_ref(),
            )
            .await;
        let mut caught_up_an_epoch = false;
        let mut catch_up_waiting = false;
        let mut unfinished = None;
        if let LaneExchangeOutcome::AuthorityCatchupRequired(cycle) = &mut outcome {
            let catch_up = facets_clock_entropy::timeout(
                RecoveryWallBudget::wall_budget(),
                self.runtime.host.complete_required_authority_catchup_for_sync_progress_with_transport_within_async(
                    &mut provided.transport,
                    &context.config,
                    cycle,
                    &mut RecoveryWallBudget::new(),
                ),
            )
            .await;
            unfinished = match catch_up {
                Ok(Ok(RequiredAuthorityCatchupOutcome::Advanced { follow_up_required })) => {
                    caught_up_an_epoch = true;
                    report.progressed = true;
                    report.follow_up |= follow_up_required;
                    match self
                        .runtime
                        .configured_sync_progress_refreshed_context_for_stream(scope_id, stream_id)
                    {
                        Ok(context) => {
                            outcome = self
                                .runtime
                                .exchange_lane_with_relay_async(
                                    &mut provided.transport,
                                    context.config,
                                    now_unix_ms,
                                    plan,
                                    fence.as_ref(),
                                )
                                .await;
                            None
                        }
                        Err(handoff) => Some(handoff),
                    }
                }
                Ok(Ok(RequiredAuthorityCatchupOutcome::Waiting)) => {
                    catch_up_waiting = true;
                    None
                }
                Ok(Err(handoff)) => Some(handoff),
                Err(facets_clock_entropy::Elapsed { .. }) => {
                    super::record_sync_progress_fixed_cause(
                        &self.runtime,
                        crate::RuntimeDiagnosticStage::SYNC_ORDERED_AUTHORITY_FRONTIER_TIMEOUT,
                        crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                        true,
                    );
                    Some(SyncProgressExecutorHandoff::ScopeRetry)
                }
            };
        }
        match outcome {
            LaneExchangeOutcome::Skipped => false,
            LaneExchangeOutcome::Exchanged(cycle)
            | LaneExchangeOutcome::AuthorityCatchupRequired(cycle) => {
                let pulled = if let Some(handoff) = unfinished {
                    self.set_periodic_pull_deadline(&context.config, now_unix_ms);
                    self.fail_lane_exchange(
                        report,
                        step,
                        (scope_id, stream_id),
                        handoff,
                        now_unix_ms,
                    );
                    false
                } else {
                    self.clear_lane_exchange_attempts((scope_id, stream_id));
                    fence.as_ref().is_none_or(|fence| {
                        self.runtime
                            .host
                            .ensure_cloud_session_request_fence_current(fence)
                            .is_ok()
                    })
                };
                if pulled {
                    let catch_up_pull_again =
                        caught_up_an_epoch && cycle.replay.authority_catchup_required;
                    let follow_up = self.settle_lane_pull(
                        &context.config,
                        &cycle,
                        catch_up_waiting,
                        catch_up_pull_again,
                        now_unix_ms,
                    );
                    if catch_up_waiting {
                        report.wait_for_wake(step, facets_sync::Wake::RelayData);
                    }
                    if catch_up_pull_again {
                        self.runtime
                            .diagnostics
                            .record_runtime_operation_transition(
                            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                                operation: "product-sync",
                                stage:
                                    crate::RuntimeDiagnosticStage::NATIVE_PULL_AFTER_EPOCH_CATCHUP,
                                status: "pull-again",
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
                    report.follow_up |= follow_up;
                }
                report.progressed |= cycle.drain.claimed > 0 || cycle.replay.settlement_progressed;
                report.lanes.push(LaneExchangeReport {
                    stream_id: stream_id.to_string(),
                    cycle: Ok(cycle),
                });
                pulled
            }
            LaneExchangeOutcome::ScopeDenied(error) => {
                report.lanes.push(LaneExchangeReport {
                    stream_id: stream_id.to_string(),
                    cycle: Err(error),
                });
                let membership_config = RuntimeSyncConfig::for_space_grant(membership);
                let step_outcome = self
                    .runtime
                    .host
                    .catch_up_removed_member(
                        &mut provided.transport,
                        &membership_config,
                        now_unix_ms,
                    )
                    .await;
                report.record_step(SpaceSyncStepKind::RemovedMemberCatchUp, step_outcome);
                false
            }
            LaneExchangeOutcome::Failed { error, handoff } => {
                self.runtime
                    .record_lane_exchange_failure(fence.as_ref(), &error);
                let another_cycle_holds_the_lane = matches!(
                    error,
                    RuntimeSyncCycleError::Start(crate::RuntimeSyncStartError::ScopeSyncBusy)
                );
                report.lanes.push(LaneExchangeReport {
                    stream_id: stream_id.to_string(),
                    cycle: Err(error),
                });
                if another_cycle_holds_the_lane {
                    report.hand_off(step, handoff);
                } else {
                    self.fail_lane_exchange(
                        report,
                        step,
                        (scope_id, stream_id),
                        handoff,
                        now_unix_ms,
                    );
                }
                false
            }
        }
    }

    fn held_commit_disputed(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<bool, facets_store::StoreError> {
        Ok(crate::sync::protocol_cycle::load_relay_history_token(
            self.runtime.store,
            self.runtime.diagnostics,
            scope_id,
            stream_id,
        )?
        .stream_stop
            == Some(facets_store::RelayHistoryStopKind::Forked))
    }

    fn fail_lane_exchange(
        &self,
        report: &mut SpaceReconcileReport,
        step: SpaceSyncStepKind,
        lane: (&facets_sync::ScopeId, &str),
        handoff: SyncProgressExecutorHandoff,
        now_unix_ms: u64,
    ) {
        let (attempt, relay_retry_after_ms) = match handoff {
            SyncProgressExecutorHandoff::ScopeRetry | SyncProgressExecutorHandoff::GlobalRetry => {
                (facets_sync::AttemptReport::RelayUnreachable, None)
            }
            SyncProgressExecutorHandoff::ScopeDenied => {
                (facets_sync::AttemptReport::RelayRefused, None)
            }
            SyncProgressExecutorHandoff::ReclassifyDurableState => (
                facets_sync::AttemptReport::NotPrepared(
                    facets_sync::RetryReason::LocalStoreFailure,
                ),
                None,
            ),
        };
        self.settle_lane_exchange_attempt(lane, attempt, relay_retry_after_ms, now_unix_ms);
        self.clear_lane_wait_wake(lane.0, lane.1);
        report.ran.push(step);
        report.global_retry |= handoff == SyncProgressExecutorHandoff::GlobalRetry;
    }

    fn expire_one_pre_admitted_invite(
        &self,
        membership: &SpaceSyncGrant,
        space_state_installed: bool,
        now_unix_ms: u64,
    ) -> SpaceSyncStep {
        match self.runtime.host.settle_next_expired_invite_for_space(
            &membership.space_id,
            now_unix_ms,
            self.runtime
                .lane_read_through_unix_ms(&membership.scope_id, &membership.stream_id)
                .filter(|_| space_state_installed),
        ) {
            ExpiredInviteSettlementOutcome::Settled => {
                SpaceSyncStep::Progressed { follow_up: true }
            }
            ExpiredInviteSettlementOutcome::NothingExpired => {
                SpaceSyncStep::Progressed { follow_up: false }
            }
            ExpiredInviteSettlementOutcome::AwaitingSpaceReadThrough => {
                SpaceSyncStep::Waiting(facets_sync::Wake::LaneRead)
            }
            ExpiredInviteSettlementOutcome::Pending(_) => {
                SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
            }
            ExpiredInviteSettlementOutcome::Failed(reason) => {
                super::record_sync_progress_fixed_cause(
                    &self.runtime,
                    crate::RuntimeDiagnosticStage::PRE_ADMITTED_INVITE_EXPIRY,
                    reason,
                    false,
                );
                SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
            }
        }
    }
}

impl<'a, H: crate::sync::CourierServiceRuntimeHost> SyncProgressCoordinator<'a, H> {
    fn clear_pruned_history_probe_retry(&self, scope_id: &facets_sync::ScopeId) {
        self.runtime.with_lane_exchange_attempts(|store| {
            store.clear_sync_step_retry(
                facets_store::SyncStepKind::PrunedHistoryProbe,
                scope_id.as_str(),
            )
        });
    }

    fn save_pruned_history_probe_retry(
        &self,
        scope_id: &facets_sync::ScopeId,
        attempts: u64,
        now_unix_ms: u64,
    ) {
        let next_attempt_unix_ms = facets_sync::settle_attempt(
            facets_sync::AttemptReport::RelayUnreachable,
            attempts,
            now_unix_ms,
        )
        .and_then(|settlement| settlement.next_attempt_unix_ms);
        self.runtime.with_lane_exchange_attempts(|store| {
            store.save_sync_step_retry(
                facets_store::SyncStepKind::PrunedHistoryProbe,
                scope_id.as_str(),
                attempts.saturating_add(1),
                next_attempt_unix_ms,
            )
        });
    }
}
