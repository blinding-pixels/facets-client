use super::{RuntimeSpaces, SpacesRuntimeHost};
use facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::{
    AuthorityChangeCatchUp, AuthorityChangeFreeze, CatchUp, ControlPublication, FrozenRelayHeads,
};
use facets_store::{
    NewSpaceMembershipReconciliationJob, NewSpaceMembershipRelayRosterMember,
    NewSpaceMembershipRelayRosterProjection, SpaceMembershipReconciliationFailure,
    SpaceMembershipReconciliationOperation, SpaceMembershipReconciliationStatus,
    SpaceMembershipState, StoreError, StoredSpaceMembershipReconciliationJob,
};
use facets_sync::{
    AttemptReport, GoneReason, ProcessWait, RefusalReason, RelayClientError, RelayFailureClass,
    RetryReason, RowVerdict, SpaceMembershipFreezeRequest, SpaceMembershipReconciliationProof,
    SpaceMembershipReconciliationRequest, SpaceMembershipReconciliationResponse,
    SpaceMembershipRosterResponse, SubmitMlsArtifactsBody, Wait,
};

use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::spaces::space_membership_transition::member_transition_orchestration::QueuedMembershipIntent;
use crate::{RuntimeStoreAccessError, RuntimeSyncStartError};

const MEMBER_REMOVAL_STUCK_NOTICE_AFTER_MS: u64 = 600_000;

enum MembershipRetry {
    At(Option<u64>),
    Wait(facets_sync::Wait),
}

struct ClaimedMembershipJobInterruptionRelease {
    diagnostics: Option<facets_runtime_foundation::diagnostics::RuntimeDiagnosticsHandle>,
    store: crate::LocalStoreHandle,
    space_id: facets_sync::SpaceId,
    job_id: String,
    claimed_at_unix_ms: u64,
    claimed_at: std::time::Instant,
}

impl Drop for ClaimedMembershipJobInterruptionRelease {
    fn drop(&mut self) {
        let Ok(mut store) = self.store.main_store_handle_lock().map_err(|error| {
            if let Some(diagnostics) = &self.diagnostics {
                diagnostics.record_runtime_operation_error(error.diagnostic());
            }
            error
        }) else {
            return;
        };
        let still_claimed_attempts = store
            .list_space_membership_reconciliation_jobs(&self.space_id)
            .iter()
            .flatten()
            .find(|job| {
                job.job_id == self.job_id
                    && job.status == SpaceMembershipReconciliationStatus::Publishing
            })
            .map(|job| job.attempt_count);
        if let Some(attempt_count) = still_claimed_attempts {
            let interrupted_at_unix_ms = self.claimed_at_unix_ms.saturating_add(
                u64::try_from(self.claimed_at.elapsed().as_millis()).unwrap_or(u64::MAX),
            );
            let next_retry_unix_ms = facets_sync::settle_attempt(
                AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                attempt_count,
                interrupted_at_unix_ms,
            )
            .and_then(|settlement| settlement.next_attempt_unix_ms);
            let _ = store.mark_space_membership_reconciliation_retryable_failure(
                &self.job_id,
                SpaceMembershipReconciliationFailure {
                    error_class: "membership-reconciliation-interrupted".to_string(),
                    next_retry_unix_ms,
                },
            );
        }
    }
}

fn reconciliation_response_diagnostic_status(
    response: &SpaceMembershipReconciliationResponse,
) -> &'static str {
    match response.status {
        facets_sync::SpaceMembershipReconciliationStatus::Accepted => "accepted",
        facets_sync::SpaceMembershipReconciliationStatus::Duplicate => "duplicate",
    }
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_promote_pending_membership_candidate(
        &self,
        space_id: &facets_sync::SpaceId,
        control_relay_sequence: u64,
    ) {
        let job = self
            .store
            .main_store_handle_lock()
            .expect("store lock should succeed")
            .list_space_membership_reconciliation_jobs(space_id)
            .expect("membership jobs should list")
            .into_iter()
            .find(|job| {
                matches!(
                    job.status,
                    SpaceMembershipReconciliationStatus::Pending
                        | SpaceMembershipReconciliationStatus::Publishing
                        | SpaceMembershipReconciliationStatus::FailedRetryable
                ) && job.operation != SpaceMembershipReconciliationOperation::AdvanceEpoch
            })
            .expect("an executable membership candidate should exist");
        self.complete_relay_accepted_membership_job(&job, Some(control_relay_sequence))
            .expect("test relay acceptance should promote the exact candidate");
    }

    pub fn membership_reconciliation_proof_from_store(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<Option<SpaceMembershipReconciliationProof>, StoreError> {
        let candidate = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_space_membership_epoch_transition_candidate(&job.job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?;
        let Some(candidate) = candidate else {
            return Ok(None);
        };
        if candidate.reconciliation_job != job.intent() {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
        let outbox = candidate
            .sync_transition
            .outbox_item
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
        let [upload] = candidate.sync_transition.artifact_uploads.as_slice() else {
            return Err(StoreError::InvalidKeyingState);
        };
        let artifacts = self
            .host
            .spaces_submit_artifacts_from_candidate_upload(upload)?
            .into_iter()
            .filter(|artifact| {
                job.invite_admission_delivery.is_none()
                    || artifact.kind != facets_sync::MlsArtifactKind::Welcome
            })
            .collect();
        let reserved_at_relay_sequence = candidate
            .admission_candidate
            .as_ref()
            .map(|admission| {
                admission
                    .frozen_heads
                    .iter()
                    .find(|head| head.stream_id == outbox.authorship.envelope().stream_id)
                    .map(|head| head.relay_sequence)
                    .ok_or(StoreError::InvalidSpaceMembershipState)
            })
            .transpose()?;
        Ok(Some(SpaceMembershipReconciliationProof {
            control_envelope: outbox.authorship.envelope().clone(),
            reserved_at_relay_sequence,
            mls_artifacts: SubmitMlsArtifactsBody { artifacts },
        }))
    }

    pub(crate) fn record_membership_proof_unavailable(&self) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "membership-reconciliation",
                crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION,
                crate::RuntimeDiagnosticErrorClass::MEMBERSHIP_PROOF_UNAVAILABLE,
                false,
            ),
        );
    }

    pub async fn drain_pending_space_membership_reconciliation_with_transport_async<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<
        MembershipReconciliationDrainReport,
        MembershipReconciliationDrainError<RelayClientError>,
    >
    where
        T: AsyncMembershipReconciliationTransport
            + facets_sync::AsyncRelayTransport<Error = RelayClientError>
            + ?Sized,
    {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(MembershipReconciliationDrainError::Start)?;
        let closing = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .list_space_membership_reconciliation_jobs(space_id)
            .map_err(MembershipReconciliationDrainError::Store)?
            .into_iter()
            .find(|job| {
                job.operation == SpaceMembershipReconciliationOperation::CloseSpace
                    && job.status != SpaceMembershipReconciliationStatus::Accepted
            });
        let grant = match closing {
            Some(job) => self.space_closure_worker_grant(&job),
            None => self.host.current_local_surface_grant(space_id),
        }
        .map_err(|_| {
            MembershipReconciliationDrainError::Start(RuntimeSyncStartError::from(
                RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::SpaceGrantUnavailable,
                },
            ))
        })?;
        self.drain_pending_space_membership_reconciliation_for_validated_grant_with_transport_async(
            &grant,
            transport,
            now_unix_ms,
        )
        .await
    }

    pub(crate) async fn drain_pending_space_membership_reconciliation_for_validated_grant_with_transport_async<
        T,
    >(
        &self,
        grant: &SpaceSyncGrant,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<
        MembershipReconciliationDrainReport,
        MembershipReconciliationDrainError<RelayClientError>,
    >
    where
        T: AsyncMembershipReconciliationTransport
            + facets_sync::AsyncRelayTransport<Error = RelayClientError>
            + ?Sized,
    {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(MembershipReconciliationDrainError::Start)?;
        let account_id = self
            .authority
            .lock_account_binding()
            .map_err(|std::sync::PoisonError { .. }| {
                MembershipReconciliationDrainError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?
            .as_ref()
            .map(|binding| binding.account_id.clone())
            .ok_or(MembershipReconciliationDrainError::Start(
                RuntimeSyncStartError::AccountBindingRequired,
            ))?;
        let mut report = MembershipReconciliationDrainReport::default();

        'reconcile_one_job: {
            let claimed =
                self.claim_next_membership_reconciliation_job(&grant.space_id, now_unix_ms)?;
            let Some(mut job) = claimed else {
                break 'reconcile_one_job;
            };
            let _interrupted_claim_release = ClaimedMembershipJobInterruptionRelease {
                diagnostics: self.diagnostics.runtime_diagnostics_handle(),
                store: std::sync::Arc::clone(self.store),
                space_id: job.space_id.clone(),
                job_id: job.job_id.clone(),
                claimed_at_unix_ms: now_unix_ms,
                claimed_at: facets_clock_entropy::monotonic_now(),
            };
            report.claimed += 1;
            self.notify_member_removal_stuck_past_time_limit(&job, now_unix_ms);

            if job.actor_account_id != account_id || job.actor_device_id != grant.device_id {
                self.settle_membership_job(
                    &job,
                    AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                    "membership-reconciliation-account-binding-mismatch",
                    now_unix_ms,
                )?;
                report.retryable_failures += 1;
                break 'reconcile_one_job;
            }
            let _epoch_hold = match self.host.spaces_epoch_owner().take_epoch(
                self.store,
                self.diagnostics,
                &job.space_id,
                &job.client_mutation_id,
            ) {
                Ok(hold) => hold,
                Err(facets_runtime_foundation::SpaceEpochTakeRefusal::Held { window_ends_in }) => {
                    match window_ends_in {
                        Some(remaining) => self.record_membership_retry(
                            &job,
                            facets_runtime_foundation::SPACE_EPOCH_HELD_CLASS,
                            MembershipRetry::At(Some(now_unix_ms.saturating_add(
                                u64::try_from(remaining.as_millis()).unwrap_or(u64::MAX),
                            ))),
                        )?,
                        None => self.settle_membership_job(
                            &job,
                            AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                            facets_runtime_foundation::SPACE_EPOCH_HELD_CLASS,
                            now_unix_ms,
                        )?,
                    }
                    report.retryable_failures += 1;
                    break 'reconcile_one_job;
                }
                Err(facets_runtime_foundation::SpaceEpochTakeRefusal::Store(error)) => {
                    return Err(MembershipReconciliationDrainError::Store(error));
                }
            };

            let closing = job.operation == SpaceMembershipReconciliationOperation::CloseSpace;
            if closing {
                match self.current_space_closure_attempt(&job) {
                    Ok(attempt) => job = attempt,
                    Err(error) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                            error.reason(),
                            now_unix_ms,
                        )?;
                        report.retryable_failures += 1;
                        break 'reconcile_one_job;
                    }
                }
            }
            let candidate_exists = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(MembershipReconciliationDrainError::Store)?
                .load_space_membership_epoch_transition_candidate(&job.job_id)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .map_err(MembershipReconciliationDrainError::Store)?
                .is_some();
            if candidate_exists
                && job.operation != SpaceMembershipReconciliationOperation::CloseSpace
                && job.last_error_class.as_deref() == Some(MEMBERSHIP_TRANSITION_SUPERSEDED)
                && self.own_epoch_passed_job_base(&job)?
            {
                self.discard_stale_membership_candidate(&job, now_unix_ms, &mut report)?;
                break 'reconcile_one_job;
            }
            let queued_intent = !candidate_exists
                && match job.operation {
                    SpaceMembershipReconciliationOperation::RemoveMember => {
                        job.authority_event_id == format!("pending-removal:{}", job.job_id)
                    }
                    SpaceMembershipReconciliationOperation::UpdateMemberRole => {
                        job.authority_event_id == format!("pending-role-change:{}", job.job_id)
                    }
                    SpaceMembershipReconciliationOperation::AdvanceEpoch
                    | SpaceMembershipReconciliationOperation::CloseSpace => false,
                };
            if queued_intent {
                match self.rebase_queued_membership_intent(&job) {
                    Ok(QueuedMembershipIntent::Ready(rebased)) => job = rebased,
                    Ok(QueuedMembershipIntent::AlreadyApplied) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::Delivered,
                            "",
                            now_unix_ms,
                        )?;
                        report.accepted += 1;
                        break 'reconcile_one_job;
                    }
                    Ok(QueuedMembershipIntent::Stale) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::ReasonGone(GoneReason::Superseded),
                            MEMBERSHIP_TRANSITION_SUPERSEDED,
                            now_unix_ms,
                        )?;
                        report.terminal_failures += 1;
                        break 'reconcile_one_job;
                    }
                    Err(error) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                            error.reason(),
                            now_unix_ms,
                        )?;
                        report.retryable_failures += 1;
                        break 'reconcile_one_job;
                    }
                }
            }
            if candidate_exists
                && matches!(
                    job.operation,
                    SpaceMembershipReconciliationOperation::RemoveMember
                        | SpaceMembershipReconciliationOperation::UpdateMemberRole
                )
                && !self
                    .host
                    .spaces_is_pre_admitted_expiry_removal(&job.client_mutation_id)
            {
                match self.revalidate_staged_membership_job(&job) {
                    Ok(
                        QueuedMembershipIntent::Ready(_) | QueuedMembershipIntent::AlreadyApplied,
                    ) => {}
                    Ok(QueuedMembershipIntent::Stale) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::ReasonGone(GoneReason::ActorLostAuthority),
                            MEMBERSHIP_TRANSITION_SUPERSEDED,
                            now_unix_ms,
                        )?;
                        report.terminal_failures += 1;
                        break 'reconcile_one_job;
                    }
                    Err(error) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                            error.reason(),
                            now_unix_ms,
                        )?;
                        report.retryable_failures += 1;
                        break 'reconcile_one_job;
                    }
                }
            }
            let authors_role_change = queued_intent
                && job.operation == SpaceMembershipReconciliationOperation::UpdateMemberRole;
            if !candidate_exists
                && (authors_role_change
                    || matches!(
                        job.operation,
                        SpaceMembershipReconciliationOperation::RemoveMember
                            | SpaceMembershipReconciliationOperation::CloseSpace
                    ))
            {
                match self
                    .host
                    .publish_control(grant, transport, now_unix_ms, job.attempt_count)
                    .await?
                {
                    ControlPublication::Ready => {}
                    ControlPublication::Terminal => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::NotAllowed(RefusalReason::PublishDenied),
                            "membership-control-prerequisite-terminal",
                            now_unix_ms,
                        )?;
                        report.terminal_failures += 1;
                        break 'reconcile_one_job;
                    }
                    ControlPublication::Retryable(error_class) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::RelayRefused,
                            &error_class,
                            now_unix_ms,
                        )?;
                        report.retryable_failures += 1;
                        break 'reconcile_one_job;
                    }
                }
            }
            if authors_role_change {
                if let Err(error) = self.author_pending_role_change_candidate(&job) {
                    self.settle_candidate_authorship_failure(
                        &job,
                        &error,
                        closing,
                        now_unix_ms,
                        &mut report,
                    )?;
                    break 'reconcile_one_job;
                }
                job = self.reload_membership_job(&job)?;
            }
            if matches!(
                job.operation,
                SpaceMembershipReconciliationOperation::RemoveMember
                    | SpaceMembershipReconciliationOperation::CloseSpace
            ) {
                let [native_stream_id, opaque_stream_id] = self
                    .host
                    .spaces_removal_freeze_head_stream_ids(&grant.space_id, &grant.stream_id);
                let freeze_result = if closing {
                    let request = facets_sync::SpaceClosureFreezeRequest {
                        reconciliation: closure_reconciliation_request_from_job(&job, grant, None),
                        native_stream_id,
                        opaque_stream_id,
                    };
                    self.host
                        .freeze_for_authority_change(
                            &grant.space_id,
                            transport,
                            AuthorityChangeFreeze::Closure(request),
                        )
                        .await
                } else {
                    let mut reconciliation = reconciliation_request_from_job(&job.intent(), None)
                        .map_err(MembershipReconciliationDrainError::Store)?;
                    reconciliation.operation =
                        facets_sync::SpaceMembershipReconciliationOperation::FreezeMember;
                    let request = SpaceMembershipFreezeRequest {
                        reconciliation,
                        native_stream_id,
                        opaque_stream_id,
                    };
                    self.host
                        .freeze_for_authority_change(
                            &grant.space_id,
                            transport,
                            AuthorityChangeFreeze::Membership(request),
                        )
                        .await
                };
                let freeze = match freeze_result {
                    Ok(freeze) => freeze.response,
                    Err(error) => {
                        let failure = self
                            .host
                            .classify_authority_change_failure(transport, &error);
                        if closing {
                            let reason = if is_epoch_superseded(&failure) {
                                MEMBERSHIP_TRANSITION_SUPERSEDED
                            } else {
                                "space-closing"
                            };
                            self.settle_membership_job(
                                &job,
                                AttemptReport::RelayRefused,
                                reason,
                                now_unix_ms,
                            )?;
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                        if is_epoch_superseded(&failure) {
                            self.settle_membership_epoch_conflict(&job, now_unix_ms, &mut report)?;
                            break 'reconcile_one_job;
                        }
                        let freeze_attempt =
                            facets_sync::attempt_report_for_relay_failure(&failure);
                        let (RelayFailureClass::Retryable(error_class)
                        | RelayFailureClass::Refused(error_class)
                        | RelayFailureClass::RequestInvalid(error_class)) = failure;
                        self.settle_membership_job(
                            &job,
                            freeze_attempt,
                            &format!("removal-freeze-{error_class}"),
                            now_unix_ms,
                        )?;
                        report.retryable_failures += 1;
                        break 'reconcile_one_job;
                    }
                };
                let settled = match freeze.accepted_event.as_ref() {
                    None => false,
                    Some(event)
                        if !closing
                            && candidate_exists
                            && accepted_event_matches_job(&job.intent(), event) =>
                    {
                        true
                    }
                    Some(_) => {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::RelayRefused,
                            "membership-reconciliation-response-invalid",
                            now_unix_ms,
                        )?;
                        return Err(MembershipReconciliationDrainError::Invariant({
                            self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_RESPONSE_EVENT.as_str(), crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_RESPONSE_EVENT, false);
                            "membership-reconciliation-response-invalid"
                        }));
                    }
                };
                if !settled && closing {
                    let Some(native_cutoff) = freeze
                        .frozen_heads
                        .iter()
                        .find(|head| head.stream_id == grant.stream_id)
                        .map(|head| head.relay_sequence)
                    else {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::RelayRefused,
                            "membership-reconciliation-response-invalid",
                            now_unix_ms,
                        )?;
                        return Err(MembershipReconciliationDrainError::Invariant({
                            self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_FROZEN_NATIVE_CUTOFF.as_str(), crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_FROZEN_NATIVE_CUTOFF, false);
                            "membership-reconciliation-response-invalid"
                        }));
                    };
                    match self
                        .host
                        .catch_up_through(
                            transport,
                            AuthorityChangeCatchUp::Authoring {
                                grant: grant.clone(),
                                frozen_heads: Some(FrozenRelayHeads::native(grant, native_cutoff)),
                            },
                        )
                        .await
                        .unwrap_or(CatchUp::Pending)
                    {
                        CatchUp::Reached(_) => {}
                        CatchUp::NewerEpoch => {
                            self.discard_stale_membership_candidate(
                                &job,
                                now_unix_ms,
                                &mut report,
                            )?;
                            break 'reconcile_one_job;
                        }
                        CatchUp::Pending => {
                            self.settle_membership_job(
                                &job,
                                AttemptReport::Waiting(Wait::Process(
                                    ProcessWait::ReadUpToPosition,
                                )),
                                "membership-authoring-catchup-pending",
                                now_unix_ms,
                            )?;
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                    }
                }
                if !settled && !closing {
                    match self.host.unresolved_authority_change_cutoff(
                        &grant.scope_id,
                        &grant.stream_id,
                        &freeze.frozen_heads,
                    ) {
                        Ok(None) => {}
                        Ok(Some(_)) => {
                            self.settle_membership_job(
                                &job,
                                AttemptReport::Waiting(Wait::Process(
                                    ProcessWait::ReadUpToPosition,
                                )),
                                facets_store::REMOVAL_FROZEN_HEAD_CATCH_UP_PENDING,
                                now_unix_ms,
                            )?;
                            self.host.request_space_frozen_head_catch_up_pulls(
                                &grant.space_id,
                                now_unix_ms,
                            );
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                        Err(
                            diagnostic_discard_error @ crate::MlsArtifactReceiveError::Store(_),
                        ) => {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_CUTOFF;
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_error.diagnostic_class(),
                                false,
                            );
                            self.settle_membership_job(
                                &job,
                                AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                                "removal-frozen-head-store-unavailable",
                                now_unix_ms,
                            )?;
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                        Err(diagnostic_discard_error) => {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_CUTOFF;
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_error.diagnostic_class(),
                                false,
                            );
                            self.settle_membership_job(
                                &job,
                                AttemptReport::RelayRefused,
                                "membership-reconciliation-response-invalid",
                                now_unix_ms,
                            )?;
                            return Err(MembershipReconciliationDrainError::Invariant({
                                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CATCH_UP.as_str(), crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CATCH_UP, false);
                                "membership-reconciliation-response-invalid"
                            }));
                        }
                    }
                }
                if !settled {
                    match self.expiry_removal_target_accepted(&job) {
                        Ok(false) => {}
                        Ok(true) => {
                            self.end_superseded_membership_job(&job, now_unix_ms, &mut report)?;
                            break 'reconcile_one_job;
                        }
                        Err(error) => {
                            self.settle_membership_job(
                                &job,
                                AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                                error.reason(),
                                now_unix_ms,
                            )?;
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                    }
                }
                let candidate_result = match (closing, candidate_exists) {
                    _ if settled => Ok(()),
                    (true, true) => self.refresh_pending_space_closure_manifest(&job, &freeze),
                    (true, false) => self.author_pending_space_closure_candidate(&job, &freeze),
                    (false, true) => self.refresh_pending_removal_manifest(&job, &freeze),
                    (false, false) => self.author_pending_removal_candidate(&job, &freeze),
                };
                if let Err(error) = candidate_result {
                    self.settle_candidate_authorship_failure(
                        &job,
                        &error,
                        closing,
                        now_unix_ms,
                        &mut report,
                    )?;
                    break 'reconcile_one_job;
                }
                if !candidate_exists {
                    job = self.reload_membership_job(&job)?;
                }
            }

            if closing {
                job = self.current_space_closure_attempt(&job).map_err(|error| {
                    MembershipReconciliationDrainError::Invariant({ self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CLOSURE_ATTEMPT_LOAD, { self.diagnostics.record_store_access_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, false); error.reason() })
                })?;
            }
            let proof = self
                .membership_reconciliation_proof_from_store(&job)
                .map_err(MembershipReconciliationDrainError::Store)?;
            if job.operation != SpaceMembershipReconciliationOperation::AdvanceEpoch
                && proof.is_none()
            {
                self.record_membership_proof_unavailable();
                crate::spaces::space_membership_transition::record_membership_transition(
                    self,
                    crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                    "proof-unavailable",
                    Some(job.base_epoch),
                    Some(job.resulting_epoch),
                );
                if closing {
                    self.settle_membership_job(
                        &job,
                        AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                        "membership-proof-unavailable",
                        now_unix_ms,
                    )?;
                    report.retryable_failures += 1;
                } else {
                    self.settle_membership_job(
                        &job,
                        AttemptReport::ReasonGone(GoneReason::CannotBeAuthored),
                        "membership-proof-unavailable",
                        now_unix_ms,
                    )?;
                    report.terminal_failures += 1;
                }
                break 'reconcile_one_job;
            }
            let locally_committed_advance = job.operation
                == SpaceMembershipReconciliationOperation::AdvanceEpoch
                && proof.is_none();
            let carries_admission_reservation = proof
                .as_ref()
                .is_some_and(|proof| proof.reserved_at_relay_sequence.is_some());
            let lease_check = if carries_admission_reservation {
                self.admission_lease_send_check(&job.client_mutation_id)
            } else {
                crate::spaces::atomic_admission::AdmissionLeaseSendCheck::Open
            };
            if lease_check == crate::spaces::atomic_admission::AdmissionLeaseSendCheck::MarginSpent
            {
                crate::spaces::space_membership_transition::record_membership_transition(
                    self,
                    crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                    "lease-deadline",
                    Some(job.base_epoch),
                    Some(job.resulting_epoch),
                );
                self.settle_membership_job(
                    &job,
                    AttemptReport::RelayRefused,
                    crate::InviteAdmissionRefusal::AdmissionLeaseDeadline.as_str(),
                    now_unix_ms,
                )?;
                report.retryable_failures += 1;
                break 'reconcile_one_job;
            }
            let lease_lapsed =
                lease_check == crate::spaces::atomic_admission::AdmissionLeaseSendCheck::Lapsed;
            if carries_admission_reservation
                && self
                    .start_admission_send(&job.job_id, now_unix_ms)
                    .map_err(MembershipReconciliationDrainError::Store)?
                    == crate::spaces::atomic_admission::AdmissionSendStart::CancelledForRemovedDevice
            {
                crate::spaces::space_membership_transition::record_membership_transition(
                    self,
                    crate::RuntimeDiagnosticStage::CANDIDATE_DISCARD,
                    "device-removed-before-sending",
                    Some(job.base_epoch),
                    Some(job.resulting_epoch),
                );
                report.terminal_failures += 1;
                break 'reconcile_one_job;
            }
            crate::spaces::space_membership_transition::record_membership_transition(
                self,
                crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                "started",
                Some(job.base_epoch),
                Some(job.resulting_epoch),
            );
            let result = if closing {
                let request = closure_reconciliation_request_from_job(&job, grant, proof);
                match self
                    .host
                    .submit_closure_reconciliation(&grant.space_id, transport, request)
                    .await
                {
                    Ok(acceptance) => {
                        let response = acceptance.response;
                        if self
                            .validate_space_closure_acceptance(&job, &response)
                            .is_err()
                        {
                            self.settle_membership_job(
                                &job,
                                AttemptReport::RelayRefused,
                                "membership-reconciliation-response-invalid",
                                now_unix_ms,
                            )?;
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                        Ok(response.settlement)
                    }
                    Err(error) => Err(error),
                }
            } else {
                let request = reconciliation_request_from_job(&job.intent(), proof)
                    .map_err(MembershipReconciliationDrainError::Store)?;
                self.host
                    .submit_reconciliation(&grant.space_id, transport, request)
                    .await
                    .map(|acceptance| acceptance.response)
            };
            match result {
                Ok(response) => {
                    if let Err(error) =
                        validate_membership_reconciliation_acceptance(&job.intent(), &response)
                    {
                        crate::spaces::space_membership_transition::record_membership_transition(
                            self,
                            crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                            "response-invalid",
                            Some(job.base_epoch),
                            Some(job.resulting_epoch),
                        );
                        self.settle_membership_job(
                            &job,
                            AttemptReport::RelayRefused,
                            "membership-reconciliation-response-invalid",
                            now_unix_ms,
                        )?;
                        return Err(MembershipReconciliationDrainError::Invariant({
                            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_PROMOTION_AUTHORITY, { self.diagnostics.record_store_access_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &error); error.diagnostic_class() }, false);
                            error.reason()
                        }));
                    }
                    crate::spaces::space_membership_transition::record_membership_transition(
                        self,
                        crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                        reconciliation_response_diagnostic_status(&response),
                        Some(job.base_epoch),
                        Some(job.resulting_epoch),
                    );
                    let control_relay_sequence = response.control_relay_sequence;
                    let roster_result = if closing {
                        Ok(response.roster.clone())
                    } else {
                        self.host
                            .fetch_authority_change_roster(&grant.space_id, transport)
                            .await
                    };
                    let roster = match roster_result {
                        Ok(roster) => roster_with_reconcile_fallback(roster, response),
                        Err(diagnostic_discard_error) => {
                            let diagnostic_discard_step =
                                crate::RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_ROSTER;
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                            self.diagnostics.record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                crate::diagnostics::runtime_relay_diagnostic_class(
                                    diagnostic_discard_error.diagnostic_class(),
                                ),
                                false,
                            );
                            self.host.record_runtime_relay_failure(
                                "membership-reconciliation",
                                crate::RuntimeDiagnosticStage::ROSTER_REFRESH,
                                &diagnostic_discard_error,
                            );
                            response.roster
                        }
                    };
                    self.persist_space_membership_relay_roster_projection(&roster)?;
                    if !matches!(
                        job.operation,
                        SpaceMembershipReconciliationOperation::RemoveMember
                            | SpaceMembershipReconciliationOperation::CloseSpace
                    ) && !locally_committed_advance
                        && self
                            .host
                            .catch_up_through(
                                transport,
                                AuthorityChangeCatchUp::Authoring {
                                    grant: grant.clone(),
                                    frozen_heads: None,
                                },
                            )
                            .await
                            .unwrap_or(CatchUp::Pending)
                            == CatchUp::Pending
                    {
                        self.settle_membership_job(
                            &job,
                            AttemptReport::Waiting(Wait::Process(ProcessWait::OwnAuthorityCatchUp)),
                            "membership-promotion-catchup-pending",
                            now_unix_ms,
                        )?;
                        report.retryable_failures += 1;
                        break 'reconcile_one_job;
                    }
                    if let Err(error) =
                        self.complete_relay_accepted_membership_job(&job, control_relay_sequence)
                    {
                        let promotion_is_durable = self
                            .store
                            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                            .map_err(MembershipReconciliationDrainError::Store)?
                            .list_space_membership_reconciliation_jobs(&job.space_id)
                            .map_err(MembershipReconciliationDrainError::Store)?
                            .into_iter()
                            .any(|stored| {
                                stored.job_id == job.job_id
                                    && stored.status
                                        == SpaceMembershipReconciliationStatus::Accepted
                            });
                        if !locally_committed_advance && !promotion_is_durable {
                            self.settle_membership_job(
                                &job,
                                AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                                "membership-candidate-promotion-failed",
                                now_unix_ms,
                            )?;
                        }
                        return Err(error);
                    }
                    if carries_admission_reservation {
                        self.host.spaces_request_claimed_invite_admission_retry(
                            &job.space_id,
                            now_unix_ms,
                        );
                    }
                    report.accepted += 1;
                    report.refreshed_rosters += 1;
                    report.last_roster = Some(roster);
                }
                Err(error) => {
                    self.host.record_runtime_relay_failure(
                        "membership-reconciliation",
                        crate::RuntimeDiagnosticStage::RECONCILE,
                        &error,
                    );
                    let failure = self
                        .host
                        .classify_authority_change_failure(transport, &error);
                    if (is_epoch_superseded(&failure)
                        || key_refresh_lost_its_epoch(
                            &job,
                            &failure,
                            carries_admission_reservation,
                        ))
                        && !locally_committed_advance
                    {
                        crate::spaces::space_membership_transition::record_membership_transition(
                            self,
                            crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                            "conflict",
                            Some(job.base_epoch),
                            Some(job.resulting_epoch),
                        );
                        self.settle_membership_epoch_conflict(&job, now_unix_ms, &mut report)?;
                        break 'reconcile_one_job;
                    }
                    let submit_attempt = facets_sync::attempt_report_for_relay_failure(&failure);
                    match failure {
                        RelayFailureClass::Retryable(error_class) => {
                            crate::spaces::space_membership_transition::record_membership_transition(
                                self,
                                crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                                "retryable",
                                Some(job.base_epoch),
                                Some(job.resulting_epoch),
                            );
                            if carries_admission_reservation
                                && crate::InviteAdmissionRefusal::class_refused_after_duplicate_lookup(
                                    &error_class,
                                )
                            {
                                self.discard_refused_admission_candidate(&job.job_id)
                                    .map_err(MembershipReconciliationDrainError::Store)?;
                                crate::spaces::space_membership_transition::record_membership_transition(
                                    self,
                                    crate::RuntimeDiagnosticStage::CANDIDATE_DISCARD,
                                    "refused-after-duplicate-lookup",
                                    Some(job.base_epoch),
                                    Some(job.resulting_epoch),
                                );
                                report.retryable_failures += 1;
                                break 'reconcile_one_job;
                            }
                            if carries_admission_reservation
                                && error_class == "admission-frozen"
                                && if lease_lapsed {
                                    self.discard_refused_admission_candidate(&job.job_id)
                                        .map_err(MembershipReconciliationDrainError::Store)?
                                } else {
                                    self.store
                                        .main_store_handle_lock_or_record_unavailable(self.diagnostics).map_err(MembershipReconciliationDrainError::Store)?
                                        .reset_expired_space_admission_candidate(
                                            &job.job_id,
                                            now_unix_ms,
                                        ).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })
                                        .map_err(MembershipReconciliationDrainError::Store)?
                                }
                            {
                                self.host.spaces_epoch_owner().release_epoch_of_change(
                                    self.store,
                                    self.diagnostics,
                                    &job.client_mutation_id,
                                    facets_runtime_foundation::SpaceEpochRelease::LetGo,
                                );
                                crate::spaces::space_membership_transition::record_membership_transition(
                                    self,
                                    crate::RuntimeDiagnosticStage::CANDIDATE_DISCARD,
                                    "lease-expired",
                                    Some(job.base_epoch),
                                    Some(job.resulting_epoch),
                                );
                                report.retryable_failures += 1;
                                break 'reconcile_one_job;
                            }
                            self.settle_membership_job(
                                &job,
                                AttemptReport::RelayUnreachable,
                                &error_class,
                                now_unix_ms,
                            )?;
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                        RelayFailureClass::Refused(error_class)
                        | RelayFailureClass::RequestInvalid(error_class) => {
                            if closing {
                                self.settle_membership_job(
                                    &job,
                                    AttemptReport::RelayRefused,
                                    "space-closing",
                                    now_unix_ms,
                                )?;
                                report.retryable_failures += 1;
                                break 'reconcile_one_job;
                            }
                            crate::spaces::space_membership_transition::record_membership_transition(
                                self,
                                crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                                "retryable",
                                Some(job.base_epoch),
                                Some(job.resulting_epoch),
                            );
                            self.settle_membership_job(
                                &job,
                                submit_attempt,
                                &error_class,
                                now_unix_ms,
                            )?;
                            report.retryable_failures += 1;
                            break 'reconcile_one_job;
                        }
                    }
                }
            }
        }

        Ok(report)
    }
    pub(crate) async fn drain_pending_space_membership_reconciliation_for_sync_progress_with_transport_async<
        T,
    >(
        &self,
        grant: &SpaceSyncGrant,
        transport: &mut T,
        now_unix_ms: u64,
    ) -> Result<
        MembershipReconciliationDrainReport,
        facets_runtime_foundation::SyncProgressExecutorHandoff,
    >
    where
        T: AsyncMembershipReconciliationTransport
            + facets_sync::AsyncRelayTransport<Error = RelayClientError>
            + ?Sized,
    {
        self.drain_pending_space_membership_reconciliation_for_validated_grant_with_transport_async(
            grant,
            transport,
            now_unix_ms,
        )
        .await
        .map_err(|error| error.into_membership_reconciliation_sync_progress_handoff(self))
    }

    fn claim_next_membership_reconciliation_job(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<
        Option<StoredSpaceMembershipReconciliationJob>,
        MembershipReconciliationDrainError<RelayClientError>,
    > {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .claim_next_space_membership_reconciliation_job(space_id, now_unix_ms)
            .map_err(MembershipReconciliationDrainError::Store)
    }

    fn reload_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<
        StoredSpaceMembershipReconciliationJob,
        MembershipReconciliationDrainError<RelayClientError>,
    > {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .list_space_membership_reconciliation_jobs(&job.space_id)
            .map_err(MembershipReconciliationDrainError::Store)?
            .into_iter()
            .find(|stored| stored.job_id == job.job_id)
            .ok_or(MembershipReconciliationDrainError::Store(
                StoreError::InvalidSpaceMembershipState,
            ))
    }

    fn settle_candidate_authorship_failure(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        error: &RuntimeStoreAccessError,
        closing: bool,
        now_unix_ms: u64,
        report: &mut MembershipReconciliationDrainReport,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        let error_class = error.reason();
        if closing
            || matches!(
                error,
                RuntimeStoreAccessError::Store(StoreError::StoreUnavailable { .. })
                    | RuntimeStoreAccessError::LocalStoreNotOpen { .. }
                    | RuntimeStoreAccessError::SyncGateFailed {
                        reason: crate::SyncGateRefusal::RuntimeBusy,
                        ..
                    }
            )
        {
            self.settle_membership_job(
                job,
                AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                error_class,
                now_unix_ms,
            )?;
            report.retryable_failures += 1;
        } else {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                    crate::RuntimeDiagnosticStage::REMOVAL_CANDIDATE_AUTHORSHIP,
                    crate::RuntimeDiagnosticErrorClass::REMOVAL_CANDIDATE_AUTHORSHIP_FAILED,
                    false,
                ),
            );
            self.settle_membership_job(
                job,
                AttemptReport::ReasonGone(GoneReason::CannotBeAuthored),
                error_class,
                now_unix_ms,
            )?;
            report.terminal_failures += 1;
        }
        Ok(())
    }

    fn mark_membership_reconciliation_accepted(
        &self,
        job_id: &str,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .mark_space_membership_reconciliation_accepted(job_id)
            .map_err(MembershipReconciliationDrainError::Store)?;
        self.join_bundle_sends.check_epoch_publications_now();
        Ok(())
    }

    fn expiry_removal_target_accepted(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<bool, RuntimeStoreAccessError> {
        if !self
            .host
            .spaces_is_pre_admitted_expiry_removal(&job.client_mutation_id)
        {
            return Ok(false);
        }
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(facets_runtime_foundation::RuntimeStoreAccessError::Store)?
            .load_space_member_authority_record(&job.space_id, &job.target_member_id)?
            .is_some_and(|member| member.accepted_at_unix_ms.is_some()))
    }

    fn settle_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        attempt: AttemptReport,
        error_class: &str,
        now_unix_ms: u64,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        let Some(settlement) = facets_sync::settle_attempt(attempt, job.attempt_count, now_unix_ms)
        else {
            return self.mark_membership_reconciliation_accepted(&job.job_id);
        };
        match (settlement.verdict, settlement.next_attempt_unix_ms) {
            (RowVerdict::Wait(wait), None) => {
                self.record_membership_retry(job, error_class, MembershipRetry::Wait(wait))
            }
            (RowVerdict::Retry(_) | RowVerdict::Wait(_), next_attempt_unix_ms) => self
                .record_membership_retry(
                    job,
                    error_class,
                    MembershipRetry::At(next_attempt_unix_ms),
                ),
            (RowVerdict::Refuse(_) | RowVerdict::ReasonGone(_), _) => {
                self.terminalize_stale_membership_job(job, error_class, now_unix_ms)
            }
        }
    }

    fn record_membership_retry(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        error_class: &str,
        retry: MembershipRetry,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?;
        match retry {
            MembershipRetry::At(next_retry_unix_ms) => store
                .mark_space_membership_reconciliation_retryable_failure(
                    &job.job_id,
                    SpaceMembershipReconciliationFailure {
                        error_class: error_class.to_string(),
                        next_retry_unix_ms,
                    },
                ),
            MembershipRetry::Wait(wait) => store.mark_space_membership_reconciliation_waiting(
                &job.job_id,
                error_class,
                wait.kind_label(),
            ),
        }
        .map_err(MembershipReconciliationDrainError::Store)
    }

    fn notify_member_removal_stuck_past_time_limit(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        now_unix_ms: u64,
    ) {
        if job.operation != SpaceMembershipReconciliationOperation::RemoveMember
            || now_unix_ms.saturating_sub(job.created_at_unix_ms)
                < MEMBER_REMOVAL_STUCK_NOTICE_AFTER_MS
            || self
                .host
                .spaces_is_pre_admitted_expiry_removal(&job.client_mutation_id)
        {
            return;
        }
        if self
            .host
            .spaces_enqueue_member_removal_stuck_notice(job.space_id.clone(), &job.job_id)
            .is_err()
        {
            crate::spaces::space_membership_transition::record_membership_transition(
                self,
                crate::RuntimeDiagnosticStage::MEMBER_REMOVAL,
                "stuck-notice-deferred",
                Some(job.base_epoch),
                Some(job.resulting_epoch),
            );
        }
    }

    fn mark_membership_reconciliation_terminal(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        error_class: &str,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .mark_space_membership_reconciliation_terminal_failure(
                &job.job_id,
                SpaceMembershipReconciliationFailure {
                    error_class: error_class.to_string(),
                    next_retry_unix_ms: None,
                },
            )
            .map_err(MembershipReconciliationDrainError::Store)
    }

    fn terminalize_stale_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        error_class: &str,
        now_unix_ms: u64,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        if let Err(diagnostic_discard_error) =
            crate::spaces::space_membership_transition::enqueue_stale_membership_action_notification(
                self, job,
            )
        {
            let diagnostic_discard_step =
                crate::RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_STALE_NOTICE;
            self.diagnostics.record_runtime_local_failure(
                diagnostic_discard_step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_step,
                false,
            );
            self.diagnostics.record_runtime_local_failure(
                diagnostic_discard_step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_error.diagnostic_class(),
                false,
            );
            self.settle_membership_job(
                job,
                AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                "membership-stale-notification-unavailable",
                now_unix_ms,
            )?;
            return Err(MembershipReconciliationDrainError::Store(
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
            ));
        }
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?;
        if store
            .load_space_membership_epoch_transition_candidate(&job.job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(MembershipReconciliationDrainError::Store)?
            .is_some()
        {
            store
                .terminalize_space_membership_epoch_transition_candidate(
                    &job.job_id,
                    SpaceMembershipReconciliationFailure {
                        error_class: error_class.to_string(),
                        next_retry_unix_ms: None,
                    },
                )
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .map_err(MembershipReconciliationDrainError::Store)
        } else {
            drop(store);
            self.mark_membership_reconciliation_terminal(job, error_class)
        }
    }

    pub fn complete_relay_accepted_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        control_relay_sequence: Option<u64>,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        self.promote_relay_accepted_membership_job(job, control_relay_sequence)?;
        self.host.spaces_epoch_owner().release_epoch(
            self.store,
            self.diagnostics,
            &job.space_id,
            &job.client_mutation_id,
            facets_runtime_foundation::SpaceEpochRelease::Applied,
        );
        Ok(())
    }

    fn promote_relay_accepted_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        control_relay_sequence: Option<u64>,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        let candidate_staged = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .load_space_membership_epoch_transition_candidate(&job.job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(MembershipReconciliationDrainError::Store)?
            .is_some();
        if job.operation == SpaceMembershipReconciliationOperation::AdvanceEpoch
            && !candidate_staged
        {
            self.mark_membership_reconciliation_accepted(&job.job_id)?;
            return Ok(());
        }
        crate::spaces::space_membership_transition::record_membership_transition(
            self,
            crate::RuntimeDiagnosticStage::CANDIDATE_PROMOTION,
            "started",
            Some(job.base_epoch),
            Some(job.resulting_epoch),
        );
        let Some(control_relay_sequence) = control_relay_sequence.filter(|sequence| *sequence > 0)
        else {
            crate::spaces::space_membership_transition::record_membership_transition(
                self,
                crate::RuntimeDiagnosticStage::CANDIDATE_PROMOTION,
                "failed",
                Some(job.base_epoch),
                Some(job.resulting_epoch),
            );
            return Err(MembershipReconciliationDrainError::Invariant({
                self.diagnostics.record_runtime_local_failure(crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CONTROL_RECEIPT.as_str(), crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION, crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_RECONCILIATION_CONTROL_RECEIPT, false);
                "membership-control-relay-receipt-missing"
            }));
        };
        let promotion = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics).map_err(MembershipReconciliationDrainError::Store)
            .and_then(|mut store| {
                store
                    .promote_space_membership_epoch_transition_candidate(
                        &job.job_id,
                        control_relay_sequence,
                    ).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); }).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                    .map_err(MembershipReconciliationDrainError::Store)
            });
        crate::spaces::space_membership_transition::record_membership_transition(
            self,
            crate::RuntimeDiagnosticStage::CANDIDATE_PROMOTION,
            if promotion.is_ok() {
                "completed"
            } else {
                "failed"
            },
            Some(job.base_epoch),
            Some(job.resulting_epoch),
        );
        let stored = promotion?;
        self.join_bundle_sends.check_epoch_publications_now();
        if job.operation == SpaceMembershipReconciliationOperation::CloseSpace {
            return self
                .host
                .apply_local_space_closure(
                    &stored.authority.authority.scope_id,
                    &stored.authority.authority.stream_id,
                    stored.authority.authority.accepted_epoch,
                )
                .map_err(|error| match error {
                    crate::MlsArtifactReceiveError::Store(
                        crate::RuntimeStoreAccessError::Store(error),
                    ) => MembershipReconciliationDrainError::Store(error),
                    _ => MembershipReconciliationDrainError::Store(
                        StoreError::InvalidSpaceAuthorityState {
                            cause: facets_store::StoreSpaceAuthorityCause::Direct,
                        },
                    ),
                });
        }
        self.host
            .refresh_membership_runtime_selection(&facets_store::NewSyncAuthorityState {
                authority: stored.authority.authority,
            })
            .map_err(MembershipReconciliationDrainError::Store)?;
        Ok(())
    }

    fn settle_membership_epoch_conflict(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        now_unix_ms: u64,
        report: &mut MembershipReconciliationDrainReport,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        let attempt = if job.operation == SpaceMembershipReconciliationOperation::CloseSpace {
            AttemptReport::RelayRefused
        } else if self.own_epoch_passed_job_base(job)? {
            return self.discard_stale_membership_candidate(job, now_unix_ms, report);
        } else {
            AttemptReport::Waiting(facets_sync::Wait::Process(
                facets_sync::ProcessWait::OwnMembershipCatchUp,
            ))
        };
        self.settle_membership_job(job, attempt, MEMBERSHIP_TRANSITION_SUPERSEDED, now_unix_ms)?;
        report.retryable_failures += 1;
        Ok(())
    }

    fn discard_stale_membership_candidate(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        now_unix_ms: u64,
        report: &mut MembershipReconciliationDrainReport,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        let carries_admission = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                MembershipReconciliationDrainError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?
            .load_space_membership_epoch_transition_candidate(&job.job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(MembershipReconciliationDrainError::Store)?
            .is_some_and(|candidate| candidate.admission_candidate.is_some());
        if carries_admission {
            self.discard_refused_admission_candidate(&job.job_id)
                .map_err(MembershipReconciliationDrainError::Store)?;
        } else if matches!(
            job.operation,
            SpaceMembershipReconciliationOperation::RemoveMember
                | SpaceMembershipReconciliationOperation::UpdateMemberRole
        ) {
            self.store
                .main_store_handle_lock()
                .map_err(|error| {
                    self.diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                    MembershipReconciliationDrainError::Store(StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    })
                })?
                .reset_queued_membership_intent_after_epoch_conflict(&job.job_id)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .map_err(MembershipReconciliationDrainError::Store)?;
        } else {
            return self.end_superseded_membership_job(job, now_unix_ms, report);
        }
        crate::spaces::space_membership_transition::record_membership_transition(
            self,
            crate::RuntimeDiagnosticStage::CANDIDATE_DISCARD,
            "reauthor-after-epoch-conflict",
            Some(job.base_epoch),
            Some(job.resulting_epoch),
        );
        report.retryable_failures += 1;
        Ok(())
    }

    fn own_epoch_passed_job_base(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<bool, MembershipReconciliationDrainError<RelayClientError>> {
        Ok(self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                MembershipReconciliationDrainError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?
            .load_space_authority_record(&job.space_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(MembershipReconciliationDrainError::Store)?
            .is_some_and(|authority| {
                authority.accepted_epoch == authority.current_epoch
                    && authority.current_epoch > job.base_epoch
            }))
    }

    fn end_superseded_membership_job(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        now_unix_ms: u64,
        report: &mut MembershipReconciliationDrainReport,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        crate::spaces::space_membership_transition::record_membership_transition(
            self,
            crate::RuntimeDiagnosticStage::CANDIDATE_DISCARD,
            "started",
            Some(job.base_epoch),
            Some(job.resulting_epoch),
        );
        let settlement = self.settle_membership_job(
            job,
            AttemptReport::ReasonGone(GoneReason::Superseded),
            MEMBERSHIP_TRANSITION_SUPERSEDED,
            now_unix_ms,
        );
        crate::spaces::space_membership_transition::record_membership_transition(
            self,
            crate::RuntimeDiagnosticStage::CANDIDATE_DISCARD,
            if settlement.is_ok() {
                "completed"
            } else {
                "deferred"
            },
            Some(job.base_epoch),
            Some(job.resulting_epoch),
        );
        settlement?;
        report.terminal_failures += 1;
        Ok(())
    }

    pub fn persist_space_membership_relay_roster_projection(
        &self,
        roster: &SpaceMembershipRosterResponse,
    ) -> Result<(), MembershipReconciliationDrainError<RelayClientError>> {
        let projection = NewSpaceMembershipRelayRosterProjection {
            space_id: roster.space_id.clone(),
            accepted_epoch: roster.accepted_epoch,
            current_epoch: roster.current_epoch,
            members: roster
                .members
                .iter()
                .filter_map(|member| {
                    Some(NewSpaceMembershipRelayRosterMember {
                        member_id: member.member_id.clone(),
                        member_key_id: member.member_key_id.clone()?,
                        role: member.role,
                        member_state: relay_state_to_store(member.state),
                        granted_at_epoch: member.granted_at_epoch,
                        publish_denied_at_epoch: member.publish_denied_at_epoch,
                        revoked_at_epoch: member.revoked_at_epoch,
                    })
                })
                .collect(),
        };
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(MembershipReconciliationDrainError::Store)?
            .upsert_space_membership_relay_roster_projection(projection)
            .map(|_| ())
            .map_err(MembershipReconciliationDrainError::Store)
    }
}

pub fn validate_membership_reconciliation_acceptance(
    job: &NewSpaceMembershipReconciliationJob,
    response: &SpaceMembershipReconciliationResponse,
) -> Result<(), RuntimeStoreAccessError> {
    let exact_event = response
        .accepted_event
        .as_ref()
        .map(|event| accepted_event_matches_job(job, event));
    let roster_at_resulting_epoch = response.roster.accepted_epoch == job.resulting_epoch
        && response.roster.current_epoch == job.resulting_epoch;
    let duplicate_past_resulting_epoch = response.status
        == facets_sync::SpaceMembershipReconciliationStatus::Duplicate
        && exact_event == Some(true)
        && response.roster.accepted_epoch == response.roster.current_epoch
        && response.roster.current_epoch > job.resulting_epoch;
    if response.roster.space_id != job.space_id
        || exact_event == Some(false)
        || !(roster_at_resulting_epoch || duplicate_past_resulting_epoch)
        || (job.operation != SpaceMembershipReconciliationOperation::AdvanceEpoch
            && response
                .control_relay_sequence
                .is_none_or(|sequence| sequence == 0))
    {
        return Err(RuntimeStoreAccessError::Store(
            StoreError::InvalidSpaceMembershipState,
        ));
    }
    if duplicate_past_resulting_epoch {
        return Ok(());
    }
    let matching_targets = response
        .roster
        .members
        .iter()
        .filter(|member| member.member_id == job.target_member_id)
        .collect::<Vec<_>>();
    let expected_state = match job.target_state {
        SpaceMembershipState::Active => facets_sync::SpaceMembershipRosterState::Active,
        SpaceMembershipState::Revoked => facets_sync::SpaceMembershipRosterState::Revoked,
    };
    if !matches!(
        matching_targets.as_slice(),
        [target]
            if target.role == job.to_role
                && target.state == expected_state
                && target.granted_at_epoch == job.granted_at_epoch
                && target.publish_denied_at_epoch == job.publish_denied_at_epoch
                && target.revoked_at_epoch == job.revoked_at_epoch
    ) {
        return Err(RuntimeStoreAccessError::Store(
            StoreError::InvalidSpaceMembershipState,
        ));
    }
    Ok(())
}

fn accepted_event_matches_job(
    job: &NewSpaceMembershipReconciliationJob,
    event: &facets_sync::SpaceMembershipAcceptedEvent,
) -> bool {
    event.authority_event_id == job.authority_event_id
        && event.client_mutation_id == job.client_mutation_id
        && event.base_epoch == job.base_epoch
        && event.resulting_epoch == job.resulting_epoch
}

fn key_refresh_lost_its_epoch(
    job: &StoredSpaceMembershipReconciliationJob,
    failure: &RelayFailureClass,
    carries_admission_reservation: bool,
) -> bool {
    is_device_key_refresh(job, carries_admission_reservation)
        && matches!(
            failure,
            RelayFailureClass::Refused(class)
            | RelayFailureClass::RequestInvalid(class)
            | RelayFailureClass::Retryable(class)
                if class == facets_sync::RelayErrorClass::Conflict.as_str()
        )
}

fn is_device_key_refresh(
    job: &StoredSpaceMembershipReconciliationJob,
    carries_admission_reservation: bool,
) -> bool {
    job.operation == SpaceMembershipReconciliationOperation::AdvanceEpoch
        && !carries_admission_reservation
}

const MEMBERSHIP_TRANSITION_SUPERSEDED: &str = "membership-transition-superseded";

fn is_epoch_superseded(failure: &RelayFailureClass) -> bool {
    matches!(failure, RelayFailureClass::Retryable(class) if class == "sync-epoch-superseded")
}

fn closure_reconciliation_request_from_job(
    job: &StoredSpaceMembershipReconciliationJob,
    grant: &SpaceSyncGrant,
    proof: Option<SpaceMembershipReconciliationProof>,
) -> facets_sync::SpaceClosureReconciliationRequest {
    facets_sync::SpaceClosureReconciliationRequest {
        client_mutation_id: job.client_mutation_id.clone(),
        authority_event_id: job.authority_event_id.clone(),
        scope_id: grant.scope_id.clone(),
        actor_member_id: job.actor_member_id.clone(),
        actor_device_id: job.actor_device_id.clone(),
        base_epoch: job.base_epoch,
        resulting_epoch: job.resulting_epoch,
        proof,
    }
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    fn validate_space_closure_acceptance(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        response: &facets_sync::SpaceClosureReconciliationResponse,
    ) -> Result<(), RuntimeStoreAccessError> {
        validate_membership_reconciliation_acceptance(&job.intent(), &response.settlement)?;
        let candidate = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_space_membership_epoch_transition_candidate(&job.job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
        let [artifact] = candidate.sync_transition.artifact_uploads.as_slice() else {
            return Err(StoreError::InvalidKeyingState.into());
        };
        if response.authority_event_id != job.authority_event_id
            || response.commit_identity
                != facets_crypto::mls_commit_sha256_hex(&artifact.commit_bytes)
        {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        let expected = &candidate.sync_transition.authority.authority.participants;
        let actual = &response.settlement.roster.members;
        if !facets_runtime_foundation::membership_policy::MembershipLifecycle::closure_roster_matches_authority(
            expected, actual,
        ) {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        Ok(())
    }
}

pub fn reconciliation_request_from_job(
    job: &NewSpaceMembershipReconciliationJob,
    proof: Option<SpaceMembershipReconciliationProof>,
) -> Result<SpaceMembershipReconciliationRequest, StoreError> {
    Ok(SpaceMembershipReconciliationRequest {
        client_mutation_id: job.client_mutation_id.clone(),
        authority_event_id: job.authority_event_id.clone(),
        operation: match job.operation {
            SpaceMembershipReconciliationOperation::CloseSpace => {
                return Err(StoreError::InvalidSpaceMembershipState)
            }
            SpaceMembershipReconciliationOperation::AdvanceEpoch => {
                facets_sync::SpaceMembershipReconciliationOperation::AdvanceEpoch
            }
            SpaceMembershipReconciliationOperation::RemoveMember => {
                facets_sync::SpaceMembershipReconciliationOperation::RemoveMember
            }
            SpaceMembershipReconciliationOperation::UpdateMemberRole => {
                facets_sync::SpaceMembershipReconciliationOperation::UpdateMemberRole
            }
        },
        actor_member_id: job.actor_member_id.clone(),
        target_member_id: job.target_member_id.clone(),
        target_member_registration_commitment: job.target_member_registration_commitment,
        admission_delivery: job.invite_admission_delivery.as_ref().map(|delivery| {
            facets_sync::SpaceMembershipAdmissionDelivery {
                mailbox_capability: delivery.mailbox_capability.clone(),
                sealed_welcome_base64: base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD,
                    &delivery.sealed_welcome,
                ),
            }
        }),
        retired_device_label: job.retired_device_label.clone(),
        target_role: job.to_role,
        target_state: membership_state_to_relay(job.target_state),
        granted_at_epoch: job.granted_at_epoch,
        publish_denied_at_epoch: job.publish_denied_at_epoch,
        revoked_at_epoch: job.revoked_at_epoch,
        base_epoch: job.base_epoch,
        accepted_epoch: job.resulting_epoch,
        invite_label: None,
        current_epoch: job.resulting_epoch,
        proof,
    })
}

fn membership_state_to_relay(
    state: SpaceMembershipState,
) -> facets_sync::SpaceMembershipRosterState {
    match state {
        SpaceMembershipState::Active => facets_sync::SpaceMembershipRosterState::Active,
        SpaceMembershipState::Revoked => facets_sync::SpaceMembershipRosterState::Revoked,
    }
}

fn relay_state_to_store(state: facets_sync::SpaceMembershipRosterState) -> SpaceMembershipState {
    match state {
        facets_sync::SpaceMembershipRosterState::Active => SpaceMembershipState::Active,
        facets_sync::SpaceMembershipRosterState::Revoked => SpaceMembershipState::Revoked,
        facets_sync::SpaceMembershipRosterState::Frozen => SpaceMembershipState::Active,
    }
}

fn roster_with_reconcile_fallback(
    roster: SpaceMembershipRosterResponse,
    response: SpaceMembershipReconciliationResponse,
) -> SpaceMembershipRosterResponse {
    if roster.members.is_empty() {
        return response.roster;
    }
    roster
}

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_reconciliation_transport::AsyncMembershipReconciliationTransport;

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::{
    MembershipReconciliationDrainError, MembershipReconciliationDrainReport,
};
