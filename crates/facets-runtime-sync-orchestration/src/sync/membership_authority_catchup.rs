use facets_sync::{
    AsyncRelayTransport, RelayClientError, ReplayApplicationReport, ReplayApplyConfig,
};

use crate::openmls_replay_fallback_guard_for_current_authority;
use crate::openmls_replay_fallback_guard_for_pending_authority_transition;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::sync::configured_relay_sync::sync_store_error_to_start_error;
use crate::sync_authority_from_store;
use crate::MlsArtifactReceiveError;
use crate::RuntimeSyncConfig;
use crate::RuntimeSyncStartError;
use facets_runtime_foundation::AsyncMlsArtifactReadTransport;
use facets_runtime_foundation::RuntimeSyncCycleError;
use facets_runtime_foundation::RuntimeSyncCycleReport;
use facets_runtime_foundation::TransitionStep;
use facets_runtime_foundation::TransitionWait;

#[derive(Clone, Copy)]
enum AuthorityCatchupGate {
    ProductService,
    MembershipLifecycle,
}

impl<'a, H: crate::sync::SyncAuthorityProgressionHost>
    crate::sync::RuntimeSyncAuthorityProgression<'a, H>
{
    pub fn lifecycle_observe_sync_progress_membership(
        runtime: &Self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<MembershipSyncProgressObservation, RuntimeSyncStartError> {
        if facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_space_id(stream_id).is_some() {
            let grant = runtime
                .host
                .projected_document_lane_grant_for_sync_path(scope_id, stream_id)
                .map_err(RuntimeSyncStartError::from)?
                .ok_or(RuntimeSyncStartError::SpaceGrantRequired)?;
            return Ok(MembershipSyncProgressObservation {
                grant: MembershipSyncProgressGrantFact::Active,
                space_id: grant.space_id.clone(),
                observed_grant: grant,
                authority_transition_pending: false,
            });
        }
        let observation = runtime.observe_persisted_space_grant_for_sync(scope_id, stream_id)?;
        let state = observation.state;
        let grant = observation.grant;
        let space_id = grant.space_id.clone();

        let (grant_fact, gate) = match state {
            facets_store::SpaceGrantState::Active => (
                MembershipSyncProgressGrantFact::Active,
                AuthorityCatchupGate::ProductService,
            ),
            facets_store::SpaceGrantState::RemovalPending => (
                MembershipSyncProgressGrantFact::RemovalPending,
                AuthorityCatchupGate::MembershipLifecycle,
            ),
            facets_store::SpaceGrantState::Revoked | facets_store::SpaceGrantState::Denied => {
                return Ok(MembershipSyncProgressObservation {
                    grant: MembershipSyncProgressGrantFact::Removed,
                    space_id,
                    observed_grant: grant,
                    authority_transition_pending: false,
                });
            }
            facets_store::SpaceGrantState::Paused | facets_store::SpaceGrantState::Unavailable => {
                return Err(RuntimeSyncStartError::SpaceGrantMismatch);
            }
        };

        let superseded_transition_pending = runtime
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                runtime
                    .diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            })?
            .list_space_membership_reconciliation_jobs(&space_id)
            .map_err(|error| sync_store_error_to_start_error(runtime.diagnostics, error))?
            .iter()
            .any(|job| {
                job.last_error_class.as_deref() == Some("membership-transition-superseded")
                    && (job.operation
                        == facets_store::SpaceMembershipReconciliationOperation::CloseSpace
                        || job.base_epoch >= grant.accepted_epoch)
            });
        let authority_transition_pending =
            Self::lifecycle_authority_transition_is_incomplete_with_gate(runtime, &grant, gate)?
                || superseded_transition_pending;
        Ok(MembershipSyncProgressObservation {
            grant: grant_fact,
            space_id,
            observed_grant: grant,
            authority_transition_pending,
        })
    }

    pub async fn lifecycle_complete_required_authority_catchup_for_sync_progress_with_transport_within_async<
        T,
    >(
        runtime: &Self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        report: &mut RuntimeSyncCycleReport,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> Result<
        RequiredAuthorityCatchupOutcome,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    >
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Self::lifecycle_complete_required_authority_catchup_async(
            runtime, transport, config, report, budget,
        )
        .await
        .map_err(|error| error.into_membership_authority_catchup_sync_progress_handoff(runtime))
    }

    async fn lifecycle_complete_required_authority_catchup_async<T>(
        runtime: &Self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        report: &mut RuntimeSyncCycleReport,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> Result<RequiredAuthorityCatchupOutcome, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        match Self::lifecycle_advance_next_authority_frontier_with_transport_async(
            runtime, transport, config, None, budget,
        )
        .await?
        {
            MembershipAuthorityCatchupProgress::ArtifactPending
            | MembershipAuthorityCatchupProgress::RemovedMemberCatchupPending => {
                Ok(RequiredAuthorityCatchupOutcome::Waiting)
            }
            MembershipAuthorityCatchupProgress::AuthorityControlPending { replay } => {
                report.replay.absorb(replay);
                Ok(RequiredAuthorityCatchupOutcome::Waiting)
            }
            MembershipAuthorityCatchupProgress::SelfRemoved => {
                Ok(RequiredAuthorityCatchupOutcome::Advanced {
                    follow_up_required: false,
                })
            }
            MembershipAuthorityCatchupProgress::Applied {
                replay,
                follow_up_required,
            } => {
                report.replay.absorb(replay);
                Ok(RequiredAuthorityCatchupOutcome::Advanced { follow_up_required })
            }
        }
    }

    pub async fn lifecycle_advance_next_authority_frontier_for_sync_progress_with_transport_async<
        T,
    >(
        runtime: &Self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> Result<
        MembershipAuthorityCatchupProgress,
        crate::sync::product_sync_progress::SyncProgressExecutorHandoff,
    >
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Self::lifecycle_advance_next_authority_frontier_with_transport_async(
            runtime,
            transport,
            config,
            live_generation,
            budget,
        )
        .await
        .map_err(|error| error.into_membership_authority_catchup_sync_progress_handoff(runtime))
    }

    async fn lifecycle_advance_next_authority_frontier_with_transport_async<T>(
        runtime: &Self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> Result<MembershipAuthorityCatchupProgress, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        let progress = Self::lifecycle_advance_next_authority_frontier_step_with_transport_async(
            runtime,
            transport,
            config,
            live_generation,
            facets_sync::RelayHeadAccess::Served,
            budget,
        )
        .await?;
        Ok(match progress {
            AuthorityFrontierStepProgress::ArtifactPending => {
                MembershipAuthorityCatchupProgress::ArtifactPending
            }
            AuthorityFrontierStepProgress::AuthorityControlPending { replay } => {
                MembershipAuthorityCatchupProgress::AuthorityControlPending { replay }
            }
            AuthorityFrontierStepProgress::TerminalSelfRemovalAuthenticated { proof } => {
                match runtime
                    .host
                    .complete_self_removal_after_authenticated_terminal_commit_with_transport_async(
                        transport,
                        config,
                        live_generation,
                        proof,
                        budget,
                    )
                    .await?
                {
                    facets_runtime_foundation::RemovedMemberCatchupProgress::Pending(_) => {
                        MembershipAuthorityCatchupProgress::RemovedMemberCatchupPending
                    }
                    facets_runtime_foundation::RemovedMemberCatchupProgress::SelfRemoved => {
                        MembershipAuthorityCatchupProgress::SelfRemoved
                    }
                }
            }
            AuthorityFrontierStepProgress::Applied {
                replay,
                follow_up_required,
            } => MembershipAuthorityCatchupProgress::Applied {
                replay,
                follow_up_required,
            },
        })
    }

    pub async fn lifecycle_advance_next_authority_frontier_step_after_entitled_replay_with_transport_async<
        T,
    >(
        runtime: &Self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> Result<AuthorityFrontierStepProgress, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Self::lifecycle_advance_next_authority_frontier_step_with_transport_async(
            runtime,
            transport,
            config,
            live_generation,
            facets_sync::RelayHeadAccess::WithheldFromThisDevice,
            budget,
        )
        .await
    }

    async fn lifecycle_advance_next_authority_frontier_step_with_transport_async<T>(
        runtime: &Self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        relay_head: facets_sync::RelayHeadAccess,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> Result<AuthorityFrontierStepProgress, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        let triggering_grant = runtime
            .persisted_membership_lifecycle_grant_for_authority(
                &config.scope_id,
                &config.stream_id,
                config.accepted_epoch,
            )
            .map_err(|error| {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::TRIGGERING_GRANT,
                    "failed",
                );
                MembershipAuthorityCatchupError::Cycle(RuntimeSyncCycleError::Start(error))
            })?;
        let grant = runtime
            .membership_lifecycle_space_grant_for_space(&triggering_grant.space_id)
            .and_then(|grant| {
                if grant.scope_id == triggering_grant.scope_id {
                    Ok(grant)
                } else {
                    Err(RuntimeSyncStartError::SpaceGrantMismatch)
                }
            })
            .map_err(|error| {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::CANONICAL_SPACE_GRANT,
                    "failed",
                );
                MembershipAuthorityCatchupError::Cycle(RuntimeSyncCycleError::Start(error))
            })?;
        if grant.stream_id != triggering_grant.stream_id {
            report_membership_authority_recovery(
                runtime,
                crate::RuntimeDiagnosticStage::CANONICAL_SPACE_AUTHORITY_ROUTE,
                "applied",
            );
        }
        match Self::lifecycle_authority_catchup_context_for_grant(runtime, grant.clone()) {
            Ok(mut context) => {
                context.config.relay_head = relay_head;
                return Self::lifecycle_replay_control_after_installed_keying_async(
                    runtime,
                    transport,
                    &config.scope_id,
                    &grant.device_id,
                    context,
                    live_generation,
                    budget,
                )
                .await;
            }
            Err(RuntimeSyncStartError::SyncKeyingStateMismatch) => {}
            Err(error) => {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::PRE_ARTIFACT_CONTEXT,
                    "failed",
                );
                return Err(MembershipAuthorityCatchupError::Cycle(
                    RuntimeSyncCycleError::Start(error),
                ));
            }
        }
        let mut replay = None;
        let step = loop {
            let step = budget
                .step(async {
                    runtime
                        .host
                        .next_received_epoch_transition_async(
                            &grant.scope_id,
                            &grant.stream_id,
                            &grant.device_id,
                            transport,
                            live_generation,
                        )
                        .await
                        .map_err(MembershipAuthorityCatchupError::ArtifactReceive)
                })
                .await?;
            if replay.is_some()
                || !matches!(
                    step,
                    Some(TransitionStep::WaitingFor(
                        TransitionWait::ReplayBehindControl
                    ))
                )
            {
                break step;
            }
            let context = Self::lifecycle_replay_context_for_grant(runtime, grant.clone(), false)
                .map_err(|error| {
                MembershipAuthorityCatchupError::Cycle(RuntimeSyncCycleError::Start(error))
            })?;
            let Some(settled) = budget
                .step(async {
                    runtime
                        .host
                        .replay_remote_updates_after_mls_keying_catchup_async(
                            transport,
                            context.config,
                            context.authority,
                            live_generation,
                            None,
                        )
                        .await
                        .map_err(|error| {
                            MembershipAuthorityCatchupError::Cycle(RuntimeSyncCycleError::Replay(
                                error,
                            ))
                        })
                })
                .await?
            else {
                break step;
            };
            replay = Some(settled);
        };
        let replay = replay.unwrap_or_default();
        let Some(step) = step else {
            return Ok(AuthorityFrontierStepProgress::ArtifactPending);
        };
        match step {
            TransitionStep::Applied => {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::AUTHORITY_TRANSITION,
                    "applied",
                );
                Ok(AuthorityFrontierStepProgress::Applied {
                    replay,
                    follow_up_required: true,
                })
            }
            TransitionStep::WaitingFor(TransitionWait::CommitNotPublished) => {
                Ok(AuthorityFrontierStepProgress::ArtifactPending)
            }
            TransitionStep::WaitingFor(_) => {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::AUTHORITY_CONTROL_REPLAY,
                    "waiting",
                );
                Ok(AuthorityFrontierStepProgress::AuthorityControlPending { replay })
            }
            TransitionStep::Refused(refusal) => {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::AUTHORITY_TRANSITION,
                    "failed",
                );
                Err(MembershipAuthorityCatchupError::ArtifactReceive(
                    MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::Classified(
                        refusal.diagnostic_class(),
                    )),
                ))
            }
            TransitionStep::SelfRemoved(proof) => {
                runtime
                    .host
                    .mark_authenticated_terminal_self_removal_pending(
                        &config.scope_id,
                        &config.stream_id,
                        config.accepted_epoch,
                    )?;
                Ok(AuthorityFrontierStepProgress::TerminalSelfRemovalAuthenticated { proof })
            }
        }
    }

    async fn lifecycle_replay_control_after_installed_keying_async<T>(
        runtime: &Self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        target_device_id: &str,
        context: MembershipAuthorityCatchupContext,
        live_generation: Option<u64>,
        budget: &mut crate::sync::product_sync_progress::RecoveryWallBudget,
    ) -> Result<AuthorityFrontierStepProgress, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        let canonical_stream_id = context.config.stream_id.clone();
        let catchup_report = budget
            .step(async {
                runtime
                    .host
                    .replay_remote_updates_after_mls_keying_catchup_async(
                        transport,
                        context.config,
                        context.authority,
                        live_generation,
                        None,
                    )
                    .await
                    .map_err(|error| {
                        MembershipAuthorityCatchupError::Cycle(RuntimeSyncCycleError::Replay(error))
                    })
            })
            .await?;
        let Some(catchup_report) = catchup_report else {
            return Ok(AuthorityFrontierStepProgress::AuthorityControlPending {
                replay: ReplayApplicationReport::default(),
            });
        };
        let step = budget
            .step(async {
                runtime
                    .host
                    .apply_control_after_installed_keying_async(
                        scope_id,
                        &canonical_stream_id,
                        target_device_id,
                        transport,
                        live_generation,
                    )
                    .await
                    .map_err(MembershipAuthorityCatchupError::ArtifactReceive)
            })
            .await?;
        match step {
            Some(TransitionStep::Applied) => {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::AUTHORITY_TRANSITION,
                    "applied",
                );
                Ok(AuthorityFrontierStepProgress::Applied {
                    replay: catchup_report,
                    follow_up_required: true,
                })
            }
            None | Some(TransitionStep::WaitingFor(_)) => {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::AUTHORITY_CONTROL_REPLAY,
                    "waiting",
                );
                Ok(AuthorityFrontierStepProgress::AuthorityControlPending {
                    replay: catchup_report,
                })
            }
            Some(TransitionStep::Refused(refusal)) => {
                report_membership_authority_recovery(
                    runtime,
                    crate::RuntimeDiagnosticStage::AUTHORITY_TRANSITION,
                    "failed",
                );
                Err(MembershipAuthorityCatchupError::ArtifactReceive(
                    MlsArtifactReceiveError::Crypto(crate::MlsArtifactCryptoError::Classified(
                        refusal.diagnostic_class(),
                    )),
                ))
            }
            Some(TransitionStep::SelfRemoved(_)) => Err(
                MembershipAuthorityCatchupError::ArtifactReceive(MlsArtifactReceiveError::Store(
                    facets_store::StoreError::InvalidKeyingState.into(),
                )),
            ),
        }
    }

    fn lifecycle_authority_transition_is_incomplete_with_gate(
        runtime: &Self,
        grant: &SpaceSyncGrant,
        gate: AuthorityCatchupGate,
    ) -> Result<bool, RuntimeSyncStartError> {
        let gate_result = match gate {
            AuthorityCatchupGate::ProductService => runtime.ensure_product_service_sync_gates(
                &grant.scope_id,
                &grant.stream_id,
                grant.accepted_epoch,
            ),
            AuthorityCatchupGate::MembershipLifecycle => runtime
                .ensure_membership_lifecycle_sync_gates(
                    &grant.scope_id,
                    &grant.stream_id,
                    grant.accepted_epoch,
                ),
        };
        let gate_result = match (gate, gate_result) {
            (
                AuthorityCatchupGate::ProductService,
                Err(RuntimeSyncStartError::SyncKeyingStateMismatch),
            ) => runtime.ensure_membership_lifecycle_sync_gates(
                &grant.scope_id,
                &grant.stream_id,
                grant.accepted_epoch,
            ),
            (_, result) => result,
        };
        gate_result.inspect_err(|error| {
            report_membership_authority_failure(
                runtime,
                crate::RuntimeDiagnosticStage::CATCHUP_SYNC_GATES,
                error,
            );
        })?;
        let mut store = runtime.store.main_store_handle_lock().map_err(|error| {
            runtime
                .diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            }
        })?;
        let authority = store
            .load_sync_authority_state(&grant.scope_id, &grant.stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        runtime
                            .diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(|error| sync_store_error_to_start_error(runtime.diagnostics, error))?
            .ok_or(RuntimeSyncStartError::SyncAuthorityRequired)?;
        if authority.authority.accepted_epoch != grant.accepted_epoch {
            return Err(RuntimeSyncStartError::AcceptedEpochMismatch {
                configured: grant.accepted_epoch,
                authority: authority.authority.accepted_epoch,
            });
        }
        let next_epoch = grant
            .accepted_epoch
            .checked_add(1)
            .ok_or(RuntimeSyncStartError::SyncKeyingStateMismatch)?;
        Ok(store
            .load_latest_sync_keying_epoch(&grant.scope_id, &grant.stream_id)
            .map_err(|error| sync_store_error_to_start_error(runtime.diagnostics, error))?
            .is_some_and(|stored| stored.epoch.epoch == next_epoch))
    }

    pub fn lifecycle_authority_catchup_context_for_grant(
        runtime: &Self,
        grant: SpaceSyncGrant,
    ) -> Result<MembershipAuthorityCatchupContext, RuntimeSyncStartError> {
        Self::lifecycle_replay_context_for_grant(runtime, grant, true)
    }

    fn lifecycle_replay_context_for_grant(
        runtime: &Self,
        grant: SpaceSyncGrant,
        next_keying_installed: bool,
    ) -> Result<MembershipAuthorityCatchupContext, RuntimeSyncStartError> {
        runtime.ensure_membership_lifecycle_sync_gates(
            &grant.scope_id,
            &grant.stream_id,
            grant.accepted_epoch,
        )?;

        let (authority, keying_epoch) = {
            let mut store = runtime.store.main_store_handle_lock().map_err(|error| {
                runtime
                    .diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    RuntimeSyncStartError::LocalStoreNotOpen {
                        state: LocalRuntimeState::Error,
                    }
                }
            })?;
            let stored_authority = store
                .load_sync_authority_state(&grant.scope_id, &grant.stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| sync_store_error_to_start_error(runtime.diagnostics, error))?
                .ok_or(RuntimeSyncStartError::SyncAuthorityRequired)?;
            let authority = sync_authority_from_store(stored_authority).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority-frontier", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| sync_store_error_to_start_error(runtime.diagnostics, error))?;
            if authority.accepted_epoch != grant.accepted_epoch {
                return Err(RuntimeSyncStartError::AcceptedEpochMismatch {
                    configured: grant.accepted_epoch,
                    authority: authority.accepted_epoch,
                });
            }
            let keyed_epoch = grant
                .accepted_epoch
                .checked_add(u64::from(next_keying_installed))
                .ok_or(RuntimeSyncStartError::SyncKeyingStateMismatch)?;
            let stored_epoch = store
                .load_latest_sync_keying_epoch(&grant.scope_id, &grant.stream_id)
                .map_err(|error| sync_store_error_to_start_error(runtime.diagnostics, error))?
                .ok_or(RuntimeSyncStartError::SyncKeyingStateMismatch)?;
            if stored_epoch.epoch.epoch != keyed_epoch {
                return Err(RuntimeSyncStartError::SyncKeyingStateMismatch);
            }
            (authority, stored_epoch.epoch)
        };

        runtime
            .ensure_stream_authority(
                &authority,
                facets_runtime_foundation::StreamAuthorityCheck::MembershipLifecycle,
            )
            .map_err(|refusal| {
                let (stage, error) = match refusal {
                    facets_runtime_foundation::StreamAuthorityRefusal::Grant(error) => (
                        crate::RuntimeDiagnosticStage::CATCHUP_PERSISTED_GRANT_AUTHORITY,
                        error,
                    ),
                    facets_runtime_foundation::StreamAuthorityRefusal::Capability(error) => (
                        crate::RuntimeDiagnosticStage::CATCHUP_PERSISTED_SPACE_CAPABILITY,
                        error,
                    ),
                };
                report_membership_authority_failure(runtime, stage, &error);
                error
            })?;

        if next_keying_installed {
            openmls_replay_fallback_guard_for_pending_authority_transition(
                runtime.diagnostics,
                keying_epoch,
                &authority,
                &grant.participant_id,
            )
        } else {
            openmls_replay_fallback_guard_for_current_authority(
                runtime.diagnostics,
                keying_epoch,
                &authority,
                &grant.participant_id,
            )
        }
        .inspect_err(|error| {
            report_membership_authority_failure(
                runtime,
                crate::RuntimeDiagnosticStage::CATCHUP_OPENMLS_REPLAY_CONTEXT,
                error,
            );
        })?;

        Ok(MembershipAuthorityCatchupContext {
            config: ReplayApplyConfig {
                scope_id: grant.scope_id,
                stream_id: grant.stream_id,
                accepted_epoch: grant.accepted_epoch,
                after_sequence: None,
                limit: Some(100),
                authority: Some(authority.clone()),
                device_label: None,
                relay_head: facets_sync::RelayHeadAccess::Served,
            },
            authority,
        })
    }
}

fn report_membership_authority_failure(
    runtime: &crate::sync::RuntimeSyncAuthorityProgression<
        '_,
        impl crate::sync::SyncAuthorityProgressionHost,
    >,
    stage: crate::RuntimeDiagnosticStage,
    error: &RuntimeSyncStartError,
) {
    runtime.report_membership_sync_gate_failure(stage, error);
    report_membership_authority_recovery(runtime, stage, "failed");
}

fn report_membership_authority_recovery(
    runtime: &crate::sync::RuntimeSyncAuthorityProgression<
        '_,
        impl crate::sync::SyncAuthorityProgressionHost,
    >,
    stage: crate::RuntimeDiagnosticStage,
    status: &'static str,
) {
    runtime.diagnostics.record_runtime_operation_transition(
        crate::diagnostics::RuntimeOperationTransitionDiagnostic {
            operation: "membership-authority-catchup",
            stage,
            status,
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

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::{
    AuthorityFrontierStepProgress, MembershipAuthorityCatchupContext,
    MembershipAuthorityCatchupError, MembershipAuthorityCatchupProgress,
    MembershipSyncProgressGrantFact, MembershipSyncProgressObservation,
    RequiredAuthorityCatchupOutcome,
};
