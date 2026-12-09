use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use facets_store::{
    AuthorityGrantSourceKind, NewSpaceMembershipReconciliationJob, NewSyncAuthorityState,
    SpaceAdmissionEpochCandidate, SpaceMembershipEpochTransition, StoreError,
};

use crate::{InviteAdmissionRefusal, RuntimeStoreAccessError};
use facets_runtime_foundation::runtime_foundation::spaces_mls_commit_packaging_contracts::{
    MlsCommitArtifactTrigger, MlsCommitStreamIdentity,
};

pub const ADMISSION_LEASE_SEND_MARGIN_MS: u64 = 15_000;

pub use facets_runtime_foundation::runtime_foundation::invite_atomic_admission_values::AdmissionSendStart;

pub use facets_runtime_foundation::runtime_foundation::invite_atomic_admission_values::AdmissionLeaseSendCheck;

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn stage_atomic_admission_candidate(
        &self,
        authoring: AtomicAdmissionAuthoring<'_>,
        reconciliation_job: impl FnOnce(
            &NewSyncAuthorityState,
            u64,
        ) -> Result<
            NewSpaceMembershipReconciliationJob,
            InviteAdmissionRefusal,
        >,
    ) -> Result<StagedAtomicAdmission, InviteAdmissionRefusal> {
        let (
            _binding,
            space_id,
            epoch_transition,
            next_authority,
            grant_provenance,
            commit_bytes,
            welcome_bytes,
            admitted_participant_id,
            admitted_device_id,
            admitted_key_package_bytes,
            sibling_key_packages,
            lease,
        ) = authoring.into_invite_admission_authoring_inputs();
        if self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?
            .load_document_join_install(space_id)
            .map_err(|error| InviteAdmissionRefusal::from(RuntimeStoreAccessError::from(error)))?
            .is_some()
        {
            return Err(InviteAdmissionRefusal::from(
                RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Store(
                        facets_store::SyncGateReason::SpaceJoining,
                        facets_store::StoreSyncGateCause::Direct,
                    ),
                },
            ));
        }
        let artifact_upload = self
            .host
            .spaces_package_mls_commit_artifact_upload(
                MlsCommitStreamIdentity {
                    space_id,
                    scope_id: &next_authority.authority.scope_id,
                    stream_id: &next_authority.authority.stream_id,
                    epoch: next_authority.authority.accepted_epoch,
                },
                commit_bytes,
                MlsCommitArtifactTrigger::AdmissionWelcome {
                    welcome_target_device_id: admitted_device_id.to_string(),
                    welcome_bytes,
                },
            )
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING, crate::RuntimeDiagnosticErrorClass::STORE_AUTHORITY_MLS_ATOMIC_ADMISSION_COMMIT_PACKAGE, error.diagnostic_class(), false); InviteAdmissionRefusal::OpenmlsArtifactInvalid })?;
        let frozen_native_relay_sequence = lease
            .frozen_heads
            .iter()
            .find(|head| head.stream_id == next_authority.authority.stream_id)
            .map(|head| head.relay_sequence)
            .filter(|relay_sequence| *relay_sequence != u64::MAX)
            .ok_or(InviteAdmissionRefusal::RelaySettlementInvalid)?;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        let mut prepared = self
            .host
            .prepare_runtime_control_epoch_transition(
                epoch_transition,
                next_authority,
                Some(grant_provenance.clone()),
                Some(frozen_native_relay_sequence),
                vec![artifact_upload],
                now_unix_ms,
            )
            .map_err(|error| {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                        crate::RuntimeDiagnosticStage::LOCAL_MEMBERSHIP_EPOCH_COMMIT,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                                &error,
                            );
                            error.diagnostic_class()
                        },
                    ),
                );
                InviteAdmissionRefusal::from(error)
            })?;
        {
            let lock_error_state = self.authority.state();
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?;
            self.host
                .authorize_prepared_runtime_control_epoch_transition(
                    store.as_mut(),
                    &prepared,
                    lock_error_state,
                )
                .map_err(InviteAdmissionRefusal::from)?;
        }
        prepared.apply_control_admission_deadline();
        let finalized_authority = prepared.control_transition_authority().clone();
        let reconciliation_job = reconciliation_job(&finalized_authority, now_unix_ms)?;
        if lease
            .frozen_heads
            .iter()
            .find(|head| head.stream_id == facets_sync::SPACE_AUTHORITY_STREAM_ID)
            .is_none_or(|head| head.relay_sequence == u64::MAX)
        {
            return Err(InviteAdmissionRefusal::RelaySettlementInvalid);
        }
        let (expected_base_authority_event_id, projection) = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?;
            let expected = store
                .load_space_authority_record(space_id)
                .map_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_ADMISSION_AUTHORITY_READ;
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) },
                            false,
                        );
                    InviteAdmissionRefusal::StoreUnavailable
                })?
                .ok_or(InviteAdmissionRefusal::SpaceAuthorityRequired)?
                .last_authority_event_id;
            let projection = crate::spaces::space_capability_projection::space_capability_projection_from_sync_authority(
                store.as_mut(),
                &finalized_authority,
            )
            .map_err(|error| InviteAdmissionRefusal::from(RuntimeStoreAccessError::from(error)))?;
            (expected, projection)
        };
        let members = projection
            .members
            .into_iter()
            .filter(|member| member.participant_id == admitted_participant_id)
            .collect::<Vec<_>>();
        let mut key_packages = sibling_key_packages
            .into_iter()
            .chain(std::iter::once((
                admitted_device_id.to_string(),
                admitted_key_package_bytes,
            )))
            .collect::<std::collections::BTreeMap<_, _>>();
        let admitted_count = key_packages.len();
        let mut devices = projection
            .devices
            .into_iter()
            .filter(|device| {
                device.participant_id == admitted_participant_id
                    && key_packages.contains_key(&device.device_id)
            })
            .collect::<Vec<_>>();
        if members.len() != 1 || devices.len() != admitted_count {
            return Err(InviteAdmissionRefusal::InvalidSpaceMembershipState);
        }
        for device in &mut devices {
            device.key_package_bytes = key_packages
                .remove(&device.device_id)
                .ok_or(InviteAdmissionRefusal::InvalidSpaceMembershipState)?;
        }
        let candidate = SpaceMembershipEpochTransition {
            expected_base_authority_event_id,
            sync_transition: prepared.take_control_transition(),
            authority: projection.authority,
            members,
            devices,
            reconciliation_job: reconciliation_job.clone(),
            admission_candidate: Some(SpaceAdmissionEpochCandidate {
                client_mutation_id: reconciliation_job.client_mutation_id.clone(),
                frozen_heads: lease.frozen_heads,
                lease_expires_at_unix_ms: lease.expires_at_unix_ms,
                grant_provenance,
            }),
        };
        crate::spaces::space_membership_transition::member_transition_orchestration::stage_prepared_membership_transition(
            self,
            candidate,
        )
        .map_err(InviteAdmissionRefusal::from)?;
        Ok(StagedAtomicAdmission::from_staged_admission_projection(
            finalized_authority,
            reconciliation_job,
        ))
    }

    pub fn staged_atomic_admission_for_source(
        &self,
        space_id: &facets_sync::SpaceId,
        source_kind: AuthorityGrantSourceKind,
        source_record_id: &str,
    ) -> Result<Option<SpaceMembershipEpochTransition>, InviteAdmissionRefusal> {
        let result = (|| {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                InviteAdmissionRefusal::StoreUnavailable
            })?;
            let jobs = store
                .list_space_membership_reconciliation_jobs(space_id)
                .map_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_ADMISSION_JOBS_READ;
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) },
                            false,
                        );
                    InviteAdmissionRefusal::StoreUnavailable
                })?;
            let mut candidate = None;
            for job in jobs {
                let Some(staged) = store
                    .load_space_membership_epoch_transition_candidate(&job.job_id)
                    .inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })
                    .map_err(|diagnostic_discard_error| {
                        let diagnostic_discard_step =
                            crate::RuntimeDiagnosticErrorClass::SPACES_ADMISSION_CANDIDATE_READ;
                        self.diagnostics
                            .record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                diagnostic_discard_step,
                                false,
                            );
                        self.diagnostics
                            .record_runtime_local_failure(
                                diagnostic_discard_step.as_str(),
                                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                                { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) },
                                false,
                            );
                        InviteAdmissionRefusal::StoreUnavailable
                    })?
                else {
                    continue;
                };
                if staged
                    .admission_candidate
                    .as_ref()
                    .is_some_and(|admission| {
                        admission.grant_provenance.source_kind == source_kind
                            && admission.grant_provenance.source_record_id == source_record_id
                    })
                    && candidate.replace(staged).is_some()
                {
                    return Err(InviteAdmissionRefusal::InvalidSpaceMembershipState);
                }
            }
            Ok(candidate)
        })();
        if let Err(reason) = &result {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-membership-admission",
                    crate::RuntimeDiagnosticStage::MEMBERSHIP_CANDIDATE_LOOKUP,
                    reason.diagnostic_class(),
                    *reason == InviteAdmissionRefusal::StoreUnavailable,
                ),
            );
        }
        result
    }

    pub fn admission_lease_send_check(&self, client_mutation_id: &str) -> AdmissionLeaseSendCheck {
        let Some(received_at) = self
            .host
            .spaces_epoch_owner()
            .epoch_granted_at(client_mutation_id)
        else {
            return AdmissionLeaseSendCheck::Lapsed;
        };
        let lease = std::time::Duration::from_millis(facets_sync::SCOPE_EPOCH_RESERVATION_TTL_MS);
        let margin = std::time::Duration::from_millis(ADMISSION_LEASE_SEND_MARGIN_MS);
        let elapsed = received_at.elapsed();
        if elapsed.saturating_add(margin) < lease {
            return AdmissionLeaseSendCheck::Open;
        }
        if elapsed < lease {
            return AdmissionLeaseSendCheck::MarginSpent;
        }
        AdmissionLeaseSendCheck::Lapsed
    }

    pub fn start_admission_send(
        &self,
        reconciliation_job_id: &str,
        now_unix_ms: u64,
    ) -> Result<AdmissionSendStart, StoreError> {
        let own_binding = self.authority.required_account_binding();
        let removed_before_sending = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let admitted_request = store
                .load_space_membership_epoch_transition_candidate(reconciliation_job_id)?
                .and_then(|candidate| candidate.admission_candidate)
                .filter(|admission| {
                    admission.grant_provenance.source_kind
                        == AuthorityGrantSourceKind::DeviceAdmissionApproval
                })
                .and_then(|admission| {
                    admission
                        .grant_provenance
                        .source_record_id
                        .strip_prefix(facets_store::DEVICE_ADMISSION_APPROVAL_ID_PREFIX)
                        .map(str::to_string)
                });
            let own_device = match (admitted_request, own_binding) {
                (Some(request_id), Ok(binding))
                    if !store.space_membership_job_send_started(reconciliation_job_id)? =>
                {
                    store
                        .load_device_admission_request_record(&request_id)?
                        .filter(|request| request.requesting_account_subject == binding.account_id)
                        .map(|request| request.new_device_binding_id)
                }
                _ => None,
            };
            let removed = match own_device {
                Some(device_id) => {
                    let devices = <facets_runtime_foundation::DeviceListContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)?;
                    !devices.device_is_active(&device_id)
                        || store.own_device_sign_out_owed(&device_id)?
                }
                None => false,
            };
            if !removed {
                store.start_space_membership_job_send(reconciliation_job_id, now_unix_ms)?;
            }
            removed
        };
        if removed_before_sending {
            self.discard_refused_admission_candidate(reconciliation_job_id)?;
            return Ok(AdmissionSendStart::CancelledForRemovedDevice);
        }
        Ok(AdmissionSendStart::Send)
    }

    pub(crate) fn discard_refused_admission_candidate(
        &self,
        reconciliation_job_id: &str,
    ) -> Result<bool, StoreError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let Some(admission) = store
            .load_space_membership_epoch_transition_candidate(reconciliation_job_id)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?
            .and_then(|candidate| candidate.admission_candidate)
        else {
            return Ok(false);
        };
        let discarded = store
            .reset_expired_space_admission_candidate(
                reconciliation_job_id,
                admission.lease_expires_at_unix_ms,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })?;
        drop(store);
        self.host.spaces_epoch_owner().release_epoch_of_change(
            self.store,
            self.diagnostics,
            &admission.client_mutation_id,
            facets_runtime_foundation::SpaceEpochRelease::LetGo,
        );
        Ok(discarded)
    }

    pub fn settle_rejected_atomic_admission_candidate(
        &self,
        reconciliation_job_id: &str,
        reason: &InviteAdmissionRefusal,
    ) -> Result<(), InviteAdmissionRefusal> {
        if *reason == InviteAdmissionRefusal::Relay(facets_sync::RelayErrorClass::AdmissionFrozen) {
            let now_unix_ms = facets_clock_entropy::positive_unix_time_ms()
                .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
            let change = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .and_then(|mut store| {
                    store.load_space_membership_epoch_transition_candidate(reconciliation_job_id)
                })
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .map_err(|error| {
                    InviteAdmissionRefusal::from(RuntimeStoreAccessError::Store(error))
                })?
                .and_then(|candidate| candidate.admission_candidate)
                .map(|admission| admission.client_mutation_id);
            let discarded = self.store
                .main_store_handle_lock()
                .map_err(|error| {
                    self.diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                    InviteAdmissionRefusal::StoreUnavailable
                })?
                .reset_expired_space_admission_candidate(reconciliation_job_id, now_unix_ms)
                .inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); })
                .map_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_ADMISSION_RESET;
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) },
                            false,
                        );
                    InviteAdmissionRefusal::StoreUnavailable
                })?;
            if let (true, Some(change)) = (discarded, change) {
                self.host.spaces_epoch_owner().release_epoch_of_change(
                    self.store,
                    self.diagnostics,
                    &change,
                    facets_runtime_foundation::SpaceEpochRelease::LetGo,
                );
            }
            return Ok(());
        }
        if reason.refused_after_duplicate_lookup() {
            self.discard_refused_admission_candidate(reconciliation_job_id)
                .map_err(|diagnostic_discard_error| {
                    let diagnostic_discard_step =
                        crate::RuntimeDiagnosticErrorClass::SPACES_ADMISSION_DISCARD;
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            diagnostic_discard_step,
                            false,
                        );
                    self.diagnostics
                        .record_runtime_local_failure(
                            diagnostic_discard_step.as_str(),
                            crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, &diagnostic_discard_error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&diagnostic_discard_error) },
                            false,
                        );
                    InviteAdmissionRefusal::StoreUnavailable
                })?;
            return Ok(());
        }
        Ok(())
    }
}

pub use facets_runtime_foundation::runtime_foundation::spaces_mls_transition_contracts::{
    AtomicAdmissionAuthoring, StagedAtomicAdmission,
};
