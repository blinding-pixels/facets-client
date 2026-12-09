use super::{RuntimeSpaces, SpacesRuntimeHost};
use crate::diagnostics::RuntimeOperationErrorDiagnostic;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::AsyncMlsArtifactReadTransport;
use crate::{RuntimeSyncConfig, RuntimeSyncStartError};
use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::{
    RecoveryWallBudget, RemovedMemberCatchupPendingReason, RemovedMemberCatchupProgress,
    SpaceSyncStep, SyncProgressTransportProvider, INVITE_UPLOAD_MAX_RELAY_CALLS_PER_ITEM,
};
use facets_runtime_foundation::SyncProgressExecutorHandoff;
use facets_store::StoreError;
use facets_sync::{AsyncRelayTransport, RelayClientError};

type MembershipLifecycleSpaces = Vec<(
    facets_sync::SpaceId,
    Result<SpaceSyncGrant, RuntimeSyncStartError>,
)>;

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn membership_lifecycle_spaces(
        &self,
    ) -> Result<MembershipLifecycleSpaces, RuntimeSyncStartError> {
        let mut grants = self.host.locally_authorized_space_grants()?;
        grants.extend(
            crate::spaces::RuntimeSpaces::lifecycle_removal_pending_admission_grants(self)?,
        );
        let mut grants_by_space = std::collections::BTreeMap::<_, Vec<_>>::new();
        for grant in &grants {
            grants_by_space
                .entry(grant.space_id.clone())
                .or_default()
                .push(grant);
        }
        Ok(grants_by_space
            .into_iter()
            .map(|(space_id, grants)| {
                let identity_is_consistent = grants.windows(2).all(|pair| {
                    pair[0].participant_id == pair[1].participant_id
                        && pair[0].device_id == pair[1].device_id
                        && pair[0].grant_epoch == pair[1].grant_epoch
                });
                let grant = if identity_is_consistent {
                    self.host
                        .membership_lifecycle_space_grant_for_space(&space_id)
                } else {
                    Err(RuntimeSyncStartError::SpaceGrantMismatch)
                };
                (space_id, grant)
            })
            .collect())
    }

    fn start_failure_step(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: RuntimeSyncStartError,
    ) -> SpaceSyncStep {
        SpaceSyncStep::Handoff(error.into_sync_progress_executor_handoff(self.host, stage))
    }

    fn observe_membership_grant_after_recovery(
        &self,
        grant: &SpaceSyncGrant,
        now_unix_ms: u64,
    ) -> Option<SpaceSyncStep> {
        let observation = self
            .host
            .observe_membership_lifecycle_space_grant_for_space(&grant.space_id)
            .and_then(|observation| {
                let mut expected = grant.clone();
                expected.accepted_epoch = observation.grant.accepted_epoch;
                if observation.grant != expected {
                    return Err(RuntimeSyncStartError::SpaceGrantMismatch);
                }
                match observation.state {
                    facets_store::SpaceGrantState::Active
                    | facets_store::SpaceGrantState::RemovalPending
                    | facets_store::SpaceGrantState::Revoked
                    | facets_store::SpaceGrantState::Denied => Ok(observation),
                    _ => Err(RuntimeSyncStartError::SpaceGrantMismatch),
                }
            });
        let observation = match observation {
            Ok(observation) => observation,
            Err(error) => {
                return Some(self.start_failure_step(
                    crate::RuntimeDiagnosticStage::ATTENTION_MEMBERSHIP_GRANT,
                    error,
                ))
            }
        };
        if matches!(
            observation.state,
            facets_store::SpaceGrantState::Revoked | facets_store::SpaceGrantState::Denied
        ) {
            return Some(SpaceSyncStep::Removed);
        }
        self.host.set_periodic_pull_deadline(
            &RuntimeSyncConfig::for_space_grant(&observation.grant),
            now_unix_ms,
        );
        None
    }

    pub async fn advance_space_authority<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> SpaceSyncStep
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        let grant = match self
            .host
            .current_persisted_space_grant_for_sync_path(&config.scope_id, &config.stream_id)
        {
            Ok(grant) => grant,
            Err(error) => {
                return self.start_failure_step(
                    crate::RuntimeDiagnosticStage::WORKSPACE_GRANT_UNAVAILABLE,
                    error,
                )
            }
        };
        let catchup = facets_clock_entropy::timeout(
            RecoveryWallBudget::wall_budget(),
            self.host
                .advance_next_authority_frontier_for_sync_progress_with_transport_async(
                    transport,
                    config,
                    None,
                    &mut RecoveryWallBudget::new(),
                ),
        )
        .await;
        use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::MembershipAuthorityCatchupProgress as Catchup;
        match catchup {
            Ok(Ok(Catchup::Applied {
                follow_up_required, ..
            })) => self
                .observe_membership_grant_after_recovery(&grant, now_unix_ms)
                .unwrap_or(SpaceSyncStep::Progressed {
                    follow_up: follow_up_required,
                }),
            Ok(Ok(Catchup::SelfRemoved)) => SpaceSyncStep::Removed,
            Ok(Ok(
                Catchup::RemovedMemberCatchupPending
                | Catchup::ArtifactPending
                | Catchup::AuthorityControlPending { .. },
            )) => SpaceSyncStep::Waiting(facets_sync::Wake::Retry),
            Ok(Err(handoff)) => SpaceSyncStep::Handoff(handoff),
            Err(facets_clock_entropy::Elapsed { .. }) => {
                self.host.spaces_record_sync_progress_fixed_cause(
                    crate::RuntimeDiagnosticStage::SYNC_RECOVERY_AUTHORITY_FRONTIER_TIMEOUT,
                    crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                    true,
                );
                SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
            }
        }
    }

    pub async fn step_space_membership_change<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> SpaceSyncStep
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + crate::AsyncMembershipReconciliationTransport
            + Send
            + ?Sized,
    {
        let grant = match self
            .host
            .current_persisted_space_grant_for_sync_path(&config.scope_id, &config.stream_id)
        {
            Ok(grant) => grant,
            Err(error) => {
                return self.start_failure_step(
                    crate::RuntimeDiagnosticStage::WORKSPACE_GRANT_UNAVAILABLE,
                    error,
                )
            }
        };
        let reconciliation = facets_clock_entropy::timeout(
            RecoveryWallBudget::wall_budget(),
            self.drain_pending_space_membership_reconciliation_for_sync_progress_with_transport_async(
                &grant,
                transport,
                now_unix_ms,
            ),
        )
        .await;
        match reconciliation {
            Ok(Ok(_)) if self.membership_change_waits_on_other_work(&grant.space_id) => {
                SpaceSyncStep::Waiting(facets_sync::Wake::LocalChange)
            }
            Ok(Ok(_)) => self
                .observe_membership_grant_after_recovery(&grant, now_unix_ms)
                .unwrap_or(SpaceSyncStep::Progressed { follow_up: false }),
            Ok(Err(handoff)) => SpaceSyncStep::Handoff(handoff),
            Err(facets_clock_entropy::Elapsed { .. }) => {
                self.host.spaces_record_sync_progress_fixed_cause(
                    crate::RuntimeDiagnosticStage::MEMBERSHIP_RECONCILIATION_TIMEOUT,
                    crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                    true,
                );
                SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
            }
        }
    }

    fn membership_change_waits_on_other_work(&self, space_id: &facets_sync::SpaceId) -> bool {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return false;
        };
        match store.list_space_membership_reconciliation_jobs(space_id) {
            Ok(jobs) => jobs.iter().any(|job| {
                job.status == facets_store::SpaceMembershipReconciliationStatus::Pending
                    && job.wait_kind.is_some()
            }),
            Err(error) => {
                self.host.spaces_record_sync_progress_fixed_cause(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    facets_runtime_foundation::runtime_sync_store_error_class(&error),
                    true,
                );
                false
            }
        }
    }

    pub async fn reupload_retained_membership_commits<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
    ) -> SpaceSyncStep
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + crate::AsyncMembershipReconciliationTransport
            + Send
            + ?Sized,
    {
        let grant = match self
            .host
            .current_persisted_space_grant_for_sync_path(&config.scope_id, &config.stream_id)
        {
            Ok(grant) => grant,
            Err(error) => {
                return self.start_failure_step(
                    crate::RuntimeDiagnosticStage::WORKSPACE_GRANT_UNAVAILABLE,
                    error,
                )
            }
        };
        let retained = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| store.load_retained_authored_membership_commits(&grant.space_id));
        let retained = match retained {
            Ok(retained) => retained,
            Err(error) => {
                self.host.spaces_record_sync_progress_fixed_cause(
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    facets_runtime_foundation::runtime_sync_store_error_class(&error),
                    true,
                );
                return SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
            }
        };
        if retained.is_empty() {
            return SpaceSyncStep::Settled;
        }
        let mut relay_epoch = match self
            .host
            .fetch_authority_change_roster(&grant.space_id, transport)
            .await
        {
            Ok(roster) => roster.current_epoch,
            Err(error) => {
                self.host.spaces_record_sync_progress_fixed_cause(
                    crate::RuntimeDiagnosticStage::ROSTER_REFRESH,
                    crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()),
                    true,
                );
                return SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
            }
        };
        let mut reuploaded = false;
        for commit in &retained {
            if commit.job.resulting_epoch <= relay_epoch {
                continue;
            }
            if commit.job.base_epoch != relay_epoch {
                break;
            }
            let request = self
                .host
                .spaces_submit_artifacts_from_candidate_upload(&commit.artifact)
                .and_then(|artifacts| {
                    crate::space_membership_relay_reconciliation::reconciliation_request_from_job(
                        &commit.job.intent(),
                        Some(facets_sync::SpaceMembershipReconciliationProof {
                            control_envelope: commit.control_envelope.clone(),
                            reserved_at_relay_sequence: None,
                            mls_artifacts: facets_sync::SubmitMlsArtifactsBody { artifacts },
                        }),
                    )
                });
            let request = match request {
                Ok(request) => request,
                Err(error) => {
                    self.host.spaces_record_sync_progress_fixed_cause(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        facets_runtime_foundation::runtime_sync_store_error_class(&error),
                        false,
                    );
                    return SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
                }
            };
            if commit.job.operation
                == facets_store::SpaceMembershipReconciliationOperation::RemoveMember
            {
                let [native_stream_id, opaque_stream_id] = self
                    .host
                    .spaces_removal_freeze_head_stream_ids(&grant.space_id, &grant.stream_id);
                let mut reconciliation = request.clone();
                reconciliation.operation =
                    facets_sync::SpaceMembershipReconciliationOperation::FreezeMember;
                reconciliation.proof = None;
                if let Err(error) = self
                    .host
                    .freeze_for_authority_change(
                        &grant.space_id,
                        transport,
                        crate::runtime_capabilities::space_authority_change_delivery::AuthorityChangeFreeze::Membership(
                            facets_sync::SpaceMembershipFreezeRequest {
                                reconciliation,
                                native_stream_id,
                                opaque_stream_id,
                            },
                        ),
                    )
                    .await
                {
                    self.host.spaces_record_sync_progress_fixed_cause(
                        crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                        crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()),
                        true,
                    );
                    return SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
                }
            }
            if let Err(error) = self
                .host
                .submit_reconciliation(&grant.space_id, transport, request)
                .await
            {
                self.host.spaces_record_sync_progress_fixed_cause(
                    crate::RuntimeDiagnosticStage::RELAY_SUBMIT,
                    crate::diagnostics::runtime_relay_diagnostic_class(error.diagnostic_class()),
                    true,
                );
                return SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
            }
            relay_epoch = commit.job.resulting_epoch;
            reuploaded = true;
        }
        if reuploaded {
            SpaceSyncStep::Progressed { follow_up: true }
        } else {
            SpaceSyncStep::Settled
        }
    }

    pub async fn upload_space_invite<P>(
        &self,
        provider: &P,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> SpaceSyncStep
    where
        P: SyncProgressTransportProvider,
    {
        let provided = match provider.invite_transport(
            RecoveryWallBudget::wall_budget() / INVITE_UPLOAD_MAX_RELAY_CALLS_PER_ITEM,
        ) {
            Ok(provided) => provided,
            Err(handoff) => return SpaceSyncStep::Handoff(handoff),
        };
        let cloud_session_fence = provided.cloud_session_fence;
        let upload = match self
            .host
            .drain_scoped_invite_upload_for_sync_progress(
                provided.transport,
                space_id.clone(),
                now_unix_ms,
            )
            .await
        {
            Ok(upload) => upload,
            Err(handoff) => return SpaceSyncStep::Handoff(handoff),
        };
        let outcome = match upload {
            Ok(outcome) => outcome,
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_cause = if diagnostic_discard_error.is_cancelled() {
                    crate::RuntimeDiagnosticErrorClass::SPACES_INVITE_UPLOAD_JOIN_CANCELLED
                } else {
                    crate::RuntimeDiagnosticErrorClass::SPACES_INVITE_UPLOAD_JOIN_PANICKED
                };
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                self.host.spaces_record_sync_progress_fixed_cause(
                    crate::RuntimeDiagnosticStage::SCOPED_INVITE_UPLOAD_WORKER_JOIN,
                    crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_WORKER_JOIN_FAILED,
                    true,
                );
                return SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
            }
        };
        if let Some(cause) = outcome.cause {
            self.diagnostics.record_runtime_operation_error(cause);
        }
        if outcome.cloud_session_expired {
            if let Some(fence) = cloud_session_fence.as_ref() {
                self.host
                    .clear_current_cloud_session_after_sync_progress_auth_rejection(true, fence);
            }
        }
        match outcome.handoff {
            SyncProgressExecutorHandoff::ReclassifyDurableState if outcome.attempted => {
                SpaceSyncStep::Progressed { follow_up: false }
            }
            SyncProgressExecutorHandoff::ReclassifyDurableState => SpaceSyncStep::Settled,
            handoff => SpaceSyncStep::Handoff(handoff),
        }
    }

    pub async fn catch_up_removed_member<T>(
        &self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        now_unix_ms: u64,
    ) -> SpaceSyncStep
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        let first_observed = match self.removal_pending_first_observed_unix_ms(config) {
            Ok(first_observed) => first_observed,
            Err(error) => {
                self.diagnostics.record_runtime_operation_error(
                    RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::REMOVAL_PENDING_STATE,
                        {
                            self.diagnostics.record_store_error_causes(
                                crate::RuntimeDiagnosticStage::REMOVAL_PENDING_STATE,
                                &error,
                            );
                            crate::runtime_sync_store_error_class(&error)
                        },
                        true,
                    ),
                );
                return SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
            }
        };
        let proof_window_elapsed = self
            .host
            .spaces_removal_proof_window_elapsed(now_unix_ms, first_observed);
        let removal = facets_clock_entropy::timeout(
            RecoveryWallBudget::wall_budget(),
            crate::spaces::RuntimeSpaces::lifecycle_complete_removed_member_catchup_for_sync_progress_with_transport_async(
                self,
                transport,
                &config.scope_id,
                &config.stream_id,
                config.accepted_epoch,
                None,
                &mut RecoveryWallBudget::new(),
            ),
        )
        .await;
        let reason = match removal {
            Ok(Ok(RemovedMemberCatchupProgress::SelfRemoved)) => return SpaceSyncStep::Removed,
            Ok(Ok(RemovedMemberCatchupProgress::Pending(reason))) => reason,
            Ok(Err(SyncProgressExecutorHandoff::ScopeDenied)) => {
                RemovedMemberCatchupPendingReason::EntitledReplay
            }
            Ok(Err(handoff)) => return SpaceSyncStep::Handoff(handoff),
            Err(facets_clock_entropy::Elapsed { .. }) => {
                crate::spaces::RuntimeSpaces::lifecycle_record_removed_member_catchup_timeout(
                    self,
                    crate::RuntimeDiagnosticStage::SYNC_RECOVERY_REMOVED_MEMBER_CATCHUP_TIMEOUT,
                );
                RemovedMemberCatchupPendingReason::EntitledReplay
            }
        };
        let pending_stage = match reason {
            RemovedMemberCatchupPendingReason::IntermediateFrontier => {
                return SpaceSyncStep::Progressed { follow_up: true }
            }
            RemovedMemberCatchupPendingReason::EntitledReplay => {
                crate::RuntimeDiagnosticStage::ENTITLED_REPLAY_PENDING
            }
            RemovedMemberCatchupPendingReason::AuthorityControl => {
                crate::RuntimeDiagnosticStage::AUTHORITY_CONTROL_PENDING
            }
            RemovedMemberCatchupPendingReason::RemovalArtifact => {
                crate::RuntimeDiagnosticStage::REMOVAL_ARTIFACT_PENDING
            }
        };
        if proof_window_elapsed {
            self.diagnostics.record_runtime_operation_error(
                RuntimeOperationErrorDiagnostic::sync_progress(
                    pending_stage,
                    crate::RuntimeDiagnosticErrorClass::RELAY_SCOPE_DENIED,
                    false,
                ),
            );
        }
        SpaceSyncStep::Waiting(facets_sync::Wake::Retry)
    }

    pub fn removal_pending_first_observed_unix_ms(
        &self,
        config: &RuntimeSyncConfig,
    ) -> Result<Option<u64>, StoreError> {
        let vault_id = self
            .authority
            .lock_account_binding()
            .map_err(
                |std::sync::PoisonError { .. }| StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
            )?
            .as_ref()
            .map(|binding| binding.vault_id.clone());
        let Some(vault_id) = vault_id else {
            return Ok(None);
        };
        let record = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_space_grant_record(&vault_id, &config.scope_id, &config.stream_id)?;
        Ok(record
            .filter(|record| record.grant_state == facets_store::SpaceGrantState::RemovalPending)
            .map(|record| record.updated_at_unix_ms))
    }
}
