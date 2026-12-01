use super::{RuntimeSpaces, SpacesRuntimeHost};
use facets_runtime_foundation::runtime_capabilities::space_authority_change_delivery::{
    AuthorityChangeCatchUp, AuthorityChangeCatchUpError, CatchUp,
};
use std::collections::BTreeSet;

use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{
    AsyncMlsArtifactReadTransport, AuthenticatedTerminalSelfRemovalCommit, RuntimeSyncConfig,
    RuntimeSyncCycleError, RuntimeSyncStartError,
};
use facets_store::{LocalRemovalPendingTransition, SpaceGrantState};
use facets_sync::{AsyncRelayTransport, RelayClientError};

use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::AuthorityFrontierStepProgress;
use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::MembershipAuthorityCatchupError;

pub use facets_runtime_foundation::diagnostics::membership_reservation_diagnostic::{
    record_removed_member_catchup_request_refusal, record_removed_member_catchup_transition,
};

struct RemovedMemberCatchupPassDiagnostic<'a> {
    runtime: &'a crate::RuntimeDiagnosticsRecorder,
    outcome_recorded: bool,
}

impl<'a> RemovedMemberCatchupPassDiagnostic<'a> {
    fn start(runtime: &'a crate::RuntimeDiagnosticsRecorder) -> Self {
        record_removed_member_catchup_transition(
            runtime,
            crate::RuntimeDiagnosticStage::REMOVED_MEMBER_CATCHUP_PASS_START,
            "started",
        );
        Self {
            runtime,
            outcome_recorded: false,
        }
    }

    fn finish(
        &mut self,
        result: &Result<RemovedMemberCatchupProgress, MembershipAuthorityCatchupError>,
    ) {
        self.outcome_recorded = true;
        let status = match result {
            Ok(RemovedMemberCatchupProgress::Pending(_)) => "deferred",
            Ok(RemovedMemberCatchupProgress::SelfRemoved) => "completed",
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_REMOVED_CATCHUP_OUTCOME;
                self.runtime.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        diagnostic_discard_step.as_str(),
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_step,
                        false,
                    ),
                );
                self.runtime.record_runtime_operation_error(crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(diagnostic_discard_step.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, crate::RuntimeDiagnosticErrorClass::spaces_removed_catchup_source_cause_diagnostic_class(diagnostic_discard_error), false,));
                "failed"
            }
        };
        record_removed_member_catchup_transition(
            self.runtime,
            crate::RuntimeDiagnosticStage::REMOVED_MEMBER_CATCHUP_PASS_OUTCOME,
            status,
        );
    }
}

impl Drop for RemovedMemberCatchupPassDiagnostic<'_> {
    fn drop(&mut self) {
        if !self.outcome_recorded {
            record_removed_member_catchup_transition(
                self.runtime,
                crate::RuntimeDiagnosticStage::REMOVED_MEMBER_CATCHUP_PASS_OUTCOME,
                "cancelled",
            );
        }
    }
}

impl<'a, H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'a, H> {
    pub(crate) fn lifecycle_removal_pending_admission_grants(
        runtime: &Self,
    ) -> Result<
        Vec<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        RuntimeSyncStartError,
    > {
        let binding = runtime
            .authority
            .lock_account_binding()
            .map_err(|_| RuntimeSyncStartError::AccountBindingRequired)?
            .clone()
            .ok_or(RuntimeSyncStartError::AccountBindingRequired)?;
        let stored_grants = runtime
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
            .load_space_grant_records(&binding.vault_id)
            .map_err(|error| runtime.host.spaces_sync_store_error_to_start_error(error))?;
        let mut seen = BTreeSet::new();
        let mut grants = Vec::new();
        for stored in stored_grants {
            if stored.grant_state != SpaceGrantState::RemovalPending
                || stored.account_subject != binding.account_id
            {
                continue;
            }
            let admission = (
                stored.space_id.clone(),
                stored.participant_id.clone(),
                stored.space_device_label.clone(),
                stored.grant_epoch,
            );
            if !seen.insert(admission) {
                continue;
            }
            grants.push(
                runtime
                    .host
                    .spaces_runtime_grant_from_stored(stored)
                    .map_err(|error| RuntimeSyncStartError::UnknownSyncGate {
                        state: LocalRuntimeState::Error,
                        reason: error.into(),
                    })?,
            );
        }
        grants.sort_by(|left, right| left.space_id.cmp(&right.space_id));
        Ok(grants)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub async fn lifecycle_complete_removed_member_catchup_with_transport_async<T>(
        runtime: &Self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
        live_generation: Option<u64>,
    ) -> Result<RemovedMemberCatchupProgress, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Self::lifecycle_complete_removed_member_entitled_replay_before_terminal_self_removal_async(
            runtime,
            transport,
            scope_id,
            stream_id,
            accepted_epoch,
            live_generation,
            None,
            &mut facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RecoveryWallBudget::new(),
        )
        .await
    }

    pub(crate) async fn lifecycle_complete_removed_member_catchup_for_sync_progress_with_transport_async<
        T,
    >(
        runtime: &Self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
        live_generation: Option<u64>,
        budget: &mut facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RecoveryWallBudget,
    ) -> Result<RemovedMemberCatchupProgress, facets_runtime_foundation::SyncProgressExecutorHandoff>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Self::lifecycle_complete_removed_member_entitled_replay_before_terminal_self_removal_async(
            runtime,
            transport,
            scope_id,
            stream_id,
            accepted_epoch,
            live_generation,
            None,
            budget,
        )
        .await
        .map_err(|error| error.into_membership_authority_catchup_sync_progress_handoff(runtime))
    }

    pub fn lifecycle_record_removed_member_catchup_timeout(
        runtime: &Self,
        stage: crate::RuntimeDiagnosticStage,
    ) {
        runtime.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                stage,
                crate::RuntimeDiagnosticErrorClass::SYNC_PROGRESS_TIMEOUT,
                true,
            ),
        );
    }

    pub async fn lifecycle_complete_self_removal_after_authenticated_terminal_commit_with_transport_async<
        T,
    >(
        runtime: &Self,
        transport: &mut T,
        config: &RuntimeSyncConfig,
        live_generation: Option<u64>,
        proof: AuthenticatedTerminalSelfRemovalCommit,
        budget: &mut facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RecoveryWallBudget,
    ) -> Result<RemovedMemberCatchupProgress, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        Self::lifecycle_complete_removed_member_entitled_replay_before_terminal_self_removal_async(
            runtime,
            transport,
            &config.scope_id,
            &config.stream_id,
            config.accepted_epoch,
            live_generation,
            Some(proof),
            budget,
        )
        .await
    }

    async fn lifecycle_replay_removed_member_admission_grants_async<T>(
        runtime: &Self,
        transport: &mut T,
        admission_grants: Vec<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
        live_generation: Option<u64>,
        budget: &mut facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RecoveryWallBudget,
    ) -> Result<bool, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + Send + ?Sized,
    {
        let mut ready_for_frontier_advance = true;
        for grant in admission_grants {
            let native_outer_stream_id = runtime
                .host
                .native_outer_stream_id_for_space(&grant.space_id)
                .map_err(|error| {
                    membership_catchup_start_error(RuntimeSyncStartError::from(error))
                })?;
            if grant.stream_id != native_outer_stream_id
                && grant.stream_id != facets_sync::space_document_lane_stream_id(&grant.space_id)
            {
                continue;
            }
            let observation = runtime
                .host
                .observe_sync_progress_membership(&grant.scope_id, &grant.stream_id)
                .map_err(membership_catchup_start_error)?;
            let pending = observation.authority_transition_pending;
            let grant = observation.observed_grant;
            let (mut config, authority) = if pending {
                let context = runtime
                    .host
                    .authority_catchup_context_for_grant(grant.clone())
                    .map_err(membership_catchup_start_error)?;
                (context.config, context.authority)
            } else {
                let context = runtime
                    .host
                    .membership_lifecycle_product_sync_context_for_grant(grant.clone())
                    .map_err(membership_catchup_start_error)?;
                let authority = runtime
                    .host
                    .load_sync_authority_from_store(
                        &grant.scope_id,
                        &grant.stream_id,
                        Some(grant.accepted_epoch),
                    )
                    .map_err(membership_catchup_start_error)?;
                (context.config.replay_config(authority.clone()), authority)
            };
            config.relay_head = facets_sync::RelayHeadAccess::WithheldFromThisDevice;
            let progress = budget
                .step(async {
                    runtime
                        .host
                        .catch_up_through(
                            transport,
                            AuthorityChangeCatchUp::EntitledReplay {
                                config,
                                authority,
                                live_generation,
                            },
                        )
                        .await
                        .map_err(|error| match error {
                            AuthorityChangeCatchUpError::Replay(error) => {
                                MembershipAuthorityCatchupError::Cycle(
                                    RuntimeSyncCycleError::Replay(error),
                                )
                            }
                            AuthorityChangeCatchUpError::Artifact(error) => {
                                MembershipAuthorityCatchupError::ArtifactReceive(error)
                            }
                        })
                })
                .await?;
            let Some(progress) = progress else {
                return Ok(false);
            };
            let stream_ready = matches!(progress, CatchUp::Reached(_) | CatchUp::NewerEpoch);
            if !stream_ready {
                ready_for_frontier_advance = false;
                record_removed_member_catchup_transition(
                    runtime.diagnostics,
                    crate::RuntimeDiagnosticStage::ENTITLED_REPLAY_PENDING,
                    "waiting",
                );
            }
        }
        Ok(ready_for_frontier_advance)
    }

    async fn lifecycle_complete_removed_member_entitled_replay_before_terminal_self_removal_async<
        T,
    >(
        runtime: &Self,
        transport: &mut T,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
        live_generation: Option<u64>,
        authenticated_terminal_self_removal: Option<AuthenticatedTerminalSelfRemovalCommit>,
        budget: &mut facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RecoveryWallBudget,
    ) -> Result<RemovedMemberCatchupProgress, MembershipAuthorityCatchupError>
    where
        T: AsyncRelayTransport<Error = RelayClientError>
            + AsyncMlsArtifactReadTransport
            + Send
            + ?Sized,
    {
        let mut diagnostic = RemovedMemberCatchupPassDiagnostic::start(runtime.diagnostics);
        let result = async {
            let (triggering_grant, admission_grants) =
                load_removed_member_admission(runtime, scope_id, stream_id, accepted_epoch)?;

            if !Self::lifecycle_replay_removed_member_admission_grants_async(
                runtime,
                transport,
                admission_grants,
                live_generation,
                budget,
            )
            .await
            .inspect_err(|error| {
                record_removed_member_catchup_relay_refusal(
                    runtime,
                    crate::RuntimeDiagnosticStage::REMOVED_MEMBER_CATCHUP_ENTITLED_REPLAY_REQUEST,
                    error,
                )
            })?
            {
                return Ok(RemovedMemberCatchupProgress::Pending(
                    RemovedMemberCatchupPendingReason::EntitledReplay,
                ));
            }

            record_removed_member_catchup_transition(
                runtime.diagnostics,
                crate::RuntimeDiagnosticStage::ENTITLED_REPLAY_COMPLETE,
                "completed",
            );

            let canonical_grant = runtime
                .host
                .membership_lifecycle_space_grant_for_space(&triggering_grant.space_id)
                .map_err(membership_catchup_start_error)?;
            let terminal_proof = match authenticated_terminal_self_removal {
                Some(proof) => Some(proof),
                None => runtime
                    .host
                    .load_deferred_space_closure(
                        &canonical_grant.scope_id,
                        &canonical_grant.stream_id,
                    )
                    .map_err(MembershipAuthorityCatchupError::ArtifactReceive)?,
            };
            if let Some(proof) = terminal_proof {
                apply_authenticated_terminal_self_removal_after_entitled_replay(runtime, proof)?;
                record_removed_member_catchup_transition(
                    runtime.diagnostics,
                    crate::RuntimeDiagnosticStage::SELF_REMOVAL_APPLIED,
                    "removed",
                );
                return Ok(RemovedMemberCatchupProgress::SelfRemoved);
            }

            let canonical_config = RuntimeSyncConfig::for_space_grant(&canonical_grant);
            match runtime
                .host
                .advance_next_authority_frontier_step_after_entitled_replay_with_transport_async(
                    transport,
                    &canonical_config,
                    live_generation,
                    budget,
                )
                .await
                .inspect_err(|error| {
                    record_removed_member_catchup_relay_refusal(
                        runtime,
                        crate::RuntimeDiagnosticStage::REMOVED_MEMBER_CATCHUP_AUTHORITY_REPLAY_REQUEST,
                        error,
                    )
                })?
            {
                AuthorityFrontierStepProgress::TerminalSelfRemovalAuthenticated { proof } => {
                    apply_authenticated_terminal_self_removal_after_entitled_replay(
                        runtime, proof,
                    )?;
                    record_removed_member_catchup_transition(
                        runtime.diagnostics,
                        crate::RuntimeDiagnosticStage::SELF_REMOVAL_APPLIED,
                        "removed",
                    );
                    Ok(RemovedMemberCatchupProgress::SelfRemoved)
                }
                AuthorityFrontierStepProgress::ArtifactPending => {
                    record_removed_member_catchup_transition(
                        runtime.diagnostics,
                        crate::RuntimeDiagnosticStage::REMOVAL_ARTIFACT_PENDING,
                        "waiting",
                    );
                    Ok(RemovedMemberCatchupProgress::Pending(
                        RemovedMemberCatchupPendingReason::RemovalArtifact,
                    ))
                }
                AuthorityFrontierStepProgress::AuthorityControlPending { .. } => {
                    record_removed_member_catchup_transition(
                        runtime.diagnostics,
                        crate::RuntimeDiagnosticStage::AUTHORITY_CONTROL_PENDING,
                        "waiting",
                    );
                    Ok(RemovedMemberCatchupProgress::Pending(
                        RemovedMemberCatchupPendingReason::AuthorityControl,
                    ))
                }
                AuthorityFrontierStepProgress::Applied { .. } => {
                    record_removed_member_catchup_transition(
                        runtime.diagnostics,
                        crate::RuntimeDiagnosticStage::INTERMEDIATE_FRONTIER_APPLIED,
                        "applied",
                    );
                    Ok(RemovedMemberCatchupProgress::Pending(
                        RemovedMemberCatchupPendingReason::IntermediateFrontier,
                    ))
                }
            }
        }
        .await;
        diagnostic.finish(&result);
        result
    }

    pub fn lifecycle_mark_authenticated_terminal_self_removal_pending(
        runtime: &Self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), MembershipAuthorityCatchupError> {
        mark_removal_pending_after_authenticated_self_removal(
            runtime,
            scope_id,
            stream_id,
            accepted_epoch,
        )
    }
}

type TriggeringGrant<'a> = (
    facets_runtime_foundation::runtime_foundation::account_contracts::RuntimeAccountBinding,
    facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'a>,
    facets_store::StoredSpaceGrantRecord,
);

fn load_triggering_grant<'a>(
    runtime: &'a RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    accepted_epoch: u64,
) -> Result<TriggeringGrant<'a>, MembershipAuthorityCatchupError> {
    let binding = runtime
        .authority
        .lock_account_binding()
        .map_err(|_| membership_catchup_start_error(RuntimeSyncStartError::AccountBindingRequired))?
        .clone()
        .ok_or_else(|| {
            membership_catchup_start_error(RuntimeSyncStartError::AccountBindingRequired)
        })?;
    let mut store = runtime.store.main_store_handle_lock().map_err(|error| {
        runtime
            .diagnostics
            .record_runtime_operation_error(error.diagnostic());
        {
            membership_catchup_start_error(RuntimeSyncStartError::LocalStoreNotOpen {
                state: LocalRuntimeState::Error,
            })
        }
    })?;
    let triggering = store
        .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
        .map_err(|error| runtime.host.spaces_sync_store_error_to_start_error(error))
        .map_err(membership_catchup_start_error)?
        .ok_or_else(|| membership_catchup_start_error(RuntimeSyncStartError::SpaceGrantRequired))?;
    if triggering.account_subject != binding.account_id
        || triggering.accepted_epoch != accepted_epoch
        || !matches!(
            triggering.grant_state,
            SpaceGrantState::Active | SpaceGrantState::RemovalPending
        )
    {
        return Err(membership_catchup_start_error(
            RuntimeSyncStartError::SpaceGrantMismatch,
        ));
    }
    Ok((binding, store, triggering))
}

fn load_removed_member_admission(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    accepted_epoch: u64,
) -> Result<
    (
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        Vec<crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant>,
    ),
    MembershipAuthorityCatchupError,
> {
    let (binding, mut store, triggering) =
        load_triggering_grant(runtime, scope_id, stream_id, accepted_epoch)?;
    let stored_grants = store
        .load_space_grant_records(&binding.vault_id)
        .map_err(|error| runtime.host.spaces_sync_store_error_to_start_error(error))
        .map_err(membership_catchup_start_error)?;
    drop(store);

    let triggering_grant = runtime
        .host
        .spaces_runtime_grant_from_stored(triggering)
        .map_err(|error| {
            membership_catchup_start_error(RuntimeSyncStartError::UnknownSyncGate {
                state: LocalRuntimeState::Error,
                reason: error.into(),
            })
        })?;
    let mut admission_grants = stored_grants
        .into_iter()
        .filter(|grant| {
            matches!(
                grant.grant_state,
                SpaceGrantState::Active | SpaceGrantState::RemovalPending
            ) && grant.account_subject == binding.account_id
                && grant.space_id.as_deref() == Some(triggering_grant.space_id.as_str())
                && grant.participant_id == triggering_grant.participant_id
                && grant.space_device_label == triggering_grant.device_id
                && grant.grant_epoch == triggering_grant.grant_epoch
        })
        .map(|grant| {
            runtime
                .host
                .spaces_runtime_grant_from_stored(grant)
                .map_err(|error| {
                    membership_catchup_start_error(RuntimeSyncStartError::UnknownSyncGate {
                        state: LocalRuntimeState::Error,
                        reason: error.into(),
                    })
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    admission_grants.sort_by(|left, right| left.stream_id.cmp(&right.stream_id));
    if admission_grants.is_empty() {
        return Err(membership_catchup_start_error(
            RuntimeSyncStartError::SpaceGrantMismatch,
        ));
    }
    Ok((triggering_grant, admission_grants))
}

fn mark_removal_pending_after_authenticated_self_removal(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    accepted_epoch: u64,
) -> Result<(), MembershipAuthorityCatchupError> {
    let (_, mut store, triggering) =
        load_triggering_grant(runtime, scope_id, stream_id, accepted_epoch)?;
    if triggering.grant_state == SpaceGrantState::Active {
        store
            .mark_local_removal_pending(LocalRemovalPendingTransition {
                vault_id: triggering.vault_id.clone(),
                space_id: triggering.space_id.clone().ok_or_else(|| {
                    membership_catchup_start_error(RuntimeSyncStartError::SpaceGrantMismatch)
                })?,
                account_subject: triggering.account_subject.clone(),
                participant_id: triggering.participant_id.clone(),
                device_id: triggering.space_device_label.clone(),
                admitted_at_epoch: triggering.grant_epoch,
            })
            .map_err(|error| runtime.host.spaces_sync_store_error_to_start_error(error))
            .map_err(membership_catchup_start_error)?;
    }
    Ok(())
}

fn apply_authenticated_terminal_self_removal_after_entitled_replay(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    proof: AuthenticatedTerminalSelfRemovalCommit,
) -> Result<(), MembershipAuthorityCatchupError> {
    runtime
        .host
        .apply_authenticated_terminal_self_removal_commit(proof)
        .map_err(MembershipAuthorityCatchupError::ArtifactReceive)
}

fn record_removed_member_catchup_relay_refusal(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    replay_stage: crate::RuntimeDiagnosticStage,
    error: &MembershipAuthorityCatchupError,
) {
    let (stage, relay_error) = match error {
        MembershipAuthorityCatchupError::Cycle(RuntimeSyncCycleError::Replay(
            facets_sync::ReplayApplyError::Transport(relay_error),
        )) => (replay_stage, relay_error),
        MembershipAuthorityCatchupError::ArtifactReceive(
            crate::MlsArtifactReceiveError::Relay {
                request,
                error: relay_error,
            },
        ) => (*request, relay_error),
        _ => return,
    };
    record_removed_member_catchup_request_refusal(
        runtime.diagnostics,
        stage,
        crate::runtime_relay_diagnostic_class(relay_error.diagnostic_class()),
    );
}

fn membership_catchup_start_error(error: RuntimeSyncStartError) -> MembershipAuthorityCatchupError {
    MembershipAuthorityCatchupError::Cycle(RuntimeSyncCycleError::Start(error))
}

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RemovedMemberCatchupPendingReason;

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::RemovedMemberCatchupProgress;
