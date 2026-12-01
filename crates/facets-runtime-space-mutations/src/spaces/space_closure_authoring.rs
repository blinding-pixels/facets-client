use super::{
    durable_membership_action::{
        build_space_membership_reconciliation_job, membership_operation_now_unix_ms,
    },
    member_transition_orchestration::{
        load_canonical_membership_authority, load_canonical_membership_authority_for_grant,
        member_for_roster_mutation,
    },
    MembershipLifecycle,
};
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use crate::{CloseSpaceRequest, RuntimeStoreAccessError, SpaceMembershipMutationOutcome};
use facets_store::{
    SpaceMembershipReconciliationOperation, SpaceMembershipReconciliationStatus,
    SpaceMembershipState, SpaceRole, StoreError, StoredSpaceMembershipReconciliationJob,
};

fn refuse_space_closure_without_publish_authority(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), RuntimeStoreAccessError> {
    if runtime
        .store
        .main_store_handle_lock_or_record_failure(runtime.diagnostics)?
        .local_publish_denied(scope_id)?
    {
        return Err(RuntimeStoreAccessError::SyncGateFailed {
            state: runtime.authority.state(),
            reason: crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::SpacePublishDenied,
            ),
        });
    }
    Ok(())
}

fn stage_space_closure(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    request: CloseSpaceRequest,
    expected_authority_fingerprint: Option<&str>,
    fresh_proof: &crate::RuntimeRecoveryPhraseFreshProof,
) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
    if let Some(outcome) =
        runtime.existing_space_closure_outcome(&request, expected_authority_fingerprint)?
    {
        return Ok(outcome);
    }
    let grant = runtime
        .host
        .current_local_surface_grant(&request.space_id)?;
    refuse_space_closure_without_publish_authority(runtime, &grant.scope_id)?;
    let authority = load_canonical_membership_authority(runtime, &request.space_id)?;
    if authority.current_role != SpaceRole::Owner {
        return Err(RuntimeStoreAccessError::SyncGateFailed {
            state: runtime.authority.state(),
            reason: crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::OwnerAuthorityRequired,
            ),
        });
    }
    let purpose = runtime.space_delete_fresh_proof_purpose(&request)?;
    if !fresh_proof.authorizes(&purpose)
        || !fresh_proof.is_current_for_epoch(runtime.host.spaces_recovery_proof_epoch())
    {
        return Err(RuntimeStoreAccessError::SyncGateFailed {
            state: runtime.authority.state(),
            reason: crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::FreshProofRequired,
            ),
        });
    }
    runtime
        .host
        .spaces_consume_recovery_proof(fresh_proof)
        .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
            state: runtime.authority.state(),
            reason: reason.into(),
        })?;
    let owner = member_for_roster_mutation(
        &authority,
        &authority.current_participant_id,
        runtime.authority.state(),
    )?;
    let base_epoch = authority.snapshot.authority.current_epoch;
    let next_epoch = base_epoch.checked_add(1).ok_or(StoreError::NumericRange {
        field:
            facets_store::StoreNumericField::SpacesSpaceClosureAuthoringStageSpaceClosureCheckBaseEpoch, prior_cause: None })?;
    let mut job = build_space_membership_reconciliation_job(
        runtime,
        &authority,
        "pending".into(),
        &request.space_id,
        SpaceMembershipReconciliationOperation::CloseSpace,
        &owner,
        SpaceRole::Owner,
        SpaceMembershipState::Revoked,
        base_epoch,
        next_epoch,
        owner.publish_denied_at_epoch,
        Some(next_epoch),
        Some(&request.client_mutation_id),
        membership_operation_now_unix_ms(runtime)?,
    )?;
    job.authority_event_id = format!("pending-space-closure:{}", job.job_id);
    let generation = crate::next_host_mutation_generation();
    let mutation = facets_store::NewShellMutationLedgerEntry {
        request: space_closure_ledger_request(
            &request,
            closure_client_mutation_id(&request)?,
            &purpose,
        ),
        shell_state_generation: generation,
        response_envelope_json: crate::serialize_host_mutation_envelope(
            &crate::HostMutationEnvelope::<()> {
                status: "pending".into(),
                client_mutation_id: request.client_mutation_id.clone(),
                mutation_kind: facets_store::DELETE_SPACE_MUTATION_KIND.into(),
                generation,
                payload: None,
                unavailable_reason: None,
            },
        )?,
    };
    runtime
        .store
        .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)?
        .stage_space_membership_reconciliation_intent(job, Some(mutation))?;
    Ok(SpaceMembershipMutationOutcome::Pending)
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn existing_space_closure_outcome(
        &self,
        request: &CloseSpaceRequest,
        expected_authority_fingerprint: Option<&str>,
    ) -> Result<Option<SpaceMembershipMutationOutcome>, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        if expected_authority_fingerprint
            .is_some_and(|expected| self.authority.local_bridge_authority_fingerprint() != expected)
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::CliGrantStale,
            });
        }
        facets_crypto::validate_sync_scope_id(&request.space_id).map_err(
            |diagnostic_discard_error| {
                let diagnostic_discard_cause =
                    facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesClosureScopeShape
                        .class(diagnostic_discard_error);
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                }
            },
        )?;
        let client_mutation_id = closure_client_mutation_id(request)?;
        let read = self
            .host
            .current_local_space_read_grant(&request.space_id)?;
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_CLOSURE_EXISTING_BINDING_POISONED;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .clone()
            .ok_or(StoreError::InvalidVaultAuthorityState {
                cause: facets_store::StoreVaultAuthorityCause::Direct,
            })?;
        let existing = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_space_membership_reconciliation_jobs(&request.space_id)?
            .into_iter()
            .find(|job| job.client_mutation_id == request.client_mutation_id);
        let ledger_request = space_closure_ledger_request(
            request,
            client_mutation_id,
            &self.space_delete_fresh_proof_purpose(request)?,
        );
        if let Some(job) = existing {
            self.store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_shell_mutation_replay(&ledger_request)?
                .ok_or(StoreError::ClientMutationConflict)?;
            if job.operation != SpaceMembershipReconciliationOperation::CloseSpace
                || job.actor_member_id != read.grant.participant_id
                || job.actor_device_id != read.grant.device_id
                || job.actor_account_id != binding.account_id
            {
                return Err(StoreError::ClientMutationConflict.into());
            }
            return Ok(Some(
                if job.status == SpaceMembershipReconciliationStatus::Accepted {
                    SpaceMembershipMutationOutcome::Replayed
                } else {
                    SpaceMembershipMutationOutcome::Pending
                },
            ));
        }
        if self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_shell_mutation_replay(&ledger_request)?
            .is_some()
        {
            return Err(StoreError::ClientMutationConflict.into());
        }
        Ok(None)
    }

    pub fn prepare_space_delete(
        &self,
        request: &crate::DeleteSpaceRequest,
        expected_authority_fingerprint: Option<&str>,
    ) -> Result<crate::RuntimeFreshProofChallenge, RuntimeStoreAccessError> {
        let request = CloseSpaceRequest {
            space_id: request.space_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
        };
        self.existing_space_closure_outcome(&request, expected_authority_fingerprint)?;
        let scope_id = self
            .host
            .current_local_surface_grant(&request.space_id)?
            .scope_id;
        refuse_space_closure_without_publish_authority(self, &scope_id)?;
        let authority = load_canonical_membership_authority(self, &request.space_id)?;
        if authority.current_role != SpaceRole::Owner {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::OwnerAuthorityRequired,
                ),
            });
        }
        Ok(crate::RuntimeFreshProofChallenge::for_fresh_proof_purpose(
            self.space_delete_fresh_proof_purpose(&request)?,
            self.host.spaces_recovery_proof_epoch(),
        ))
    }

    fn space_delete_fresh_proof_purpose(
        &self,
        request: &CloseSpaceRequest,
    ) -> Result<crate::RuntimeFreshProofPurpose, RuntimeStoreAccessError> {
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_CLOSURE_PROOF_BINDING_POISONED;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .clone()
            .ok_or(StoreError::InvalidVaultAuthorityState {
                cause: facets_store::StoreVaultAuthorityCause::Direct,
            })?;
        let read = self
            .host
            .current_local_space_read_grant(&request.space_id)?;
        Ok(crate::RuntimeFreshProofPurpose::DeleteSpace {
            account_id: binding.account_id,
            vault_id: binding.vault_id,
            device_id: read.grant.device_id,
            space_id: request.space_id.clone(),
            client_mutation_id: request.client_mutation_id.clone(),
        })
    }

    pub fn delete_space(
        &self,
        request: crate::DeleteSpaceRequest,
        fresh_proof: &crate::RuntimeRecoveryPhraseFreshProof,
        expected_authority_fingerprint: Option<&str>,
    ) -> Result<SpaceMembershipMutationOutcome, RuntimeStoreAccessError> {
        stage_space_closure(
            self,
            CloseSpaceRequest {
                space_id: request.space_id,
                client_mutation_id: request.client_mutation_id,
            },
            expected_authority_fingerprint,
            fresh_proof,
        )
    }

    pub fn space_closure_worker_grant(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        if job.operation != SpaceMembershipReconciliationOperation::CloseSpace {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        let read = self.host.current_local_space_read_grant(&job.space_id)?;
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|diagnostic_discard_error @ std::sync::PoisonError { .. }| {
                drop(diagnostic_discard_error);
                let diagnostic_discard_cause =
                    crate::RuntimeDiagnosticErrorClass::SPACES_CLOSURE_WORKER_BINDING_POISONED;
                self.diagnostics.record_runtime_local_failure(
                    diagnostic_discard_cause.as_str(),
                    crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    diagnostic_discard_cause,
                    false,
                );
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }
            })?
            .clone()
            .ok_or(StoreError::InvalidVaultAuthorityState {
                cause: facets_store::StoreVaultAuthorityCause::Direct,
            })?;
        if read.access_kind
            != crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind::ActiveMember
            || read.grant.participant_id != job.actor_member_id
            || read.grant.device_id != job.actor_device_id
            || binding.account_id != job.actor_account_id
        {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        let authority =
            load_canonical_membership_authority_for_grant(self, &job.space_id, &read.grant)?;
        if authority.current_role != SpaceRole::Owner {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        let stored = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .list_space_membership_reconciliation_jobs(&job.space_id)?
            .into_iter()
            .find(|stored| stored.job_id == job.job_id)
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
        if !stored.matches_closure_attempt(&job.intent())
            || stored.status == SpaceMembershipReconciliationStatus::Accepted
        {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        Ok(read.grant)
    }

    pub(crate) fn current_space_closure_attempt(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
    ) -> Result<StoredSpaceMembershipReconciliationJob, RuntimeStoreAccessError> {
        self.space_closure_worker_grant(job)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let authority = store.load_space_authority_record(&job.space_id)?.ok_or(
            StoreError::InvalidSpaceAuthorityState {
                cause: facets_store::StoreSpaceAuthorityCause::Direct,
            },
        )?;
        let candidate = store
            .load_space_membership_epoch_transition_candidate(&job.job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?;
        if candidate.as_ref().is_some_and(|candidate| {
            candidate.sync_transition.previous_epoch < authority.current_epoch
        }) {
            store
                .reset_queued_membership_intent_after_epoch_conflict(&job.job_id)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })?;
        }
        let stored = store
            .list_space_membership_reconciliation_jobs(&job.space_id)?
            .into_iter()
            .find(|stored| stored.job_id == job.job_id)
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
        let mut attempt = stored.clone();
        if let Some(candidate) = store
            .load_space_membership_epoch_transition_candidate(&job.job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?
        {
            attempt.base_epoch = candidate.sync_transition.previous_epoch;
            attempt.resulting_epoch = candidate.authority.current_epoch;
        } else {
            if authority.current_epoch < stored.base_epoch {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                }
                .into());
            }
            for epoch in (stored.base_epoch + 1)..=authority.current_epoch {
                let evidence = store
                    .load_sync_mls_processed_commit_evidence(
                        &authority.sync_scope_id,
                        &authority.sync_stream_id,
                        epoch,
                    )?
                    .ok_or(StoreError::InvalidKeyingState)?;
                if evidence.commit_identity.is_none() || evidence.authenticated_closure.is_some() {
                    return Err(StoreError::InvalidKeyingState.into());
                }
            }
            attempt.base_epoch = authority.current_epoch;
            attempt.resulting_epoch = authority
                .current_epoch
                .checked_add(1)
                .ok_or(StoreError::NumericRange { field: facets_store::StoreNumericField::SpacesSpaceClosureAuthoringCurrentSpaceClosureAttemptCheckCurrentEpoch, prior_cause: None })?;
        }
        attempt.revoked_at_epoch = Some(attempt.resulting_epoch);
        Ok(attempt)
    }
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub(crate) fn author_pending_space_closure_candidate(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        freeze: &facets_sync::SpaceMembershipFreezeResponse,
    ) -> Result<(), RuntimeStoreAccessError> {
        let grant = self.space_closure_worker_grant(job)?;
        let authority = load_canonical_membership_authority_for_grant(self, &job.space_id, &grant)?;
        let mut plan = plan_space_closure(self, &authority, job)?;
        let author_key = plan
            .active_sync_devices
            .iter()
            .find(|device| {
                device.device_id == job.actor_device_id
                    && device.participant_id == job.actor_member_id
            })
            .ok_or(StoreError::InvalidSpaceMembershipState)?
            .signing_public_key
            .clone();
        let keys = plan
            .active_sync_devices
            .iter()
            .map(|device| device.signing_public_key.clone())
            .collect::<Vec<_>>();
        let closure = facets_crypto::close_openmls_group(
            &plan.current_keying.epoch,
            &job.space_id,
            &author_key,
            &keys,
        )
        .map_err(|diagnostic_discard_error| {
            let diagnostic_discard_context =
                facets_runtime_foundation::EnvelopeFailureSite::SpacesClosureMls.class(
                    facets_runtime_foundation::EnvelopeShapeFailureSite::SpacesClosureMlsShape,
                    Some(crate::RuntimeDiagnosticErrorClass::SPACES_CLOSURE_MLS_STEP),
                    &diagnostic_discard_error,
                );
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_context,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(
                    &diagnostic_discard_error,
                ),
                false,
            );
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::OpenmlsRemoveMemberFailed,
            }
        })?;
        let manifest = super::member_transition_orchestration::build_removal_manifest_bytes(
            self,
            &plan,
            &closure.commit_bytes,
            freeze,
        )?;
        let artifact = self.host.spaces_package_mls_commit_artifact_upload(
            facets_runtime_foundation::runtime_foundation::spaces_mls_commit_packaging_contracts::MlsCommitStreamIdentity::from(&plan.next_sync_authority),
            closure.commit_bytes,
            facets_runtime_foundation::runtime_foundation::spaces_mls_commit_packaging_contracts::MlsCommitArtifactTrigger::SpaceClosure { removal_manifest_bytes: manifest },
        ).map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_MLS_SPACE_CLOSURE_COMMIT_PACKAGE, error.diagnostic_class(), false); StoreError::InvalidKeyingState })?;
        let prepared = self
            .host
            .prepare_space_closure_control_epoch_transition(
                closure.epoch_advance,
                plan.next_sync_authority.clone(),
                artifact,
                job,
            )
            .inspect_err(|error| {
                self.record_space_closure_failure(
                    crate::RuntimeDiagnosticStage::SPACE_CLOSURE_CONTROL_PREPARATION,
                    error,
                );
            })?;
        {
            let state = self.authority.state();
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let authorized = self
                .host
                .authorize_prepared_runtime_control_epoch_transition(
                    store.as_mut(),
                    &prepared,
                    state,
                );
            drop(store);
            authorized.inspect_err(|error| {
                self.record_space_closure_failure(
                    crate::RuntimeDiagnosticStage::SPACE_CLOSURE_CONTROL_AUTHORIZATION,
                    error,
                );
            })?;
        }
        let frontier = prepared
            .control_transition_authority()
            .authority
            .authority_frontier_id
            .clone();
        plan.reconciliation_job.authority_event_id = frontier.clone();
        let members = authority
            .snapshot
            .members
            .iter()
            .filter(|member| member.membership_state == SpaceMembershipState::Active)
            .map(|member| facets_store::NewSpaceMemberAuthorityRecord {
                space_id: member.space_id.clone(),
                participant_id: member.participant_id.clone(),
                account_subject: member.account_subject.clone(),
                role: member.role,
                membership_state: SpaceMembershipState::Revoked,
                granted_at_epoch: member.granted_at_epoch,
                publish_denied_at_epoch: member.publish_denied_at_epoch,
                revoked_at_epoch: Some(plan.next_epoch),
            })
            .collect();
        let devices = plan
            .active_space_devices
            .into_iter()
            .map(|device| facets_store::NewSpaceDeviceAuthorityRecord {
                space_id: device.space_id,
                participant_id: device.participant_id,
                device_id: device.device_id,
                account_subject: device.account_subject,
                device_binding_id: device.device_binding_id,
                signing_public_key: device.signing_public_key,
                key_package_bytes: device.key_package_bytes,
                device_state: facets_store::SpaceDeviceState::Revoked,
                admitted_at_epoch: device.admitted_at_epoch,
                revoked_at_epoch: Some(plan.next_epoch),
            })
            .collect();
        super::member_transition_orchestration::stage_prepared_membership_transition(
            self,
            facets_store::SpaceMembershipEpochTransition {
                expected_base_authority_event_id: authority
                    .snapshot
                    .authority
                    .last_authority_event_id
                    .clone(),
                sync_transition: prepared.take_control_transition(),
                authority: facets_store::NewSpaceAuthorityRecord {
                    space_id: job.space_id.clone(),
                    authority_state: facets_store::SpaceAuthorityState::Closed,
                    current_epoch: plan.next_epoch,
                    accepted_epoch: plan.next_epoch,
                    sync_scope_id: grant.scope_id,
                    sync_stream_id: grant.stream_id,
                    last_authority_event_id: Some(frontier),
                },
                members,
                devices,
                reconciliation_job: plan.reconciliation_job,
                admission_candidate: None,
            },
        )
        .inspect_err(|error| {
            self.record_space_closure_failure(
                crate::RuntimeDiagnosticStage::SPACE_CLOSURE_CANDIDATE_STAGING,
                error,
            );
        })
    }

    fn record_space_closure_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &RuntimeStoreAccessError,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "membership-transition",
            stage,
            {
                self.diagnostics
                    .record_store_access_error_causes(stage, error);
                error.diagnostic_class()
            },
            false,
        );
    }

    pub(crate) fn refresh_pending_space_closure_manifest(
        &self,
        job: &StoredSpaceMembershipReconciliationJob,
        freeze: &facets_sync::SpaceMembershipFreezeResponse,
    ) -> Result<(), RuntimeStoreAccessError> {
        let grant = self.space_closure_worker_grant(job)?;
        let authority = load_canonical_membership_authority_for_grant(self, &job.space_id, &grant)?;
        let plan = plan_space_closure(self, &authority, job)?;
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
        let manifest = super::member_transition_orchestration::build_removal_manifest_bytes(
            self,
            &plan,
            &artifact.commit_bytes,
            freeze,
        )?;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .refresh_space_membership_removal_manifest(&job.job_id, manifest)?;
        Ok(())
    }
}

fn plan_space_closure(
    runtime: &RuntimeSpaces<'_, impl SpacesRuntimeHost + ?Sized>,
    authority: &super::member_transition_orchestration::CanonicalMembershipAuthority,
    job: &StoredSpaceMembershipReconciliationJob,
) -> Result<super::member_transition_orchestration::PlannedMemberRemoval, RuntimeStoreAccessError> {
    use facets_store::{SpaceDeviceState, SyncDeviceState};
    let (current, keying, base_epoch, next_epoch) =
        super::member_transition_orchestration::load_membership_transition_epoch_state(
            runtime, authority,
        )?;
    if job.base_epoch != base_epoch || job.resulting_epoch != next_epoch {
        return Err(StoreError::InvalidSpaceMembershipState.into());
    }
    let active_space_devices = authority
        .snapshot
        .devices
        .iter()
        .filter(|device| {
            device.device_state == SpaceDeviceState::Active
                && MembershipLifecycle::epoch_is_active(
                    device.admitted_at_epoch,
                    device.revoked_at_epoch,
                    base_epoch,
                )
        })
        .cloned()
        .collect::<Vec<_>>();
    let active_sync_devices = current
        .authority
        .devices
        .iter()
        .filter(|device| {
            device.device_state == SyncDeviceState::Active
                && MembershipLifecycle::epoch_is_active(
                    device.granted_at_epoch,
                    device.revoked_at_epoch,
                    base_epoch,
                )
        })
        .cloned()
        .collect::<Vec<_>>();
    super::member_transition_orchestration::validate_membership_device_projection(
        &active_space_devices,
        &active_sync_devices,
    )?;
    let mut projected = authority.snapshot.clone();
    projected.authority.current_epoch = next_epoch;
    projected.authority.accepted_epoch = next_epoch;
    projected.authority.authority_state = facets_store::SpaceAuthorityState::Closed;
    for member in &mut projected.members {
        if member.membership_state == SpaceMembershipState::Active {
            member.membership_state = SpaceMembershipState::Revoked;
            member.revoked_at_epoch = Some(next_epoch);
        }
    }
    for device in &mut projected.devices {
        if device.device_state == SpaceDeviceState::Active {
            device.device_state = SpaceDeviceState::Revoked;
            device.revoked_at_epoch = Some(next_epoch);
        }
    }
    let next_sync_authority =
        MembershipLifecycle::project_next_sync_authority_from_canonical_snapshot(
            &projected,
            &current.authority,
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
        })?;
    Ok(
        super::member_transition_orchestration::PlannedMemberRemoval {
            current_keying: keying,
            next_sync_authority,
            active_space_devices,
            active_sync_devices,
            next_epoch,
            reconciliation_job: job.intent(),
        },
    )
}

fn closure_client_mutation_id(
    request: &CloseSpaceRequest,
) -> Result<facets_crypto::ClientMutationId, StoreError> {
    let Ok(client_mutation_id) =
        facets_crypto::ClientMutationId::parse(&request.client_mutation_id)
    else {
        return Err(StoreError::EmptyClientMutationId);
    };
    Ok(client_mutation_id)
}

fn space_closure_ledger_request(
    request: &CloseSpaceRequest,
    client_mutation_id: facets_crypto::ClientMutationId,
    purpose: &crate::RuntimeFreshProofPurpose,
) -> facets_store::ShellMutationRequest {
    facets_store::ShellMutationRequest::new(
        facets_store::ShellMutationScope::Space(request.space_id.clone()),
        client_mutation_id,
        facets_store::DELETE_SPACE_MUTATION_KIND,
        serde_json::json!(purpose),
    )
}
