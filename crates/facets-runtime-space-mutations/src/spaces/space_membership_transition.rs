use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use crate::RuntimeStoreAccessError;

#[path = "space_closure_authoring.rs"]
mod closure_authoring;

pub(crate) use durable_membership_action::{
    enqueue_stale_membership_action_notification, record_membership_transition,
};
pub(crate) use facets_runtime_foundation::membership_policy::MembershipLifecycle;
pub(crate) use facets_runtime_foundation::membership_policy::PersistedMembershipTransition;

pub use facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::RejectedAdmissionCompensation;

mod durable_membership_action {
    use super::member_transition_orchestration::{
        CanonicalMembershipAuthority, RosterMemberTransitionTarget,
    };
    use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
    use crate::*;
    use facets_crypto::generate_prefixed_id;
    use facets_store::{
        NewSpaceMembershipReconciliationJob, SpaceMembershipReconciliationOperation,
        SpaceMembershipReconciliationStatus, SpaceMembershipState, SpaceRole, StoreError,
        StoredSpaceMembershipReconciliationJob,
    };

    pub(super) fn existing_membership_mutation_outcome(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        space_id: &facets_sync::SpaceId,
        client_mutation_id: &str,
        operation: SpaceMembershipReconciliationOperation,
        target_member_id: &str,
        target_role: Option<SpaceRole>,
    ) -> Result<Option<SpaceMembershipMutationOutcome>, RuntimeStoreAccessError> {
        let existing = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .list_space_membership_reconciliation_jobs(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .find(|job| job.client_mutation_id == client_mutation_id);
        let Some(existing) = existing else {
            return Ok(None);
        };
        let matches_request = existing.operation == operation
            && existing.actor_member_id == authority.current_participant_id
            && existing.target_member_id == target_member_id
            && target_role.is_none_or(|role| existing.to_role == role);
        if matches_request {
            return match existing.status {
                SpaceMembershipReconciliationStatus::Accepted => {
                    Ok(Some(SpaceMembershipMutationOutcome::Replayed))
                }
                SpaceMembershipReconciliationStatus::Pending
                | SpaceMembershipReconciliationStatus::Publishing
                | SpaceMembershipReconciliationStatus::FailedRetryable => {
                    Ok(Some(SpaceMembershipMutationOutcome::Pending))
                }
                SpaceMembershipReconciliationStatus::FailedTerminal => {
                    Err(RuntimeStoreAccessError::SyncGateFailed {
                        state: runtime.authority.state(),
                        reason: crate::SyncGateRefusal::MembershipTransitionStale,
                    })
                }
            };
        }
        Err(RuntimeStoreAccessError::Store(
            StoreError::ClientMutationConflict,
        ))
    }

    #[allow(
        clippy::too_many_arguments,
        reason = "each argument is one field of the durable reconciliation job it builds"
    )]
    pub(super) fn build_space_membership_reconciliation_job(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        authority_event_id: String,
        space_id: &facets_sync::SpaceId,
        operation: SpaceMembershipReconciliationOperation,
        target: &RosterMemberTransitionTarget,
        to_role: SpaceRole,
        target_state: SpaceMembershipState,
        base_epoch: u64,
        resulting_epoch: u64,
        publish_denied_at_epoch: Option<u64>,
        revoked_at_epoch: Option<u64>,
        requested_client_mutation_id: Option<&str>,
        now_unix_ms: u64,
    ) -> Result<NewSpaceMembershipReconciliationJob, RuntimeStoreAccessError> {
        let grant = runtime.host.current_local_surface_grant(space_id)?;
        let lock_error_state = runtime.authority.state();
        let binding = runtime
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_RECONCILIATION_BINDING_POISONED;
                runtime.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
            })?
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            })?;
        Ok(NewSpaceMembershipReconciliationJob {
            job_id: generate_prefixed_id("space-member-reconcile-job"),
            space_id: space_id.clone(),
            authority_event_id,
            client_mutation_id: membership_reconciliation_client_mutation_id(
                requested_client_mutation_id,
                "space-member-reconcile-mutation",
            )?,
            operation,
            actor_account_id: binding.account_id,
            actor_device_id: grant.device_id,
            actor_member_id: authority.current_participant_id.clone(),
            target_member_id: target.participant_id.clone(),
            target_account_id: target.account_subject.clone(),
            target_account_subject: target.account_subject.clone(),
            target_member_registration_commitment: None,
            invite_envelope_id: None,
            invite_admission_delivery: None,
            retired_device_label: None,
            from_role: target.role,
            to_role,
            target_state,
            granted_at_epoch: target.granted_at_epoch,
            publish_denied_at_epoch,
            revoked_at_epoch,
            base_epoch,
            resulting_epoch,
            created_at_unix_ms: now_unix_ms,
        })
    }

    pub(super) fn membership_operation_now_unix_ms() -> Result<u64, RuntimeStoreAccessError> {
        facets_clock_entropy::positive_unix_time_ms().ok_or(RuntimeStoreAccessError::Store(
            StoreError::NumericRange {
                field: facets_store::StoreNumericField::SpacesMembershipOperationCheckClock,
                prior_cause: None,
            },
        ))
    }

    pub(super) fn record_membership_mutation_outcome(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        stage: crate::RuntimeDiagnosticStage,
        outcome: &Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError>,
    ) {
        let status = match outcome {
            Ok(SpaceMembershipMutationOutcome::Applied) => "applied",
            Ok(SpaceMembershipMutationOutcome::Pending) => "deferred",
            Ok(SpaceMembershipMutationOutcome::Replayed) => "completed",
            Err(error) if error.reason() == "runtime-busy" => {
                let diagnostic_discard_error = error;
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_OUTCOME;
                runtime.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    diagnostic_discard_error.diagnostic_retryable(),
                );
                runtime
                    .diagnostics
                    .record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    { runtime.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(
                        diagnostic_discard_error,
                    ) },
                    diagnostic_discard_error.diagnostic_retryable(),
                );
                "runtime-busy"
            }
            Err(diagnostic_discard_error) => {
                let diagnostic_discard_step =
                    crate::RuntimeDiagnosticErrorClass::SPACES_MEMBERSHIP_OUTCOME;
                runtime.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_step,
                    diagnostic_discard_error.diagnostic_retryable(),
                );
                runtime
                    .diagnostics
                    .record_runtime_local_failure(
                    diagnostic_discard_step.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    { runtime.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(
                        diagnostic_discard_error,
                    ) },
                    diagnostic_discard_error.diagnostic_retryable(),
                );
                "failed"
            }
        };
        runtime.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                operation: "membership-reconciliation",
                stage,
                status,
                scope_kind: "space",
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

    pub(crate) fn record_membership_transition(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        stage: crate::RuntimeDiagnosticStage,
        status: &'static str,
        base_epoch: Option<u64>,
        target_epoch: Option<u64>,
    ) {
        runtime.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                operation: "membership-transition",
                stage,
                status,
                scope_kind: "space",
                grant_epoch: None,
                accepted_epoch: None,
                base_epoch,
                target_epoch,
                relay_head_sequence: None,
                accepted_cursor_sequence: None,
                detail: None,
            },
        );
    }

    pub(crate) fn enqueue_stale_membership_action_notification(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<(), BackgroundDenial> {
        if runtime
            .host
            .spaces_is_pre_admitted_expiry_removal(&job.client_mutation_id)
        {
            return Ok(());
        }
        let action = match job.operation {
            SpaceMembershipReconciliationOperation::RemoveMember => "member removal",
            SpaceMembershipReconciliationOperation::UpdateMemberRole => "role change",
            SpaceMembershipReconciliationOperation::AdvanceEpoch
            | SpaceMembershipReconciliationOperation::CloseSpace => return Ok(()),
        };
        record_membership_transition(
            runtime,
            crate::RuntimeDiagnosticStage::CONFLICT_NOTIFICATION,
            "started",
            Some(job.base_epoch),
            Some(job.resulting_epoch),
        );
        let result = runtime
            .host
            .background_enqueue_membership_retry_notification(
                format!("membership-action-stale:{}", job.job_id),
                job.space_id.clone(),
                format!("/spaces/{}/overview", job.space_id),
                "Membership change was not applied".to_string(),
                format!("Your {action} was not applied. Review the current roster and try again."),
                job.job_id.clone(),
            );
        record_membership_transition(
            runtime,
            crate::RuntimeDiagnosticStage::CONFLICT_NOTIFICATION,
            if result.is_ok() {
                "completed"
            } else {
                "deferred"
            },
            Some(job.base_epoch),
            Some(job.resulting_epoch),
        );
        result
    }

    fn membership_reconciliation_client_mutation_id(
        requested: Option<&str>,
        fallback_prefix: &str,
    ) -> Result<String, RuntimeStoreAccessError> {
        let Some(requested) = requested else {
            return Ok(generate_prefixed_id(fallback_prefix));
        };
        if facets_crypto::ClientMutationId::parse(requested).is_err() {
            return Err(RuntimeStoreAccessError::Store(StoreError::Validation(
                facets_store::StoreValidationFailure::SpaceMembershipClientMutationIdIsInvalid,
            )));
        }
        Ok(requested.to_string())
    }
}

pub mod member_transition_orchestration {
    use super::{
        durable_membership_action::{
            build_space_membership_reconciliation_job, existing_membership_mutation_outcome,
            membership_operation_now_unix_ms, record_membership_mutation_outcome,
        },
        MembershipLifecycle, PersistedMembershipTransition, RejectedAdmissionCompensation,
    };
    use crate::runtime_foundation::command_status::LocalRuntimeState;
    use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
    use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
    use crate::{
        runtime_foundation::spaces_mls_commit_packaging_contracts::{
            MlsCommitArtifactTrigger, MlsCommitStreamIdentity,
        },
        *,
    };
    use facets_store::{
        AuthorityGrantSourceKind, NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord,
        NewSpaceMemberAuthorityRecord, NewSpaceMembershipReconciliationJob, NewSyncAuthorityState,
        SpaceDeviceState, SpaceMembershipEpochTransition, SpaceMembershipReconciliationOperation,
        SpaceMembershipReconciliationStatus, SpaceMembershipState, SpaceRole, StoreError,
        StoredAuthorityGrantProvenanceRecord, StoredSpaceCapabilitySnapshot,
        StoredSpaceDeviceAuthorityRecord, StoredSpaceMembershipReconciliationJob,
        StoredSyncAuthorityState, StoredSyncKeyingEpoch, SyncDeviceAuthority, SyncDeviceState,
    };
    use std::collections::BTreeSet;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) struct CanonicalMembershipAuthority {
        pub(super) current_participant_id: String,
        pub(super) current_role: SpaceRole,
        pub(super) snapshot: StoredSpaceCapabilitySnapshot,
    }

    pub(super) fn load_canonical_membership_authority(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
    ) -> Result<CanonicalMembershipAuthority, RuntimeStoreAccessError> {
        let grant = runtime.host.current_local_surface_grant(space_id)?;
        load_canonical_membership_authority_for_grant(runtime, space_id, &grant)
    }

    pub(super) fn load_canonical_membership_authority_for_grant(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
        grant: &SpaceSyncGrant,
    ) -> Result<CanonicalMembershipAuthority, RuntimeStoreAccessError> {
        let lock_error_state = runtime.authority.state();
        let binding = runtime
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_CANONICAL_BINDING_POISONED;
                runtime.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                }
            })?
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            })?;
        let snapshot = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .load_space_capability_snapshot(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SpaceCapabilityRequired,
                ),
            })?;
        let current_member = snapshot
            .members
            .iter()
            .find(|member| member.participant_id == grant.participant_id)
            .filter(|member| member.account_subject == binding.account_id)
            .filter(|member| {
                MembershipLifecycle::resolve_member_access(
                    member,
                    member,
                    snapshot.authority.accepted_epoch,
                )
                .can_read
            })
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SpaceCapabilityMismatch,
                ),
            })?;

        Ok(CanonicalMembershipAuthority {
            current_participant_id: current_member.participant_id.clone(),
            current_role: current_member.role,
            snapshot,
        })
    }

    impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
        pub(crate) fn author_pending_removal_candidate(
            &self,
            job: &StoredSpaceMembershipReconciliationJob,
            freeze: &facets_sync::SpaceMembershipFreezeResponse,
        ) -> Result<(), RuntimeStoreAccessError> {
            if job.operation != SpaceMembershipReconciliationOperation::RemoveMember
                || job.authority_event_id != format!("pending-removal:{}", job.job_id)
                || freeze.space_id != job.space_id
            {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let authority = load_canonical_membership_authority(self, &job.space_id)?;
            if authority.snapshot.authority.accepted_epoch != job.base_epoch
                || authority.current_participant_id != job.actor_member_id
            {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let target = member_for_roster_mutation(
                &authority,
                &job.target_member_id,
                self.authority.state(),
            )?;
            if target.account_subject != job.target_account_subject
                || target.role != job.from_role
                || target.granted_at_epoch != job.granted_at_epoch
            {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let mut plan =
                plan_space_member_removal(self, &authority, &target, &job.client_mutation_id)?;
            if plan.next_epoch != job.resulting_epoch {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            plan.reconciliation_job = job.intent();
            let transition =
                prepare_space_member_removal_transition(self, &authority, &target, plan, freeze)?;
            stage_prepared_membership_transition(self, transition)
        }

        pub(crate) fn refresh_pending_removal_manifest(
            &self,
            job: &StoredSpaceMembershipReconciliationJob,
            freeze: &facets_sync::SpaceMembershipFreezeResponse,
        ) -> Result<(), RuntimeStoreAccessError> {
            if job.operation != SpaceMembershipReconciliationOperation::RemoveMember
                || freeze.space_id != job.space_id
            {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let candidate = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?
                .load_space_membership_epoch_transition_candidate(&job.job_id)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })?
                .ok_or(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ))?;
            if candidate.reconciliation_job != job.intent() {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let [artifact] = candidate.sync_transition.artifact_uploads.as_slice() else {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidKeyingState,
                ));
            };
            let authority = load_canonical_membership_authority(self, &job.space_id)?;
            if authority.snapshot.authority.accepted_epoch != job.base_epoch
                || authority.current_participant_id != job.actor_member_id
            {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let target = member_for_roster_mutation(
                &authority,
                &job.target_member_id,
                self.authority.state(),
            )?;
            let mut plan =
                plan_space_member_removal(self, &authority, &target, &job.client_mutation_id)?;
            if plan.next_epoch != job.resulting_epoch {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            plan.reconciliation_job = job.intent();
            let manifest_bytes =
                build_removal_manifest_bytes(self, &plan, &artifact.commit_bytes, freeze)?;
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?
                .refresh_space_membership_removal_manifest(&job.job_id, manifest_bytes)
                .map_err(RuntimeStoreAccessError::from)
        }

        pub(crate) fn revalidate_staged_membership_job(
            &self,
            job: &StoredSpaceMembershipReconciliationJob,
        ) -> Result<QueuedMembershipIntent, RuntimeStoreAccessError> {
            let authority = load_canonical_membership_authority(self, &job.space_id)?;
            let target = member_for_roster_mutation(
                &authority,
                &job.target_member_id,
                self.authority.state(),
            );
            match (job.operation, &target) {
                (SpaceMembershipReconciliationOperation::RemoveMember, Err(error)) => {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::MEMBER_REMOVAL,
                        error,
                    );
                    return Ok(QueuedMembershipIntent::AlreadyApplied);
                }
                (SpaceMembershipReconciliationOperation::UpdateMemberRole, Ok(target))
                    if target.role == job.to_role =>
                {
                    return Ok(QueuedMembershipIntent::AlreadyApplied);
                }
                (
                    SpaceMembershipReconciliationOperation::RemoveMember
                    | SpaceMembershipReconciliationOperation::UpdateMemberRole,
                    _,
                ) => {}
                (SpaceMembershipReconciliationOperation::AdvanceEpoch, _)
                    if job.retired_device_label.as_ref().is_some_and(|label| {
                        !authority.snapshot.devices.iter().any(|device| {
                            &device.device_id == label
                                && device.device_state == SpaceDeviceState::Active
                        })
                    }) =>
                {
                    return Ok(QueuedMembershipIntent::AlreadyApplied);
                }
                (
                    SpaceMembershipReconciliationOperation::AdvanceEpoch
                    | SpaceMembershipReconciliationOperation::CloseSpace,
                    _,
                ) => return Ok(QueuedMembershipIntent::Ready(job.clone())),
            }
            if authority.current_participant_id != job.actor_member_id
                || roster_actor_denial_reason(&authority).is_some()
            {
                return Ok(QueuedMembershipIntent::Stale);
            }
            let target = match target {
                Ok(target) => target,
                Err(error) => {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::MEMBER_REMOVAL,
                        &error,
                    );
                    return Ok(QueuedMembershipIntent::Stale);
                }
            };
            if target.account_subject != job.target_account_subject
                || roster_target_denial_reason(&authority, &job.target_member_id).is_some()
                || (job.operation == SpaceMembershipReconciliationOperation::UpdateMemberRole
                    && !MembershipLifecycle::can_assign_role(authority.current_role, job.to_role))
            {
                return Ok(QueuedMembershipIntent::Stale);
            }
            Ok(QueuedMembershipIntent::Ready(job.clone()))
        }

        pub(crate) fn rebase_queued_membership_intent(
            &self,
            job: &StoredSpaceMembershipReconciliationJob,
        ) -> Result<QueuedMembershipIntent, RuntimeStoreAccessError> {
            let authority = load_canonical_membership_authority(self, &job.space_id)?;
            if authority.current_participant_id != job.actor_member_id
                || roster_actor_denial_reason(&authority).is_some()
            {
                return Ok(QueuedMembershipIntent::Stale);
            }
            let Ok(target) = member_for_roster_mutation(
                &authority,
                &job.target_member_id,
                self.authority.state(),
            ) else {
                return Ok(
                    if job.operation == SpaceMembershipReconciliationOperation::RemoveMember {
                        QueuedMembershipIntent::AlreadyApplied
                    } else {
                        QueuedMembershipIntent::Stale
                    },
                );
            };
            if target.account_subject != job.target_account_subject
                || roster_target_denial_reason(&authority, &job.target_member_id).is_some()
            {
                return Ok(QueuedMembershipIntent::Stale);
            }
            let planned = match job.operation {
                SpaceMembershipReconciliationOperation::RemoveMember => {
                    plan_space_member_removal(self, &authority, &target, &job.client_mutation_id)?
                        .reconciliation_job
                }
                SpaceMembershipReconciliationOperation::UpdateMemberRole => {
                    if target.role == job.to_role {
                        return Ok(QueuedMembershipIntent::AlreadyApplied);
                    }
                    if !MembershipLifecycle::can_assign_role(authority.current_role, job.to_role) {
                        return Ok(QueuedMembershipIntent::Stale);
                    }
                    plan_space_member_role_change(
                        self,
                        &authority,
                        &target,
                        job.to_role,
                        &job.client_mutation_id,
                    )?
                    .reconciliation_job
                }
                SpaceMembershipReconciliationOperation::AdvanceEpoch
                | SpaceMembershipReconciliationOperation::CloseSpace => {
                    return Err(RuntimeStoreAccessError::Store(
                        StoreError::InvalidSpaceMembershipState,
                    ));
                }
            };
            let mut rebased = job.clone();
            rebased.from_role = planned.from_role;
            rebased.to_role = planned.to_role;
            rebased.granted_at_epoch = planned.granted_at_epoch;
            rebased.publish_denied_at_epoch = planned.publish_denied_at_epoch;
            rebased.revoked_at_epoch = planned.revoked_at_epoch;
            rebased.base_epoch = planned.base_epoch;
            rebased.resulting_epoch = planned.resulting_epoch;
            Ok(QueuedMembershipIntent::Ready(rebased))
        }

        pub(crate) fn author_pending_role_change_candidate(
            &self,
            job: &StoredSpaceMembershipReconciliationJob,
        ) -> Result<(), RuntimeStoreAccessError> {
            if job.operation != SpaceMembershipReconciliationOperation::UpdateMemberRole
                || job.authority_event_id != format!("pending-role-change:{}", job.job_id)
            {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let authority = load_canonical_membership_authority(self, &job.space_id)?;
            if authority.snapshot.authority.accepted_epoch != job.base_epoch
                || authority.current_participant_id != job.actor_member_id
            {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            let target = member_for_roster_mutation(
                &authority,
                &job.target_member_id,
                self.authority.state(),
            )?;
            let mut plan = plan_space_member_role_change(
                self,
                &authority,
                &target,
                job.to_role,
                &job.client_mutation_id,
            )?;
            if plan.next_epoch != job.resulting_epoch {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidSpaceMembershipState,
                ));
            }
            plan.reconciliation_job = job.intent();
            let transition = prepare_self_update_membership_transition(self, &authority, plan)?;
            stage_prepared_membership_transition(self, transition)
        }

        pub fn membership_retry_action_space_id(
            &self,
            space_id: &facets_sync::SpaceId,
            action_id: &str,
        ) -> Result<facets_sync::SpaceId, RuntimeStoreAccessError> {
            let result = load_explicit_membership_retry_job(self, space_id, action_id)
                .map(|job| job.space_id);
            report_membership_boundary_failure(
                self,
                crate::RuntimeDiagnosticStage::RECONCILE,
                &result,
            );
            result
        }

        pub fn facets_runtime_retry_membership_action(
            &self,
            request: crate::RetryMembershipActionRequest,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let result = self.retry_membership_action_inner(request);
            report_membership_boundary_failure(
                self,
                crate::RuntimeDiagnosticStage::RECONCILE,
                &result,
            );
            result
        }

        fn retry_membership_action_inner(
            &self,
            request: crate::RetryMembershipActionRequest,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            match self.retried_membership_change(request)? {
                RetriedMembershipChange::Removal(removal) => {
                    self.apply_space_member_revocation(removal, None)
                }
                RetriedMembershipChange::RoleChange(role_change) => {
                    self.apply_space_member_role_change(role_change, None)
                }
            }
        }

        pub fn existing_membership_retry_outcome(
            &self,
            request: crate::RetryMembershipActionRequest,
        ) -> Result<Option<SpaceMembershipMutationOutcome>, RuntimeStoreAccessError> {
            match self.retried_membership_change(request)? {
                RetriedMembershipChange::Removal(removal) => {
                    self.existing_space_member_removal_outcome(&removal, None)
                }
                RetriedMembershipChange::RoleChange(role_change) => {
                    self.existing_space_member_role_change_outcome(&role_change, None)
                }
            }
        }

        fn retried_membership_change(
            &self,
            request: crate::RetryMembershipActionRequest,
        ) -> Result<RetriedMembershipChange, RuntimeStoreAccessError> {
            let job =
                load_explicit_membership_retry_job(self, &request.space_id, &request.action_id)?;
            let client_mutation_id = format!("membership-explicit-retry:v1:{}", job.job_id);
            match job.operation {
                SpaceMembershipReconciliationOperation::RemoveMember => {
                    Ok(RetriedMembershipChange::Removal(RemoveSpaceMemberRequest {
                        space_id: request.space_id,
                        member_id: job.target_member_id,
                        client_mutation_id,
                    }))
                }
                SpaceMembershipReconciliationOperation::UpdateMemberRole => Ok(
                    RetriedMembershipChange::RoleChange(UpdateSpaceMemberRoleRequest {
                        space_id: request.space_id,
                        member_id: job.target_member_id,
                        role: job.to_role.as_str().to_string(),
                        client_mutation_id,
                    }),
                ),
                SpaceMembershipReconciliationOperation::AdvanceEpoch
                | SpaceMembershipReconciliationOperation::CloseSpace => Err(
                    RuntimeStoreAccessError::Store(StoreError::InvalidSpaceMembershipState),
                ),
            }
        }

        pub fn existing_space_member_removal_outcome(
            &self,
            request: &RemoveSpaceMemberRequest,
            expected_authority_fingerprint: Option<&str>,
        ) -> Result<Option<SpaceMembershipMutationOutcome>, RuntimeStoreAccessError> {
            self.recorded_membership_change(
                &request.space_id,
                &request.client_mutation_id,
                SpaceMembershipReconciliationOperation::RemoveMember,
                &request.member_id,
                None,
                expected_authority_fingerprint,
            )
            .map(|(_, recorded)| recorded)
        }

        pub fn existing_space_member_role_change_outcome(
            &self,
            request: &UpdateSpaceMemberRoleRequest,
            expected_authority_fingerprint: Option<&str>,
        ) -> Result<Option<SpaceMembershipMutationOutcome>, RuntimeStoreAccessError> {
            let role = parse_update_role(&request.role, self.authority.state())?;
            self.recorded_membership_change(
                &request.space_id,
                &request.client_mutation_id,
                SpaceMembershipReconciliationOperation::UpdateMemberRole,
                &request.member_id,
                Some(role),
                expected_authority_fingerprint,
            )
            .map(|(_, recorded)| recorded)
        }

        fn recorded_membership_change(
            &self,
            space_id: &facets_sync::SpaceId,
            client_mutation_id: &str,
            operation: SpaceMembershipReconciliationOperation,
            target_member_id: &str,
            target_role: Option<SpaceRole>,
            expected_authority_fingerprint: Option<&str>,
        ) -> Result<
            (
                CanonicalMembershipAuthority,
                Option<SpaceMembershipMutationOutcome>,
            ),
            RuntimeStoreAccessError,
        > {
            if expected_authority_fingerprint.is_some_and(|expected| {
                self.authority.local_bridge_authority_fingerprint() != expected
            }) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::CliGrantStale,
                });
            }
            self.host.current_local_surface_grant(space_id)?;
            let authority =
                load_canonical_membership_authority(self, space_id).inspect_err(|error| {
                    report_membership_mutation_failure(
                        self,
                        crate::RuntimeDiagnosticStage::AUTHORITY_PROJECTION,
                        error.diagnostic_class(),
                    )
                })?;
            let recorded = existing_membership_mutation_outcome(
                self,
                &authority,
                space_id,
                client_mutation_id,
                operation,
                target_member_id,
                target_role,
            )?;
            Ok((authority, recorded))
        }

        pub fn remove_space_member(
            &self,
            request: RemoveSpaceMemberRequest,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let result = self.apply_space_member_revocation(request, None);
            report_membership_boundary_failure(
                self,
                crate::RuntimeDiagnosticStage::MEMBER_REMOVAL,
                &result,
            );
            result
        }

        pub fn remove_space_member_for_local_bridge(
            &self,
            request: RemoveSpaceMemberRequest,
            expected_authority_fingerprint: &str,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let result =
                self.apply_space_member_revocation(request, Some(expected_authority_fingerprint));
            report_membership_boundary_failure(
                self,
                crate::RuntimeDiagnosticStage::MEMBER_REMOVAL,
                &result,
            );
            result
        }

        pub fn update_space_member_role(
            &self,
            request: UpdateSpaceMemberRoleRequest,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let result = self.apply_space_member_role_change(request, None);
            report_membership_boundary_failure(
                self,
                crate::RuntimeDiagnosticStage::ROLE_CHANGE,
                &result,
            );
            result
        }

        pub fn update_space_member_role_for_local_bridge(
            &self,
            request: UpdateSpaceMemberRoleRequest,
            expected_authority_fingerprint: &str,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let result =
                self.apply_space_member_role_change(request, Some(expected_authority_fingerprint));
            report_membership_boundary_failure(
                self,
                crate::RuntimeDiagnosticStage::ROLE_CHANGE,
                &result,
            );
            result
        }

        pub(super) fn compensate_terminally_rejected_admission(
            &self,
            space_id: &facets_sync::SpaceId,
            inviter_participant_id: &str,
            member_id: &str,
            admission_authority_event_id: &str,
            rejected_admission_epoch: u64,
        ) -> Result<RejectedAdmissionCompensation, RuntimeStoreAccessError> {
            let authority = load_canonical_membership_authority(self, space_id)?;
            if authority.current_participant_id != inviter_participant_id {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::OwnerAuthorityRequired,
                    ),
                });
            }
            if let Some(reason) = admission_compensation_actor_denial_reason(&authority) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason,
                });
            }
            let compensation_mutation_id =
                format!("failed-admission-compensation:v1:{admission_authority_event_id}");
            if let Some(outcome) = existing_membership_mutation_outcome(
                self,
                &authority,
                space_id,
                &compensation_mutation_id,
                SpaceMembershipReconciliationOperation::RemoveMember,
                member_id,
                None,
            )? {
                return Ok(RejectedAdmissionCompensation::Removal(outcome));
            }
            let member = authority
                .snapshot
                .members
                .iter()
                .find(|member| member.participant_id == member_id)
                .filter(|member| {
                    MembershipLifecycle::resolve_member_access(
                        member,
                        member,
                        authority.snapshot.authority.accepted_epoch,
                    )
                    .can_read
                })
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::SpaceMemberNotFound,
                })?;
            if member.role == SpaceRole::Owner {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::InviteInvalid,
                    ),
                });
            }
            let current_admission = self
                .current_admission_provenance_for_member(space_id, member_id)?
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::InviteInvalid,
                    ),
                })?;
            if current_admission.claim_authority_event_id.as_deref()
                != Some(admission_authority_event_id)
                || current_admission.accepted_epoch != rejected_admission_epoch
                || member.granted_at_epoch != rejected_admission_epoch
            {
                return Ok(RejectedAdmissionCompensation::Superseded);
            }
            if let Some(reason) = roster_target_denial_reason(&authority, member_id) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason,
                });
            }
            let target = RosterMemberTransitionTarget {
                participant_id: member.participant_id.clone(),
                account_subject: member.account_subject.clone(),
                role: member.role,
                granted_at_epoch: member.granted_at_epoch,
                publish_denied_at_epoch: member.publish_denied_at_epoch,
            };
            remove_space_member_with_mls(self, &authority, &target, &compensation_mutation_id)
                .map(RejectedAdmissionCompensation::Removal)
        }

        fn current_admission_provenance_for_member(
            &self,
            space_id: &facets_sync::SpaceId,
            member_id: &str,
        ) -> Result<Option<StoredAuthorityGrantProvenanceRecord>, RuntimeStoreAccessError> {
            let records = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?
                .load_authority_grant_provenance_records(space_id)?;
            Ok(records
                .into_iter()
                .filter(|record| {
                    record.source_kind == AuthorityGrantSourceKind::InviteClaim
                        && record.minted_participant_id.as_deref() == Some(member_id)
                })
                .max_by_key(|record| (record.accepted_epoch, record.provenance_id)))
        }

        fn apply_space_member_revocation(
            &self,
            request: RemoveSpaceMemberRequest,
            expected_authority_fingerprint: Option<&str>,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let (authority, recorded) = self.recorded_membership_change(
                &request.space_id,
                &request.client_mutation_id,
                SpaceMembershipReconciliationOperation::RemoveMember,
                &request.member_id,
                None,
                expected_authority_fingerprint,
            )?;
            if let Some(outcome) = recorded {
                return Ok(outcome);
            }
            if let Some(reason) = roster_actor_denial_reason(&authority) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason,
                });
            }
            if request.member_id == authority.current_participant_id {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::OwnerTransferUnavailable,
                });
            }
            if !authority.snapshot.members.iter().any(|member| {
                member.participant_id == request.member_id
                    && MembershipLifecycle::resolve_member_access(
                        member,
                        member,
                        authority.snapshot.authority.accepted_epoch,
                    )
                    .can_read
            }) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::SpaceMemberNotFound,
                });
            }
            if let Some(reason) = roster_target_denial_reason(&authority, &request.member_id) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason,
                });
            }
            let target =
                member_for_roster_mutation(&authority, &request.member_id, self.authority.state())
                    .inspect_err(|error| {
                        report_membership_mutation_failure(
                            self,
                            crate::RuntimeDiagnosticStage::TARGET_RESOLUTION,
                            error.diagnostic_class(),
                        )
                    })?;

            remove_space_member_with_mls(self, &authority, &target, &request.client_mutation_id)
                .inspect_err(|error| {
                    report_membership_mutation_failure(
                        self,
                        crate::RuntimeDiagnosticStage::MLS_REVOCATION,
                        error.diagnostic_class(),
                    )
                })
        }

        fn apply_space_member_role_change(
            &self,
            request: UpdateSpaceMemberRoleRequest,
            expected_authority_fingerprint: Option<&str>,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let role = parse_update_role(&request.role, self.authority.state())?;
            let (authority, recorded) = self.recorded_membership_change(
                &request.space_id,
                &request.client_mutation_id,
                SpaceMembershipReconciliationOperation::UpdateMemberRole,
                &request.member_id,
                Some(role),
                expected_authority_fingerprint,
            )?;
            if let Some(outcome) = recorded {
                return Ok(outcome);
            }
            if let Some(reason) = roster_actor_denial_reason(&authority) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason,
                });
            }
            if request.member_id == authority.current_participant_id {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::OwnerTransferUnavailable,
                });
            }
            if role == SpaceRole::Owner {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::OwnerTransferUnavailable,
                });
            }
            if !MembershipLifecycle::can_assign_role(authority.current_role, role) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::OwnerAuthorityRequired,
                    ),
                });
            }
            if !authority.snapshot.members.iter().any(|member| {
                member.participant_id == request.member_id
                    && MembershipLifecycle::resolve_member_access(
                        member,
                        member,
                        authority.snapshot.authority.accepted_epoch,
                    )
                    .can_read
            }) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::SpaceMemberNotFound,
                });
            }
            if let Some(reason) = roster_target_denial_reason(&authority, &request.member_id) {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason,
                });
            }
            let target =
                member_for_roster_mutation(&authority, &request.member_id, self.authority.state())
                    .inspect_err(|error| {
                        report_membership_mutation_failure(
                            self,
                            crate::RuntimeDiagnosticStage::TARGET_RESOLUTION,
                            error.diagnostic_class(),
                        )
                    })?;
            let queued_role =
                latest_queued_role_for_member(self, &request.space_id, &request.member_id)?;
            if queued_role.is_none() && target.role == role {
                return Ok(SpaceMembershipMutationOutcome::Applied);
            }

            change_space_member_role_with_mls(
                self,
                &authority,
                &target,
                queued_role,
                role,
                &request.client_mutation_id,
            )
            .inspect_err(|error| {
                report_membership_mutation_failure(
                    self,
                    crate::RuntimeDiagnosticStage::MLS_ROLE_CHANGE,
                    error.diagnostic_class(),
                )
            })
        }

        pub(crate) fn refresh_space_device_key(
            &self,
            space_id: &facets_sync::SpaceId,
            now_unix_ms: u64,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let authority = load_canonical_membership_authority(self, space_id)?;
            let own_member = member_for_roster_mutation(
                &authority,
                &authority.current_participant_id,
                self.authority.state(),
            )?;
            let outcome = plan_space_device_key_refresh(self, &authority, &own_member, now_unix_ms)
                .and_then(|plan| promote_self_update_membership_transition(self, &authority, plan));
            record_membership_mutation_outcome(
                self,
                crate::RuntimeDiagnosticStage::DEVICE_KEY_REFRESH,
                &outcome,
            );
            outcome
        }

        pub fn retire_removed_device(
            &self,
            space_id: &facets_sync::SpaceId,
            prior_device_id: &str,
        ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
            let authority = load_canonical_membership_authority(self, space_id)?;
            let own_member = member_for_roster_mutation(
                &authority,
                &authority.current_participant_id,
                self.authority.state(),
            )?;
            let outcome =
                plan_prior_device_retirement(self, &authority, &own_member, prior_device_id)
                    .and_then(|(plan, retired)| {
                        promote_prior_device_retirement(self, &authority, plan, retired)
                    });
            record_membership_mutation_outcome(
                self,
                crate::RuntimeDiagnosticStage::DEVICE_KEY_REFRESH,
                &outcome,
            );
            outcome
        }
    }

    enum RetriedMembershipChange {
        Removal(RemoveSpaceMemberRequest),
        RoleChange(UpdateSpaceMemberRoleRequest),
    }

    fn load_explicit_membership_retry_job(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
        action_id: &str,
    ) -> Result<StoredSpaceMembershipReconciliationJob, RuntimeStoreAccessError> {
        if action_id.trim().is_empty() || action_id.trim() != action_id {
            return Err(RuntimeStoreAccessError::Store(
                StoreError::InvalidSpaceMembershipState,
            ));
        }
        runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .list_space_membership_reconciliation_jobs(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .find(|job| {
                job.job_id == action_id
                    && job.status == SpaceMembershipReconciliationStatus::FailedTerminal
                    && job.last_error_class.as_deref() == Some("membership-transition-superseded")
                    && matches!(
                        job.operation,
                        SpaceMembershipReconciliationOperation::RemoveMember
                            | SpaceMembershipReconciliationOperation::UpdateMemberRole
                    )
            })
            .ok_or(RuntimeStoreAccessError::Store(
                StoreError::InvalidSpaceMembershipState,
            ))
    }

    fn parse_update_role(
        role: &str,
        state: LocalRuntimeState,
    ) -> Result<SpaceRole, RuntimeStoreAccessError> {
        match role {
            "admin" => Ok(SpaceRole::Admin),
            "member" => Ok(SpaceRole::Member),
            "viewer" => Ok(SpaceRole::Viewer),
            _ => Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::InvalidRole,
            }),
        }
    }

    fn report_membership_mutation_failure(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        stage: crate::RuntimeDiagnosticStage,
        class: crate::RuntimeDiagnosticErrorClass,
    ) {
        crate::spaces::space_membership_transition::record_membership_transition(
            runtime,
            stage,
            "unavailable",
            None,
            None,
        );
        runtime.diagnostics.record_runtime_local_failure(
            "membership-transition",
            stage,
            class,
            false,
        );
    }

    fn report_membership_boundary_failure<T>(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        stage: crate::RuntimeDiagnosticStage,
        result: &Result<T, RuntimeStoreAccessError>,
    ) {
        if let Err(error) = result {
            runtime.diagnostics.record_runtime_local_failure(
                "membership-transition",
                stage,
                {
                    runtime
                        .diagnostics
                        .record_store_access_error_causes(stage, error);
                    error.diagnostic_class()
                },
                error.diagnostic_retryable(),
            );
        }
    }

    fn roster_actor_denial_reason(
        authority: &CanonicalMembershipAuthority,
    ) -> Option<crate::SyncGateRefusal> {
        let Some(requester) = authority
            .snapshot
            .members
            .iter()
            .find(|member| member.participant_id == authority.current_participant_id)
        else {
            return Some(crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::OwnerAuthorityRequired,
            ));
        };
        let access = facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_member_access(
            requester,
            requester,
            authority.snapshot.authority.accepted_epoch,
        );
        (!access.can_manage_roster).then_some(crate::SyncGateRefusal::Security(
            crate::SecurityFailureCode::OwnerAuthorityRequired,
        ))
    }

    fn admission_compensation_actor_denial_reason(
        authority: &CanonicalMembershipAuthority,
    ) -> Option<crate::SyncGateRefusal> {
        let Some(requester) = authority
            .snapshot
            .members
            .iter()
            .find(|member| member.participant_id == authority.current_participant_id)
        else {
            return Some(crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::OwnerAuthorityRequired,
            ));
        };
        let access = MembershipLifecycle::resolve_member_access(
            requester,
            requester,
            authority.snapshot.authority.accepted_epoch,
        );
        (!(access.can_invite && access.can_manage_roster)).then_some(
            crate::SyncGateRefusal::Security(crate::SecurityFailureCode::OwnerAuthorityRequired),
        )
    }

    fn roster_target_denial_reason(
        authority: &CanonicalMembershipAuthority,
        target_participant_id: &str,
    ) -> Option<crate::SyncGateRefusal> {
        let Some(requester) = authority
            .snapshot
            .members
            .iter()
            .find(|member| member.participant_id == authority.current_participant_id)
        else {
            return Some(crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::OwnerAuthorityRequired,
            ));
        };
        let Some(target) = authority
            .snapshot
            .members
            .iter()
            .find(|member| member.participant_id == target_participant_id)
        else {
            return Some(crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::OwnerAuthorityRequired,
            ));
        };
        let access = facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_member_access(
            requester,
            target,
            authority.snapshot.authority.accepted_epoch,
        );
        (!access.can_remove).then_some(crate::SyncGateRefusal::Security(
            crate::SecurityFailureCode::OwnerAuthorityRequired,
        ))
    }

    pub(super) fn member_for_roster_mutation(
        authority: &CanonicalMembershipAuthority,
        member_id: &str,
        state: LocalRuntimeState,
    ) -> Result<RosterMemberTransitionTarget, RuntimeStoreAccessError> {
        let member = authority
            .snapshot
            .members
            .iter()
            .find(|member| member.participant_id == member_id)
            .filter(|member| {
                MembershipLifecycle::resolve_member_access(
                    member,
                    member,
                    authority.snapshot.authority.accepted_epoch,
                )
                .can_read
            })
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceMemberNotFound,
            })?;
        Ok(RosterMemberTransitionTarget {
            participant_id: member.participant_id.clone(),
            account_subject: member.account_subject.clone(),
            role: member.role,
            granted_at_epoch: member.granted_at_epoch,
            publish_denied_at_epoch: member.publish_denied_at_epoch,
        })
    }

    pub(crate) enum QueuedMembershipIntent {
        Ready(StoredSpaceMembershipReconciliationJob),
        AlreadyApplied,
        Stale,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(super) struct RosterMemberTransitionTarget {
        pub(super) participant_id: String,
        pub(super) account_subject: String,
        pub(super) role: SpaceRole,
        pub(super) granted_at_epoch: u64,
        pub(super) publish_denied_at_epoch: Option<u64>,
    }

    impl RosterMemberTransitionTarget {
        fn as_member_authority_record(
            &self,
            space_id: &facets_sync::SpaceId,
        ) -> NewSpaceMemberAuthorityRecord {
            NewSpaceMemberAuthorityRecord {
                space_id: space_id.clone(),
                participant_id: self.participant_id.clone(),
                account_subject: self.account_subject.clone(),
                role: self.role,
                membership_state: SpaceMembershipState::Active,
                granted_at_epoch: self.granted_at_epoch,
                publish_denied_at_epoch: self.publish_denied_at_epoch,
                revoked_at_epoch: None,
            }
        }
    }

    pub(super) fn load_membership_transition_epoch_state(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
    ) -> Result<(StoredSyncAuthorityState, StoredSyncKeyingEpoch, u64, u64), RuntimeStoreAccessError>
    {
        let base_epoch = authority.snapshot.authority.current_epoch;
        let next_epoch = base_epoch
            .checked_add(1)
            .ok_or(RuntimeStoreAccessError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::SpacesSpaceMembershipTransitionLoadMembershipTransitionEpochStateCheckBaseEpoch, prior_cause: None }))?;
        let runtime_state = runtime.authority.state();
        let (current_sync_authority, current_keying) = {
            let mut store = runtime
                .store
                .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?;
            let current_sync_authority = store
                .load_sync_authority_state(
                    &authority.snapshot.authority.sync_scope_id,
                    &authority.snapshot.authority.sync_stream_id,
                ).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(RuntimeStoreAccessError::from)?
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state: runtime_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::SyncAuthorityRequired,
                    ),
                })?;
            let current_keying = store
                .load_latest_sync_keying_epoch(
                    &authority.snapshot.authority.sync_scope_id,
                    &authority.snapshot.authority.sync_stream_id,
                )
                .map_err(RuntimeStoreAccessError::from)?
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state: runtime_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::SyncKeyingRequired,
                    ),
                })?;
            (current_sync_authority, current_keying)
        };
        if current_sync_authority.authority.space_id != authority.snapshot.authority.space_id
            || current_sync_authority.authority.accepted_epoch != base_epoch
            || current_keying.epoch.epoch != base_epoch
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncEpochMismatch,
                ),
            });
        }
        Ok((
            current_sync_authority,
            current_keying,
            base_epoch,
            next_epoch,
        ))
    }

    fn latest_queued_role_for_member(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        space_id: &facets_sync::SpaceId,
        member_id: &str,
    ) -> Result<Option<SpaceRole>, RuntimeStoreAccessError> {
        Ok(runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .list_space_membership_reconciliation_jobs(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .rfind(|job| {
                job.target_member_id == member_id
                    && matches!(
                        job.operation,
                        SpaceMembershipReconciliationOperation::UpdateMemberRole
                            | SpaceMembershipReconciliationOperation::RemoveMember
                    )
                    && matches!(
                        job.status,
                        SpaceMembershipReconciliationStatus::Pending
                            | SpaceMembershipReconciliationStatus::Publishing
                            | SpaceMembershipReconciliationStatus::FailedRetryable
                    )
            })
            .map(|job| job.to_role))
    }

    fn change_space_member_role_with_mls(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        target: &RosterMemberTransitionTarget,
        queued_role: Option<SpaceRole>,
        role: SpaceRole,
        client_mutation_id: &str,
    ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
        let mut job = match queued_role {
            None => {
                plan_space_member_role_change(runtime, authority, target, role, client_mutation_id)?
                    .reconciliation_job
            }
            Some(queued_role) => {
                let base_epoch = authority.snapshot.authority.current_epoch;
                let next_epoch = base_epoch
                    .checked_add(1)
                    .ok_or(RuntimeStoreAccessError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::SpacesSpaceMembershipTransitionChangeSpaceMemberRoleWithMlsCheckBaseEpoch, prior_cause: None }))?;
                let mut behind = target.clone();
                behind.role = queued_role;
                build_space_membership_reconciliation_job(
                    runtime,
                    authority,
                    String::new(),
                    &authority.snapshot.authority.space_id,
                    SpaceMembershipReconciliationOperation::UpdateMemberRole,
                    &behind,
                    role,
                    SpaceMembershipState::Active,
                    base_epoch,
                    next_epoch,
                    (!role.may_publish()).then_some(next_epoch),
                    None,
                    Some(client_mutation_id),
                    membership_operation_now_unix_ms()?,
                )?
            }
        };
        job.authority_event_id = format!("pending-role-change:{}", job.job_id);
        let outcome = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)
            .and_then(|mut store| {
                store
                    .stage_space_membership_reconciliation_intent(job, None)
                    .map(|_| SpaceMembershipMutationOutcome::Pending)
                    .map_err(RuntimeStoreAccessError::from)
            });
        record_membership_mutation_outcome(
            runtime,
            crate::RuntimeDiagnosticStage::ROLE_CHANGE,
            &outcome,
        );
        outcome
    }

    struct PlannedSelfUpdateTransition {
        current_keying: StoredSyncKeyingEpoch,
        next_sync_authority: NewSyncAuthorityState,
        member_record: NewSpaceMemberAuthorityRecord,
        next_epoch: u64,
        authority_event_id: String,
        reconciliation_job: NewSpaceMembershipReconciliationJob,
    }

    fn plan_space_member_role_change(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        target: &RosterMemberTransitionTarget,
        role: SpaceRole,
        client_mutation_id: &str,
    ) -> Result<PlannedSelfUpdateTransition, RuntimeStoreAccessError> {
        let (current_sync_authority, current_keying, base_epoch, next_epoch) =
            load_membership_transition_epoch_state(runtime, authority)?;

        let publish_denied_at_epoch = (!role.may_publish()).then_some(next_epoch);
        let mut projected_snapshot = authority.snapshot.clone();
        projected_snapshot.authority.current_epoch = next_epoch;
        projected_snapshot.authority.accepted_epoch = next_epoch;
        let projected_member = projected_snapshot
            .members
            .iter_mut()
            .find(|member| member.participant_id == target.participant_id)
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::SyncAuthorityMismatch,
            })?;
        projected_member.role = role;
        projected_member.publish_denied_at_epoch = publish_denied_at_epoch;
        let next_sync_authority =
            MembershipLifecycle::project_next_sync_authority_from_canonical_snapshot(
                &projected_snapshot,
                &current_sync_authority.authority,
                next_epoch,
            )
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        runtime
                            .diagnostics
                            .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)?;
        let authority_event_id = next_sync_authority.authority.authority_frontier_id.clone();
        let member_record = NewSpaceMemberAuthorityRecord {
            space_id: authority.snapshot.authority.space_id.clone(),
            participant_id: target.participant_id.clone(),
            account_subject: target.account_subject.clone(),
            role,
            membership_state: SpaceMembershipState::Active,
            granted_at_epoch: target.granted_at_epoch,
            publish_denied_at_epoch,
            revoked_at_epoch: None,
        };
        MembershipLifecycle::validate_persisted_transition(
            &target.as_member_authority_record(&authority.snapshot.authority.space_id),
            &member_record,
            PersistedMembershipTransition::ChangeRole,
            next_epoch,
        )
        .map_err(RuntimeStoreAccessError::from)?;
        let reconciliation_job = build_space_membership_reconciliation_job(
            runtime,
            authority,
            authority_event_id.clone(),
            &authority.snapshot.authority.space_id,
            SpaceMembershipReconciliationOperation::UpdateMemberRole,
            target,
            role,
            SpaceMembershipState::Active,
            base_epoch,
            next_epoch,
            publish_denied_at_epoch,
            None,
            Some(client_mutation_id),
            membership_operation_now_unix_ms()?,
        )?;
        Ok(PlannedSelfUpdateTransition {
            current_keying,
            next_sync_authority,
            member_record,
            next_epoch,
            authority_event_id,
            reconciliation_job,
        })
    }

    fn plan_space_device_key_refresh(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        own_member: &RosterMemberTransitionTarget,
        now_unix_ms: u64,
    ) -> Result<PlannedSelfUpdateTransition, RuntimeStoreAccessError> {
        let (mut current_sync_authority, current_keying, base_epoch, next_epoch) =
            load_membership_transition_epoch_state(runtime, authority)?;
        if let Ok(profile_key) = runtime.host.with_host_local_root(|root| {
            facets_crypto::ProfileKey::of_account(root).bytes().to_vec()
        }) {
            current_sync_authority
                .authority
                .participants
                .iter_mut()
                .filter(|participant| participant.participant_id == own_member.participant_id)
                .for_each(|participant| participant.profile_key.clone_from(&profile_key));
        }
        let next_sync_authority = facets_runtime_foundation::membership_policy::authority_epoch_advance::finish_sync_authority_epoch_advance(
            facets_runtime_foundation::membership_policy::authority_epoch_advance::begin_sync_authority_epoch_advance(
                &current_sync_authority.authority,
                next_epoch,
            )?,
        ).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority-frontier", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })?;
        let authority_event_id = next_sync_authority.authority.authority_frontier_id.clone();
        let reconciliation_job = build_space_membership_reconciliation_job(
            runtime,
            authority,
            authority_event_id.clone(),
            &authority.snapshot.authority.space_id,
            SpaceMembershipReconciliationOperation::AdvanceEpoch,
            own_member,
            own_member.role,
            SpaceMembershipState::Active,
            base_epoch,
            next_epoch,
            own_member.publish_denied_at_epoch,
            None,
            None,
            now_unix_ms,
        )?;
        Ok(PlannedSelfUpdateTransition {
            current_keying,
            next_sync_authority,
            member_record: own_member
                .as_member_authority_record(&authority.snapshot.authority.space_id),
            next_epoch,
            authority_event_id,
            reconciliation_job,
        })
    }

    fn plan_prior_device_retirement(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        own_member: &RosterMemberTransitionTarget,
        prior_device_id: &str,
    ) -> Result<(PlannedSelfUpdateTransition, RetiredPriorDevice), RuntimeStoreAccessError> {
        let (current_sync_authority, current_keying, base_epoch, next_epoch) =
            load_membership_transition_epoch_state(runtime, authority)?;
        let current_device_id = runtime
            .host
            .current_local_surface_grant(&authority.snapshot.authority.space_id)?
            .device_id;
        let retired = current_sync_authority
            .authority
            .devices
            .iter()
            .find(|device| {
                device.device_id == prior_device_id
                    && device.device_id != current_device_id
                    && device.participant_id == own_member.participant_id
                    && device.device_state == SyncDeviceState::Active
                    && device.revoked_at_epoch.is_none()
            })
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::SyncAuthority(
                    facets_sync::SyncAuthorityError::DeviceNotGranted,
                ),
            })?
            .clone();
        let mut next = facets_runtime_foundation::membership_policy::authority_epoch_advance::begin_sync_authority_epoch_advance(
            &current_sync_authority.authority,
            next_epoch,
        )?;
        let device = next
            .devices
            .iter_mut()
            .find(|device| device.device_id == retired.device_id)
            .ok_or(RuntimeStoreAccessError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ))?;
        device.device_state = SyncDeviceState::Revoked;
        device.revoked_at_epoch = Some(next_epoch);
        let retired_space_device = authority
            .snapshot
            .devices
            .iter()
            .find(|device| {
                device.device_id == retired.device_id
                    && device.participant_id == retired.participant_id
                    && device.device_state == SpaceDeviceState::Active
            })
            .cloned()
            .ok_or(RuntimeStoreAccessError::Store(
                StoreError::InvalidAuthorityState {
                    cause: facets_store::StoreSyncAuthorityCause::Direct,
                },
            ))?;
        let next_sync_authority = facets_runtime_foundation::membership_policy::authority_epoch_advance::finish_sync_authority_epoch_advance(next).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority-frontier", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })?;
        let authority_event_id = next_sync_authority.authority.authority_frontier_id.clone();
        let retirement_mutation_id = facets_crypto::membership_client_mutation_id(
            "device-retirement",
            authority.snapshot.authority.space_id.as_str(),
            base_epoch,
            &[retired.device_id.as_str()],
        );
        let mut reconciliation_job = build_space_membership_reconciliation_job(
            runtime,
            authority,
            authority_event_id.clone(),
            &authority.snapshot.authority.space_id,
            SpaceMembershipReconciliationOperation::AdvanceEpoch,
            own_member,
            own_member.role,
            SpaceMembershipState::Active,
            base_epoch,
            next_epoch,
            own_member.publish_denied_at_epoch,
            None,
            Some(&retirement_mutation_id),
            membership_operation_now_unix_ms()?,
        )?;
        reconciliation_job.retired_device_label = Some(retired.device_id.clone());
        Ok((
            PlannedSelfUpdateTransition {
                current_keying,
                next_sync_authority,
                member_record: own_member
                    .as_member_authority_record(&authority.snapshot.authority.space_id),
                next_epoch,
                authority_event_id,
                reconciliation_job,
            },
            RetiredPriorDevice {
                signing_public_key: retired.signing_public_key,
                space_device: NewSpaceDeviceAuthorityRecord {
                    space_id: retired_space_device.space_id,
                    participant_id: retired_space_device.participant_id,
                    device_id: retired_space_device.device_id,
                    account_subject: retired_space_device.account_subject,
                    device_binding_id: retired_space_device.device_binding_id,
                    signing_public_key: retired_space_device.signing_public_key,
                    key_package_bytes: retired_space_device.key_package_bytes,
                    device_state: SpaceDeviceState::Revoked,
                    admitted_at_epoch: retired_space_device.admitted_at_epoch,
                    revoked_at_epoch: Some(next_epoch),
                },
            },
        ))
    }

    struct RetiredPriorDevice {
        signing_public_key: Vec<u8>,
        space_device: NewSpaceDeviceAuthorityRecord,
    }

    fn promote_prior_device_retirement(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        plan: PlannedSelfUpdateTransition,
        retired: RetiredPriorDevice,
    ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
        let removal = MembershipLifecycle::remove_for_revocation(
            &plan.current_keying.epoch,
            &[retired.signing_public_key],
        )
        .map_err(|diagnostic_discard_error| {
            let diagnostic_discard_context =
                facets_runtime_foundation::EnvelopeFailureSite::SpacesRetireDeviceMls.class(
                    facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesRetireDeviceMlsShape,
                    Some(crate::RuntimeDiagnosticErrorClass::SPACES_RETIRE_DEVICE_MLS_STEP),
                    &diagnostic_discard_error,
                );
            runtime.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_context,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                    &diagnostic_discard_error,
                ),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::OpenmlsRoleUpdateFailed,
            }
        })?;
        let transition = prepare_self_authored_membership_transition(
            runtime,
            authority,
            plan,
            removal.commit_bytes,
            removal.epoch_advance,
            vec![retired.space_device],
        )?;
        stage_prepared_membership_transition(runtime, transition)?;
        Ok(SpaceMembershipMutationOutcome::Pending)
    }

    fn promote_self_update_membership_transition(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        plan: PlannedSelfUpdateTransition,
    ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
        let base_epoch = plan.reconciliation_job.base_epoch;
        let resulting_epoch = plan.reconciliation_job.resulting_epoch;
        crate::spaces::space_membership_transition::record_membership_transition(
            runtime,
            crate::RuntimeDiagnosticStage::CANDIDATE_AUTHORSHIP,
            "started",
            Some(base_epoch),
            Some(resulting_epoch),
        );
        let transition = match prepare_self_update_membership_transition(runtime, authority, plan) {
            Ok(transition) => transition,
            Err(error) => {
                crate::spaces::space_membership_transition::record_membership_transition(
                    runtime,
                    crate::RuntimeDiagnosticStage::CANDIDATE_AUTHORSHIP,
                    "failed",
                    Some(base_epoch),
                    Some(resulting_epoch),
                );
                return Err(error);
            }
        };
        crate::spaces::space_membership_transition::record_membership_transition(
            runtime,
            crate::RuntimeDiagnosticStage::CANDIDATE_AUTHORSHIP,
            "completed",
            Some(transition.reconciliation_job.base_epoch),
            Some(transition.reconciliation_job.resulting_epoch),
        );
        stage_prepared_membership_transition(runtime, transition)?;
        Ok(SpaceMembershipMutationOutcome::Pending)
    }

    fn prepare_self_update_membership_transition(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        plan: PlannedSelfUpdateTransition,
    ) -> Result<SpaceMembershipEpochTransition, RuntimeStoreAccessError> {
        let update = MembershipLifecycle::advance_by_self_update(&plan.current_keying.epoch)
            .map_err(|diagnostic_discard_error| {
                let diagnostic_discard_context =
                    facets_runtime_foundation::EnvelopeFailureSite::SpacesSelfUpdateMls.class(facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesSelfUpdateMlsShape, Some(crate::RuntimeDiagnosticErrorClass::SPACES_SELF_UPDATE_MLS_STEP), &diagnostic_discard_error);
                runtime
                    .diagnostics
                    .record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        diagnostic_discard_context,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &diagnostic_discard_error,
                        ),
                        false,
                    );
                RuntimeStoreAccessError::SyncGateFailed {
                    state: runtime.authority.state(),
                    reason: crate::SyncGateRefusal::OpenmlsRoleUpdateFailed,
                }
            })?;
        prepare_self_authored_membership_transition(
            runtime,
            authority,
            plan,
            update.commit_bytes,
            update.epoch_advance,
            Vec::new(),
        )
    }

    fn prepare_self_authored_membership_transition(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        mut plan: PlannedSelfUpdateTransition,
        commit_bytes: Vec<u8>,
        epoch_advance: facets_crypto::OpenMlsVerifiedEpochAdvance,
        devices: Vec<NewSpaceDeviceAuthorityRecord>,
    ) -> Result<SpaceMembershipEpochTransition, RuntimeStoreAccessError> {
        if epoch_advance.next_epoch().epoch != plan.next_epoch {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::OpenmlsRoleUpdateFailed,
            });
        }
        let artifact_upload = runtime
            .host
            .spaces_package_mls_commit_artifact_upload(
                MlsCommitStreamIdentity::from(&plan.next_sync_authority),
                commit_bytes,
                MlsCommitArtifactTrigger::SelfUpdate,
            )
            .map_err(|error| { runtime.diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_MLS_SELF_COMMIT_PACKAGE, error.diagnostic_class(), false); RuntimeStoreAccessError::Store(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }) })?;
        let prepared = runtime.host.prepare_runtime_control_epoch_transition(
            epoch_advance,
            plan.next_sync_authority.clone(),
            None,
            None,
            vec![artifact_upload],
            plan.reconciliation_job.created_at_unix_ms,
        )?;
        {
            let lock_error_state = runtime.authority.state();
            let mut store = runtime
                .store
                .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?;
            runtime
                .host
                .authorize_prepared_runtime_control_epoch_transition(
                    store.as_mut(),
                    &prepared,
                    lock_error_state,
                )
                .map_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_SELF_UPDATE_CONTROL_AUTHORIZE;
                    runtime
                        .diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            diagnostic_discard_error
                                .diagnostic_retryable(),
                        );
                    runtime
                        .diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { runtime.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&diagnostic_discard_error) },
                            diagnostic_discard_error
                                .diagnostic_retryable(),
                        );
                    RuntimeStoreAccessError::SyncGateFailed {
                        state: lock_error_state,
                        reason: crate::SyncGateRefusal::SyncAuthorityInvalid,
                    }
                })?;
        }
        plan.reconciliation_job.authority_event_id = prepared
            .control_transition_authority()
            .authority
            .authority_frontier_id
            .clone();
        let next_space_authority = NewSpaceAuthorityRecord {
            space_id: authority.snapshot.authority.space_id.clone(),
            authority_state: authority.snapshot.authority.authority_state,
            current_epoch: plan.next_epoch,
            accepted_epoch: plan.next_epoch,
            sync_scope_id: authority.snapshot.authority.sync_scope_id.clone(),
            sync_stream_id: authority.snapshot.authority.sync_stream_id.clone(),
            last_authority_event_id: Some(plan.authority_event_id),
        };
        Ok(SpaceMembershipEpochTransition {
            expected_base_authority_event_id: authority
                .snapshot
                .authority
                .last_authority_event_id
                .clone(),
            sync_transition: prepared.take_control_transition(),
            authority: next_space_authority,
            members: vec![plan.member_record],
            devices,
            reconciliation_job: plan.reconciliation_job,
            admission_candidate: None,
        })
    }

    fn remove_space_member_with_mls(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        target: &RosterMemberTransitionTarget,
        client_mutation_id: &str,
    ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
        let mut plan = plan_space_member_removal(runtime, authority, target, client_mutation_id)?;
        plan.reconciliation_job.authority_event_id =
            format!("pending-removal:{}", plan.reconciliation_job.job_id);
        let outcome = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)
            .and_then(|mut store| {
                store
                    .stage_space_membership_reconciliation_intent(plan.reconciliation_job, None)
                    .map(|_| SpaceMembershipMutationOutcome::Pending)
                    .map_err(RuntimeStoreAccessError::from)
            });
        record_membership_mutation_outcome(
            runtime,
            crate::RuntimeDiagnosticStage::MEMBER_REMOVAL,
            &outcome,
        );
        outcome
    }

    pub(super) struct PlannedMemberRemoval {
        pub(super) current_keying: StoredSyncKeyingEpoch,
        pub(super) next_sync_authority: NewSyncAuthorityState,
        pub(super) active_space_devices: Vec<StoredSpaceDeviceAuthorityRecord>,
        pub(super) active_sync_devices: Vec<SyncDeviceAuthority>,
        pub(super) next_epoch: u64,
        pub(super) reconciliation_job: NewSpaceMembershipReconciliationJob,
    }

    fn plan_space_member_removal(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        target: &RosterMemberTransitionTarget,
        client_mutation_id: &str,
    ) -> Result<PlannedMemberRemoval, RuntimeStoreAccessError> {
        let (current_sync_authority, current_keying, base_epoch, next_epoch) =
            load_membership_transition_epoch_state(runtime, authority)?;

        let active_space_devices = authority
            .snapshot
            .devices
            .iter()
            .filter(|device| {
                device.participant_id == target.participant_id
                    && device.device_state == SpaceDeviceState::Active
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                        device.admitted_at_epoch,
                        device.revoked_at_epoch,
                        base_epoch,
                    )
            })
            .cloned()
            .collect::<Vec<_>>();
        if active_space_devices.is_empty() {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncAuthorityRequired,
                ),
            });
        }
        let active_sync_devices = current_sync_authority
            .authority
            .devices
            .iter()
            .filter(|device| {
                device.participant_id == target.participant_id
                    && device.device_state == SyncDeviceState::Active
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                        device.granted_at_epoch,
                        device.revoked_at_epoch,
                        base_epoch,
                    )
            })
            .cloned()
            .collect::<Vec<_>>();
        validate_membership_device_projection(&active_space_devices, &active_sync_devices)?;

        let mut projected_snapshot = authority.snapshot.clone();
        projected_snapshot.authority.current_epoch = next_epoch;
        projected_snapshot.authority.accepted_epoch = next_epoch;
        let projected_member = projected_snapshot
            .members
            .iter_mut()
            .find(|member| member.participant_id == target.participant_id)
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::SyncAuthorityMismatch,
            })?;
        projected_member.membership_state = SpaceMembershipState::Revoked;
        projected_member.revoked_at_epoch = Some(next_epoch);
        for device in &mut projected_snapshot.devices {
            if device.participant_id == target.participant_id
                && active_space_devices
                    .iter()
                    .any(|removed| removed.device_id == device.device_id)
            {
                device.device_state = SpaceDeviceState::Revoked;
                device.revoked_at_epoch = Some(next_epoch);
            }
        }
        let next_sync_authority =
            MembershipLifecycle::project_next_sync_authority_from_canonical_snapshot(
                &projected_snapshot,
                &current_sync_authority.authority,
                next_epoch,
            )
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        runtime
                            .diagnostics
                            .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)?;
        let authority_event_id = next_sync_authority.authority.authority_frontier_id.clone();
        let reconciliation_job = build_space_membership_reconciliation_job(
            runtime,
            authority,
            authority_event_id.clone(),
            &authority.snapshot.authority.space_id,
            SpaceMembershipReconciliationOperation::RemoveMember,
            target,
            target.role,
            SpaceMembershipState::Revoked,
            base_epoch,
            next_epoch,
            target.publish_denied_at_epoch,
            Some(next_epoch),
            Some(client_mutation_id),
            membership_operation_now_unix_ms()?,
        )?;
        Ok(PlannedMemberRemoval {
            current_keying,
            next_sync_authority,
            active_space_devices,
            active_sync_devices,
            next_epoch,
            reconciliation_job,
        })
    }

    pub(super) fn validate_membership_device_projection(
        space_devices: &[facets_store::StoredSpaceDeviceAuthorityRecord],
        sync_devices: &[facets_store::SyncDeviceAuthority],
    ) -> Result<(), RuntimeStoreAccessError> {
        let space_grants = space_devices
            .iter()
            .map(|device| {
                (
                    device.participant_id.as_str(),
                    device.device_id.as_str(),
                    device.device_binding_id.as_str(),
                    device.admitted_at_epoch,
                    device.signing_public_key.as_slice(),
                )
            })
            .collect::<BTreeSet<_>>();
        let sync_grants = sync_devices
            .iter()
            .map(|device| {
                (
                    device.participant_id.as_str(),
                    device.device_id.as_str(),
                    device.device_binding_id.as_str(),
                    device.granted_at_epoch,
                    device.signing_public_key.as_slice(),
                )
            })
            .collect::<BTreeSet<_>>();
        if space_grants.is_empty()
            || space_grants != sync_grants
            || space_grants.len() != space_devices.len()
            || sync_grants.len() != sync_devices.len()
        {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        Ok(())
    }

    fn prepare_space_member_removal_transition(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        authority: &CanonicalMembershipAuthority,
        target: &RosterMemberTransitionTarget,
        mut plan: PlannedMemberRemoval,
        freeze: &facets_sync::SpaceMembershipFreezeResponse,
    ) -> Result<SpaceMembershipEpochTransition, RuntimeStoreAccessError> {
        let removed_signature_keys = plan
            .active_sync_devices
            .iter()
            .map(|device| device.signing_public_key.clone())
            .collect::<Vec<_>>();
        let removal = MembershipLifecycle::remove_for_revocation(
            &plan.current_keying.epoch,
            &removed_signature_keys,
        )
        .map_err(|diagnostic_discard_error| {
            let diagnostic_discard_context =
                facets_runtime_foundation::EnvelopeFailureSite::SpacesRemoveMemberMls.class(
                    facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesRemoveMemberMlsShape,
                    Some(crate::RuntimeDiagnosticErrorClass::SPACES_REMOVE_MEMBER_MLS_STEP),
                    &diagnostic_discard_error,
                );
            runtime.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_context,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                    &diagnostic_discard_error,
                ),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::OpenmlsRemoveMemberFailed,
            }
        })?;
        if removal.removed_member_count != removed_signature_keys.len()
            || removal.epoch_advance.next_epoch().epoch != plan.next_epoch
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::OpenmlsRemoveMemberFailed,
            });
        }
        let manifest_bytes =
            build_removal_manifest_bytes(runtime, &plan, &removal.commit_bytes, freeze)?;
        let artifact_upload = runtime
            .host
            .spaces_package_mls_commit_artifact_upload(
                MlsCommitStreamIdentity::from(&plan.next_sync_authority),
                removal.commit_bytes,
                MlsCommitArtifactTrigger::RevocationRemoval {
                    removal_manifest_bytes: manifest_bytes,
                },
            )
            .map_err(|error| { runtime.diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_MLS_REMOVAL_COMMIT_PACKAGE, error.diagnostic_class(), false); RuntimeStoreAccessError::Store(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct }) })?;
        let prepared = runtime.host.prepare_runtime_control_epoch_transition(
            removal.epoch_advance,
            plan.next_sync_authority.clone(),
            None,
            None,
            vec![artifact_upload],
            plan.reconciliation_job.created_at_unix_ms,
        )?;
        {
            let lock_error_state = runtime.authority.state();
            let mut store = runtime
                .store
                .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?;
            runtime
                .host
                .authorize_prepared_runtime_control_epoch_transition(
                    store.as_mut(),
                    &prepared,
                    lock_error_state,
                )
                .map_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_REMOVE_MEMBER_CONTROL_AUTHORIZE;
                    runtime
                        .diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            diagnostic_discard_error
                                .diagnostic_retryable(),
                        );
                    runtime
                        .diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { runtime.diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); crate::RuntimeDiagnosticErrorClass::sync_access_source_cause_diagnostic_class(&diagnostic_discard_error) },
                            diagnostic_discard_error
                                .diagnostic_retryable(),
                        );
                    RuntimeStoreAccessError::SyncGateFailed {
                        state: lock_error_state,
                        reason: crate::SyncGateRefusal::SyncAuthorityInvalid,
                    }
                })?;
        }
        let finalized_authority_event_id = prepared
            .control_transition_authority()
            .authority
            .authority_frontier_id
            .clone();
        plan.reconciliation_job.authority_event_id = finalized_authority_event_id.clone();
        let next_space_authority = NewSpaceAuthorityRecord {
            space_id: authority.snapshot.authority.space_id.clone(),
            authority_state: authority.snapshot.authority.authority_state,
            current_epoch: plan.next_epoch,
            accepted_epoch: plan.next_epoch,
            sync_scope_id: authority.snapshot.authority.sync_scope_id.clone(),
            sync_stream_id: authority.snapshot.authority.sync_stream_id.clone(),
            last_authority_event_id: Some(finalized_authority_event_id),
        };
        let removed_member = NewSpaceMemberAuthorityRecord {
            space_id: authority.snapshot.authority.space_id.clone(),
            participant_id: target.participant_id.clone(),
            account_subject: target.account_subject.clone(),
            role: target.role,
            membership_state: SpaceMembershipState::Revoked,
            granted_at_epoch: target.granted_at_epoch,
            publish_denied_at_epoch: target.publish_denied_at_epoch,
            revoked_at_epoch: Some(plan.next_epoch),
        };
        facets_runtime_foundation::membership_policy::MembershipLifecycle::validate_persisted_transition(
            &target.as_member_authority_record(&authority.snapshot.authority.space_id),
            &removed_member,
            crate::spaces::space_membership_transition::PersistedMembershipTransition::Revoke,
            plan.next_epoch,
        )
        .map_err(RuntimeStoreAccessError::from)?;
        let removed_devices = plan
            .active_space_devices
            .into_iter()
            .map(|device| NewSpaceDeviceAuthorityRecord {
                space_id: device.space_id,
                participant_id: device.participant_id,
                device_id: device.device_id,
                account_subject: device.account_subject,
                device_binding_id: device.device_binding_id,
                signing_public_key: device.signing_public_key,
                key_package_bytes: device.key_package_bytes,
                device_state: SpaceDeviceState::Revoked,
                admitted_at_epoch: device.admitted_at_epoch,
                revoked_at_epoch: Some(plan.next_epoch),
            })
            .collect();
        Ok(SpaceMembershipEpochTransition {
            expected_base_authority_event_id: authority
                .snapshot
                .authority
                .last_authority_event_id
                .clone(),
            sync_transition: prepared.take_control_transition(),
            authority: next_space_authority,
            members: vec![removed_member],
            devices: removed_devices,
            reconciliation_job: plan.reconciliation_job,
            admission_candidate: None,
        })
    }

    pub(super) fn build_removal_manifest_bytes(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        plan: &PlannedMemberRemoval,
        commit_bytes: &[u8],
        freeze: &facets_sync::SpaceMembershipFreezeResponse,
    ) -> Result<Vec<u8>, RuntimeStoreAccessError> {
        let commit_identity = facets_crypto::mls_commit_sha256_hex(commit_bytes);
        let [native_stream_id, document_stream_id] =
            runtime.host.spaces_removal_freeze_head_stream_ids(
                &plan.next_sync_authority.authority.space_id,
                &plan.next_sync_authority.authority.stream_id,
            );
        if freeze.space_id != plan.next_sync_authority.authority.space_id
            || freeze.frozen_until_unix_ms == 0
            || freeze.frozen_heads.len() != 2
            || freeze.frozen_heads[0].stream_id != native_stream_id
            || freeze.frozen_heads[1].stream_id != document_stream_id
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::RemovalFreezeBoundaryInvalid,
            });
        }
        let (binding, current_device_binding_id) = runtime
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: reason.into(),
            })?;
        let (signing_public_key, signer) = runtime.host.load_local_device_authority_signer(
            &binding.account_id,
            &current_device_binding_id,
            &plan.next_sync_authority.authority.scope_id,
            runtime.authority.state(),
        )?;
        if !plan
            .next_sync_authority
            .authority
            .devices
            .iter()
            .any(|device| {
                device.device_id == plan.reconciliation_job.actor_device_id
                    && device.participant_id == plan.reconciliation_job.actor_member_id
                    && device.signing_public_key == signing_public_key
            })
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: runtime.authority.state(),
                reason: crate::SyncGateRefusal::SyncDeviceSigningKeyMismatch,
            });
        }
        let mut manifest = facets_sync::RemovalManifest {
            scope_id: plan.next_sync_authority.authority.scope_id.clone(),
            removal_epoch: plan.next_epoch,
            commit_identity,
            frozen_heads: freeze.frozen_heads.clone(),
            sealed_authorship: Vec::new(),
        };
        let remover_device_id = plan.reconciliation_job.actor_device_id.clone();
        let message = runtime
            .host
            .spaces_removal_manifest_signed_message(&manifest, &remover_device_id);
        let signature =
            facets_crypto::sign_openmls_device_authority(&signer, &message).map_err(|error| {
                removal_manifest_signing_refusal(runtime, runtime.authority.state(), error)
            })?;
        let authorship = serde_json::to_vec(&facets_sync::RemovalManifestAuthorship {
            remover_device_id,
            signature,
        })
        .map_err(removal_manifest_encoding_refusal)?;
        let pre_removal_epoch =
            plan.next_epoch
                .checked_sub(1)
                .ok_or(RuntimeStoreAccessError::Store(
                    StoreError::InvalidKeyingState,
                ))?;
        let pre_removal_group = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::Store)?
            .load_sync_mls_group_epoch(&manifest.scope_id, pre_removal_epoch)?
            .ok_or(RuntimeStoreAccessError::Store(
                StoreError::InvalidKeyingState,
            ))?;
        let pre_removal_key =
            facets_crypto::space_document_epoch_key_from_canonical_state(&pre_removal_group.group)
                .map_err(|error| {
                    removal_manifest_keying_refusal(
                        runtime,
                        facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                            &error,
                        ),
                    )
                })?;
        manifest.sealed_authorship = facets_crypto::seal_removal_manifest_authorship(
            &pre_removal_key,
            &manifest.public_fields(),
            &authorship,
        )
        .map_err(|error| {
            removal_manifest_keying_refusal(
                runtime,
                facets_runtime_foundation::diagnostics::runtime_document_epoch_envelope_error_class(
                    &error,
                ),
            )
        })?;
        serde_json::to_vec(&manifest).map_err(|diagnostic_discard_error| {
            let diagnostic_discard_cause = crate::JsonFailureSite::SpacesRemovalManifestJson
                .class(diagnostic_discard_error.classify());
            runtime.diagnostics.record_runtime_local_failure(
                diagnostic_discard_cause.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_cause,
                false,
            );
            RuntimeStoreAccessError::Store(StoreError::InvalidKeyingState)
        })
    }

    pub(crate) fn stage_prepared_membership_transition(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        transition: SpaceMembershipEpochTransition,
    ) -> Result<(), RuntimeStoreAccessError> {
        let base_epoch = transition.reconciliation_job.base_epoch;
        let resulting_epoch = transition.reconciliation_job.resulting_epoch;
        let _epoch_hold = runtime
            .host
            .spaces_epoch_owner()
            .take_epoch(
                runtime.store,
                runtime.diagnostics,
                &transition.reconciliation_job.space_id,
                &transition.reconciliation_job.client_mutation_id,
            )
            .map_err(|refusal| match refusal {
                facets_runtime_foundation::SpaceEpochTakeRefusal::Held { .. } => {
                    RuntimeStoreAccessError::SyncGateFailed {
                        state: runtime.authority.state(),
                        reason: crate::SyncGateRefusal::RuntimeBusy,
                    }
                }
                facets_runtime_foundation::SpaceEpochTakeRefusal::Store(error) => {
                    RuntimeStoreAccessError::Store(error)
                }
            })?;
        crate::spaces::space_membership_transition::record_membership_transition(
            runtime,
            crate::RuntimeDiagnosticStage::CANDIDATE_STAGING,
            "started",
            Some(base_epoch),
            Some(resulting_epoch),
        );
        let result = runtime
            .store
            .main_store_handle_lock_or_record_unavailable(runtime.diagnostics).map_err(RuntimeStoreAccessError::Store)
            .and_then(|mut store| {
                store
                    .stage_space_membership_epoch_transition_candidate(transition).inspect_err(|error| { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); }).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                    .map_err(RuntimeStoreAccessError::from)
            });
        crate::spaces::space_membership_transition::record_membership_transition(
            runtime,
            crate::RuntimeDiagnosticStage::CANDIDATE_STAGING,
            if result.is_ok() {
                "completed"
            } else {
                "failed"
            },
            Some(base_epoch),
            Some(resulting_epoch),
        );
        result
    }

    fn removal_manifest_signing_refusal(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        state: LocalRuntimeState,
        error: facets_crypto::EnvelopeCryptoError,
    ) -> RuntimeStoreAccessError {
        runtime.diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::REMOVAL_CANDIDATE_AUTHORSHIP,
            facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
        RuntimeStoreAccessError::SyncGateFailed {
            state,
            reason: crate::SyncGateRefusal::RemovalManifestSigningFailed,
        }
    }

    fn removal_manifest_keying_refusal(
        runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
        class: crate::RuntimeDiagnosticErrorClass,
    ) -> RuntimeStoreAccessError {
        runtime.diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::REMOVAL_CANDIDATE_AUTHORSHIP,
            class,
            false,
        );
        RuntimeStoreAccessError::Store(StoreError::InvalidKeyingState)
    }

    fn removal_manifest_encoding_refusal(_: serde_json::Error) -> RuntimeStoreAccessError {
        RuntimeStoreAccessError::Store(StoreError::InvalidKeyingState)
    }
}

impl<'a, H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'a, H> {
    pub fn lifecycle_compensate_rejected_space_member_admission(
        runtime: &Self,
        space_id: &facets_sync::SpaceId,
        inviter_participant_id: &str,
        member_id: &str,
        admission_authority_event_id: &str,
        rejected_admission_epoch: u64,
    ) -> Result<RejectedAdmissionCompensation, RuntimeStoreAccessError> {
        runtime.compensate_terminally_rejected_admission(
            space_id,
            inviter_participant_id,
            member_id,
            admission_authority_event_id,
            rejected_admission_epoch,
        )
    }
}
