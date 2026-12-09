use super::{MlsRuntimeHost, RuntimeMls};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{
    known_frontiers_from_store_authority,
    runtime_foundation::sync_authority_mapping::map_new_sync_authority_to_sync,
    RuntimeStoreAccessError,
};
use facets_authority_judge::evaluate_publish_envelope;
use facets_crypto::{
    create_openmls_application_message_with_persisted_state, issue_mls_sync_application_payload,
    EnvelopeHeadAttestation, MlsSyncApplicationPayloadIssueRequest,
};
pub use facets_runtime_foundation::membership_policy::authority_epoch_advance::{
    begin_sync_authority_epoch_advance, finish_sync_authority_epoch_advance,
};
use facets_store::{
    NewAuthorityGrantProvenanceRecord, NewSyncAuthorityState, NewSyncEpochTransition,
    NewSyncKeyingEpoch, NewSyncMlsArtifactUpload, NewSyncOutboxItem, StoreError, SyncDeviceState,
    SyncMemberState,
};
use facets_sync::SyncAuthorityState;

use facets_runtime_foundation::runtime_foundation::runtime_control_contracts::{
    RuntimeControlAdmissionSource, RuntimeControlAdmissionSourceKind, RuntimeControlEnvelopePayload,
};

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn prepare_runtime_control_epoch_transition(
        &self,
        keying_epoch: facets_crypto::OpenMlsVerifiedEpochAdvance,
        authority: NewSyncAuthorityState,
        grant_provenance: Option<NewAuthorityGrantProvenanceRecord>,
        frozen_native_relay_sequence: Option<u64>,
        artifact_uploads: Vec<NewSyncMlsArtifactUpload>,
        keying_created_at_unix_ms: u64,
    ) -> Result<PreparedRuntimeControlEpochTransition, RuntimeStoreAccessError> {
        let [artifact] = artifact_uploads.as_slice() else {
            return Err(StoreError::InvalidKeyingState.into());
        };
        let commit_sha256 = facets_crypto::mls_commit_sha256_hex(&artifact.commit_bytes);
        self.prepare_runtime_control_epoch_transition_with_closure(
            keying_epoch,
            authority,
            grant_provenance,
            frozen_native_relay_sequence,
            artifact_uploads,
            Some(commit_sha256),
            None,
            keying_created_at_unix_ms,
        )
    }

    pub fn prepare_space_closure_control_epoch_transition(
        &self,
        keying_epoch: facets_crypto::OpenMlsVerifiedEpochAdvance,
        authority: NewSyncAuthorityState,
        artifact: NewSyncMlsArtifactUpload,
        job: &facets_store::StoredSpaceMembershipReconciliationJob,
    ) -> Result<PreparedRuntimeControlEpochTransition, RuntimeStoreAccessError> {
        self.host.space_closure_worker_grant(job)?;
        if authority.authority.space_id != job.space_id
            || authority.authority.accepted_epoch != job.resulting_epoch
            || authority
                .authority
                .participants
                .iter()
                .any(|member| member.member_state == SyncMemberState::Active)
            || authority
                .authority
                .devices
                .iter()
                .any(|device| device.device_state == SyncDeviceState::Active)
        {
            return Err(StoreError::InvalidSpaceMembershipState.into());
        }
        let commit_sha256 = facets_crypto::mls_commit_sha256_hex(&artifact.commit_bytes);
        self.prepare_runtime_control_epoch_transition_with_closure(
            keying_epoch,
            authority,
            None,
            None,
            vec![artifact],
            Some(commit_sha256),
            Some(job),
            job.created_at_unix_ms,
        )
    }

    fn prepare_runtime_control_epoch_transition_with_closure(
        &self,
        keying_epoch: facets_crypto::OpenMlsVerifiedEpochAdvance,
        authority: NewSyncAuthorityState,
        grant_provenance: Option<NewAuthorityGrantProvenanceRecord>,
        frozen_native_relay_sequence: Option<u64>,
        artifact_uploads: Vec<NewSyncMlsArtifactUpload>,
        commit_sha256: Option<String>,
        closure_job: Option<&facets_store::StoredSpaceMembershipReconciliationJob>,
        keying_created_at_unix_ms: u64,
    ) -> Result<PreparedRuntimeControlEpochTransition, RuntimeStoreAccessError> {
        self.host.ensure_local_store_open()?;
        let current_epoch = keying_epoch.current_epoch().epoch;
        let state = {
            let state =
                self.authority
                    .lock_state()
                    .map_err(|std::sync::PoisonError { .. }| {
                        RuntimeStoreAccessError::SyncGateFailed {
                            state: LocalRuntimeState::Error,
                            reason: crate::SyncGateRefusal::RuntimeStateUnavailable,
                        }
                    })?;
            let state =
                state
                    .provider_available_or_lock_state(self.host)
                    .map_err(|(state, reason)| RuntimeStoreAccessError::SyncGateFailed {
                        state,
                        reason,
                    })?;
            match *state {
                LocalRuntimeState::Locked => {
                    return Err(RuntimeStoreAccessError::SyncGateFailed {
                        state: LocalRuntimeState::Locked,
                        reason: crate::SyncGateRefusal::Security(
                            crate::SecurityFailureCode::HostLocalRoot(
                                crate::runtime_foundation::local_authority_contracts::HostLocalRootReason::LocalUnlockRequired,
                            ),
                        ),
                    });
                }
                LocalRuntimeState::Paused => {
                    return Err(RuntimeStoreAccessError::SyncGateFailed {
                        state: LocalRuntimeState::Paused,
                        reason: crate::SyncGateRefusal::RuntimePaused,
                    });
                }
                LocalRuntimeState::Error => {
                    return Err(RuntimeStoreAccessError::SyncGateFailed {
                        state: *state,
                        reason: crate::SyncGateRefusal::RuntimeError,
                    });
                }
                _ => *state,
            }
        };
        self.host
            .ensure_product_service_sync_gates(
                &authority.authority.scope_id,
                &authority.authority.stream_id,
                current_epoch,
            )
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: error.into(),
            })?;
        let current_grant = self
            .host
            .persisted_space_grant_for_authority(
                &authority.authority.scope_id,
                &authority.authority.stream_id,
                current_epoch,
            )
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: error.into(),
            })?;
        let _binding = self
            .authority
            .lock_account_binding()
            .map_err(|error @ std::sync::PoisonError { .. }| { drop(error);
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_PREPARE_EPOCH_ACCOUNT_BINDING_POISONED_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_POISONED, false);
RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            }
})?
            .clone()
            .ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_PREPARE_EPOCH_ACCOUNT_BINDING_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            }
})?;
        let projected_next_grant =
            crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant {
                accepted_epoch: authority.authority.accepted_epoch,
                ..current_grant.clone()
            };
        let (expected_current_keying, next_epoch) = keying_epoch.into_epochs();
        let admission_source = grant_provenance
            .as_ref()
            .map(|provenance| {
                let pre_admission = match provenance.source_kind {
                    facets_store::AuthorityGrantSourceKind::InviteClaim => self
                        .host
                        .pre_admitted_invite_deadline(&provenance.source_record_id)?,
                    facets_store::AuthorityGrantSourceKind::DeviceAdmissionApproval => None,
                };
                Ok::<_, RuntimeStoreAccessError>(RuntimeControlAdmissionSource {
                    source_kind: match provenance.source_kind {
                        facets_store::AuthorityGrantSourceKind::InviteClaim => {
                            RuntimeControlAdmissionSourceKind::InviteClaim
                        }
                        facets_store::AuthorityGrantSourceKind::DeviceAdmissionApproval => {
                            RuntimeControlAdmissionSourceKind::DeviceAdmissionApproval
                        }
                    },
                    pre_admitted_until_unix_ms: pre_admission
                        .as_ref()
                        .map(|(pre_admitted_until_unix_ms, _)| *pre_admitted_until_unix_ms),
                    pre_admitted_invited_email: pre_admission
                        .and_then(|(_, invited_email)| invited_email),
                    source_record_id: provenance.source_record_id.clone(),
                    frozen_native_relay_sequence: frozen_native_relay_sequence.ok_or(
                        StoreError::InvalidAuthorityState {
                            cause: facets_store::StoreSyncAuthorityCause::Direct,
                        },
                    )?,
                })
            })
            .transpose()?;
        let published_pre_admission = admission_source.as_ref().and_then(|source| {
            source
                .pre_admitted_until_unix_ms
                .map(|pre_admitted_until_unix_ms| {
                    (
                        pre_admitted_until_unix_ms,
                        source.pre_admitted_invited_email.clone(),
                    )
                })
        });
        let (authority, next_epoch, outbox_item, own_author) = self
            .author_runtime_control_envelope(
                &next_epoch,
                authority,
                admission_source,
                &current_grant,
                commit_sha256,
            )
            .inspect_err(|error| {
                self.diagnostics.record_runtime_local_failure(
                    "membership-transition",
                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY,
                            error,
                        );
                        error.diagnostic_class()
                    },
                    false,
                );
            })?;
        let next_authority = sync_authority_from_new(&authority)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: RuntimeStoreAccessError::from(error).into(),
            })?;
        if let Some(job) = closure_job {
            let current = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .load_sync_authority_state(&current_grant.scope_id, &current_grant.stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })?
                .ok_or(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct })?;
            let current = sync_authority_from_new(&NewSyncAuthorityState {
                authority: current.authority,
            })
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })?;
            let header = facets_authority_judge::authorize_epoch_ahead_control_envelope(
                &current,
                outbox_item.authorship.envelope(),
                &own_author,
            )
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            })?;
            if header.author_participant_id != job.actor_member_id
                || header.author_device_id != job.actor_device_id
            {
                return Err(StoreError::InvalidSpaceMembershipState.into());
            }
        } else {
            evaluate_publish_envelope(
                &next_authority,
                outbox_item.authorship.envelope(),
                false,
                &own_author,
            )
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            })?;
        }
        let pre_admitted_member_deadline =
            published_pre_admission.and_then(|(pre_admitted_until_unix_ms, invited_email)| {
                facets_runtime_foundation::membership_policy::MembershipLifecycle::sole_participant_admitted_at_epoch(
                    &authority.authority,
                    authority.authority.accepted_epoch,
                )
                .map(|participant_id| {
                    facets_store::PreAdmittedSpaceMemberDeadline {
                        space_id: authority.authority.space_id.clone(),
                        participant_id,
                        pre_admitted_until_unix_ms,
                        invited_email,
                    }
                })
            });
        Ok(
            PreparedRuntimeControlEpochTransition::from_prepared_control_epoch_material(
                NewSyncEpochTransition {
                    previous_epoch: current_epoch,
                    epoch: NewSyncKeyingEpoch {
                        epoch: next_epoch,
                        created_at_unix_ms: keying_created_at_unix_ms,
                    },
                    authority,
                    outbox_item: Some(outbox_item),
                    grant_provenance,
                    artifact_uploads,
                    capability_projection: None,
                    pre_admitted_member_deadline: None,
                    membership_reconciliation_job: None,
                },
                pre_admitted_member_deadline,
                projected_next_grant,
                expected_current_keying,
            ),
        )
    }

    pub fn authorize_prepared_runtime_control_epoch_transition(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        prepared: &PreparedRuntimeControlEpochTransition,
        lock_error_state: LocalRuntimeState,
    ) -> Result<(), RuntimeStoreAccessError> {
        let (projected_next_grant, expected_current_keying, transition) =
            prepared.mls_control_validation_inputs();
        let current_authority = store
            .load_sync_authority_state(
                &projected_next_grant.scope_id,
                &projected_next_grant.stream_id,
            )
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncAuthorityRequired,
                ),
            })?;
        if current_authority.authority.accepted_epoch != transition.previous_epoch {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncEpochMismatch,
                ),
            });
        }
        let current_keying_epoch = store
            .load_latest_sync_keying_epoch(
                &projected_next_grant.scope_id,
                &projected_next_grant.stream_id,
            )
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncKeyingRequired,
                ),
            })?;
        if current_keying_epoch.epoch != *expected_current_keying {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncEpochMismatch,
                ),
            });
        }
        self.host
            .authorize_runtime_authored_sync_authority_persistence(
                store,
                &current_authority.authority,
                &transition.authority,
            )
            .map_err(RuntimeStoreAccessError::from)
    }

    pub(crate) fn author_runtime_control_envelope(
        &self,
        next_epoch: &facets_crypto::OpenMlsPersistedEpoch,
        mut authority: NewSyncAuthorityState,
        admission_source: Option<RuntimeControlAdmissionSource>,
        current_grant: &crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        commit_sha256: Option<String>,
    ) -> Result<
        (
            NewSyncAuthorityState,
            facets_crypto::OpenMlsPersistedEpoch,
            NewSyncOutboxItem,
            facets_authority_judge::EnvelopeAuthorSignature,
        ),
        RuntimeStoreAccessError,
    > {
        self.host.ensure_local_store_open()?;
        let lock_error_state = self.authority.state();
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|error @ std::sync::PoisonError { .. }| { drop(error);
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_ACCOUNT_BINDING_POISONED_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_POISONED, false);
RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            }
})?
            .clone()
            .ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_ACCOUNT_BINDING_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            }
})?;
        let context = self.host.current_security_context().map_err(|error| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: error.into(),
            }
        })?;
        let current_authority = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;

            store
                .load_sync_authority_state(
                    &authority.authority.scope_id,
                    &authority.authority.stream_id,
                ).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(RuntimeStoreAccessError::from)?
                .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::SyncAuthorityRequired,
                    ),
                })?
        };
        if current_grant.scope_id != authority.authority.scope_id
            || current_grant.stream_id != authority.authority.stream_id
            || current_grant.accepted_epoch != current_authority.authority.accepted_epoch
        {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_COORDINATE_REFUSAL_1, if current_grant.scope_id != authority.authority.scope_id { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_SCOPE_MISMATCH } else if current_grant.stream_id != authority.authority.stream_id { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_STREAM_MISMATCH } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_EPOCH_MISMATCH }, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        let current_device = current_authority
            .authority
            .devices
            .iter()
            .find(|device| {
                device.device_id == current_grant.device_id
                    && device.participant_id == current_grant.participant_id
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                        device.granted_at_epoch,
                        device.revoked_at_epoch,
                        current_authority.authority.accepted_epoch,
                    )
            })
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SyncAuthority(
                    facets_sync::SyncAuthorityError::DeviceNotGranted,
                ),
            })?;
        let (signing_public_key, signer) = self.load_local_device_authority_signer(
            &binding.account_id,
            &context.device_binding_id,
            &current_grant.scope_id,
            lock_error_state,
        )?;
        let author_device_id = current_grant.device_id.clone();
        let signing_key_is_bound = current_device.device_id == author_device_id
            && current_device.signing_public_key == signing_public_key
            && current_device.device_binding_id == context.device_binding_id;
        if !signing_key_is_bound {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SyncDeviceSigningKeyMismatch,
            });
        }
        let sequence = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .next_native_lane_sequence(
                &authority.authority.scope_id,
                &authority.authority.stream_id,
                next_epoch.epoch,
                &author_device_id,
            )
            .map_err(RuntimeStoreAccessError::from)?;
        let issued_at_unix_ms = facets_clock_entropy::positive_unix_time_ms()
            .ok_or(RuntimeStoreAccessError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::MlsEpochAdvanceAuthorRuntimeControlEnvelopeCheckClock, prior_cause: None }))?;
        authority = finish_sync_authority_epoch_advance(authority.authority)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)?;
        let payload_bytes = RuntimeControlEnvelopePayload::encode(
            authority.clone(),
            admission_source,
            self.diagnostics,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_CODEC_ENCODE,
        )
        .map_err(RuntimeStoreAccessError::from)?;
        let payload_author_device_id = author_device_id.as_str();
        let payload_signer = &signer;
        let head_attestation = {
            let active_device_ids = authority
                .authority
                .devices
                .iter()
                .filter(|device| device.device_state == SyncDeviceState::Active)
                .map(|device| device.device_id.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            Some(
                crate::mls::mls_head_attestation_authoring::author_head_attestation(
                    self.diagnostics,
                    self.store
                        .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                        .map_err(RuntimeStoreAccessError::Store)?
                        .as_mut(),
                    &active_device_ids,
                    &authority.authority.scope_id,
                    &authority.authority.stream_id,
                    next_epoch.epoch,
                    &author_device_id,
                    sequence,
                    crate::mls::mls_head_attestation_authoring::HeadAttestationCoverage::Complete,
                )
                .map_err(RuntimeStoreAccessError::from)?,
            )
        };
        let head_attestation_digest = head_attestation
            .as_ref()
            .map(EnvelopeHeadAttestation::digest)
            .transpose()
            .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_CRYPTO_AUTHORING_1, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false);
RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SyncControlEnvelopeInvalid,
            }
})?;
        let signed_payload = issue_mls_sync_application_payload(
            payload_signer,
            MlsSyncApplicationPayloadIssueRequest {
                space_id: authority.authority.space_id.clone().into_string(),
                stream_id: authority.authority.stream_id.clone(),
                epoch: next_epoch.epoch,
                sequence,
                kind: facets_crypto::EnvelopeKind::Control,
                authority_frontier_id: authority.authority.authority_frontier_id.clone(),
                frontier_epoch: authority.authority.frontier_epoch,
                sender_account_id: binding.account_id,
                sender_device_id: payload_author_device_id.to_string(),
                sender_participant_id: current_grant.participant_id.clone(),
                issued_at_unix_ms,
                payload_bytes,
                head_attestation,
            },
        )
        .map_err(|error| {
self.diagnostics
                .record_runtime_local_failure(
                    "product-sync",
                    crate::RuntimeDiagnosticStage::PUBLISH,
                    crate::diagnostics::runtime_mls_application_message_error_class(&error),
                    false,
                );
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_CRYPTO_AUTHORING_2, facets_runtime_foundation::diagnostics::runtime_mls_application_message_error_class(&error), false);
RuntimeStoreAccessError::SyncGateFailed {
            state: lock_error_state,
            reason: crate::SyncGateRefusal::SyncControlEnvelopeInvalid,
        }
})?;
        let header = facets_sync::RelaySignedHeader {
            author_participant_id: current_grant.participant_id.clone(),
            author_device_id: author_device_id.clone(),
            signed_epoch: next_epoch.epoch,
            lane_sequence: sequence,
            protection_profile: facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage,
            head_attestation_digest,
            commit_sha256,
            authority_frontier_id: authority.authority.authority_frontier_id.clone(),
            frontier_epoch: authority.authority.frontier_epoch,
        };
        let authenticated_data = facets_sync::relay_header_authenticated_data(
            &authority.authority.scope_id,
            &authority.authority.stream_id,
            next_epoch.epoch,
            sequence,
            facets_crypto::EnvelopeKind::Control,
            &header,
        );
        let (mls_message_bytes, updated_next_epoch) =
            create_openmls_application_message_with_persisted_state(
                next_epoch,
                Some(&authenticated_data),
                &signed_payload,
            )
            .map_err(|error| {
self.diagnostics
                    .record_runtime_local_failure(
                        "membership-transition",
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                        false,
                    );
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_CRYPTO_AUTHORING_3, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false);
RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SyncControlEnvelopeInvalid,
            }
})?;
        let envelope = facets_sync::SyncEnvelope {
            scope_id: authority.authority.scope_id.clone(),
            stream_id: authority.authority.stream_id.clone(),
            epoch: next_epoch.epoch,
            lane_sequence: sequence,
            kind: facets_crypto::EnvelopeKind::Control,
            protected_body: facets_sync::ProtectedSyncBody::OpenMlsPrivateMessage {
                bytes: mls_message_bytes,
            },
            relay_signed_header_json: serde_json::to_string(&header).map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_CONTROL_AUTHOR_RUNTIME_CONTROL_ENVELOPE_HEADER_JSON_1, crate::JsonFailureSite::SyncCauseJson.class(error.classify()), false);

                RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::SyncControlEnvelopeInvalid,
                }

})?,
        };

        Ok((
            authority,
            updated_next_epoch,
            NewSyncOutboxItem {
                authorship: facets_store::SyncOutboxAuthorship::Authored { envelope },
            },
            facets_authority_judge::EnvelopeAuthorSignature::AuthenticatedSender {
                signing_public_key,
            },
        ))
    }
}

pub fn sync_authority_from_new(
    authority: &NewSyncAuthorityState,
) -> Result<SyncAuthorityState, StoreError> {
    Ok(map_new_sync_authority_to_sync(
        authority,
        known_frontiers_from_store_authority(&authority.authority)?,
    ))
}

pub use facets_runtime_foundation::runtime_foundation::spaces_mls_transition_contracts::PreparedRuntimeControlEpochTransition;
