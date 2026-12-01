use super::{
    admit_member_through_verified_membership_chokepoint,
    unverified_identity_from_openmls_key_package, validate_current_inviter_processing_binding,
    validate_openmls_key_package_facets_credential_chain,
    FacetsMlsCredentialChainValidationContext, InviteAdmissionCeremony, LocalRuntimeStore,
    MembershipAdmissionOutcome, MembershipAdmissionProof, NewSyncAuthorityState, SecurityFailure,
    SpaceMembershipState,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_runtime_foundation::runtime_foundation::invite_security_preparation_values::PreparedMemberReturnAdmission;
use facets_store::{
    AdmissionState, StoredDeviceAdmissionRequestRecord, StoredSpaceCapabilitySnapshot,
    SyncParticipantAuthority, SyncParticipantPublishAuthority, SyncStreamAuthorityState,
    TrustDependentOperationsRefusal, MEMBER_RETURN_REQUEST_ID_PREFIX,
};

pub(super) struct MemberReturnGauntletAdmissionProof {
    pub(super) returning_participant_id: String,
    pub(super) approver_participant_id: String,
    pub(super) approver_device_id: String,
}

fn member_return_refusal(code: crate::SecurityFailureCode) -> SecurityFailure {
    SecurityFailure::new(code)
}

fn store_unavailable<E>(_: E) -> SecurityFailure {
    member_return_refusal(crate::SecurityFailureCode::StoreUnavailable)
}

pub(super) fn verify_member_return_gauntlet_for_membership_admission(
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    current_device_binding_id: &str,
    current_snapshot: &StoredSpaceCapabilitySnapshot,
    current_authority: &SyncStreamAuthorityState,
    request: &StoredDeviceAdmissionRequestRecord,
) -> Result<MemberReturnGauntletAdmissionProof, SecurityFailure> {
    validate_current_inviter_processing_binding(
        current_authority,
        binding,
        current_device_binding_id,
    )?;
    let epoch = current_authority.accepted_epoch;
    let approver_device = current_authority
        .devices
        .iter()
        .find(|device| {
            device.device_binding_id == current_device_binding_id
                && MembershipLifecycle::stored_sync_device_is_active_at(device, epoch)
        })
        .ok_or_else(|| member_return_refusal(crate::SecurityFailureCode::OwnerAuthorityRequired))?;
    let approver = active_participant(current_authority, &approver_device.participant_id)
        .filter(|participant| participant.account_subject == binding.account_id)
        .ok_or_else(|| member_return_refusal(crate::SecurityFailureCode::OwnerAuthorityRequired))?;
    let approver_member = current_snapshot
        .members
        .iter()
        .find(|member| {
            member.participant_id == approver.participant_id
                && member.account_subject == approver.account_subject
                && member.membership_state == SpaceMembershipState::Active
        })
        .ok_or_else(|| member_return_refusal(crate::SecurityFailureCode::OwnerAuthorityRequired))?;
    if !approver_member.role.may_publish()
        || !MembershipLifecycle::epoch_is_unset(approver_member.publish_denied_at_epoch)
        || approver.publish_authority != SyncParticipantPublishAuthority::Allowed
        || !MembershipLifecycle::epoch_is_unset(approver.publish_denied_at_epoch)
    {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::SpacePublishDenied,
        ));
    }

    if request.space_id != current_authority.space_id {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::DeviceAdmissionSpaceMismatch,
        ));
    }
    let own_account = request.requesting_account_subject == binding.account_id;
    let identity = unverified_identity_from_openmls_key_package(&request.key_package_bytes)
        .map_err(|error| {
            SecurityFailure::with_deferred_cause(
                crate::SecurityFailureCode::DeviceAdmissionDenied,
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBER_RETURN_KEY_PACKAGE_IDENTITY,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            )
        })?;
    if identity.account_id != request.requesting_account_subject
        || identity.device_binding_id != request.new_device_binding_id
        || identity.mls_leaf_signing_public_key != request.new_device_signing_public_key
    {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::DeviceAdmissionDeviceMismatch,
        ));
    }
    let returning = current_authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == identity.participant_id)
        .filter(|participant| {
            participant.account_subject == request.requesting_account_subject
                && !participant.account_binding_public_key.is_empty()
                && MembershipLifecycle::stored_sync_participant_is_active_at(participant, epoch)
        })
        .ok_or_else(|| {
            member_return_refusal(crate::SecurityFailureCode::DeviceAdmissionAccountMismatch)
        })?;
    if !current_snapshot.members.iter().any(|member| {
        member.participant_id == returning.participant_id
            && member.account_subject == returning.account_subject
            && member.role == returning.role
            && member.membership_state == SpaceMembershipState::Active
            && MembershipLifecycle::epoch_is_unset(member.revoked_at_epoch)
    }) {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::DeviceAdmissionRevoked,
        ));
    }
    if current_authority.devices.iter().any(|device| {
        device.device_id == request.new_device_id
            || device.device_binding_id == request.new_device_binding_id
            || device.signing_public_key == request.new_device_signing_public_key
    }) {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::DeviceAdmissionDeviceMismatch,
        ));
    }
    if own_account && returning.participant_id != approver.participant_id {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::DeviceAdmissionAccountMismatch,
        ));
    }
    let mut peer_pin = None;
    let last_accepted_authority_generation = if own_account {
        store
            .load_account_authority_binding_public_key(&binding.account_id)
            .map_err(store_unavailable)?
            .filter(|key| *key == returning.account_binding_public_key)
            .ok_or_else(|| {
                member_return_refusal(crate::SecurityFailureCode::DeviceAdmissionDenied)
            })?;
        store
            .load_account_authority_generation(&binding.account_id)
            .map_err(store_unavailable)?
    } else {
        match store.ensure_trust_dependent_operations_allowed(
            &binding.account_id,
            &returning.account_subject,
        ) {
            Ok(()) => {}
            Err(TrustDependentOperationsRefusal::PinQuarantined) => {
                return Err(member_return_refusal(
                    crate::SecurityFailureCode::TrustPinQuarantined,
                ))
            }
            Err(TrustDependentOperationsRefusal::PinHistoryUnreadable(_)) => {
                return Err(member_return_refusal(
                    crate::SecurityFailureCode::TrustPinStoreUnavailable,
                ))
            }
        }
        let pin = store
            .load_active_trust_pin(&binding.account_id, &returning.account_subject)
            .map_err(store_unavailable)?
            .filter(|pin| pin.account_binding_public_key == returning.account_binding_public_key)
            .ok_or_else(|| {
                member_return_refusal(crate::SecurityFailureCode::DeviceAdmissionDenied)
            })?;
        let generation = pin.last_accepted_authority_generation;
        peer_pin = Some(pin);
        generation
    };
    let chain_is_valid = |generation| {
        validate_openmls_key_package_facets_credential_chain(
            &request.key_package_bytes,
            &FacetsMlsCredentialChainValidationContext {
                expected_account_binding_public_key: returning.account_binding_public_key.clone(),
                expected_account_id: returning.account_subject.clone(),
                expected_device_id: None,
                expected_device_binding_id: request.new_device_binding_id.clone(),
                expected_participant_id: Some(returning.participant_id.clone()),
                expected_mls_leaf_signing_public_key: request.new_device_signing_public_key.clone(),
                current_authority_generation: generation,
            },
        )
        .is_ok()
    };
    let [current_generation, next_generation] =
        facets_store::device_admission_generation_window(last_accepted_authority_generation);
    let verified_generation = if chain_is_valid(current_generation) {
        current_generation
    } else if !own_account && chain_is_valid(next_generation) {
        next_generation
    } else {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::DeviceAdmissionDenied,
        ));
    };
    if let Some(pin) =
        peer_pin.filter(|pin| verified_generation > pin.last_accepted_authority_generation)
    {
        let recorded = store
            .introduce_or_confirm_trust_pin(facets_store::NewTrustPin {
                entry_id: format!("member-return-pin-{}", request.request_id),
                owner_account_subject: pin.owner_account_subject,
                subject_account_id: pin.subject_account_id,
                subject_clerk_subject_id: pin.subject_clerk_subject_id,
                account_binding_public_key: pin.account_binding_public_key,
                authority_generation: verified_generation,
                trust_source: pin.trust_source,
                provenance: facets_store::TrustPinProvenance {
                    timestamp_unix_ms: request.updated_at_unix_ms.max(1),
                    originating_flow: "member-return-admission".to_string(),
                    evidence_artifact: request.key_package_bytes.clone(),
                },
            })
            .map_err(store_unavailable)?;
        if !matches!(
            recorded,
            facets_store::TrustPinWriteOutcome::RecoveryObserved(_)
        ) {
            return Err(member_return_refusal(
                crate::SecurityFailureCode::DeviceAdmissionDenied,
            ));
        }
    }
    Ok(MemberReturnGauntletAdmissionProof {
        returning_participant_id: returning.participant_id.clone(),
        approver_participant_id: approver.participant_id.clone(),
        approver_device_id: approver_device.device_id.clone(),
    })
}

fn active_participant<'a>(
    authority: &'a SyncStreamAuthorityState,
    participant_id: &str,
) -> Option<&'a SyncParticipantAuthority> {
    authority.participants.iter().find(|participant| {
        participant.participant_id == participant_id
            && MembershipLifecycle::stored_sync_participant_is_active_at(
                participant,
                authority.accepted_epoch,
            )
    })
}

pub(super) fn next_authority_for_member_return(
    current_snapshot: &StoredSpaceCapabilitySnapshot,
    current_authority: &SyncStreamAuthorityState,
    request: &StoredDeviceAdmissionRequestRecord,
    returning_participant_id: &str,
    next_epoch: u64,
) -> Result<NewSyncAuthorityState, SecurityFailure> {
    let mut next_snapshot = current_snapshot.clone();
    next_snapshot.authority.current_epoch = next_epoch;
    next_snapshot.authority.accepted_epoch = next_epoch;
    next_snapshot
        .devices
        .push(facets_store::StoredSpaceDeviceAuthorityRecord {
            space_id: request.space_id.clone(),
            participant_id: returning_participant_id.to_string(),
            device_id: request.new_device_id.clone(),
            account_subject: request.requesting_account_subject.clone(),
            device_binding_id: request.new_device_binding_id.clone(),
            signing_public_key: request.new_device_signing_public_key.clone(),
            key_package_bytes: request.key_package_bytes.clone(),
            device_state: facets_store::SpaceDeviceState::Active,
            admitted_at_epoch: next_epoch,
            revoked_at_epoch: None,
            created_at_unix_ms: 0,
            updated_at_unix_ms: 0,
        });
    let next_authority = MembershipLifecycle::project_next_sync_authority_from_canonical_snapshot(
        &next_snapshot,
        current_authority,
        next_epoch,
    )
    .map_err(|error| {
        let additional_diagnostic =
            if let facets_store::StoreError::InvalidAuthorityState { cause } = &error {
                if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                    Some(
                        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                            "native-account-ceremony",
                            crate::RuntimeDiagnosticStage::LOCAL_STORE,
                            facets_runtime_foundation::runtime_sync_store_error_class(&error),
                            false,
                        ),
                    )
                } else {
                    None
                }
            } else {
                None
            };
        let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
        SecurityFailure::with_deferred_cause_and_diagnostic(
            crate::SecurityFailureCode::InvalidSyncAuthority,
            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBER_RETURN_NEXT_AUTHORITY,
            diagnostic_error.diagnostic_class(),
            diagnostic_error.diagnostic_retryable(),
            additional_diagnostic,
        )
        .with_store_access_error_cause(diagnostic_error)
    })?;
    if next_authority.authority.participants != current_authority.participants
        || !MembershipLifecycle::authority_account_bindings_are_consistent(
            &next_authority.authority,
        )
    {
        return Err(member_return_refusal(
            crate::SecurityFailureCode::InvalidSyncAuthority,
        ));
    }
    Ok(next_authority)
}

impl InviteAdmissionCeremony<'_> {
    pub(crate) fn prepare_member_return_admission(
        &self,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<PreparedMemberReturnAdmission, SecurityFailure> {
        let mut store = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
                error
            })
            .map_err(store_unavailable)?;
        let request = store
            .load_device_admission_request_record(request_id)
            .map_err(store_unavailable)?
            .ok_or_else(|| {
                member_return_refusal(crate::SecurityFailureCode::DeviceAdmissionRequired)
            })?;
        if !request
            .request_id
            .starts_with(MEMBER_RETURN_REQUEST_ID_PREFIX)
            || !matches!(
                request.admission_state,
                AdmissionState::Pending | AdmissionState::Approved
            )
        {
            return Err(member_return_refusal(
                crate::SecurityFailureCode::DeviceAdmissionDenied,
            ));
        }
        if request.expires_at_unix_ms <= now_unix_ms {
            return Err(member_return_refusal(
                crate::SecurityFailureCode::DeviceAdmissionExpired,
            ));
        }
        let snapshot = store
            .load_space_capability_snapshot(&request.space_id)
            .map_err(store_unavailable)?
            .ok_or_else(|| {
                member_return_refusal(crate::SecurityFailureCode::SyncAuthorityRequired)
            })?;
        let sync_authority = store
            .load_sync_authority_state(
                &snapshot.authority.sync_scope_id,
                &snapshot.authority.sync_stream_id,
            )
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.security.record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); } facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(store_unavailable)?
            .ok_or_else(|| {
                member_return_refusal(crate::SecurityFailureCode::SyncAuthorityRequired)
            })?;
        let current_keying = store
            .load_latest_sync_keying_epoch(
                &snapshot.authority.sync_scope_id,
                &snapshot.authority.sync_stream_id,
            )
            .map_err(store_unavailable)?
            .ok_or_else(|| member_return_refusal(crate::SecurityFailureCode::SyncKeyingRequired))?;
        if snapshot.authority.authority_state != facets_store::SpaceAuthorityState::Active
            || request.accepted_epoch > sync_authority.authority.accepted_epoch
            || snapshot.authority.accepted_epoch != sync_authority.authority.accepted_epoch
            || current_keying.epoch.epoch != sync_authority.authority.accepted_epoch
        {
            return Err(member_return_refusal(
                crate::SecurityFailureCode::SyncEpochMismatch,
            ));
        }
        let gauntlet = match verify_member_return_gauntlet_for_membership_admission(
            store.as_mut(),
            binding,
            current_device_binding_id,
            &snapshot,
            &sync_authority.authority,
            &request,
        ) {
            Ok(gauntlet) => gauntlet,
            Err(error) => {
                drop(store);
                return Err(self.security.record_deferred_security_failure(error));
            }
        };
        drop(store);
        let approver_participant_id = gauntlet.approver_participant_id.clone();
        let approver_device_id = gauntlet.approver_device_id.clone();
        let returning_participant_id = gauntlet.returning_participant_id.clone();
        let MembershipAdmissionOutcome {
            epoch_transition,
            next_authority,
            welcome_bytes,
            commit_bytes,
            ..
        } = admit_member_through_verified_membership_chokepoint(
            MembershipAdmissionProof::MemberReturn {
                current_keying: &current_keying.epoch,
                current_snapshot: &snapshot,
                current_authority: &sync_authority.authority,
                request: &request,
                gauntlet,
            },
        )
        .map_err(|error| self.security.record_deferred_security_failure(error))?;
        Ok(PreparedMemberReturnAdmission {
            request,
            returning_participant_id,
            approver_participant_id,
            approver_device_id,
            epoch_transition,
            next_authority,
            commit_bytes,
            welcome_bytes,
        })
    }
}
