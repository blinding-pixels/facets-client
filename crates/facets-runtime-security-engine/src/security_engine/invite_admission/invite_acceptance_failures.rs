use super::{
    trust_pin_source_grade, AuthorityGrantSourceKind, InviteAdmissionError, InviteClaimResult,
    InviteEnvelopeLifecycleState, NewInviteAuthorityRecord, SecurityFailure, SpaceRole, StoreError,
    StoredInviteAuthorityRecord, TrustPinStoreError,
};

pub(super) fn map_invite_admission_failure(error: InviteAdmissionError) -> SecurityFailure {
    let source = error.clone();
    let failure = match error {
        InviteAdmissionError::Store(_) => {
            SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
        }
        InviteAdmissionError::InviteRequired => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteRequired)
        }
        InviteAdmissionError::InviteInvalid { .. }
        | InviteAdmissionError::InviteInvalidCrypto(_)
        | InviteAdmissionError::InviteInvalidDeliveredInviteMaterial(_)
        | InviteAdmissionError::InviteInvalidCrossAccountClaimPackage(_) => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
        }
        InviteAdmissionError::InviteRecipientMismatch => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteRecipientMismatch)
        }
        InviteAdmissionError::InviteEmailMismatch => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteEmailMismatch)
        }
        InviteAdmissionError::InviteRevoked => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteRevoked)
        }
        InviteAdmissionError::InviteExpired => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteExpired)
        }
        InviteAdmissionError::InviteDenied => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteDenied)
        }
        InviteAdmissionError::InviteSuperseded => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteSuperseded)
        }
        InviteAdmissionError::InviteAlreadyPreAdmitted => {
            SecurityFailure::new(crate::SecurityFailureCode::InviteAlreadyPreAdmitted)
        }
        InviteAdmissionError::DeviceAdmissionRequired => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceAdmissionRequired)
        }
        InviteAdmissionError::DeviceAdmissionAccountMismatch => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceAdmissionAccountMismatch)
        }
        InviteAdmissionError::DeviceAdmissionDeviceMismatch => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceAdmissionDeviceMismatch)
        }
        InviteAdmissionError::DeviceAdmissionSpaceMismatch => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceAdmissionSpaceMismatch)
        }
        InviteAdmissionError::DeviceAdmissionRevoked => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceAdmissionRevoked)
        }
        InviteAdmissionError::DeviceAdmissionExpired => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceAdmissionExpired)
        }
        InviteAdmissionError::DeviceAdmissionDenied
        | InviteAdmissionError::DeviceAdmissionDeniedCrypto(_) => {
            SecurityFailure::new(crate::SecurityFailureCode::DeviceAdmissionDenied)
        }
        InviteAdmissionError::AdminAuthorityRequired { .. } => {
            SecurityFailure::new(crate::SecurityFailureCode::OwnerAuthorityRequired)
        }
        InviteAdmissionError::AuthorityEventConflict => {
            SecurityFailure::new(crate::SecurityFailureCode::AuthorityEventConflict)
        }
    };
    failure.with_invite_error_cause(source)
}

pub(super) fn map_delivered_invite_materialization_failure(
    error: InviteAdmissionError,
) -> SecurityFailure {
    let source = error.clone();
    let failure = match error {
        InviteAdmissionError::Store(
            StoreError::StoreUnavailable { .. }
            | StoreError::Sqlite(..)
            | StoreError::Validation(_)
            | StoreError::Serialization(_)
            | StoreError::Filesystem { .. }
            | StoreError::TimeFormat
            | StoreError::InvariantViolation(_),
        ) => SecurityFailure::new(crate::SecurityFailureCode::DeliveredInviteStoreUnavailable),
        InviteAdmissionError::Store(
            StoreError::InvalidInviteAdmissionState { .. }
            | StoreError::InvalidInviteAdmissionStateCrypto(_)
            | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
            | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(_),
        ) => SecurityFailure::new(crate::SecurityFailureCode::DeliveredInviteStoreInvalid),
        InviteAdmissionError::Store(_) => {
            SecurityFailure::new(crate::SecurityFailureCode::DeliveredInviteStoreInvalid)
        }
        other => map_invite_admission_failure(other),
    };
    failure.with_invite_error_cause(source)
}

pub(super) fn map_delivered_invite_trust_pin_failure(error: TrustPinStoreError) -> SecurityFailure {
    match error {
        TrustPinStoreError::ActivePinRequired => {
            SecurityFailure::new(crate::SecurityFailureCode::TrustPinQuarantined)
        }
        TrustPinStoreError::StaleGeneration { .. } => {
            SecurityFailure::new(crate::SecurityFailureCode::IdentityAssertionInvalid)
        }
        TrustPinStoreError::Store(
            StoreError::StoreUnavailable { .. }
            | StoreError::Sqlite(..)
            | StoreError::Validation(_)
            | StoreError::Serialization(_)
            | StoreError::Filesystem { .. }
            | StoreError::TimeFormat
            | StoreError::InvariantViolation(_),
        ) => SecurityFailure::new(crate::SecurityFailureCode::TrustPinStoreUnavailable),
        TrustPinStoreError::Store(_) => {
            SecurityFailure::new(crate::SecurityFailureCode::TrustPinStoreInvalid)
        }
        TrustPinStoreError::ReapprovalWithoutQuarantine
        | TrustPinStoreError::ManualVerificationStalePin => {
            SecurityFailure::new(crate::SecurityFailureCode::TrustPinStoreInvalid)
        }
    }
}

pub(super) fn map_claim_invite_failure(error: InviteAdmissionError) -> SecurityFailure {
    let source = error.clone();
    let failure = match error {
        InviteAdmissionError::Store(
            StoreError::InvalidInviteAdmissionState { .. }
            | StoreError::InvalidInviteAdmissionStateCrypto(_)
            | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(_)
            | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(_),
        ) => SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid),
        other => map_invite_admission_failure(other),
    };
    failure.with_invite_error_cause(source)
}

pub(super) fn space_role_wire_value(role: SpaceRole) -> &'static str {
    match role {
        SpaceRole::Owner => "owner",
        SpaceRole::Admin => "admin",
        SpaceRole::Member => "member",
        SpaceRole::Viewer => "viewer",
    }
}

pub(super) fn space_role_from_wire_value(value: &str) -> Result<SpaceRole, SecurityFailure> {
    match value {
        "owner" => Ok(SpaceRole::Owner),
        "admin" => Ok(SpaceRole::Admin),
        "member" => Ok(SpaceRole::Member),
        "viewer" => Ok(SpaceRole::Viewer),
        _ => Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteInvalid,
        )),
    }
}

pub(super) fn stored_invite_from_new_within_security_engine(
    record: &NewInviteAuthorityRecord,
) -> StoredInviteAuthorityRecord {
    StoredInviteAuthorityRecord {
        invite_id: record.invite_id.clone(),
        space_id: record.space_id.clone(),
        role: record.role,
        accepted_epoch: record.accepted_epoch,
        authority_event_id: record.authority_event_id.clone(),
        canonical_payload_hash: record.canonical_payload_hash.clone(),
        invite_state: record.invite_state,
        inviter_binding: record.inviter_binding.clone(),
        actor_binding: record.actor_binding.clone(),
        delegation_authority_event_id: record.delegation_authority_event_id.clone(),
        expected_joiner_bootstrap_control_event_id: record
            .expected_joiner_bootstrap_control_event_id
            .clone(),
        intended_recipient_binding: record.intended_recipient_binding.clone(),
        expires_at_unix_ms: record.expires_at_unix_ms,
        claimed_at_unix_ms: record.claimed_at_unix_ms,
        claimed_by_participant_id: record.claimed_by_participant_id.clone(),
        claimed_by_device_id: record.claimed_by_device_id.clone(),
        claimed_by_device_binding_id: record.claimed_by_device_binding_id.clone(),
        claimed_by_device_signing_public_key: record.claimed_by_device_signing_public_key.clone(),
        key_package_bytes: record.key_package_bytes.clone(),
        claimant_identity_assertion_bytes: record.claimant_identity_assertion_bytes.clone(),
        membership_active_observed_at_unix_ms: None,
        retained_material_prune_outcome: None,
        pruned_key_package_bytes_sha256: None,
        pruned_claimant_identity_assertion_bytes_sha256: None,
        created_at_unix_ms: 0,
        updated_at_unix_ms: 0,
    }
}

pub(super) fn delivered_invite_claim_lifecycle_state(
    state: InviteEnvelopeLifecycleState,
) -> Result<InviteEnvelopeLifecycleState, SecurityFailure> {
    match state {
        InviteEnvelopeLifecycleState::Pending => Ok(state),
        InviteEnvelopeLifecycleState::Consumed => Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteConsumed,
        )),
        InviteEnvelopeLifecycleState::Revoked => Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteRevoked,
        )),
    }
}

pub(super) fn load_processed_invite_claim_result(
    store: &mut dyn crate::LocalRuntimeStore,
    invite: &StoredInviteAuthorityRecord,
) -> Result<Option<InviteClaimResult>, StoreError> {
    let provenance = store
        .load_authority_grant_provenance_records(&invite.space_id)?
        .into_iter()
        .find(|record| {
            record.source_kind == AuthorityGrantSourceKind::InviteClaim
                && record.source_record_id == invite.invite_id
        });
    let Some(provenance) = provenance else {
        return Ok(None);
    };
    let participant_id = provenance
        .minted_participant_id
        .clone()
        .or_else(|| invite.claimed_by_participant_id.clone())
        .ok_or(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        })?;
    let device_id = provenance
        .minted_device_id
        .clone()
        .or_else(|| invite.claimed_by_device_id.clone())
        .ok_or(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        })?;
    let authority = store.load_space_authority_record(&invite.space_id)?.ok_or(
        StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        },
    )?;
    let member = store
        .load_space_member_authority_record(&invite.space_id, &participant_id)?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        })?;
    let device = store
        .load_space_device_authority_records(&invite.space_id)?
        .into_iter()
        .find(|device| {
            device.device_id == device_id
                && device.participant_id == participant_id
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::epochs_match(
                    device.admitted_at_epoch,
                    provenance.accepted_epoch,
                )
        })
        .ok_or(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        })?;
    let device_key_package_matches = match invite.key_package_bytes.as_deref() {
        Some(key_package_bytes) => device.key_package_bytes == key_package_bytes,
        None => {
            let device_key_package_hash =
                facets_crypto::mls_key_package_sha256_hex(device.key_package_bytes.as_slice());
            invite
                .pruned_key_package_bytes_sha256
                .as_deref()
                .is_some_and(|hash| hash == device_key_package_hash.as_str())
        }
    };
    let approval_pin = store
        .load_trust_pin_history(
            &invite.inviter_binding.account_subject,
            &provenance.minted_account_subject,
        )?
        .into_iter()
        .find(|pin| provenance.trust_pin_entry_id.as_deref() == Some(pin.entry_id.as_str()))
        .ok_or(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        })?;
    if provenance.claim_authority_event_id.as_deref() != Some(invite.authority_event_id.as_str())
        || provenance.source_authority_event_id == invite.authority_event_id
        || provenance.authorized_by_participant_id != invite.inviter_binding.participant_id
        || provenance.authorized_by_device_id != invite.inviter_binding.device_id
        || invite.intended_recipient_binding.account_subject.as_deref()
            != Some(provenance.minted_account_subject.as_str())
        || provenance.minted_participant_id.as_deref() != Some(member.participant_id.as_str())
        || provenance.minted_device_id.as_deref() != Some(device.device_id.as_str())
        || provenance.trust_pin_entry_id.as_deref() != Some(approval_pin.entry_id.as_str())
        || provenance.trust_grade_at_approval.as_deref()
            != Some(trust_pin_source_grade(approval_pin.trust_source))
        || provenance.authority_generation_at_approval
            != Some(approval_pin.last_accepted_authority_generation)
        || member.participant_id != participant_id
        || member.account_subject.as_str() != provenance.minted_account_subject.as_str()
        || device.participant_id != member.participant_id
        || device.account_subject != member.account_subject
        || invite.claimed_by_device_binding_id.as_deref() != Some(device.device_binding_id.as_str())
        || invite.claimed_by_device_signing_public_key.as_deref()
            != Some(device.signing_public_key.as_slice())
        || !device_key_package_matches
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }

    Ok(Some(InviteClaimResult {
        invite: invite.clone(),
        authority: Some(authority),
        member: Some(member),
        device: Some(device),
        provenance: Some(provenance),
        welcome_bytes: Vec::new(),
        commit_bytes: Vec::new(),
    }))
}
