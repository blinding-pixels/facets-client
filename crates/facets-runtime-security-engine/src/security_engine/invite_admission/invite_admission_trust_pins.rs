use super::{
    email_claim_handle_for_address,
    validate_claimed_invite_authority_inputs_within_security_engine,
    ClaimedInviteGauntletAdmissionProof, LocalRuntimeStore, NewSyncAuthorityState, NewTrustPin,
    SecurityFailure, StoredInviteAuthorityRecord, TrustPinProvenance, TrustPinSource,
    TrustPinWriteOutcome,
};
use facets_runtime_foundation::membership_policy::MembershipLifecycle;

fn claimed_invite_trust_pin_store_failure(
    error: &facets_store::TrustPinStoreError,
) -> SecurityFailure {
    let (error_class, retryable) = crate::diagnostics::security_trust_pin_store_diagnostic(error);
    SecurityFailure::with_deferred_diagnostic(
        crate::SecurityFailureCode::StoreUnavailable,
        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
            "invite-membership-admission",
            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
            error_class,
            retryable,
        ),
    )
}

pub(super) fn trust_pin_source_grade(source: TrustPinSource) -> &'static str {
    match source {
        TrustPinSource::ProviderAsserted => "provider-asserted",
        TrustPinSource::ManuallyVerified => "manually-verified",
    }
}
pub(super) fn resolve_claimed_invite_trust_pin(
    security: &super::SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    invite: &StoredInviteAuthorityRecord,
) -> Result<ClaimedInviteGauntletAdmissionProof, SecurityFailure> {
    let claimant_account_subject = invite
        .intended_recipient_binding
        .account_subject
        .clone()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let owner_account_subject = invite.inviter_binding.account_subject.clone();
    store
        .ensure_trust_dependent_operations_allowed(
            &owner_account_subject,
            &claimant_account_subject,
        )
        .map_err(|refusal| match refusal {
            facets_store::TrustDependentOperationsRefusal::PinQuarantined => {
                SecurityFailure::new(crate::SecurityFailureCode::TrustPinQuarantined)
            }
            facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(error) => {
                claimed_invite_trust_pin_store_failure(&facets_store::TrustPinStoreError::Store(
                    error,
                ))
            }
        })?;
    if let Some(pin) = store
        .load_active_trust_pin(&owner_account_subject, &claimant_account_subject)
        .map_err(|error| {
            let error = facets_store::TrustPinStoreError::Store(error);
            claimed_invite_trust_pin_store_failure(&error)
        })?
    {
        return Ok(ClaimedInviteGauntletAdmissionProof {
            pin_entry_id: pin.entry_id,
            pinned_account_binding_public_key: pin.account_binding_public_key,
            pinned_authority_generation: pin.last_accepted_authority_generation,
            pinned_trust_grade: trust_pin_source_grade(pin.trust_source).to_string(),
        });
    }

    let Some(claimant_identity_assertion_bytes) =
        invite.claimant_identity_assertion_bytes.as_deref()
    else {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    };
    let verified_assertion = {
        security
            .host
            .verify_archived_identity_assertion(store, claimant_identity_assertion_bytes, None)
            .map_err(|error| {
                let (error_class, retryable) = security
                    .host
                    .identity_assertion_verification_diagnostic(&error);
                SecurityFailure::with_deferred_diagnostic(
                    crate::SecurityFailureCode::InviteInvalid,
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "invite-membership-admission",
                        crate::RuntimeDiagnosticStage::CLAIMANT_ASSERTION,
                        error_class,
                        retryable,
                    ),
                )
            })?
    };
    if verified_assertion.facets_account_id != claimant_account_subject {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    }
    if let Some(claim_handle) = invite.intended_recipient_binding.claim_handle.as_deref() {
        if email_claim_handle_for_address(&verified_assertion.verified_email) != claim_handle {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
    }
    let pin = NewTrustPin {
        entry_id: format!(
            "invite-claim-pin-{}-{}",
            invite.invite_id, invite.authority_event_id
        ),
        owner_account_subject,
        subject_account_id: claimant_account_subject,
        subject_clerk_subject_id: verified_assertion.clerk_subject_id,
        account_binding_public_key: verified_assertion.account_binding_public_key,
        authority_generation: verified_assertion.authority_generation,
        trust_source: TrustPinSource::ProviderAsserted,
        provenance: TrustPinProvenance {
            timestamp_unix_ms: invite
                .claimed_at_unix_ms
                .unwrap_or(invite.updated_at_unix_ms)
                .max(1),
            originating_flow: "production-invite-claim-anchor-resolution".to_string(),
            evidence_artifact: claimant_identity_assertion_bytes.to_vec(),
        },
    };
    match store
        .introduce_or_confirm_trust_pin(pin)
        .map_err(|error| claimed_invite_trust_pin_store_failure(&error))?
    {
        TrustPinWriteOutcome::Introduced(entry)
        | TrustPinWriteOutcome::Confirmed(entry)
        | TrustPinWriteOutcome::RecoveryObserved(entry) => {
            Ok(ClaimedInviteGauntletAdmissionProof {
                pin_entry_id: entry.entry_id,
                pinned_account_binding_public_key: entry.account_binding_public_key,
                pinned_authority_generation: entry.last_accepted_authority_generation,
                pinned_trust_grade: trust_pin_source_grade(entry.trust_source).to_string(),
            })
        }
        TrustPinWriteOutcome::ConflictQuarantined { .. } => Err(SecurityFailure::new(
            crate::SecurityFailureCode::TrustPinQuarantined,
        )),
    }
}

pub(super) fn next_authority_for_claimed_invite(
    current_snapshot: &facets_store::StoredSpaceCapabilitySnapshot,
    current_authority: &facets_store::SyncStreamAuthorityState,
    invite: &StoredInviteAuthorityRecord,
    siblings: &[facets_store::InvitedSiblingDevice],
    account_binding_public_key: &[u8],
    profile_key: &[u8],
    next_epoch: u64,
) -> Result<NewSyncAuthorityState, SecurityFailure> {
    let claimant_participant_id = invite
        .claimed_by_participant_id
        .clone()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let claimant_device_id = invite
        .claimed_by_device_id
        .clone()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    let (
        Some(claimant_device_binding_id),
        Some(claimed_signing_public_key),
        Some(key_package_bytes),
    ) = (
        invite.claimed_by_device_binding_id.clone(),
        invite.claimed_by_device_signing_public_key.clone(),
        invite.key_package_bytes.clone(),
    )
    else {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    };
    let claimant_account_subject = invite
        .intended_recipient_binding
        .account_subject
        .clone()
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
    validate_claimed_invite_authority_inputs_within_security_engine(current_authority, invite)?;

    let mut next_snapshot = current_snapshot.clone();
    next_snapshot.authority.current_epoch = next_epoch;
    next_snapshot.authority.accepted_epoch = next_epoch;
    next_snapshot
        .members
        .push(facets_store::StoredSpaceMemberAuthorityRecord {
            space_id: invite.space_id.clone(),
            participant_id: claimant_participant_id.clone(),
            account_subject: claimant_account_subject.clone(),
            role: invite.role,
            membership_state: facets_store::SpaceMembershipState::Active,
            granted_at_epoch: next_epoch,
            publish_denied_at_epoch: (!invite.role.may_publish()).then_some(next_epoch),
            revoked_at_epoch: None,
            pre_admitted_until_unix_ms: None,
            accepted_at_unix_ms: None,
            created_at_unix_ms: 0,
            updated_at_unix_ms: 0,
            pre_admitted_invited_email: None,
        });
    next_snapshot
        .devices
        .push(facets_store::StoredSpaceDeviceAuthorityRecord {
            space_id: invite.space_id.clone(),
            participant_id: claimant_participant_id.clone(),
            device_id: claimant_device_id,
            account_subject: claimant_account_subject.clone(),
            device_binding_id: claimant_device_binding_id,
            signing_public_key: claimed_signing_public_key,
            key_package_bytes,
            device_state: facets_store::SpaceDeviceState::Active,
            admitted_at_epoch: next_epoch,
            revoked_at_epoch: None,
            created_at_unix_ms: 0,
            updated_at_unix_ms: 0,
        });
    for sibling in siblings {
        next_snapshot
            .devices
            .push(facets_store::StoredSpaceDeviceAuthorityRecord {
                space_id: invite.space_id.clone(),
                participant_id: claimant_participant_id.clone(),
                device_id: sibling.device_id.clone(),
                account_subject: claimant_account_subject.clone(),
                device_binding_id: sibling.device_binding_id.clone(),
                signing_public_key: sibling.signing_public_key.clone(),
                key_package_bytes: sibling.key_package_bytes.clone(),
                device_state: facets_store::SpaceDeviceState::Active,
                admitted_at_epoch: next_epoch,
                revoked_at_epoch: None,
                created_at_unix_ms: 0,
                updated_at_unix_ms: 0,
            });
    }
    let mut next_authority =
        MembershipLifecycle::project_next_sync_authority_from_canonical_snapshot(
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
                crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIMED_INVITE_NEXT_AUTHORITY,
                diagnostic_error.diagnostic_class(),
                diagnostic_error.diagnostic_retryable(),
                additional_diagnostic,
            )
            .with_store_access_error_cause(diagnostic_error)
        })?;
    let claimant = next_authority
        .authority
        .participants
        .iter_mut()
        .find(|participant| participant.participant_id == claimant_participant_id)
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InvalidSyncAuthority))?;
    claimant.account_binding_public_key = account_binding_public_key.to_vec();
    claimant.profile_key = profile_key.to_vec();
    if facets_runtime_foundation::membership_policy::MembershipLifecycle::admits_participant_without_account_key(
        Some(current_authority),
        &next_authority.authority,
    ) {
        return Err(SecurityFailure::with_deferred_diagnostic(
            crate::SecurityFailureCode::InviteInvalid,
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::PARTICIPANT_ACCOUNT_KEY_MISSING,
                false,
            ),
        ));
    }
    if !facets_runtime_foundation::membership_policy::MembershipLifecycle::authority_account_bindings_are_consistent(
        &next_authority.authority,
    ) {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        ));
    }
    Ok(next_authority)
}
