use super::{MlsRuntimeHost, RuntimeMls};
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{
    mls::epoch_advance::sync_authority_from_new,
    runtime_foundation::runtime_control_contracts::replay_control_authority_check_envelope,
    runtime_foundation::runtime_control_contracts::RuntimeControlAdmissionSource,
    runtime_foundation::runtime_control_contracts::RuntimeControlAdmissionSourceKind,
    runtime_foundation::runtime_control_contracts::RuntimeControlEnvelopePayload,
    LocalRuntimeStore,
};
use facets_authority_judge::evaluate_replay_envelope;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_store::{
    AuthorityGrantSourceKind, InviteState, NewAuthorityGrantProvenanceRecord,
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceGrantRecord,
    NewSpaceMemberAuthorityRecord, NewSyncAuthorityCapabilityProjection, NewSyncAuthorityState,
    ReceivedMlsJoinerAuthorityBootstrap, SpaceAuthorityState, SpaceDeviceState, SpaceGrantState,
    SpaceMembershipState, StoreError, SyncDeviceState, SyncMemberState, TrustPinSource,
};
use facets_sync::{ReplayAppendOutcome, ReplayControlEnvelope};
use std::collections::BTreeMap;

struct JoinerBootstrapAdmission {
    source_kind: AuthorityGrantSourceKind,
    source_record_id: String,
    claim_authority_event_id: Option<String>,
    participant_id: String,
    device_id: String,
    authorized_by_participant_id: String,
    authorized_by_device_id: String,
    key_package_bytes: Vec<u8>,
    trust_pin_entry_id: Option<String>,
    trust_grade_at_approval: Option<String>,
    authority_generation_at_approval: Option<u64>,
}

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn apply_joiner_bootstrap_control_envelope(
        &self,
        mut store: facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: ReplayControlEnvelope,
        payload: RuntimeControlEnvelopePayload,
        received_application: facets_store::ReceivedMlsApplicationState,
        sender_mls_signature_key: &[u8],
        sender_credential_bytes: &[u8],
        head_attestation: Option<&facets_crypto::EnvelopeHeadAttestation>,
    ) -> Result<ReplayAppendOutcome, StoreError> {
        let admission_source = payload.admission_source.clone();
        if admission_source.as_ref().is_some_and(|source| {
            source.frozen_native_relay_sequence.checked_add(1)
                != Some(received_application.relay_sequence)
        }) {
            return self.reject_joiner_control(
                store,
                crate::RuntimeDiagnosticErrorClass::RELAY_SETTLEMENT_INVALID,
            );
        }
        let next_authority =
            payload.into_next_authority(&control.scope_id, &control.stream_id, control.epoch)?;
        let Ok(binding) = self.authority.required_account_binding() else {
            return self
                .reject_joiner_control(store, crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING);
        };
        if !MembershipLifecycle::authority_account_bindings_are_consistent(
            &next_authority.authority,
        ) {
            return self.reject_joiner_control(
                store,
                crate::RuntimeDiagnosticErrorClass::AUTHORITY_ACCOUNT_BINDING_CONFLICT,
            );
        }
        if MembershipLifecycle::admits_participant_without_account_key(
            None,
            &next_authority.authority,
        ) {
            return self.reject_joiner_control(
                store,
                crate::RuntimeDiagnosticErrorClass::PARTICIPANT_ACCOUNT_KEY_MISSING,
            );
        }
        let tree_refusal =
            crate::mls::mls_received_epoch_application::TransitionRefusal::TreeDiffersFromAuthority;
        let welcome_tree_matches_authority = facets_crypto::openmls_group_leaf_identities(
            &facets_crypto::OpenMlsCanonicalGroupState::from_persisted_epoch(
                &received_application.expected_epoch,
            ),
        )
        .map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_JOINER_BOOTSTRAP_TREE_LOAD,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            tree_refusal
        })
        .and_then(|leaves| {
            crate::mls::mls_received_epoch_application::gate_group_tree_against_authority(
                self.diagnostics,
                &next_authority.authority,
                &leaves,
                control.epoch,
            )
        });
        if let Err(refusal) = welcome_tree_matches_authority {
            return self.reject_joiner_control(store, refusal.diagnostic_class());
        }

        let admission = match admission_source.as_ref() {
            Some(RuntimeControlAdmissionSource {
                source_kind: RuntimeControlAdmissionSourceKind::InviteClaim,
                source_record_id,
                ..
            }) if !source_record_id.trim().is_empty() => {
                let Some(invite) = matching_claimed_invite_for_joiner_bootstrap(
                    self.host,
                    store.as_mut(),
                    &binding,
                    &next_authority,
                    source_record_id,
                )?
                else {
                    return self.reject_joiner_control(
                        store,
                        crate::RuntimeDiagnosticErrorClass::CLAIMED_INVITE_MATCH,
                    );
                };
                let trust = store.ensure_trust_dependent_operations_allowed(
                    &binding.account_id,
                    &invite.inviter_binding.account_subject,
                );
                match trust {
                    Ok(()) => {}
                    Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => {
                        return self.reject_joiner_control(
                            store,
                            crate::RuntimeDiagnosticErrorClass::TRUST_DEPENDENT_OPERATIONS_BLOCKED,
                        );
                    }
                    Err(facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(
                        error,
                    )) => return Err(error),
                }
                let Some(pin) = store.load_active_trust_pin(
                    &binding.account_id,
                    &invite.inviter_binding.account_subject,
                )?
                else {
                    return self.reject_joiner_control(
                        store,
                        crate::RuntimeDiagnosticErrorClass::ACTIVE_INVITER_PIN,
                    );
                };
                if !joiner_control_author_matches_invite_and_pin(
                    self.diagnostics,
                    &control,
                    &next_authority,
                    &invite,
                    &pin,
                    sender_mls_signature_key,
                    sender_credential_bytes,
                )? {
                    return self.reject_joiner_control(
                        store,
                        crate::RuntimeDiagnosticErrorClass::AUTHOR_INVITE_PIN,
                    );
                }
                let Some(local_account_key) =
                    store.load_account_authority_binding_public_key(&binding.account_id)?
                else {
                    return self.reject_joiner_control(
                        store,
                        crate::RuntimeDiagnosticErrorClass::CLAIMED_IDENTITY_AUTHORITY,
                    );
                };
                let Some(joiner_space_device_label) =
                    joiner_invited_space_device_label(store.as_mut(), &invite)?
                else {
                    return self.reject_joiner_control(
                        store,
                        crate::RuntimeDiagnosticErrorClass::CLAIMED_IDENTITY_AUTHORITY,
                    );
                };
                if !joiner_claimed_identity_matches_authority(
                    &next_authority,
                    &invite,
                    &binding,
                    &local_account_key,
                    &joiner_space_device_label,
                ) {
                    return self.reject_joiner_control(
                        store,
                        crate::RuntimeDiagnosticErrorClass::CLAIMED_IDENTITY_AUTHORITY,
                    );
                }
                JoinerBootstrapAdmission {
                    source_kind: AuthorityGrantSourceKind::InviteClaim,
                    source_record_id: invite.invite_id,
                    claim_authority_event_id: Some(invite.authority_event_id),
                    participant_id: invite.claimed_by_participant_id.ok_or(
                        StoreError::InvalidInviteAdmissionState {
                            cause: facets_store::StoreInviteAdmissionCause::Direct,
                        },
                    )?,
                    device_id: joiner_space_device_label,
                    authorized_by_participant_id: invite.inviter_binding.participant_id,
                    authorized_by_device_id: invite.inviter_binding.device_id,
                    key_package_bytes: invite.key_package_bytes.ok_or(
                        StoreError::InvalidInviteAdmissionState {
                            cause: facets_store::StoreInviteAdmissionCause::Direct,
                        },
                    )?,
                    trust_pin_entry_id: Some(pin.entry_id),
                    trust_grade_at_approval: Some(
                        trust_pin_source_grade_for_runtime(pin.trust_source).to_string(),
                    ),
                    authority_generation_at_approval: Some(pin.last_accepted_authority_generation),
                }
            }
            Some(RuntimeControlAdmissionSource {
                source_kind: RuntimeControlAdmissionSourceKind::DeviceAdmissionApproval,
                source_record_id,
                ..
            }) if !source_record_id.trim().is_empty() => {
                let Some(admission) = matching_member_return_for_joiner_bootstrap(
                    self.diagnostics,
                    store.as_mut(),
                    &binding,
                    &control,
                    &next_authority,
                    source_record_id,
                    sender_mls_signature_key,
                    sender_credential_bytes,
                )?
                else {
                    return self.reject_joiner_control(
                        store,
                        crate::RuntimeDiagnosticErrorClass::MEMBER_RETURN_MATCH,
                    );
                };
                admission
            }
            _ => {
                return self.reject_joiner_control(
                    store,
                    crate::RuntimeDiagnosticErrorClass::ADMISSION_SOURCE,
                );
            }
        };

        let sync_authority = sync_authority_from_new(&next_authority).inspect_err(|error| {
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
        let authority_check_envelope =
            replay_control_authority_check_envelope(self.diagnostics, &control)?;
        if evaluate_replay_envelope(
            &sync_authority,
            &authority_check_envelope,
            &facets_authority_judge::EnvelopeAuthorSignature::AuthenticatedSender {
                signing_public_key: sender_mls_signature_key.to_vec(),
            },
        )
        .is_err()
        {
            return self.reject_joiner_control(
                store,
                crate::RuntimeDiagnosticErrorClass::REPLAY_AUTHORIZATION,
            );
        }
        let joiner_lane_baselines = match joiner_lane_baselines_from_head_attestation(
            head_attestation,
            &next_authority,
            &control.authority.author_device_id,
            control.sequence,
        ) {
            Ok(baselines) => baselines,
            Err(reason) => {
                return self.reject_joiner_control(store, reason);
            }
        };
        let space_grant = SpaceSyncGrant {
            space_id: next_authority.authority.space_id.clone(),
            scope_id: next_authority.authority.scope_id.clone(),
            stream_id: next_authority.authority.stream_id.clone(),
            accepted_epoch: next_authority.authority.accepted_epoch,
            participant_id: admission.participant_id.clone(),
            device_id: admission.device_id.clone(),
            grant_epoch: next_authority.authority.accepted_epoch,
        };
        let snapshot_rows = joiner_space_capability_rows_from_authority(
            &next_authority,
            &admission.participant_id,
            &admission.device_id,
            &admission.key_package_bytes,
        )?;
        let outcome = store
            .commit_received_mls_joiner_authority_bootstrap(ReceivedMlsJoinerAuthorityBootstrap {
                received_application,
                control_author_participant_id: control.authority.author_participant_id.clone(),
                control_author_device_id: control.authority.author_device_id.clone(),
                joiner_lane_baselines,
                authority: next_authority.clone(),
                space_grant: NewSpaceGrantRecord {
                    vault_id: binding.vault_id.clone(),
                    space_id: Some(space_grant.space_id.clone()),
                    scope_id: space_grant.scope_id.clone(),
                    stream_id: space_grant.stream_id.clone(),
                    account_subject: binding.account_id.clone(),
                    participant_id: space_grant.participant_id.clone(),
                    space_device_label: space_grant.device_id.clone(),
                    local_device_id: binding.device_id.clone(),
                    accepted_epoch: space_grant.accepted_epoch,
                    grant_epoch: space_grant.grant_epoch,
                    grant_state: SpaceGrantState::Active,
                },
                grant_provenance: NewAuthorityGrantProvenanceRecord {
                    source_kind: admission.source_kind,
                    source_record_id: admission.source_record_id,
                    source_authority_event_id: control.authority.authority_frontier_id.clone(),
                    claim_authority_event_id: admission.claim_authority_event_id,
                    space_id: next_authority.authority.space_id.clone(),
                    minted_account_subject: binding.account_id.clone(),
                    minted_participant_id: Some(admission.participant_id),
                    minted_device_id: Some(admission.device_id),
                    authorized_by_participant_id: admission.authorized_by_participant_id,
                    authorized_by_device_id: admission.authorized_by_device_id,
                    accepted_epoch: next_authority.authority.accepted_epoch,
                    trust_pin_entry_id: admission.trust_pin_entry_id,
                    trust_grade_at_approval: admission.trust_grade_at_approval,
                    authority_generation_at_approval: admission.authority_generation_at_approval,
                    authority_frontier_id: Some(
                        next_authority.authority.authority_frontier_id.clone(),
                    ),
                    device_sequence_frontier: None,
                },
                capability_projection: snapshot_rows,
            })
            .inspect_err(|error| {
                if let facets_store::TrustPinStoreError::Store(
                    error @ facets_store::StoreError::InvalidAuthorityState { cause },
                ) = error
                {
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
            .map_err(|error| self.host.map_trust_pin_persistence_error(error))?;
        drop(store);
        if outcome.authority_persisted {
            self.host.install_bootstrapped_space_grant(space_grant);
        }

        crate::mls::sync_application_messages::received_mls_application_outcome_to_replay(
            outcome.application,
        )
    }

    fn reject_joiner_control(
        &self,
        store: facets_runtime_foundation::bootstrap::main_store_access::MainStoreGuard<'_>,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> Result<ReplayAppendOutcome, StoreError> {
        drop(store);
        Ok(self.refuse_joiner_control_admission(reason))
    }

    pub fn refuse_joiner_control_admission(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> ReplayAppendOutcome {
        self.diagnostics.record_runtime_local_failure(
            "recipient-invite-join",
            crate::RuntimeDiagnosticStage::JOINER_CONTROL_ADMISSION,
            reason,
            false,
        );
        ReplayAppendOutcome::Rejected
    }
}

fn matching_claimed_invite_for_joiner_bootstrap(
    host: &(impl MlsRuntimeHost + ?Sized),
    store: &mut dyn LocalRuntimeStore,
    binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
    next_authority: &NewSyncAuthorityState,
    invite_id: &str,
) -> Result<Option<facets_store::StoredInviteAuthorityRecord>, StoreError> {
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        },
    )?;
    let summaries =
        store.load_claimed_invite_authority_summaries_for_recipient_account(&binding.account_id)?;
    let mut matched = None;
    for summary in summaries {
        if summary.invite_id != invite_id
            || summary.space_id != next_authority.authority.space_id
            || summary.invite_state != InviteState::Claimed
            || summary.expires_at_unix_ms <= now_unix_ms
            || summary
                .intended_recipient_binding
                .account_subject
                .as_deref()
                != Some(binding.account_id.as_str())
            || summary.accepted_epoch >= next_authority.authority.accepted_epoch
        {
            continue;
        }
        let Some(invite) = store.load_invite_authority_record(&summary.invite_id)? else {
            continue;
        };
        if invite.invite_state == InviteState::Claimed
            && invite.invite_id == invite_id
            && invite.space_id == next_authority.authority.space_id
            && invite.expires_at_unix_ms > now_unix_ms
            && invite.accepted_epoch < next_authority.authority.accepted_epoch
            && invite.intended_recipient_binding.account_subject.as_deref()
                == Some(binding.account_id.as_str())
            && invite.claimed_by_device_id.as_deref() == Some(binding.device_id.as_str())
        {
            let candidate = facets_runtime_foundation::runtime_foundation::background_delivery_contracts::ClaimedInviteProcessingCandidate {
                invite_id: invite.invite_id.clone(),
                space_id: invite.space_id.clone(),
                invite_state: invite.invite_state,
                inviter_account_subject: invite.inviter_binding.account_subject.clone(),
                recipient_account_subject: invite
                    .intended_recipient_binding
                    .account_subject
                    .clone(),
                claimed_by_participant_id: invite.claimed_by_participant_id.clone(),
                claimed_by_device_id: invite.claimed_by_device_id.clone(),
                claimed_by_device_binding_id: invite.claimed_by_device_binding_id.clone(),
                expected_joiner_bootstrap_control_event_id: invite
                    .expected_joiner_bootstrap_control_event_id
                    .clone(),
            };
            if host.claimed_invite_already_applied(store, &candidate)? {
                continue;
            }
            if matched.replace(invite).is_some() {
                return Ok(None);
            }
        }
    }
    Ok(matched)
}

fn delivered_invite_package_unreadable(
    _: facets_crypto::DeliveredInviteMaterialError,
) -> StoreError {
    StoreError::InvalidInviteAdmissionState {
        cause: facets_store::StoreInviteAdmissionCause::Direct,
    }
}

fn joiner_invited_space_device_label(
    store: &mut dyn LocalRuntimeStore,
    invite: &facets_store::StoredInviteAuthorityRecord,
) -> Result<Option<String>, StoreError> {
    let Some(device_binding_id) = invite.claimed_by_device_binding_id.as_deref() else {
        return Ok(None);
    };
    let Some(material) = store.load_delivered_invite_relay_material(&invite.invite_id)? else {
        return Ok(None);
    };
    let package = facets_crypto::parse_delivered_invite_envelope_package(&material.package_bytes)
        .map_err(delivered_invite_package_unreadable)?;
    Ok(facets_crypto::invited_space_device_label(
        &package.member_registration_token,
        device_binding_id,
    ))
}

fn matching_member_return_for_joiner_bootstrap(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    store: &mut dyn LocalRuntimeStore,
    binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
    control: &ReplayControlEnvelope,
    next_authority: &NewSyncAuthorityState,
    approval_id: &str,
    sender_mls_signature_key: &[u8],
    sender_credential_bytes: &[u8],
) -> Result<Option<JoinerBootstrapAdmission>, StoreError> {
    let Some(request_id) =
        approval_id.strip_prefix(facets_store::DEVICE_ADMISSION_APPROVAL_ID_PREFIX)
    else {
        return Ok(None);
    };
    if request_id.trim().is_empty()
        || facets_sync::ScopeId::for_space(&next_authority.authority.space_id) != control.scope_id
        || next_authority.authority.accepted_epoch != control.epoch
        || control.authority.authority_frontier_id != next_authority.authority.authority_frontier_id
        || control.authority.frontier_epoch != control.epoch
    {
        return Ok(None);
    }
    let Some(request) = store.load_device_admission_request_record(request_id)? else {
        return Ok(None);
    };
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        },
    )?;
    if request.request_id != request_id
        || request.space_id != next_authority.authority.space_id
        || request.requesting_account_subject != binding.account_id
        || request.admission_state != facets_store::AdmissionState::Pending
        || request.expires_at_unix_ms <= now_unix_ms
        || request.accepted_epoch >= control.epoch
    {
        return Ok(None);
    }
    let identity =
        facets_crypto::unverified_identity_from_openmls_key_package(&request.key_package_bytes)
            .map_err(|error| {
                diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_MEMBER_RETURN_KEY_PACKAGE_IDENTITY,
            facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
                StoreError::InvalidInviteAdmissionState {
                    cause: facets_store::StoreInviteAdmissionCause::Direct,
                }
            })?;
    if identity.account_id != binding.account_id
        || identity.device_id != binding.device_id
        || identity.device_binding_id != request.new_device_binding_id
        || identity.mls_leaf_signing_public_key != request.new_device_signing_public_key
    {
        return Ok(None);
    }
    let Some(local_account_key) =
        store.load_account_authority_binding_public_key(&binding.account_id)?
    else {
        return Ok(None);
    };
    let local_generation = store.load_account_authority_generation(&binding.account_id)?;
    let target_validation = |generation| {
        facets_crypto::validate_openmls_key_package_facets_credential_chain(
            &request.key_package_bytes,
            &facets_crypto::FacetsMlsCredentialChainValidationContext {
                expected_account_binding_public_key: local_account_key.clone(),
                expected_account_id: binding.account_id.clone(),
                expected_device_id: Some(binding.device_id.clone()),
                expected_device_binding_id: request.new_device_binding_id.clone(),
                expected_participant_id: Some(identity.participant_id.clone()),
                expected_mls_leaf_signing_public_key: request.new_device_signing_public_key.clone(),
                current_authority_generation: generation,
            },
        )
    };
    let [current_generation, next_generation] =
        facets_store::device_admission_generation_window(local_generation);
    if target_validation(current_generation)
        .or_else(|_| target_validation(next_generation))
        .is_err()
    {
        return Ok(None);
    }
    let Some(target_participant) = next_authority
        .authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == identity.participant_id)
    else {
        return Ok(None);
    };
    let Some(target_device) = next_authority.authority.devices.iter().find(|device| {
        device.participant_id == identity.participant_id
            && device.device_id == request.new_device_id
            && device.device_binding_id == request.new_device_binding_id
    }) else {
        return Ok(None);
    };
    if target_participant.account_subject != binding.account_id
        || target_participant.account_binding_public_key != local_account_key
        || target_participant.member_state != SyncMemberState::Active
        || !MembershipLifecycle::epoch_is_active(
            target_participant.granted_at_epoch,
            target_participant.removed_at_epoch,
            control.epoch,
        )
        || !MembershipLifecycle::epoch_is_before(target_participant.granted_at_epoch, control.epoch)
        || target_device.signing_public_key != request.new_device_signing_public_key
        || target_device.device_state != SyncDeviceState::Active
        || !MembershipLifecycle::epochs_match(target_device.granted_at_epoch, control.epoch)
        || !MembershipLifecycle::epoch_is_unset(target_device.revoked_at_epoch)
    {
        return Ok(None);
    }
    let Some(author_participant) = next_authority
        .authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == control.authority.author_participant_id)
    else {
        return Ok(None);
    };
    let Some(author_device) = next_authority.authority.devices.iter().find(|device| {
        device.participant_id == author_participant.participant_id
            && device.device_id == control.authority.author_device_id
    }) else {
        return Ok(None);
    };
    if author_participant.member_state != SyncMemberState::Active
        || !MembershipLifecycle::epoch_is_active(
            author_participant.granted_at_epoch,
            author_participant.removed_at_epoch,
            control.epoch,
        )
        || author_device.device_state != SyncDeviceState::Active
        || !MembershipLifecycle::epoch_is_active(
            author_device.granted_at_epoch,
            author_device.revoked_at_epoch,
            control.epoch,
        )
        || author_device.signing_public_key != sender_mls_signature_key
        || author_device.device_id == request.new_device_id
    {
        return Ok(None);
    }
    let (author_key, author_generation, trust_pin_entry_id, trust_grade) = if author_participant
        .account_subject
        == binding.account_id
    {
        (local_account_key, local_generation, None, None)
    } else {
        match store.ensure_trust_dependent_operations_allowed(
            &binding.account_id,
            &author_participant.account_subject,
        ) {
            Ok(()) => {}
            Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => return Ok(None),
            Err(facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(error)) => {
                return Err(error);
            }
        }
        let Some(pin) = store
            .load_active_trust_pin(&binding.account_id, &author_participant.account_subject)?
        else {
            return Ok(None);
        };
        (
            pin.account_binding_public_key,
            pin.last_accepted_authority_generation,
            Some(pin.entry_id),
            Some(trust_pin_source_grade_for_runtime(pin.trust_source).to_string()),
        )
    };
    if author_participant.account_binding_public_key != author_key {
        return Ok(None);
    }
    if facets_crypto::verify_facets_mls_credential_chain(
        sender_credential_bytes,
        &facets_crypto::FacetsMlsCredentialChainValidationContext {
            expected_account_binding_public_key: author_key,
            expected_account_id: author_participant.account_subject.clone(),
            expected_device_id: None,
            expected_device_binding_id: author_device.device_binding_id.clone(),
            expected_participant_id: None,
            expected_mls_leaf_signing_public_key: author_device.signing_public_key.clone(),
            current_authority_generation: author_generation,
        },
    )
    .map_err(|error| {
        diagnostics.record_runtime_local_failure(
            "recipient-invite-join",
            crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
            crate::diagnostics::runtime_mls_certificate_error_class(&error),
            false,
        );
        error
    })
    .is_err()
    {
        return Ok(None);
    }
    let authority_generation_at_approval = trust_grade.as_ref().map(|_| author_generation);
    Ok(Some(JoinerBootstrapAdmission {
        source_kind: AuthorityGrantSourceKind::DeviceAdmissionApproval,
        source_record_id: approval_id.to_string(),
        claim_authority_event_id: None,
        participant_id: identity.participant_id,
        device_id: request.new_device_id,
        authorized_by_participant_id: author_participant.participant_id.clone(),
        authorized_by_device_id: author_device.device_id.clone(),
        key_package_bytes: request.key_package_bytes,
        trust_pin_entry_id,
        trust_grade_at_approval: trust_grade,
        authority_generation_at_approval,
    }))
}

fn joiner_control_author_matches_invite_and_pin(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    control: &ReplayControlEnvelope,
    next_authority: &NewSyncAuthorityState,
    invite: &facets_store::StoredInviteAuthorityRecord,
    pin: &facets_store::StoredTrustPinEntry,
    sender_mls_signature_key: &[u8],
    sender_credential_bytes: &[u8],
) -> Result<bool, StoreError> {
    if control.authority.author_participant_id != invite.inviter_binding.participant_id
        || control.authority.authority_frontier_id != next_authority.authority.authority_frontier_id
        || control.authority.frontier_epoch != next_authority.authority.frontier_epoch
        || control.authority.frontier_epoch != control.epoch
        || invite.accepted_epoch >= control.epoch
        || pin.subject_account_id != invite.inviter_binding.account_subject
        || pin.last_accepted_authority_generation == 0
    {
        return Ok(false);
    }
    let Some(author_participant) = next_authority
        .authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == invite.inviter_binding.participant_id)
    else {
        return Ok(false);
    };
    let Some(author_device) = next_authority.authority.devices.iter().find(|device| {
        device.device_id == control.authority.author_device_id
            && device.participant_id == invite.inviter_binding.participant_id
            && MembershipLifecycle::epoch_is_active(
                device.granted_at_epoch,
                device.revoked_at_epoch,
                control.epoch,
            )
    }) else {
        return Ok(false);
    };
    if sender_mls_signature_key != author_device.signing_public_key
        || facets_crypto::verify_facets_mls_credential_chain(
            sender_credential_bytes,
            &facets_crypto::FacetsMlsCredentialChainValidationContext {
                expected_account_binding_public_key: pin.account_binding_public_key.clone(),
                expected_account_id: invite.inviter_binding.account_subject.clone(),
                expected_device_id: None,
                expected_device_binding_id: author_device.device_binding_id.clone(),
                expected_participant_id: None,
                expected_mls_leaf_signing_public_key: author_device.signing_public_key.clone(),
                current_authority_generation: pin.last_accepted_authority_generation,
            },
        )
        .map_err(|error| {
            diagnostics.record_runtime_local_failure(
                "recipient-invite-join",
                crate::RuntimeDiagnosticStage::DEVICE_AUTHORITY,
                crate::diagnostics::runtime_mls_certificate_error_class(&error),
                false,
            );
            error
        })
        .is_err()
    {
        return Ok(false);
    }
    Ok(
        author_participant.account_subject == invite.inviter_binding.account_subject
            && MembershipLifecycle::can_assign_role(author_participant.role, invite.role)
            && author_participant.account_binding_public_key == pin.account_binding_public_key
            && author_participant.member_state == SyncMemberState::Active
            && MembershipLifecycle::epoch_is_active(
                author_participant.granted_at_epoch,
                author_participant.removed_at_epoch,
                control.epoch,
            )
            && author_device.device_state == SyncDeviceState::Active
            && MembershipLifecycle::epoch_is_active(
                author_device.granted_at_epoch,
                author_device.revoked_at_epoch,
                control.epoch,
            )
            && !author_device.signing_public_key.is_empty(),
    )
}

fn joiner_claimed_identity_matches_authority(
    next_authority: &NewSyncAuthorityState,
    invite: &facets_store::StoredInviteAuthorityRecord,
    binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
    local_account_binding_public_key: &[u8],
    joiner_space_device_label: &str,
) -> bool {
    let Some(claimed_participant_id) = invite.claimed_by_participant_id.as_deref() else {
        return false;
    };
    let Some(claimed_device_id) = invite.claimed_by_device_id.as_deref() else {
        return false;
    };
    let Some(claimed_device_binding_id) = invite.claimed_by_device_binding_id.as_deref() else {
        return false;
    };
    if claimed_device_id != binding.device_id {
        return false;
    }
    let Some(participant) = next_authority
        .authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == claimed_participant_id)
    else {
        return false;
    };
    let Some(device) = next_authority.authority.devices.iter().find(|device| {
        device.device_id == joiner_space_device_label
            && device.participant_id == claimed_participant_id
            && MembershipLifecycle::epochs_match(
                device.granted_at_epoch,
                next_authority.authority.accepted_epoch,
            )
    }) else {
        return false;
    };
    participant.account_subject == binding.account_id
        && participant.account_binding_public_key == local_account_binding_public_key
        && participant.member_state == SyncMemberState::Active
        && MembershipLifecycle::epochs_match(
            participant.granted_at_epoch,
            next_authority.authority.accepted_epoch,
        )
        && MembershipLifecycle::epoch_is_unset(participant.removed_at_epoch)
        && participant.role == invite.role
        && participant.role_at_epoch(next_authority.authority.accepted_epoch) == Some(invite.role)
        && participant.publish_authority
            == match invite.role.may_publish() {
                true => facets_store::SyncParticipantPublishAuthority::Allowed,
                false => facets_store::SyncParticipantPublishAuthority::Denied,
            }
        && device.device_binding_id == claimed_device_binding_id
        && invite.claimed_by_device_signing_public_key.as_deref()
            == Some(device.signing_public_key.as_slice())
        && device.device_state == SyncDeviceState::Active
        && MembershipLifecycle::epochs_match(
            device.granted_at_epoch,
            next_authority.authority.accepted_epoch,
        )
        && MembershipLifecycle::epoch_is_unset(device.revoked_at_epoch)
}

pub(crate) fn joiner_lane_baselines_from_head_attestation(
    head_attestation: Option<&facets_crypto::EnvelopeHeadAttestation>,
    next_authority: &NewSyncAuthorityState,
    author_device_id: &str,
    control_lane_sequence: u64,
) -> Result<Vec<facets_store::NativeReceiveLaneBaseline>, crate::RuntimeDiagnosticErrorClass> {
    let attestation = head_attestation
        .ok_or(crate::RuntimeDiagnosticErrorClass::JOINER_BASELINE_ATTESTATION_MISSING)?;
    if attestation.contiguous_frontier.get(author_device_id) != Some(&control_lane_sequence) {
        return Err(crate::RuntimeDiagnosticErrorClass::JOINER_BASELINE_AUTHOR_SELF_ENTRY);
    }
    let active_device_ids = next_authority
        .authority
        .devices
        .iter()
        .filter(|device| {
            device.device_state == SyncDeviceState::Active
                && MembershipLifecycle::epoch_is_active(
                    device.granted_at_epoch,
                    device.revoked_at_epoch,
                    next_authority.authority.accepted_epoch,
                )
        })
        .map(|device| device.device_id.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let mut baselines = Vec::new();
    for (device_id, contiguous_sequence) in &attestation.contiguous_frontier {
        if !active_device_ids.contains(device_id.as_str()) {
            return Err(
                crate::RuntimeDiagnosticErrorClass::JOINER_BASELINE_ATTESTED_DEVICE_NOT_ACTIVE,
            );
        }
        if device_id == author_device_id || *contiguous_sequence == 0 {
            continue;
        }
        baselines.push(facets_store::NativeReceiveLaneBaseline {
            author_device_id: device_id.clone(),
            contiguous_sequence: *contiguous_sequence,
        });
    }
    Ok(baselines)
}

fn joiner_space_capability_rows_from_authority(
    authority: &NewSyncAuthorityState,
    admitted_participant_id: &str,
    admitted_device_id: &str,
    admitted_key_package_bytes: &[u8],
) -> Result<NewSyncAuthorityCapabilityProjection, StoreError> {
    let participant_accounts = authority
        .authority
        .participants
        .iter()
        .map(|participant| {
            (
                participant.participant_id.clone(),
                participant.account_subject.clone(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let participant_removed_epochs = authority
        .authority
        .participants
        .iter()
        .filter_map(|participant| {
            participant
                .removed_at_epoch
                .map(|removed_at_epoch| (participant.participant_id.clone(), removed_at_epoch))
        })
        .collect::<BTreeMap<_, _>>();
    let members = authority
        .authority
        .participants
        .iter()
        .map(|participant| NewSpaceMemberAuthorityRecord {
            space_id: authority.authority.space_id.clone(),
            participant_id: participant.participant_id.clone(),
            account_subject: participant.account_subject.clone(),
            role: participant.role,
            membership_state: if MembershipLifecycle::effective_terminal_epoch(
                participant.removed_at_epoch,
                authority.authority.accepted_epoch,
            )
            .is_some()
            {
                SpaceMembershipState::Revoked
            } else {
                SpaceMembershipState::Active
            },
            granted_at_epoch: participant.granted_at_epoch,
            publish_denied_at_epoch: participant.publish_denied_at_epoch,
            revoked_at_epoch: participant.removed_at_epoch,
        })
        .collect::<Vec<_>>();
    let devices = authority
        .authority
        .devices
        .iter()
        .map(|device| {
            let effective_revoked_at_epoch = MembershipLifecycle::effective_terminal_epoch(
                device.revoked_at_epoch,
                authority.authority.accepted_epoch,
            )
            .or_else(|| {
                MembershipLifecycle::effective_terminal_epoch(
                    participant_removed_epochs
                        .get(&device.participant_id)
                        .copied(),
                    authority.authority.accepted_epoch,
                )
            });
            Ok(NewSpaceDeviceAuthorityRecord {
                space_id: authority.authority.space_id.clone(),
                participant_id: device.participant_id.clone(),
                device_id: device.device_id.clone(),
                account_subject: participant_accounts
                    .get(&device.participant_id)
                    .cloned()
                    .ok_or(StoreError::InvalidSpaceAuthorityState {
                        cause: facets_store::StoreSpaceAuthorityCause::Direct,
                    })?,
                device_binding_id: device.device_binding_id.clone(),
                signing_public_key: device.signing_public_key.clone(),
                key_package_bytes: match () {
                    () if admitted_participant_id == device.participant_id
                        && admitted_device_id == device.device_id
                        && MembershipLifecycle::epochs_match(
                            device.granted_at_epoch,
                            authority.authority.accepted_epoch,
                        ) =>
                    {
                        admitted_key_package_bytes.to_vec()
                    }
                    _ => Vec::new(),
                },
                device_state: if effective_revoked_at_epoch.is_some() {
                    SpaceDeviceState::Revoked
                } else {
                    SpaceDeviceState::Active
                },
                admitted_at_epoch: device.granted_at_epoch,
                revoked_at_epoch: effective_revoked_at_epoch,
            })
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    Ok(NewSyncAuthorityCapabilityProjection {
        authority: NewSpaceAuthorityRecord {
            space_id: authority.authority.space_id.clone(),
            authority_state: SpaceAuthorityState::Active,
            current_epoch: authority.authority.accepted_epoch,
            accepted_epoch: authority.authority.accepted_epoch,
            sync_scope_id: authority.authority.scope_id.clone(),
            sync_stream_id: authority.authority.stream_id.clone(),
            last_authority_event_id: Some(authority.authority.authority_frontier_id.clone()),
        },
        members,
        devices,
    })
}

fn trust_pin_source_grade_for_runtime(source: TrustPinSource) -> &'static str {
    match source {
        TrustPinSource::ProviderAsserted => "provider-asserted",
        TrustPinSource::ManuallyVerified => "manually-verified",
    }
}
