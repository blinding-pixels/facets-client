use super::invite_relay_package_upload_sql::terminalize_invite_envelope_uploads_in_transaction;
use crate::validation::required_text_is_invalid;
use rusqlite::{
    params, params_from_iter, types::Value, Connection, OptionalExtension, Transaction,
    TransactionBehavior,
};

use crate::{
    approval_binding_matches, bind_invite_canonical_payload, find_active_member_for_account,
    from_i64, invite_binding_matches, is_terminal_admission_state, is_terminal_invite_state,
    load_account_authority_binding_public_key_from_connection,
    load_account_authority_generation_from_connection, load_space_authority_record_from_connection,
    load_space_device_authority_records_from_connection,
    load_space_member_authority_records_from_connection, map_admission_terminal,
    map_invite_terminal, request_binding_matches, to_i64,
    validate_admin_issued_device_admission_approval, validate_admin_issued_invite_record,
    validate_admission_key_package_credential_chain, validate_authority_claim_epoch,
    validate_authority_grant_provenance_record, validate_device_admission_approval_record,
    validate_device_admission_request_record, validate_email_claim_binding, validate_invite_record,
    validate_loaded_approval_record, validate_loaded_claimed_invite_summary,
    validate_loaded_delivered_invite_relay_material, validate_loaded_invite_record,
    validate_loaded_request_record, validate_new_delivered_invite_relay_material,
    validate_new_invite_relay_package_upload, validate_new_openmls_key_package_state,
    validate_space_id, validate_space_snapshot_for_invite,
    validate_verified_delivered_invite_record, validate_verified_delivered_stored_invite_record,
    AdmissionKeyPackageCredentialValidation, AdmissionState, AuthorityActorBinding,
    AuthorityClaimEpochMode, AuthorityClaimEpochRejection, AuthorityClaimRequestedDevice,
    AuthorityGrantSourceKind, IntendedRecipientBinding, InviteAdmissionError, InviteClaimRequest,
    InviteClaimResult, InviteClaimTarget, InviteRelayPackageUploadKind, InviteState,
    InviterAuthorityBinding, NewAuthorityGrantProvenanceRecord, NewDeliveredInviteRelayMaterial,
    NewDeviceAdmissionApprovalRecord, NewDeviceAdmissionRequestRecord, NewInviteAuthorityRecord,
    NewInviteRelayPackageUpload, SpaceAuthorityState, SpaceMembershipState, StoreError,
    StoredAuthorityGrantProvenanceRecord, StoredClaimedInviteAuthoritySummary,
    StoredDeliveredInviteRelayMaterial, StoredDeviceAdmissionApprovalRecord,
    StoredDeviceAdmissionRequestRecord, StoredInviteAuthorityRecord, StoredSpaceCapabilitySnapshot,
    VerifiedDeliveredInviteAcceptanceIntent, VerifiedInviteMembershipActiveObservation,
    INVITE_MATERIAL_PRUNE_OUTCOME_MEMBERSHIP_ACTIVE,
};

#[derive(Clone, Copy)]
pub(crate) enum PendingInviteAuthorization {
    LocalAdmin,
    VerifiedDelivered,
    SiblingIssued,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum InviteClaimAuthorization {
    LocalSnapshot,
    VerifiedDelivered,
}

enum PreAdmittedResendResolution {
    Absent,
    Unresolved(StoredInviteAuthorityRecord),
    NoCurrentSeat,
}

pub(crate) fn save_invite_authority_record_to_connection(
    connection: &mut Connection,
    record: NewInviteAuthorityRecord,
) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_invite_authority_record_in_transaction(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn save_verified_delivered_invite_authority_record_to_connection(
    connection: &mut Connection,
    record: NewInviteAuthorityRecord,
) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_invite_authority_record_in_connection_with_authorization(
        &transaction,
        record,
        PendingInviteAuthorization::VerifiedDelivered,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn save_verified_delivered_invite_authority_record_with_relay_material_to_connection(
    connection: &mut Connection,
    record: NewInviteAuthorityRecord,
    material: NewDeliveredInviteRelayMaterial,
) -> Result<
    (
        StoredInviteAuthorityRecord,
        StoredDeliveredInviteRelayMaterial,
    ),
    InviteAdmissionError,
> {
    if record.invite_id != material.invite_id {
        return Err(InviteAdmissionError::InviteInvalid { cause: crate::InviteInvalidCause::SaveVerifiedDeliveredInviteAuthorityRecordWithRelayMaterialToConnectionRefusal1 });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored_invite = save_invite_authority_record_in_connection_with_authorization(
        &transaction,
        record,
        PendingInviteAuthorization::VerifiedDelivered,
    )?;
    let stored_material =
        save_delivered_invite_relay_material_in_connection(&transaction, material)
            .map_err(InviteAdmissionError::from)?;
    crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
        &transaction,
        &[crate::AccountCheck::MemberReturn],
    )
    .map_err(InviteAdmissionError::from)?;
    transaction.commit()?;
    Ok((stored_invite, stored_material))
}

pub const MEMBER_RETURN_REQUEST_ID_PREFIX: &str = "member-return-request:";
pub const DEVICE_ADMISSION_APPROVAL_ID_PREFIX: &str = "device-admission-approval:";

pub(super) fn save_invite_authority_record_in_transaction(
    connection: &Transaction<'_>,
    record: NewInviteAuthorityRecord,
) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
    save_invite_authority_record_in_connection_with_authorization(
        connection,
        record,
        PendingInviteAuthorization::LocalAdmin,
    )
}

pub(super) fn save_invite_authority_record_in_connection_with_authorization(
    connection: &Connection,
    mut record: NewInviteAuthorityRecord,
    pending_authorization: PendingInviteAuthorization,
) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
    validate_invite_record(&record)?;
    validate_claimed_invite_key_package_chain_in_connection(connection, &record)?;
    if let Some(existing) =
        load_invite_by_event_id_from_connection(connection, &record.authority_event_id)?
    {
        if existing.invite_id == record.invite_id && invite_matches(&existing, &record) {
            return Ok(existing);
        }
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlSaveInviteAuthorityRecordInConnectionWithAuthorizationCheckClock, prior_cause: None })?;
    let existing_by_id =
        load_invite_authority_record_from_connection(connection, &record.invite_id)?;
    if let Some(existing) = existing_by_id.as_ref() {
        if !invite_binding_matches(existing, &record) {
            return Err(if is_terminal_invite_state(existing.invite_state) {
                map_invite_terminal(existing.invite_state)
            } else {
                InviteAdmissionError::InviteInvalid { cause: crate::InviteInvalidCause::SaveInviteAuthorityRecordInConnectionWithAuthorizationRefusal1 }
            });
        }
        let active_claim_decline = active_claimed_invite_decline_matches(existing, &record);
        if is_terminal_invite_state(existing.invite_state)
            && !invite_matches(existing, &record)
            && !retained_declined_invite_matches(existing, &record)
            && !active_claim_decline
        {
            return Err(map_invite_terminal(existing.invite_state));
        }
        if retained_declined_invite_matches(existing, &record) {
            return Ok(existing.clone());
        }
        if existing.invite_state == InviteState::Pending
            && record.invite_state == InviteState::Pending
            && !invite_matches(existing, &record)
        {
            return Err(InviteAdmissionError::InviteInvalid { cause: crate::InviteInvalidCause::SaveInviteAuthorityRecordInConnectionWithAuthorizationRefusal2 });
        }
    }
    let mut supersede_pre_admitted = false;
    if record.invite_state == InviteState::Pending {
        match pending_authorization {
            PendingInviteAuthorization::LocalAdmin => {
                let snapshot =
                    load_space_capability_snapshot_in_connection(connection, &record.space_id)?
                        .ok_or(InviteAdmissionError::AdminAuthorityRequired {
                            cause: crate::InviteAdminAuthorityCause::Direct,
                        })?;
                validate_admin_issued_invite_record(&snapshot, &record)?;
                if existing_by_id.is_none() {
                    match classify_pre_admitted_resend(connection, &snapshot, &record, now)? {
                        PreAdmittedResendResolution::Absent => {}
                        PreAdmittedResendResolution::Unresolved(existing) => {
                            if existing.role != record.role {
                                return Err(InviteAdmissionError::InviteAlreadyPreAdmitted);
                            }
                            return Ok(existing);
                        }
                        PreAdmittedResendResolution::NoCurrentSeat => {
                            supersede_pre_admitted = true;
                        }
                    }
                }
            }
            PendingInviteAuthorization::VerifiedDelivered => {
                validate_verified_delivered_invite_record(&record)?;
            }
            PendingInviteAuthorization::SiblingIssued => {}
        }
    }
    if existing_by_id.is_none()
        && record.invite_state == InviteState::Pending
        && record.expires_at_unix_ms > now
    {
        let issued_at_unix_ms = signed_invite_issued_at_unix_ms(&record)?;
        if newer_matching_invite_exists_in_connection(connection, &record, issued_at_unix_ms)? {
            record.invite_state = InviteState::Superseded;
        } else {
            supersede_prior_invites_in_connection(
                connection,
                &record,
                now,
                issued_at_unix_ms,
                supersede_pre_admitted,
            )?;
        }
    }
    let previous_state = existing_by_id.as_ref().map(|stored| stored.invite_state);
    let created_at_unix_ms = existing_by_id.map_or(now, |stored| stored.created_at_unix_ms);
    let stored =
        write_invite_authority_row_in_connection(connection, record, created_at_unix_ms, now)?;
    super::invite_state_transition_sql::align_invite_admission_attention_in_connection(
        connection,
        &stored.invite_id,
        stored.invite_state,
        previous_state,
    )?;
    Ok(stored)
}

fn classify_pre_admitted_resend(
    connection: &Connection,
    snapshot: &StoredSpaceCapabilitySnapshot,
    candidate: &NewInviteAuthorityRecord,
    now_unix_ms: u64,
) -> Result<PreAdmittedResendResolution, InviteAdmissionError> {
    let Some(claim_handle) = candidate.intended_recipient_binding.claim_handle.as_deref() else {
        return Ok(PreAdmittedResendResolution::Absent);
    };
    let mut statement = connection.prepare(
        "SELECT invite_id
         FROM invite_authority
         WHERE invite_state = ?1
           AND expires_at_unix_ms > ?2
           AND space_id = ?3
           AND inviter_account_subject = ?4
           AND lower(trim(intended_recipient_claim_handle)) = lower(trim(?5))
         ORDER BY invite_id ASC",
    )?;
    let invite_ids = statement
        .query_map(
            params![
                InviteState::PreAdmitted.as_str(),
                to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlClassifyPreAdmittedResendWriteNowUnixMs)?,
                candidate.space_id.as_str(),
                candidate.inviter_binding.account_subject,
                claim_handle,
            ],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let pre_admitted = invite_ids
        .iter()
        .map(|invite_id| {
            load_invite_authority_record_from_connection(connection, invite_id)?.ok_or(
                StoreError::InvalidInviteAdmissionState {
                    cause: crate::StoreInviteAdmissionCause::Direct,
                },
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let recipient_account_subject = pre_admitted
        .iter()
        .find_map(|invite| invite.intended_recipient_binding.account_subject.as_deref())
        .or(candidate
            .intended_recipient_binding
            .account_subject
            .as_deref());
    let Some(recipient_account_subject) = recipient_account_subject else {
        return Ok(PreAdmittedResendResolution::Absent);
    };
    let mut active_members = snapshot.members.iter().filter(|member| {
        member.account_subject == recipient_account_subject
            && member.membership_state == SpaceMembershipState::Active
            && member.granted_at_epoch <= snapshot.authority.accepted_epoch
            && member
                .revoked_at_epoch
                .is_none_or(|revoked_at_epoch| snapshot.authority.accepted_epoch < revoked_at_epoch)
    });
    let Some(active_member) = active_members.next() else {
        return Ok(if !pre_admitted.is_empty() {
            PreAdmittedResendResolution::NoCurrentSeat
        } else {
            PreAdmittedResendResolution::Absent
        });
    };
    if active_members.next().is_some() {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ClassifyPreAdmittedResendRefusal1,
        });
    }
    let Some(existing) = pre_admitted.into_iter().find(|invite| {
        invite.claimed_by_participant_id.as_deref() == Some(active_member.participant_id.as_str())
    }) else {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ClassifyPreAdmittedResendRefusal2,
        });
    };
    if active_member.pre_admitted_until_unix_ms.is_none()
        || active_member.accepted_at_unix_ms.is_some()
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::ClassifyPreAdmittedResendRefusal3,
        });
    }
    Ok(PreAdmittedResendResolution::Unresolved(existing))
}

fn supersede_prior_invites_in_connection(
    connection: &Connection,
    replacement: &NewInviteAuthorityRecord,
    superseded_at_unix_ms: u64,
    replacement_issued_at_unix_ms: u64,
    supersede_pre_admitted: bool,
) -> Result<(), InviteAdmissionError> {
    let Some(claim_handle) = replacement
        .intended_recipient_binding
        .claim_handle
        .as_deref()
    else {
        return Ok(());
    };
    let transition = super::invite_state_transition_sql::InviteStateTransition::Supersede {
        include_pre_admitted: supersede_pre_admitted,
    };
    let superseded = connection
        .prepare(&format!(
            "SELECT invite_id FROM invite_authority
             WHERE invite_id <> ?1
               AND space_id = ?2
               AND inviter_account_subject = ?3
               AND lower(trim(intended_recipient_claim_handle)) = lower(trim(?4))
               AND (
                 expires_at_unix_ms - ?5 < ?6
                 OR (expires_at_unix_ms - ?5 = ?6 AND invite_id < ?1)
               )
               AND {}
             ORDER BY invite_id ASC",
            transition.source_condition()
        ))?
        .query_map(
            params![
                replacement.invite_id,
                replacement.space_id.as_str(),
                replacement.inviter_binding.account_subject,
                claim_handle,
                to_i64(crate::PENDING_EMAIL_INVITE_EXPIRY_MS, crate::StoreNumericField::InvitesInviteAdmissionSqlSupersedePriorInvitesInConnectionWriteValue)?,
                to_i64(replacement_issued_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSupersedePriorInvitesInConnectionWriteReplacementIssuedAtUnixMs)?,
            ],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let now = to_i64(superseded_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSupersedePriorInvitesInConnectionWriteSupersededAtUnixMs)?;
    for invite_id in superseded {
        super::invite_state_transition_sql::apply_invite_state_transition_in_connection(
            connection,
            &invite_id,
            super::invite_state_transition_sql::InviteStateTransition::Supersede {
                include_pre_admitted: supersede_pre_admitted,
            },
            now,
        )?;
    }
    Ok(())
}

fn newer_matching_invite_exists_in_connection(
    connection: &Connection,
    candidate: &NewInviteAuthorityRecord,
    candidate_issued_at_unix_ms: u64,
) -> Result<bool, InviteAdmissionError> {
    let Some(claim_handle) = candidate.intended_recipient_binding.claim_handle.as_deref() else {
        return Ok(false);
    };
    connection
        .query_row(
            "SELECT EXISTS(
               SELECT 1
               FROM invite_authority invite
               WHERE invite.space_id = ?1
                 AND invite.inviter_account_subject = ?2
                 AND lower(trim(invite.intended_recipient_claim_handle)) = lower(trim(?3))
                 AND (
                   invite.expires_at_unix_ms - ?4 > ?5
                   OR (invite.expires_at_unix_ms - ?4 = ?5 AND invite.invite_id > ?6)
                 )
             )",
            params![
                candidate.space_id.as_str(),
                candidate.inviter_binding.account_subject,
                claim_handle,
                to_i64(crate::PENDING_EMAIL_INVITE_EXPIRY_MS, crate::StoreNumericField::InvitesInviteAdmissionSqlNewerMatchingInviteExistsInConnectionWriteValue)?,
                to_i64(candidate_issued_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlNewerMatchingInviteExistsInConnectionWriteCandidateIssuedAtUnixMs)?,
                candidate.invite_id,
            ],
            |row| row.get(0),
        )
        .map_err(Into::into)
}

fn signed_invite_issued_at_unix_ms(
    invite: &NewInviteAuthorityRecord,
) -> Result<u64, InviteAdmissionError> {
    invite
        .expires_at_unix_ms
        .checked_sub(crate::PENDING_EMAIL_INVITE_EXPIRY_MS)
        .ok_or(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::SignedInviteIssuedAtUnixMsRefusal1,
        })
}

fn write_invite_authority_row_in_connection(
    connection: &Connection,
    record: NewInviteAuthorityRecord,
    created_at_unix_ms: u64,
    now_unix_ms: u64,
) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
    connection.execute(
        "INSERT INTO invite_authority (
            invite_id, space_id, invite_role, accepted_epoch, authority_event_id, canonical_payload_hash,
            invite_state, inviter_participant_id, inviter_device_id, inviter_device_binding_id,
            inviter_account_subject, actor_participant_id, actor_device_id,
            actor_device_binding_id, actor_account_subject, delegation_authority_event_id,
            intended_recipient_account_subject, intended_recipient_claim_handle,
            expires_at_unix_ms, claimed_at_unix_ms, claimed_by_participant_id, claimed_by_device_id,
            claimed_by_device_binding_id, claimed_by_device_signing_public_key, key_package_bytes,
            claimant_identity_assertion_bytes, expected_joiner_bootstrap_control_event_id,
            created_at_unix_ms, updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29)
        ON CONFLICT(invite_id) DO UPDATE SET
            space_id = excluded.space_id,
            invite_role = excluded.invite_role,
            accepted_epoch = excluded.accepted_epoch,
            authority_event_id = excluded.authority_event_id,
            canonical_payload_hash = excluded.canonical_payload_hash,
            invite_state = excluded.invite_state,
            inviter_participant_id = excluded.inviter_participant_id,
            inviter_device_id = excluded.inviter_device_id,
            inviter_device_binding_id = excluded.inviter_device_binding_id,
            inviter_account_subject = excluded.inviter_account_subject,
            actor_participant_id = excluded.actor_participant_id,
            actor_device_id = excluded.actor_device_id,
            actor_device_binding_id = excluded.actor_device_binding_id,
            actor_account_subject = excluded.actor_account_subject,
            delegation_authority_event_id = excluded.delegation_authority_event_id,
            intended_recipient_account_subject = excluded.intended_recipient_account_subject,
            intended_recipient_claim_handle = excluded.intended_recipient_claim_handle,
            expires_at_unix_ms = excluded.expires_at_unix_ms,
            claimed_at_unix_ms = excluded.claimed_at_unix_ms,
            claimed_by_participant_id = excluded.claimed_by_participant_id,
            claimed_by_device_id = excluded.claimed_by_device_id,
            claimed_by_device_binding_id = excluded.claimed_by_device_binding_id,
            claimed_by_device_signing_public_key = excluded.claimed_by_device_signing_public_key,
            key_package_bytes = excluded.key_package_bytes,
            claimant_identity_assertion_bytes = excluded.claimant_identity_assertion_bytes,
            expected_joiner_bootstrap_control_event_id = excluded.expected_joiner_bootstrap_control_event_id,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            record.invite_id,
            record.space_id.as_str(),
            record.role.as_str(),
            to_i64(record.accepted_epoch, crate::StoreNumericField::InvitesInviteAdmissionSqlWriteInviteAuthorityRowInConnectionWriteRecordAcceptedEpoch)?,
            record.authority_event_id,
            record.canonical_payload_hash,
            record.invite_state.as_str(),
            record.inviter_binding.participant_id,
            record.inviter_binding.device_id,
            record.inviter_binding.device_binding_id,
            record.inviter_binding.account_subject,
            record.actor_binding.participant_id,
            record.actor_binding.device_id,
            record.actor_binding.device_binding_id,
            record.actor_binding.account_subject,
            record.delegation_authority_event_id,
            record.intended_recipient_binding.account_subject,
            record.intended_recipient_binding.claim_handle,
            to_i64(record.expires_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlWriteInviteAuthorityRowInConnectionWriteRecordExpiresAtUnixMs)?,
            record.claimed_at_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlWriteInviteAuthorityRowInConnectionWriteValue)).transpose()?,
            record.claimed_by_participant_id,
            record.claimed_by_device_id,
            record.claimed_by_device_binding_id,
            record.claimed_by_device_signing_public_key,
            record.key_package_bytes,
            record.claimant_identity_assertion_bytes,
            record.expected_joiner_bootstrap_control_event_id,
            to_i64(created_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlWriteInviteAuthorityRowInConnectionWriteCreatedAtUnixMs)?,
            to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlWriteInviteAuthorityRowInConnectionWriteNowUnixMs)?,
        ],
    )?;
    load_invite_authority_record_from_connection(connection, &record.invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }
        .into(),
    )
}

fn save_delivered_invite_relay_material_in_connection(
    connection: &Connection,
    material: NewDeliveredInviteRelayMaterial,
) -> Result<StoredDeliveredInviteRelayMaterial, StoreError> {
    validate_new_delivered_invite_relay_material(&material)?;
    if let Some(existing) =
        load_delivered_invite_relay_material_from_connection(connection, &material.invite_id)?
    {
        if delivered_invite_relay_material_matches(&material, &existing) {
            return Ok(existing);
        }
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeliveredInviteRelayMaterialInConnectionCheckClock, prior_cause: None })?;
    let package_sha256 = facets_crypto::invite_package_sha256_hex(&material.package_bytes);
    connection.execute(
        r#"
        INSERT INTO delivered_invite_relay_material
          (invite_id, recipient_claim_handle, space_display_name, inviter_display_name,
           package_sha256, package_bytes, uploaded_at_unix_ms, consumed_at_unix_ms,
           materialized_at_unix_ms, updated_at_unix_ms, sealed_admission_welcome,
           pre_admitted)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9, ?10, ?11)
        "#,
        params![
            &material.invite_id,
            &material.recipient_claim_handle,
            &material.space_display_name,
            material.inviter_display_name.as_deref(),
            &package_sha256,
            &material.package_bytes,
            to_i64(material.uploaded_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeliveredInviteRelayMaterialInConnectionWriteMaterialUploadedAtUnixMs)?,
            material.consumed_at_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeliveredInviteRelayMaterialInConnectionWriteValue)).transpose()?,
            to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeliveredInviteRelayMaterialInConnectionWriteNow)?,
            material.sealed_admission_welcome.as_deref(),
            material.pre_admitted,
        ],
    )?;
    Ok(StoredDeliveredInviteRelayMaterial {
        invite_id: material.invite_id,
        recipient_claim_handle: material.recipient_claim_handle,
        space_display_name: material.space_display_name,
        inviter_display_name: material.inviter_display_name,
        package_sha256,
        package_bytes: material.package_bytes,
        sealed_admission_welcome: material.sealed_admission_welcome,
        pre_admitted: material.pre_admitted,
        uploaded_at_unix_ms: material.uploaded_at_unix_ms,
        consumed_at_unix_ms: material.consumed_at_unix_ms,
        admission_completed_at_unix_ms: None,
        materialized_at_unix_ms: now,
        updated_at_unix_ms: now,
    })
}

pub(crate) fn load_invite_authority_record_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Option<StoredInviteAuthorityRecord>, StoreError> {
    load_invite_admission_record_from_connection(
        connection,
        invite_id,
        "SELECT
                invite_id, space_id, invite_role, accepted_epoch, authority_event_id, canonical_payload_hash,
                invite_state, inviter_participant_id, inviter_device_id, inviter_device_binding_id,
                inviter_account_subject, actor_participant_id, actor_device_id,
                actor_device_binding_id, actor_account_subject, delegation_authority_event_id,
                intended_recipient_account_subject, intended_recipient_claim_handle,
                expires_at_unix_ms, claimed_at_unix_ms, claimed_by_participant_id,
                claimed_by_device_id, claimed_by_device_binding_id,
                claimed_by_device_signing_public_key, key_package_bytes,
                claimant_identity_assertion_bytes,
                expected_joiner_bootstrap_control_event_id,
                membership_active_observed_at_unix_ms, retained_material_prune_outcome,
                pruned_key_package_bytes_sha256,
                pruned_claimant_identity_assertion_bytes_sha256,
                created_at_unix_ms, updated_at_unix_ms
             FROM invite_authority WHERE invite_id = ?1",
        stored_invite_from_row,
    )
}

pub(crate) fn set_invite_expected_joiner_bootstrap_control_event_id_in_connection(
    connection: &mut Connection,
    invite_id: &str,
    expected_event_id: &str,
) -> Result<StoredInviteAuthorityRecord, StoreError> {
    if required_text_is_invalid(invite_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if !crate::invite_admission_validation::identifier_is_valid(expected_event_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing = load_invite_authority_record_from_connection(&transaction, invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    if !crate::invite_admission_validation::invite_state_carries_claim_material(
        existing.invite_state,
    ) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if let Some(existing_expected) = existing
        .expected_joiner_bootstrap_control_event_id
        .as_deref()
    {
        if existing_expected == expected_event_id {
            transaction.commit()?;
            return Ok(existing);
        }
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::InvitesInviteAdmissionSqlSetInviteExpectedJoinerBootstrapControlEventIdInConnectionCheckClock, prior_cause: None })?;
    let changed = transaction.execute(
        "UPDATE invite_authority
         SET expected_joiner_bootstrap_control_event_id = ?2,
             updated_at_unix_ms = ?3
         WHERE invite_id = ?1
           AND invite_state = ?4
           AND expected_joiner_bootstrap_control_event_id IS NULL",
        params![
            invite_id,
            expected_event_id,
            to_i64(
                now,
                crate::StoreNumericField::InvitesInviteAdmissionSqlSetInviteExpectedJoinerBootstrapControlEventIdInConnectionWriteNow
            )?,
            existing.invite_state.as_str(),
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let updated = load_invite_authority_record_from_connection(&transaction, invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    transaction.commit()?;
    Ok(updated)
}

pub(crate) fn load_expired_invite_authority_records_for_space_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    let invite_ids = connection
        .prepare(
            &format!(
                "SELECT invite.invite_id
                 FROM invite_authority AS invite
                 WHERE invite.space_id = ?1
                   AND invite.invite_state IN (?2, ?3)
                   AND invite.expires_at_unix_ms <= ?4
                   AND NOT ({awaits_first_contact})
                 ORDER BY invite.expires_at_unix_ms ASC, invite.invite_id ASC",
                awaits_first_contact = super::invite_relay_package_upload_sql::INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL,
            ),
        )?
        .query_map(
            params![
                space_id.as_str(),
                InviteState::PreAdmitted.as_str(),
                InviteState::Pending.as_str(),
                to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlLoadExpiredInviteAuthorityRecordsForSpaceFromConnectionWriteNowUnixMs)?,
            ],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    for invite_id in invite_ids {
        rows.push(
            load_invite_authority_record_from_connection(connection, &invite_id)?.ok_or(
                StoreError::InvalidInviteAdmissionState {
                    cause: crate::StoreInviteAdmissionCause::Direct,
                },
            )?,
        );
    }
    Ok(rows)
}

pub(crate) fn revert_pre_admitted_invite_to_issued_in_connection(
    connection: &mut Connection,
    record: NewInviteAuthorityRecord,
) -> Result<Option<StoredInviteAuthorityRecord>, InviteAdmissionError> {
    if record.invite_state != InviteState::Pending {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::RevertPreAdmittedInviteToIssuedInConnectionRefusal1,
        });
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::from)?;
    let existing = load_invite_authority_record_from_connection(&transaction, &record.invite_id)?;
    let Some(existing) = existing else {
        return Err(InviteAdmissionError::InviteRequired);
    };
    if existing.invite_state != InviteState::PreAdmitted {
        transaction.commit().map_err(StoreError::from)?;
        return Ok(None);
    }
    if !invite_binding_matches(&existing, &record) {
        return Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::RevertPreAdmittedInviteToIssuedInConnectionRefusal2,
        });
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::InvitesInviteAdmissionSqlRevertPreAdmittedInviteToIssuedInConnectionCheckClock, prior_cause: None })?;
    let reverted = write_invite_authority_row_in_connection(
        &transaction,
        record,
        existing.created_at_unix_ms,
        now,
    )?;
    super::invite_state_transition_sql::align_invite_admission_attention_in_connection(
        &transaction,
        &reverted.invite_id,
        reverted.invite_state,
        Some(existing.invite_state),
    )?;
    transaction.commit().map_err(StoreError::from)?;
    Ok(Some(reverted))
}

pub(crate) fn settle_pre_admitted_invite_as_claimed_for_participant_in_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    now_unix_ms: u64,
) -> Result<Option<String>, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let settled = settle_pre_admitted_invite_as_claimed_for_participant_in_transaction(
        &transaction,
        space_id,
        participant_id,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(settled)
}

pub(crate) fn settle_pre_admitted_invite_as_claimed_for_participant_in_transaction(
    connection: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    now_unix_ms: u64,
) -> Result<Option<String>, StoreError> {
    crate::validate_space_id(space_id)?;
    crate::reject_admission_to_closed_space(connection, Some(space_id), None)?;
    crate::validate_participant_id(participant_id)?;
    let invite_id = connection
        .query_row(
            "SELECT invite_id
               FROM invite_authority
              WHERE space_id = ?1
                AND claimed_by_participant_id = ?2
                AND invite_state = ?3
                AND expires_at_unix_ms > ?4
              ORDER BY invite_id ASC
              LIMIT 1",
            params![
                space_id.as_str(),
                participant_id,
                InviteState::PreAdmitted.as_str(),
                to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSettlePreAdmittedInviteAsClaimedForParticipantInTransactionWriteNowUnixMs)?,
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(invite_id) = invite_id else {
        return Ok(None);
    };
    super::invite_state_transition_sql::apply_invite_state_transition_in_connection(
        connection,
        &invite_id,
        super::invite_state_transition_sql::InviteStateTransition::SettlePreAdmittedAsClaimed,
        to_i64(
            now_unix_ms,
            crate::StoreNumericField::InvitesInviteAdmissionSqlSettlePreAdmittedInviteAsClaimedForParticipantInTransactionWriteNowUnixMsStep2
        )?,
    )?
    .ok_or(StoreError::InvalidInviteAdmissionState { cause: crate::StoreInviteAdmissionCause::Direct })?;
    Ok(Some(invite_id))
}

pub(crate) fn expire_invite_authority_record_in_connection(
    connection: &mut Connection,
    invite_id: &str,
    now_unix_ms: u64,
) -> Result<StoredInviteAuthorityRecord, StoreError> {
    if required_text_is_invalid(invite_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing = load_invite_authority_record_from_connection(&transaction, invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    if existing.invite_state == InviteState::Expired {
        transaction.commit()?;
        return Ok(existing);
    }
    if !matches!(
        existing.invite_state,
        InviteState::Pending | InviteState::PreAdmitted
    ) || existing.expires_at_unix_ms > now_unix_ms
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    super::invite_state_transition_sql::apply_invite_state_transition_in_connection(
        &transaction,
        invite_id,
        super::invite_state_transition_sql::InviteStateTransition::Expire,
        to_i64(
            now_unix_ms,
            crate::StoreNumericField::InvitesInviteAdmissionSqlExpireInviteAuthorityRecordInConnectionWriteNowUnixMs
        )?,
    )?
    .ok_or(StoreError::InvalidInviteAdmissionState { cause: crate::StoreInviteAdmissionCause::Direct })?;
    let updated = load_invite_authority_record_from_connection(&transaction, invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    transaction.commit()?;
    Ok(updated)
}

fn load_invite_admission_record_from_connection<T>(
    connection: &Connection,
    id: &str,
    sql: &'static str,
    map_row: impl Fn(&rusqlite::Row<'_>) -> Result<T, StoreError>,
) -> Result<Option<T>, StoreError> {
    if required_text_is_invalid(id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    connection
        .query_row(sql, params![id], |row| Ok(map_row(row)))
        .optional()?
        .transpose()
}

pub(crate) fn load_delivered_invite_relay_material_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Option<StoredDeliveredInviteRelayMaterial>, StoreError> {
    load_invite_admission_record_from_connection(
        connection,
        invite_id,
        r#"
            SELECT invite_id, recipient_claim_handle, space_display_name, inviter_display_name,
                   package_sha256, package_bytes, uploaded_at_unix_ms, consumed_at_unix_ms,
                   materialized_at_unix_ms, updated_at_unix_ms, sealed_admission_welcome,
                   admission_completed_at_unix_ms, pre_admitted
            FROM delivered_invite_relay_material
            WHERE invite_id = ?1
            "#,
        stored_delivered_invite_relay_material_from_row,
    )
}

fn stored_delivered_invite_relay_material_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredDeliveredInviteRelayMaterial, StoreError> {
    validate_loaded_delivered_invite_relay_material(StoredDeliveredInviteRelayMaterial {
        invite_id: row.get("invite_id")?,
        recipient_claim_handle: row.get("recipient_claim_handle")?,
        space_display_name: row.get("space_display_name")?,
        inviter_display_name: row.get("inviter_display_name")?,
        package_sha256: row.get("package_sha256")?,
        package_bytes: row.get("package_bytes")?,
        sealed_admission_welcome: row.get("sealed_admission_welcome")?,
        pre_admitted: row.get("pre_admitted")?,
        uploaded_at_unix_ms: from_i64(row.get("uploaded_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredDeliveredInviteRelayMaterialFromRowReadUploadedAtUnixMs)?,
        consumed_at_unix_ms: row
            .get::<_, Option<i64>>("consumed_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredDeliveredInviteRelayMaterialFromRowReadValue))
            .transpose()?,
        admission_completed_at_unix_ms: row
            .get::<_, Option<i64>>("admission_completed_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredDeliveredInviteRelayMaterialFromRowReadValueStep2))
            .transpose()?,
        materialized_at_unix_ms: from_i64(row.get("materialized_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredDeliveredInviteRelayMaterialFromRowReadMaterializedAtUnixMs)?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredDeliveredInviteRelayMaterialFromRowReadUpdatedAtUnixMs)?,
    })
}

pub(crate) fn mark_delivered_invite_relay_material_consumed_in_connection(
    connection: &mut Connection,
    invite_id: &str,
    consumed_at_unix_ms: u64,
) -> Result<(), StoreError> {
    if required_text_is_invalid(invite_id) || consumed_at_unix_ms == 0 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlMarkDeliveredInviteRelayMaterialConsumedInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE delivered_invite_relay_material
        SET consumed_at_unix_ms = COALESCE(consumed_at_unix_ms, ?2),
            updated_at_unix_ms = ?3
        WHERE invite_id = ?1
        "#,
        params![invite_id, to_i64(consumed_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlMarkDeliveredInviteRelayMaterialConsumedInConnectionWriteConsumedAtUnixMs)?, to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlMarkDeliveredInviteRelayMaterialConsumedInConnectionWriteNow)?],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn mark_delivered_invite_relay_material_admission_completed_in_connection(
    connection: &mut Connection,
    invite_id: &str,
    completed_at_unix_ms: u64,
) -> Result<(), StoreError> {
    if required_text_is_invalid(invite_id) || completed_at_unix_ms == 0 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlMarkDeliveredInviteRelayMaterialAdmissionCompletedInConnectionCheckClock, prior_cause: None })?;
    let changed = connection.execute(
        r#"
        UPDATE delivered_invite_relay_material
        SET consumed_at_unix_ms = COALESCE(consumed_at_unix_ms, ?2),
            admission_completed_at_unix_ms = COALESCE(admission_completed_at_unix_ms, ?2),
            updated_at_unix_ms = ?3
        WHERE invite_id = ?1
        "#,
        params![invite_id, to_i64(completed_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlMarkDeliveredInviteRelayMaterialAdmissionCompletedInConnectionWriteCompletedAtUnixMs)?, to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlMarkDeliveredInviteRelayMaterialAdmissionCompletedInConnectionWriteNow)?],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn attach_sealed_admission_welcome_to_delivered_material_in_connection(
    connection: &mut Connection,
    invite_id: &str,
    sealed_admission_welcome: &[u8],
) -> Result<bool, StoreError> {
    if required_text_is_invalid(invite_id) || sealed_admission_welcome.is_empty() {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlAttachSealedAdmissionWelcomeToDeliveredMaterialInConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let attached = transaction.execute(
        r#"
        UPDATE delivered_invite_relay_material
        SET sealed_admission_welcome = ?2,
            updated_at_unix_ms = ?3
        WHERE invite_id = ?1
          AND sealed_admission_welcome IS NULL
        "#,
        params![invite_id, sealed_admission_welcome, to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlAttachSealedAdmissionWelcomeToDeliveredMaterialInConnectionWriteNow)?],
    )?;
    if !matches!(
        load_delivered_invite_relay_material_from_connection(&transaction, invite_id)?,
        Some(material) if material.sealed_admission_welcome.as_deref() == Some(sealed_admission_welcome)
    ) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if attached == 1 {
        crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
            &transaction,
            &[crate::AccountCheck::MemberReturn],
        )?;
    }
    transaction.commit()?;
    Ok(attached == 1)
}

pub(crate) fn release_delivered_invite_pre_admission_in_connection(
    connection: &mut Connection,
    invite_id: &str,
) -> Result<bool, StoreError> {
    if required_text_is_invalid(invite_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let released = connection.execute(
        r#"
        UPDATE delivered_invite_relay_material
        SET pre_admitted = 0
        WHERE invite_id = ?1
          AND pre_admitted = 1
          AND sealed_admission_welcome IS NULL
        "#,
        params![invite_id],
    )?;
    Ok(released == 1)
}

fn load_invite_by_event_id_from_connection(
    connection: &Connection,
    authority_event_id: &str,
) -> Result<Option<StoredInviteAuthorityRecord>, StoreError> {
    let invite_id = connection
        .query_row(
            "SELECT invite_id FROM invite_authority WHERE authority_event_id = ?1",
            params![authority_event_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    match invite_id {
        Some(invite_id) => load_invite_authority_record_from_connection(connection, &invite_id),
        None => Ok(None),
    }
}

pub(crate) fn load_pending_invite_authority_records_for_claim_handles_from_connection(
    connection: &Connection,
    claim_handles: &[String],
) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
    let normalized_handles = claim_handles
        .iter()
        .map(|claim_handle| {
            crate::normalize_optional_claim_handle(Some(claim_handle.as_str()))
                .map(|value| value.expect("claim handle normalization should preserve Some"))
        })
        .collect::<Result<std::collections::BTreeSet<_>, _>>()
        .map_err(|error| StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::PendingClaimHandles(Box::new(error)),
        })?;
    if normalized_handles.is_empty() {
        return Ok(Vec::new());
    }

    let now = to_i64(
        facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::InvitesInviteAdmissionSqlLoadPendingInviteAuthorityRecordsForClaimHandlesFromConnectionCheckClock, prior_cause: None })?,
        crate::StoreNumericField::InvitesInviteAdmissionSqlLoadPendingInviteAuthorityRecordsForClaimHandlesFromConnectionWriteValue,
    )?;
    let placeholders = std::iter::repeat_n("?", normalized_handles.len())
        .collect::<Vec<_>>()
        .join(", ");
    let mut query_params = vec![
        Value::Text(InviteState::Pending.as_str().to_string()),
        Value::Integer(now),
    ];
    query_params.extend(normalized_handles.iter().cloned().map(Value::Text));
    let invite_ids = connection
        .prepare(&format!(
            "SELECT invite_id
             FROM invite_authority
             WHERE invite_state = ?1
               AND expires_at_unix_ms > ?2
               AND intended_recipient_claim_handle IS NOT NULL
               AND lower(trim(intended_recipient_claim_handle)) IN ({placeholders})
             ORDER BY updated_at_unix_ms ASC, invite_id ASC",
        ))?
        .query_map(params_from_iter(query_params), |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    for invite_id in invite_ids {
        let invite = load_invite_authority_record_from_connection(connection, &invite_id)?.ok_or(
            StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            },
        )?;
        if invite
            .intended_recipient_binding
            .claim_handle
            .as_deref()
            .is_some_and(|claim_handle| {
                crate::normalize_optional_claim_handle(Some(claim_handle)).is_ok_and(
                    |claim_handle| {
                        claim_handle
                            .is_some_and(|claim_handle| normalized_handles.contains(&claim_handle))
                    },
                )
            })
        {
            rows.push(invite);
        }
    }
    Ok(rows)
}

pub(crate) fn load_pending_delivered_invite_authority_records_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
    let now_unix_ms = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlLoadPendingDeliveredInviteAuthorityRecordsFromConnectionCheckClock, prior_cause: None })?;
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::InvitesInviteAdmissionSqlLoadPendingDeliveredInviteAuthorityRecordsFromConnectionWriteNowUnixMs,
    )?;
    let invite_ids = connection
        .prepare(
            "SELECT invite.invite_id
             FROM invite_authority invite
             JOIN delivered_invite_relay_material material
               ON material.invite_id = invite.invite_id
             WHERE invite.invite_state = ?1
               AND invite.expires_at_unix_ms > ?2
             ORDER BY material.materialized_at_unix_ms ASC, invite.invite_id ASC",
        )?
        .query_map(params![InviteState::Pending.as_str(), now], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    for invite_id in invite_ids {
        let invite = load_invite_authority_record_from_connection(connection, &invite_id)?.ok_or(
            StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            },
        )?;
        if invite.invite_state == InviteState::Pending && invite.expires_at_unix_ms > now_unix_ms {
            rows.push(invite);
        }
    }
    Ok(rows)
}

pub(crate) fn load_open_invite_authority_records_for_space_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
    validate_space_id(space_id)?;
    let invite_ids = connection
        .prepare(
            &format!(
                "SELECT invite.invite_id
                 FROM invite_authority AS invite
                 WHERE invite.space_id = ?1
                   AND {cancellable}
                   AND (invite.invite_state <> ?2
                        OR invite.expires_at_unix_ms > ?3
                        OR ({awaits_first_contact}))
                 ORDER BY invite.expires_at_unix_ms ASC, invite.invite_id ASC",
                cancellable = super::invite_state_transition_sql::cancellable_invite_sql("invite"),
                awaits_first_contact = super::invite_relay_package_upload_sql::INVITE_AWAITING_FIRST_CONTACT_PREDICATE_SQL,
            ),
        )?
        .query_map(
            params![
                space_id.as_str(),
                InviteState::Pending.as_str(),
                to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlLoadPendingInviteAuthorityRecordsForSpaceFromConnectionWriteNowUnixMs)?
            ],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    for invite_id in invite_ids {
        rows.push(
            load_invite_authority_record_from_connection(connection, &invite_id)?.ok_or(
                StoreError::InvalidInviteAdmissionState {
                    cause: crate::StoreInviteAdmissionCause::Direct,
                },
            )?,
        );
    }
    Ok(rows)
}

pub(crate) fn defer_invite_admission_in_connection(
    connection: &Connection,
    invite_id: &str,
    attention_unix_ms: Option<u64>,
    wait_kind: Option<&str>,
    wait_reason: Option<&str>,
) -> Result<(), StoreError> {
    validate_required_id(invite_id)?;
    if attention_unix_ms.is_none() == wait_kind.is_none() {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    connection.execute(
        "UPDATE invite_authority
            SET admission_attention_unix_ms = ?2,
                admission_wait_kind = ?3,
                admission_wait_reason = ?4,
                admission_attempt_count = admission_attempt_count + (?2 IS NOT NULL)
          WHERE invite_id = ?1
            AND invite_state IN ('claimed', 'pre-admitted', 'pending')",
        params![
            invite_id,
            attention_unix_ms
                .map(|attention| to_i64(
                    attention,
                    crate::StoreNumericField::InvitesInviteAdmissionSqlDeferInviteAdmissionInConnectionWriteAttention,
                ))
                .transpose()?,
            wait_kind,
            wait_reason,
        ],
    )?;
    Ok(())
}

pub(crate) fn mark_space_invite_admissions_due_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    connection.execute(
        "UPDATE invite_authority
            SET admission_attention_unix_ms = ?2,
                admission_wait_kind = NULL
          WHERE space_id = ?1
            AND invite_state IN ('claimed', 'pre-admitted')",
        params![
            space_id.as_str(),
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::InvitesInviteAdmissionSqlMarkSpaceInviteAdmissionsDueInConnectionWriteNow,
            )?,
        ],
    )?;
    Ok(())
}

pub(crate) fn settle_invite_admission_in_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<(), StoreError> {
    validate_required_id(invite_id)?;
    connection.execute(
        "UPDATE invite_authority
            SET admission_attention_unix_ms = NULL,
                admission_wait_kind = NULL,
                admission_wait_reason = NULL,
                admission_attempt_count = 0
          WHERE invite_id = ?1",
        params![invite_id],
    )?;
    Ok(())
}

pub(crate) fn release_seat_waiting_admissions_in_connection(
    connection: &Connection,
    space_id: Option<&facets_sync::SpaceId>,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    if let Some(space_id) = space_id {
        validate_space_id(space_id)?;
    }
    connection.execute(
        "UPDATE invite_authority
            SET admission_attention_unix_ms = ?2
          WHERE admission_wait_kind = 'data'
            AND admission_wait_reason IS NOT NULL
            AND admission_attention_unix_ms IS NULL
            AND invite_state IN ('claimed', 'pre-admitted', 'pending')
            AND (?1 IS NULL OR space_id = ?1)",
        params![
            space_id.map(facets_sync::SpaceId::as_str),
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::InvitesInviteAdmissionSqlReleaseSeatWaitingAdmissionsInConnectionWriteNow,
            )?,
        ],
    )?;
    Ok(())
}

pub(crate) fn load_invite_admission_seat_waits_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<(String, u64)>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        "SELECT admission_wait_reason, updated_at_unix_ms FROM invite_authority
          WHERE space_id = ?1
            AND admission_wait_kind = 'data'
            AND admission_wait_reason IS NOT NULL
            AND invite_state IN ('claimed', 'pre-admitted')",
    )?;
    let rows = statement.query_map(params![space_id.as_str()], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

pub(crate) fn load_invite_admission_attempt_count_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Option<u64>, StoreError> {
    validate_required_id(invite_id)?;
    Ok(connection
        .query_row(
            "SELECT admission_attempt_count FROM invite_authority WHERE invite_id = ?1",
            params![invite_id],
            |row| row.get::<_, u64>(0),
        )
        .optional()?)
}

pub(crate) fn load_invite_ids_due_for_admission_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Vec<String>, StoreError> {
    validate_space_id(space_id)?;
    let mut statement = connection.prepare(&format!(
        "SELECT invite.invite_id FROM invite_authority AS invite
          WHERE invite.space_id = ?1
            AND ({due} <= ?2 OR {checked})
          ORDER BY invite.admission_attention_unix_ms ASC, invite.invite_id ASC",
        due = crate::sync::invite_admission_due_at("invite", "?2", "0"),
        checked = crate::sync::invite_admission_checked_each_pass("invite"),
    ))?;
    let rows = statement.query_map(
        params![
            space_id.as_str(),
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::InvitesInviteAdmissionSqlLoadInviteIdsDueForAdmissionFromConnectionWriteNow,
            )?
        ],
        |row| row.get::<_, String>(0),
    )?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

pub(crate) fn load_invite_id_claimed_by_participant_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
) -> Result<Option<String>, StoreError> {
    validate_space_id(space_id)?;
    crate::validate_participant_id(participant_id)?;
    Ok(connection
        .query_row(
            "SELECT invite_id
               FROM invite_authority
              WHERE space_id = ?1
                AND claimed_by_participant_id = ?2
                AND invite_state IN (?3, ?4)
              ORDER BY updated_at_unix_ms DESC, invite_id ASC
              LIMIT 1",
            params![
                space_id.as_str(),
                participant_id,
                InviteState::Claimed.as_str(),
                InviteState::PreAdmitted.as_str(),
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()?)
}

pub(crate) fn load_invite_authority_records_awaiting_claim_for_inviter_account_from_connection(
    connection: &Connection,
    inviter_account_subject: &str,
) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
    crate::validate_account_subject(inviter_account_subject)?;
    let now = to_i64(facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlLoadInviteAuthorityRecordsAwaitingClaimForInviterAccountFromConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::InvitesInviteAdmissionSqlLoadInviteAuthorityRecordsAwaitingClaimForInviterAccountFromConnectionWriteValue)?;
    let invite_ids = connection
        .prepare(
            "SELECT invite_id
             FROM invite_authority
             WHERE invite_state = ?1
               AND expires_at_unix_ms > ?2
               AND inviter_account_subject = ?3
             ORDER BY updated_at_unix_ms ASC, invite_id ASC",
        )?
        .query_map(
            params![InviteState::Pending.as_str(), now, inviter_account_subject],
            |row| row.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    for invite_id in invite_ids {
        let invite = load_invite_authority_record_from_connection(connection, &invite_id)?.ok_or(
            StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            },
        )?;
        if invite.invite_state == InviteState::Pending
            && invite.inviter_binding.account_subject == inviter_account_subject
        {
            rows.push(invite);
        }
    }
    Ok(rows)
}

pub(crate) fn load_issued_invite_authority_records_from_connection(
    connection: &Connection,
    inviter_account_subject: &str,
    expires_after_unix_ms: u64,
) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
    crate::validate_account_subject(inviter_account_subject)?;
    let expires_after = to_i64(
        expires_after_unix_ms,
        crate::StoreNumericField::InvitesInviteAdmissionSqlLoadIssuedInviteAuthorityRecordsFromConnectionWriteExpiresAfterUnixMs,
    )?;
    let invite_ids = connection
        .prepare(
            "SELECT invite_id
             FROM invite_authority
             WHERE inviter_account_subject = ?1
               AND expires_at_unix_ms > ?2
             ORDER BY invite_id ASC",
        )?
        .query_map(params![inviter_account_subject, expires_after], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    invite_ids
        .iter()
        .map(|invite_id| {
            load_invite_authority_record_from_connection(connection, invite_id)?.ok_or(
                StoreError::InvalidInviteAdmissionState {
                    cause: crate::StoreInviteAdmissionCause::Direct,
                },
            )
        })
        .collect()
}

pub(crate) fn load_claimed_invite_authority_summaries_for_recipient_account_from_connection(
    connection: &Connection,
    recipient_account_subject: &str,
) -> Result<Vec<StoredClaimedInviteAuthoritySummary>, StoreError> {
    load_claimed_invite_authority_summaries_by_account_from_connection(
        connection,
        "intended_recipient_account_subject",
        recipient_account_subject,
    )
}

pub(crate) fn load_claimed_invite_authority_summaries_for_inviter_account_from_connection(
    connection: &Connection,
    inviter_account_subject: &str,
) -> Result<Vec<StoredClaimedInviteAuthoritySummary>, StoreError> {
    load_claimed_invite_authority_summaries_by_account_from_connection(
        connection,
        "inviter_account_subject",
        inviter_account_subject,
    )
}

pub(crate) fn prune_invite_after_membership_active_in_connection(
    connection: &mut Connection,
    observation: &VerifiedInviteMembershipActiveObservation,
) -> Result<StoredInviteAuthorityRecord, StoreError> {
    let invite_id = observation.invite_id();
    let observed_at_unix_ms = observation.observed_at_unix_ms();
    if required_text_is_invalid(invite_id) || observed_at_unix_ms == 0 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing = load_invite_authority_record_from_connection(&transaction, invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    if !crate::invite_admission_validation::invite_state_carries_claim_material(
        existing.invite_state,
    ) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    if existing.membership_active_observed_at_unix_ms.is_some() {
        transaction.commit()?;
        return Ok(existing);
    }
    prune_invite_retained_material_in_transaction(&transaction, &existing, observed_at_unix_ms)?;
    let pruned = load_invite_authority_record_from_connection(&transaction, invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    transaction.commit()?;
    Ok(pruned)
}

fn prune_invite_retained_material_in_transaction(
    transaction: &Transaction<'_>,
    existing: &StoredInviteAuthorityRecord,
    observed_at_unix_ms: u64,
) -> Result<(), StoreError> {
    let key_package_hash = existing
        .key_package_bytes
        .as_deref()
        .map(facets_crypto::mls_key_package_sha256_hex)
        .ok_or(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        })?;
    let assertion_hash = existing
        .claimant_identity_assertion_bytes
        .as_deref()
        .map(facets_crypto::identity_assertion_sha256_hex);
    let changed = transaction.execute(
        "UPDATE invite_authority
         SET key_package_bytes = NULL,
             claimant_identity_assertion_bytes = NULL,
             membership_active_observed_at_unix_ms = ?2,
             retained_material_prune_outcome = ?3,
             pruned_key_package_bytes_sha256 = ?4,
             pruned_claimant_identity_assertion_bytes_sha256 = ?5,
             updated_at_unix_ms = ?6
         WHERE invite_id = ?1",
        params![
            existing.invite_id,
            to_i64(observed_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlPruneInviteRetainedMaterialInTransactionWriteObservedAtUnixMs)?,
            INVITE_MATERIAL_PRUNE_OUTCOME_MEMBERSHIP_ACTIVE,
            key_package_hash,
            assertion_hash,
            to_i64(facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlPruneInviteRetainedMaterialInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::InvitesInviteAdmissionSqlPruneInviteRetainedMaterialInTransactionWriteValue)?,
        ],
    )?;
    if changed != 1 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(())
}

fn load_claimed_invite_authority_summaries_by_account_from_connection(
    connection: &Connection,
    account_column: &str,
    account_subject: &str,
) -> Result<Vec<StoredClaimedInviteAuthoritySummary>, StoreError> {
    if !matches!(
        account_column,
        "intended_recipient_account_subject" | "inviter_account_subject"
    ) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    crate::validate_account_subject(account_subject)?;
    connection
        .prepare(&format!(
            "SELECT invite_id,
                    space_id,
                    invite_role,
                    accepted_epoch,
                    invite_state,
                    inviter_participant_id,
                    inviter_device_id,
                    inviter_device_binding_id,
                    inviter_account_subject,
                    intended_recipient_account_subject,
                    intended_recipient_claim_handle,
                    expected_joiner_bootstrap_control_event_id,
                    expires_at_unix_ms,
                    claimed_at_unix_ms,
                    claimed_by_participant_id,
                    claimed_by_device_id,
                    claimed_by_device_binding_id,
                    updated_at_unix_ms
             FROM invite_authority
             WHERE invite_state IN (?1, ?2)
               AND {account_column} = ?3
             ORDER BY updated_at_unix_ms ASC, invite_id ASC",
        ))?
        .query_map(
            params![
                InviteState::Claimed.as_str(),
                InviteState::PreAdmitted.as_str(),
                account_subject
            ],
            |row| Ok(stored_claimed_invite_summary_from_row(row)),
        )?
        .map(|row| row?)
        .collect()
}

fn stored_claimed_invite_summary_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredClaimedInviteAuthoritySummary, StoreError> {
    let accepted_epoch = from_i64(
        row.get("accepted_epoch")?,
        crate::StoreNumericField::InvitesInviteAdmissionSqlStoredClaimedInviteSummaryFromRowReadAcceptedEpoch,
    )?;
    let invite_state = InviteState::from_str(&row.get::<_, String>("invite_state")?)?;
    if !crate::invite_admission_validation::invite_state_carries_claim_material(invite_state) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let space_id: facets_sync::SpaceId = row.get::<_, String>("space_id").map(Into::into)?;
    validate_loaded_claimed_invite_summary(StoredClaimedInviteAuthoritySummary {
        invite_id: row.get("invite_id")?,
        space_id: space_id.clone(),
        role: crate::space_role_from_str(&row.get::<_, String>("invite_role")?)?,
        accepted_epoch,
        invite_state,
        inviter_binding: InviterAuthorityBinding {
            space_id,
            participant_id: row.get("inviter_participant_id")?,
            device_id: row.get("inviter_device_id")?,
            device_binding_id: row.get("inviter_device_binding_id")?,
            account_subject: row.get("inviter_account_subject")?,
            accepted_epoch,
        },
        intended_recipient_binding: IntendedRecipientBinding {
            account_subject: row.get("intended_recipient_account_subject")?,
            claim_handle: row.get("intended_recipient_claim_handle")?,
        },
        expected_joiner_bootstrap_control_event_id: row
            .get("expected_joiner_bootstrap_control_event_id")?,
        expires_at_unix_ms: from_i64(row.get("expires_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredClaimedInviteSummaryFromRowReadExpiresAtUnixMs)?,
        claimed_at_unix_ms: row
            .get::<_, Option<i64>>("claimed_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredClaimedInviteSummaryFromRowReadValue))
            .transpose()?,
        claimed_by_participant_id: row.get("claimed_by_participant_id")?,
        claimed_by_device_id: row.get("claimed_by_device_id")?,
        claimed_by_device_binding_id: row.get("claimed_by_device_binding_id")?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredClaimedInviteSummaryFromRowReadUpdatedAtUnixMs)?,
    })
}

pub(crate) fn save_device_admission_request_record_to_connection(
    connection: &mut Connection,
    record: NewDeviceAdmissionRequestRecord,
) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_device_admission_request_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn save_device_admission_request_record_in_connection(
    connection: &Connection,
    record: NewDeviceAdmissionRequestRecord,
) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
    validate_device_admission_request_record(&record)?;
    validate_device_admission_request_key_package_chain_in_connection(connection, &record)?;
    save_validated_device_admission_request_record_in_connection(connection, record)
}

pub(crate) fn save_peer_member_return_request_record_to_connection(
    connection: &mut Connection,
    owner_account_subject: &str,
    record: NewDeviceAdmissionRequestRecord,
) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_device_admission_request_record(&record)?;
    validate_peer_member_return_request_key_package_chain_in_connection(
        &transaction,
        owner_account_subject,
        &record,
    )?;
    let stored =
        save_validated_device_admission_request_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

fn validate_peer_member_return_request_key_package_chain_in_connection(
    connection: &Connection,
    owner_account_subject: &str,
    record: &NewDeviceAdmissionRequestRecord,
) -> Result<(), InviteAdmissionError> {
    if !record
        .request_id
        .starts_with(MEMBER_RETURN_REQUEST_ID_PREFIX)
        || record.requesting_account_subject == owner_account_subject
    {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    let snapshot = load_space_capability_snapshot_in_connection(connection, &record.space_id)?
        .ok_or(InviteAdmissionError::DeviceAdmissionDenied)?;
    if snapshot.authority.authority_state != SpaceAuthorityState::Active
        || record.accepted_epoch > snapshot.authority.accepted_epoch
    {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    let participant =
        find_active_member_for_account(&snapshot, &record.requesting_account_subject)?;
    let pin = crate::load_active_trust_pin_from_connection(
        connection,
        owner_account_subject,
        &record.requesting_account_subject,
    )?
    .ok_or(InviteAdmissionError::DeviceAdmissionDenied)?;
    let validation = |candidate_generation| {
        validate_admission_key_package_credential_chain(
            AdmissionKeyPackageCredentialValidation {
                key_package_bytes: &record.key_package_bytes,
                expected_signing_public_key: &record.new_device_signing_public_key,
                expected_account_binding_public_key: pin.account_binding_public_key.clone(),
                expected_account_id: &record.requesting_account_subject,
                expected_device_binding_id: &record.new_device_binding_id,
                expected_participant_id: Some(&participant.participant_id),
                current_authority_generation: candidate_generation,
            },
            InviteAdmissionError::DeviceAdmissionDeniedCrypto,
        )
    };
    let [current_generation, next_generation] =
        crate::device_admission_generation_window(pin.last_accepted_authority_generation);
    validation(current_generation).or_else(|_| validation(next_generation))
}

fn save_validated_device_admission_request_record_in_connection(
    connection: &Connection,
    record: NewDeviceAdmissionRequestRecord,
) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
    if let Some(existing) = load_device_admission_record_by_event_id_from_connection(
        connection,
        &record.authority_event_id,
        "SELECT request_id FROM device_admission_request WHERE authority_event_id = ?1",
        load_device_admission_request_record_from_connection,
    )? {
        if existing.request_id == record.request_id && request_matches(&existing, &record) {
            return Ok(existing);
        }
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlSaveValidatedDeviceAdmissionRequestRecordInConnectionCheckClock, prior_cause: None })?;
    let existing_by_id =
        load_device_admission_request_record_from_connection(connection, &record.request_id)?;
    if let Some(existing) = existing_by_id.as_ref() {
        if !request_binding_matches(existing, &record) {
            return Err(if is_terminal_admission_state(existing.admission_state) {
                map_admission_terminal(existing.admission_state)
            } else {
                InviteAdmissionError::DeviceAdmissionDenied
            });
        }
        if existing.admission_state == AdmissionState::Pending
            && record.admission_state == AdmissionState::Pending
            && !request_matches(existing, &record)
        {
            return Err(InviteAdmissionError::DeviceAdmissionDenied);
        }
        if is_terminal_admission_state(existing.admission_state)
            && !request_matches(existing, &record)
        {
            return Err(map_admission_terminal(existing.admission_state));
        }
    }
    let created_at_unix_ms = existing_by_id.map_or(now, |stored| stored.created_at_unix_ms);
    connection.execute(
        "INSERT INTO device_admission_request (
            request_id, space_id, requesting_account_subject, new_device_id,
            new_device_binding_id, new_device_signing_public_key, key_package_bytes,
            last_known_device_sequence_frontier, accepted_epoch, authority_event_id,
            canonical_payload_hash, admission_state, expires_at_unix_ms,
            created_at_unix_ms, updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
        ON CONFLICT(request_id) DO UPDATE SET
            space_id = excluded.space_id,
            requesting_account_subject = excluded.requesting_account_subject,
            new_device_id = excluded.new_device_id,
            new_device_binding_id = excluded.new_device_binding_id,
            new_device_signing_public_key = excluded.new_device_signing_public_key,
            key_package_bytes = excluded.key_package_bytes,
            last_known_device_sequence_frontier = excluded.last_known_device_sequence_frontier,
            accepted_epoch = excluded.accepted_epoch,
            authority_event_id = excluded.authority_event_id,
            canonical_payload_hash = excluded.canonical_payload_hash,
            admission_state = excluded.admission_state,
            expires_at_unix_ms = excluded.expires_at_unix_ms,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            record.request_id,
            record.space_id.as_str(),
            record.requesting_account_subject,
            record.new_device_id,
            record.new_device_binding_id,
            record.new_device_signing_public_key,
            record.key_package_bytes,
            record.last_known_device_sequence_frontier,
            to_i64(record.accepted_epoch, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveValidatedDeviceAdmissionRequestRecordInConnectionWriteRecordAcceptedEpoch)?,
            record.authority_event_id,
            record.canonical_payload_hash,
            record.admission_state.as_str(),
            to_i64(record.expires_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveValidatedDeviceAdmissionRequestRecordInConnectionWriteRecordExpiresAtUnixMs)?,
            to_i64(created_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveValidatedDeviceAdmissionRequestRecordInConnectionWriteCreatedAtUnixMs)?,
            to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveValidatedDeviceAdmissionRequestRecordInConnectionWriteNow)?,
        ],
    )?;
    load_device_admission_request_record_from_connection(connection, &record.request_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }
        .into(),
    )
}

pub(super) fn save_device_admission_request_record_without_space_authority_in_connection(
    connection: &Connection,
    record: NewDeviceAdmissionRequestRecord,
) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
    validate_device_admission_request_record(&record)?;
    if let Some(existing) = load_device_admission_record_by_event_id_from_connection(
        connection,
        &record.authority_event_id,
        "SELECT request_id FROM device_admission_request WHERE authority_event_id = ?1",
        load_device_admission_request_record_from_connection,
    )? {
        return if existing.request_id == record.request_id && request_matches(&existing, &record) {
            Ok(existing)
        } else {
            Err(InviteAdmissionError::AuthorityEventConflict)
        };
    }
    if let Some(existing) =
        load_device_admission_request_record_from_connection(connection, &record.request_id)?
    {
        return if request_matches(&existing, &record) {
            Ok(existing)
        } else {
            Err(InviteAdmissionError::DeviceAdmissionDenied)
        };
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionRequestRecordWithoutSpaceAuthorityInConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO device_admission_request (
            request_id, space_id, requesting_account_subject, new_device_id,
            new_device_binding_id, new_device_signing_public_key, key_package_bytes,
            last_known_device_sequence_frontier, accepted_epoch, authority_event_id,
            canonical_payload_hash, admission_state, expires_at_unix_ms,
            created_at_unix_ms, updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            record.request_id,
            record.space_id.as_str(),
            record.requesting_account_subject,
            record.new_device_id,
            record.new_device_binding_id,
            record.new_device_signing_public_key,
            record.key_package_bytes,
            record.last_known_device_sequence_frontier,
            to_i64(record.accepted_epoch, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionRequestRecordWithoutSpaceAuthorityInConnectionWriteRecordAcceptedEpoch)?,
            record.authority_event_id,
            record.canonical_payload_hash,
            record.admission_state.as_str(),
            to_i64(record.expires_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionRequestRecordWithoutSpaceAuthorityInConnectionWriteRecordExpiresAtUnixMs)?,
            to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionRequestRecordWithoutSpaceAuthorityInConnectionWriteNow)?,
            to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionRequestRecordWithoutSpaceAuthorityInConnectionWriteNowStep2)?,
        ],
    )?;
    load_device_admission_request_record_from_connection(connection, &record.request_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }
        .into(),
    )
}

fn validate_claimed_invite_key_package_chain_in_connection(
    connection: &Connection,
    record: &NewInviteAuthorityRecord,
) -> Result<(), InviteAdmissionError> {
    if !crate::invite_admission_validation::invite_state_carries_claim_material(record.invite_state)
    {
        return Ok(());
    }
    let account_subject = record
        .intended_recipient_binding
        .account_subject
        .as_deref()
        .ok_or(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal1,
        })?;
    record
        .claimed_by_participant_id
        .as_deref()
        .ok_or(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal2,
        })?;
    record
        .claimed_by_device_id
        .as_deref()
        .ok_or(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal3,
        })?;
    let device_binding_id =
        record
            .claimed_by_device_binding_id
            .as_deref()
            .ok_or(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal4,
        })?;
    let account_binding_public_key =
        load_account_authority_binding_public_key_from_connection(connection, account_subject)?
            .ok_or(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal5,
        })?;
    let authority_generation =
        load_account_authority_generation_from_connection(connection, account_subject)?;
    let key_package_bytes =
        record
            .key_package_bytes
            .as_deref()
            .ok_or(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal6,
        })?;
    let expected_signing_public_key = record
        .claimed_by_device_signing_public_key
        .as_deref()
        .ok_or(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateClaimedInviteKeyPackageChainInConnectionRefusal7,
        })?;
    validate_admission_key_package_credential_chain(
        AdmissionKeyPackageCredentialValidation {
            key_package_bytes,
            expected_signing_public_key,
            expected_account_binding_public_key: account_binding_public_key,
            expected_account_id: account_subject,
            expected_device_binding_id: device_binding_id,
            expected_participant_id: None,
            current_authority_generation: authority_generation,
        },
        InviteAdmissionError::InviteInvalidCrypto,
    )
}

fn validate_device_admission_request_key_package_chain_in_connection(
    connection: &Connection,
    record: &NewDeviceAdmissionRequestRecord,
) -> Result<(), InviteAdmissionError> {
    let snapshot = load_space_capability_snapshot_in_connection(connection, &record.space_id)?
        .ok_or(InviteAdmissionError::DeviceAdmissionDenied)?;
    if snapshot.authority.authority_state != SpaceAuthorityState::Active
        || record.accepted_epoch > snapshot.authority.accepted_epoch
    {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    let participant =
        find_active_member_for_account(&snapshot, &record.requesting_account_subject)?;
    validate_device_admission_key_package_chain_for_participant_in_connection(
        connection,
        &participant.participant_id,
        record,
    )
}

pub(super) fn validate_device_admission_key_package_chain_for_participant_in_connection(
    connection: &Connection,
    expected_participant_id: &str,
    record: &NewDeviceAdmissionRequestRecord,
) -> Result<(), InviteAdmissionError> {
    let account_binding_public_key = load_account_authority_binding_public_key_from_connection(
        connection,
        &record.requesting_account_subject,
    )?
    .ok_or(InviteAdmissionError::DeviceAdmissionDenied)?;
    let authority_generation = load_account_authority_generation_from_connection(
        connection,
        &record.requesting_account_subject,
    )?;
    let validation = |candidate_generation| {
        validate_admission_key_package_credential_chain(
            AdmissionKeyPackageCredentialValidation {
                key_package_bytes: &record.key_package_bytes,
                expected_signing_public_key: &record.new_device_signing_public_key,
                expected_account_binding_public_key: account_binding_public_key.clone(),
                expected_account_id: &record.requesting_account_subject,
                expected_device_binding_id: &record.new_device_binding_id,
                expected_participant_id: Some(expected_participant_id),
                current_authority_generation: candidate_generation,
            },
            InviteAdmissionError::DeviceAdmissionDeniedCrypto,
        )
    };
    let [current_generation, next_generation] =
        crate::device_admission_generation_window(authority_generation);
    validation(current_generation).or_else(|_| validation(next_generation))
}

pub(crate) fn load_device_admission_request_record_from_connection(
    connection: &Connection,
    request_id: &str,
) -> Result<Option<StoredDeviceAdmissionRequestRecord>, StoreError> {
    load_invite_admission_record_from_connection(
        connection,
        request_id,
        "SELECT
                request_id, space_id, requesting_account_subject, new_device_id,
                new_device_binding_id, new_device_signing_public_key, key_package_bytes,
                last_known_device_sequence_frontier, accepted_epoch, authority_event_id,
                canonical_payload_hash, admission_state, expires_at_unix_ms,
                created_at_unix_ms, updated_at_unix_ms
             FROM device_admission_request WHERE request_id = ?1",
        stored_request_from_row,
    )
}

pub(crate) fn load_pending_member_return_requests_for_device_from_connection(
    connection: &Connection,
    account_subject: &str,
    device_binding_id: &str,
    now_unix_ms: u64,
) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
    if required_text_is_invalid(account_subject) || required_text_is_invalid(device_binding_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let mut statement = connection.prepare(
        "SELECT
            request_id, space_id, requesting_account_subject, new_device_id,
            new_device_binding_id, new_device_signing_public_key, key_package_bytes,
            last_known_device_sequence_frontier, accepted_epoch, authority_event_id,
            canonical_payload_hash, admission_state, expires_at_unix_ms,
            created_at_unix_ms, updated_at_unix_ms
         FROM device_admission_request
         WHERE substr(request_id, 1, length(?4)) = ?4
           AND requesting_account_subject = ?1
           AND new_device_binding_id = ?2
           AND admission_state = 'pending'
           AND expires_at_unix_ms > ?3
         ORDER BY created_at_unix_ms ASC, request_id ASC",
    )?;
    let rows = statement
        .query_map(
            params![
                account_subject,
                device_binding_id,
                to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlLoadPendingMemberReturnRequestsForDeviceFromConnectionWriteNowUnixMs)?,
                MEMBER_RETURN_REQUEST_ID_PREFIX
            ],
            |row| Ok(stored_request_from_row(row)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter().collect()
}

pub(crate) fn load_own_member_return_requests_for_device_from_connection(
    connection: &Connection,
    account_subject: &str,
    device_binding_id: &str,
) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
    if required_text_is_invalid(account_subject) || required_text_is_invalid(device_binding_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let mut statement = connection.prepare(
        "SELECT
            request_id, space_id, requesting_account_subject, new_device_id,
            new_device_binding_id, new_device_signing_public_key, key_package_bytes,
            last_known_device_sequence_frontier, accepted_epoch, authority_event_id,
            canonical_payload_hash, admission_state, expires_at_unix_ms,
            created_at_unix_ms, updated_at_unix_ms
         FROM device_admission_request
         WHERE substr(request_id, 1, length(?3)) = ?3
           AND requesting_account_subject = ?1
           AND new_device_binding_id = ?2
         ORDER BY created_at_unix_ms ASC, request_id ASC",
    )?;
    let rows = statement
        .query_map(
            params![
                account_subject,
                device_binding_id,
                MEMBER_RETURN_REQUEST_ID_PREFIX
            ],
            |row| Ok(stored_request_from_row(row)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter().collect()
}

pub(crate) fn expire_member_return_request_to_connection(
    connection: &Connection,
    request_id: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    Ok(connection.execute(
        "UPDATE device_admission_request
         SET admission_state = 'expired', updated_at_unix_ms = ?2
         WHERE request_id = ?1
           AND substr(request_id, 1, length(?3)) = ?3
           AND admission_state = 'pending'
           AND expires_at_unix_ms <= ?2",
        params![
            request_id,
            to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlExpireMemberReturnRequestToConnectionWriteNowUnixMs)?,
            MEMBER_RETURN_REQUEST_ID_PREFIX
        ],
    )? == 1)
}

pub(crate) fn load_pending_member_return_requests_for_space_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
    if required_text_is_invalid(space_id.as_str()) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let mut statement = connection.prepare(
        "SELECT
            request_id, space_id, requesting_account_subject, new_device_id,
            new_device_binding_id, new_device_signing_public_key, key_package_bytes,
            last_known_device_sequence_frontier, accepted_epoch, authority_event_id,
            canonical_payload_hash, admission_state, expires_at_unix_ms,
            created_at_unix_ms, updated_at_unix_ms
         FROM device_admission_request
         WHERE substr(request_id, 1, length(?3)) = ?3
           AND space_id = ?1
           AND admission_state = 'pending'
           AND expires_at_unix_ms > ?2
         ORDER BY created_at_unix_ms ASC, request_id ASC",
    )?;
    let rows = statement
        .query_map(
            params![
                space_id.as_str(),
                to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlLoadPendingMemberReturnRequestsForSpaceFromConnectionWriteNowUnixMs)?,
                MEMBER_RETURN_REQUEST_ID_PREFIX
            ],
            |row| Ok(stored_request_from_row(row)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter().collect()
}

pub(crate) fn mark_member_return_request_approved_to_connection(
    connection: &Connection,
    request_id: &str,
    now_unix_ms: u64,
) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError> {
    if !request_id.starts_with(MEMBER_RETURN_REQUEST_ID_PREFIX) {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    let changed = connection.execute(
        "UPDATE device_admission_request
         SET admission_state = 'approved', updated_at_unix_ms = ?2
         WHERE request_id = ?1
           AND admission_state IN ('pending', 'approved')
           AND expires_at_unix_ms > ?2",
        params![
            request_id,
            to_i64(
                now_unix_ms,
                crate::StoreNumericField::InvitesInviteAdmissionSqlMarkMemberReturnRequestApprovedToConnectionWriteNowUnixMs
            )?
        ],
    )?;
    if changed != 1 {
        return Err(InviteAdmissionError::DeviceAdmissionRequired);
    }
    load_device_admission_request_record_from_connection(connection, request_id)?
        .ok_or(InviteAdmissionError::DeviceAdmissionRequired)
}

pub(crate) fn withdraw_member_return_request_approval_to_connection(
    connection: &Connection,
    request_id: &str,
) -> Result<bool, StoreError> {
    Ok(connection.execute(
        "UPDATE device_admission_request
         SET admission_state = 'pending'
         WHERE request_id = ?1
           AND substr(request_id, 1, length(?2)) = ?2
           AND admission_state = 'approved'",
        params![request_id, MEMBER_RETURN_REQUEST_ID_PREFIX],
    )? == 1)
}

pub(crate) fn load_approved_member_return_requests_from_connection(
    connection: &Connection,
    now_unix_ms: u64,
) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT
            request_id, space_id, requesting_account_subject, new_device_id,
            new_device_binding_id, new_device_signing_public_key, key_package_bytes,
            last_known_device_sequence_frontier, accepted_epoch, authority_event_id,
            canonical_payload_hash, admission_state, expires_at_unix_ms,
            created_at_unix_ms, updated_at_unix_ms
         FROM device_admission_request
         WHERE substr(request_id, 1, length(?2)) = ?2
           AND admission_state = 'approved'
           AND expires_at_unix_ms > ?1
         ORDER BY updated_at_unix_ms ASC, request_id ASC",
    )?;
    let rows = statement
        .query_map(
            params![to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlLoadApprovedMemberReturnRequestsFromConnectionWriteNowUnixMs)?, MEMBER_RETURN_REQUEST_ID_PREFIX],
            |row| Ok(stored_request_from_row(row)),
        )?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter().collect()
}

pub(crate) fn save_device_admission_approval_record_to_connection(
    connection: &mut Connection,
    record: NewDeviceAdmissionApprovalRecord,
) -> Result<StoredDeviceAdmissionApprovalRecord, InviteAdmissionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_device_admission_approval_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn save_device_admission_approval_record_in_connection(
    connection: &Connection,
    record: NewDeviceAdmissionApprovalRecord,
) -> Result<StoredDeviceAdmissionApprovalRecord, InviteAdmissionError> {
    validate_device_admission_approval_record(&record)?;
    let Some(request) =
        load_device_admission_request_record_from_connection(connection, &record.request_id)?
    else {
        return Err(InviteAdmissionError::DeviceAdmissionRequired);
    };
    if request.space_id != record.space_id {
        return Err(InviteAdmissionError::DeviceAdmissionSpaceMismatch);
    }
    if request.requesting_account_subject != record.approved_account_subject {
        return Err(InviteAdmissionError::DeviceAdmissionAccountMismatch);
    }
    if request.new_device_id != record.new_device_id
        || request.new_device_binding_id != record.new_device_binding_id
        || request.new_device_signing_public_key != record.new_device_signing_public_key
    {
        return Err(InviteAdmissionError::DeviceAdmissionDeviceMismatch);
    }
    if is_terminal_admission_state(request.admission_state) {
        return Err(map_admission_terminal(request.admission_state));
    }
    if request.expires_at_unix_ms
        <= facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionApprovalRecordInConnectionCheckClock, prior_cause: None })?
    {
        return Err(InviteAdmissionError::DeviceAdmissionExpired);
    }
    if request.accepted_epoch > record.accepted_epoch {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    if let Some(existing) = load_device_admission_record_by_event_id_from_connection(
        connection,
        &record.authority_event_id,
        "SELECT approval_id FROM device_admission_approval WHERE authority_event_id = ?1",
        load_device_admission_approval_record_from_connection,
    )? {
        if existing.approval_id == record.approval_id && approval_matches(&existing, &record) {
            return Ok(existing);
        }
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionApprovalRecordInConnectionCheckClockStep2, prior_cause: None })?;
    let existing_by_id =
        load_device_admission_approval_record_from_connection(connection, &record.approval_id)?;
    if let Some(existing) = existing_by_id.as_ref() {
        if !approval_binding_matches(existing, &record) {
            return Err(if is_terminal_admission_state(existing.admission_state) {
                map_admission_terminal(existing.admission_state)
            } else {
                InviteAdmissionError::DeviceAdmissionDenied
            });
        }
        if existing.admission_state == AdmissionState::Pending
            && record.admission_state == AdmissionState::Pending
            && !approval_matches(existing, &record)
        {
            return Err(InviteAdmissionError::DeviceAdmissionDenied);
        }
        if is_terminal_admission_state(existing.admission_state)
            && !approval_matches(existing, &record)
        {
            return Err(map_admission_terminal(existing.admission_state));
        }
    }
    if record.admission_state == AdmissionState::Approved {
        let snapshot = load_space_capability_snapshot_in_connection(connection, &record.space_id)?
            .ok_or(InviteAdmissionError::AdminAuthorityRequired {
                cause: crate::InviteAdminAuthorityCause::Direct,
            })?;
        validate_admin_issued_device_admission_approval(&snapshot, &record)?;
        let requested_device = AuthorityClaimRequestedDevice {
            device_id: &record.new_device_id,
            device_binding_id: &record.new_device_binding_id,
        };
        validate_authority_claim_epoch(
            &snapshot,
            record.accepted_epoch,
            Some(requested_device),
            AuthorityClaimEpochMode::StrictCurrentEpoch,
        )
        .map_err(|rejection| match rejection {
            AuthorityClaimEpochRejection::RequestedDeviceRevoked => {
                InviteAdmissionError::DeviceAdmissionRevoked
            }
            AuthorityClaimEpochRejection::AuthorityUnavailable
            | AuthorityClaimEpochRejection::EpochRejected => {
                InviteAdmissionError::AdminAuthorityRequired {
                    cause: crate::InviteAdminAuthorityCause::Direct,
                }
            }
        })?;
        validate_authority_claim_epoch(
            &snapshot,
            request.accepted_epoch,
            Some(requested_device),
            AuthorityClaimEpochMode::BoundedWithWeldedRevocationWalk,
        )
        .map_err(|rejection| match rejection {
            AuthorityClaimEpochRejection::RequestedDeviceRevoked => {
                InviteAdmissionError::DeviceAdmissionRevoked
            }
            AuthorityClaimEpochRejection::AuthorityUnavailable
            | AuthorityClaimEpochRejection::EpochRejected => {
                InviteAdmissionError::DeviceAdmissionDenied
            }
        })?;
    }
    let created_at_unix_ms = existing_by_id.map_or(now, |stored| stored.created_at_unix_ms);
    connection.execute(
        "INSERT INTO device_admission_approval (
            approval_id, request_id, space_id, approved_account_subject, new_device_id,
            new_device_binding_id, new_device_signing_public_key,
            approved_device_sequence_frontier, approver_participant_id, approver_device_id,
            approver_device_binding_id, accepted_epoch, authority_event_id,
            canonical_payload_hash, actor_participant_id, actor_device_id,
            actor_device_binding_id, actor_account_subject, delegation_authority_event_id,
            admission_state, approved_at_unix_ms, expires_at_unix_ms, created_at_unix_ms, updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23, ?24)
        ON CONFLICT(approval_id) DO UPDATE SET
            request_id = excluded.request_id,
            space_id = excluded.space_id,
            approved_account_subject = excluded.approved_account_subject,
            new_device_id = excluded.new_device_id,
            new_device_binding_id = excluded.new_device_binding_id,
            new_device_signing_public_key = excluded.new_device_signing_public_key,
            approved_device_sequence_frontier = excluded.approved_device_sequence_frontier,
            approver_participant_id = excluded.approver_participant_id,
            approver_device_id = excluded.approver_device_id,
            approver_device_binding_id = excluded.approver_device_binding_id,
            accepted_epoch = excluded.accepted_epoch,
            authority_event_id = excluded.authority_event_id,
            canonical_payload_hash = excluded.canonical_payload_hash,
            actor_participant_id = excluded.actor_participant_id,
            actor_device_id = excluded.actor_device_id,
            actor_device_binding_id = excluded.actor_device_binding_id,
            actor_account_subject = excluded.actor_account_subject,
            delegation_authority_event_id = excluded.delegation_authority_event_id,
            admission_state = excluded.admission_state,
            approved_at_unix_ms = excluded.approved_at_unix_ms,
            expires_at_unix_ms = excluded.expires_at_unix_ms,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            record.approval_id,
            record.request_id,
            record.space_id.as_str(),
            record.approved_account_subject,
            record.new_device_id,
            record.new_device_binding_id,
            record.new_device_signing_public_key,
            record.approved_device_sequence_frontier,
            record.approver_participant_id,
            record.approver_device_id,
            record.approver_device_binding_id,
            to_i64(record.accepted_epoch, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionApprovalRecordInConnectionWriteRecordAcceptedEpoch)?,
            record.authority_event_id,
            record.canonical_payload_hash,
            record.actor_binding.participant_id,
            record.actor_binding.device_id,
            record.actor_binding.device_binding_id,
            record.actor_binding.account_subject,
            record.delegation_authority_event_id,
            record.admission_state.as_str(),
            record.approved_at_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionApprovalRecordInConnectionWriteValue)).transpose()?,
            to_i64(record.expires_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionApprovalRecordInConnectionWriteRecordExpiresAtUnixMs)?,
            to_i64(created_at_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionApprovalRecordInConnectionWriteCreatedAtUnixMs)?,
            to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveDeviceAdmissionApprovalRecordInConnectionWriteNow)?,
        ],
    )?;
    load_device_admission_approval_record_from_connection(connection, &record.approval_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }
        .into(),
    )
}

pub(crate) fn load_device_admission_approval_record_from_connection(
    connection: &Connection,
    approval_id: &str,
) -> Result<Option<StoredDeviceAdmissionApprovalRecord>, StoreError> {
    load_invite_admission_record_from_connection(
        connection,
        approval_id,
        "SELECT
                approval_id, request_id, space_id, approved_account_subject, new_device_id,
                new_device_binding_id, new_device_signing_public_key,
                approved_device_sequence_frontier, approver_participant_id, approver_device_id,
                approver_device_binding_id, accepted_epoch, authority_event_id,
                canonical_payload_hash, actor_participant_id, actor_device_id,
                actor_device_binding_id, actor_account_subject, delegation_authority_event_id,
                admission_state, approved_at_unix_ms, expires_at_unix_ms, created_at_unix_ms,
                updated_at_unix_ms
             FROM device_admission_approval WHERE approval_id = ?1",
        stored_approval_from_row,
    )
}

fn load_device_admission_record_by_event_id_from_connection<T>(
    connection: &Connection,
    authority_event_id: &str,
    sql: &'static str,
    load: impl Fn(&Connection, &str) -> Result<Option<T>, StoreError>,
) -> Result<Option<T>, StoreError> {
    let id = connection
        .query_row(sql, params![authority_event_id], |row| {
            row.get::<_, String>(0)
        })
        .optional()?;
    match id {
        Some(id) => load(connection, &id),
        None => Ok(None),
    }
}

pub(crate) fn save_authority_grant_provenance_record_to_connection(
    connection: &mut Connection,
    record: NewAuthorityGrantProvenanceRecord,
) -> Result<StoredAuthorityGrantProvenanceRecord, InviteAdmissionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = save_authority_grant_provenance_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn save_authority_grant_provenance_record_in_connection(
    connection: &Connection,
    record: NewAuthorityGrantProvenanceRecord,
) -> Result<StoredAuthorityGrantProvenanceRecord, InviteAdmissionError> {
    validate_authority_grant_provenance_record(&record)?;
    if let Some(existing) = load_authority_grant_provenance_record_for_source_from_connection(
        connection,
        record.source_kind,
        &record.source_record_id,
    )? {
        if provenance_matches(&existing, &record) {
            return Ok(existing);
        }
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    let now = facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::InvitesInviteAdmissionSqlSaveAuthorityGrantProvenanceRecordInConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO authority_grant_provenance (
            source_kind, source_record_id, source_authority_event_id, claim_authority_event_id,
            space_id,
            minted_account_subject, minted_participant_id, minted_device_id,
            authorized_by_participant_id, authorized_by_device_id, accepted_epoch,
            trust_pin_entry_id, trust_grade_at_approval, authority_generation_at_approval,
            authority_frontier_id, device_sequence_frontier, created_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        params![
            record.source_kind.as_str(),
            record.source_record_id,
            record.source_authority_event_id,
            record.claim_authority_event_id,
            record.space_id.as_str(),
            record.minted_account_subject,
            record.minted_participant_id,
            record.minted_device_id,
            record.authorized_by_participant_id,
            record.authorized_by_device_id,
            to_i64(record.accepted_epoch, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveAuthorityGrantProvenanceRecordInConnectionWriteRecordAcceptedEpoch)?,
            record.trust_pin_entry_id,
            record.trust_grade_at_approval,
            record
                .authority_generation_at_approval
                .map(|value| to_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveAuthorityGrantProvenanceRecordInConnectionWriteValue))
                .transpose()?,
            record.authority_frontier_id,
            record.device_sequence_frontier,
            to_i64(now, crate::StoreNumericField::InvitesInviteAdmissionSqlSaveAuthorityGrantProvenanceRecordInConnectionWriteNow)?,
        ],
    )?;
    load_authority_grant_provenance_record_for_source_from_connection(
        connection,
        record.source_kind,
        &record.source_record_id,
    )?
    .ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }
        .into(),
    )
}

pub(crate) fn load_authority_grant_provenance_records_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredAuthorityGrantProvenanceRecord>, StoreError> {
    if required_text_is_invalid(space_id) {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let mut statement = connection.prepare(
        "SELECT
            provenance_id, source_kind, source_record_id, source_authority_event_id,
            claim_authority_event_id, space_id,
            minted_account_subject, minted_participant_id, minted_device_id,
            authorized_by_participant_id, authorized_by_device_id, accepted_epoch,
            trust_pin_entry_id, trust_grade_at_approval, authority_generation_at_approval,
            authority_frontier_id, device_sequence_frontier, created_at_unix_ms
         FROM authority_grant_provenance
         WHERE space_id = ?1
         ORDER BY provenance_id ASC",
    )?;
    let records = statement
        .query_map(params![space_id.as_str()], |row| {
            Ok(stored_provenance_from_row(row))
        })?
        .map(|row| row?)
        .collect();
    records
}

fn load_authority_grant_provenance_record_for_source_from_connection(
    connection: &Connection,
    source_kind: AuthorityGrantSourceKind,
    source_record_id: &str,
) -> Result<Option<StoredAuthorityGrantProvenanceRecord>, StoreError> {
    connection
        .query_row(
            "SELECT
                provenance_id, source_kind, source_record_id, source_authority_event_id,
                claim_authority_event_id, space_id,
                minted_account_subject, minted_participant_id, minted_device_id,
                authorized_by_participant_id, authorized_by_device_id, accepted_epoch,
                trust_pin_entry_id, trust_grade_at_approval, authority_generation_at_approval,
                authority_frontier_id, device_sequence_frontier, created_at_unix_ms
             FROM authority_grant_provenance
             WHERE source_kind = ?1 AND source_record_id = ?2",
            params![source_kind.as_str(), source_record_id],
            |row| Ok(stored_provenance_from_row(row)),
        )
        .optional()?
        .transpose()
}

pub(crate) fn claim_invite_authority_in_connection(
    connection: &mut Connection,
    request: InviteClaimRequest,
    claim_target: InviteClaimTarget,
) -> Result<InviteClaimResult, InviteAdmissionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let result = claim_invite_authority_in_transaction(
        &transaction,
        request,
        InviteClaimAuthorization::LocalSnapshot,
        claim_target,
    )?;
    transaction.commit()?;
    Ok(result)
}

pub(crate) fn load_invite_claimant_profile_key_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Vec<u8>, StoreError> {
    Ok(connection
        .query_row(
            "SELECT claimant_profile_key FROM invite_authority WHERE invite_id = ?1",
            params![invite_id],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_default())
}

pub(super) fn claim_invite_authority_in_transaction(
    connection: &Transaction<'_>,
    mut request: InviteClaimRequest,
    authorization: InviteClaimAuthorization,
    claim_target: InviteClaimTarget,
) -> Result<InviteClaimResult, InviteAdmissionError> {
    let sibling_devices = std::mem::take(&mut request.sibling_devices);
    let claimant_profile_key = std::mem::take(&mut request.claimant_profile_key);
    let Some(existing) =
        load_invite_authority_record_from_connection(connection, &request.invite_id)?
    else {
        return Err(InviteAdmissionError::InviteRequired);
    };
    crate::reject_admission_to_closed_space(connection, Some(&existing.space_id), None)?;
    if existing
        .intended_recipient_binding
        .account_subject
        .as_deref()
        .is_some_and(|account_subject| account_subject != request.claimant_account_subject)
    {
        return Err(InviteAdmissionError::InviteRecipientMismatch);
    }
    match existing.invite_state {
        InviteState::Revoked | InviteState::SpaceClosed | InviteState::SentToOldDevice => {
            return Err(InviteAdmissionError::InviteRevoked);
        }
        InviteState::Denied => return Err(InviteAdmissionError::InviteDenied),
        InviteState::Superseded => return Err(InviteAdmissionError::InviteSuperseded),
        InviteState::Expired => return Err(InviteAdmissionError::InviteExpired),
        InviteState::PreAdmitted => return Err(InviteAdmissionError::AuthorityEventConflict),
        InviteState::Claimed => {
            if existing.authority_event_id == request.authority_event_id
                && existing.claimed_by_participant_id.as_deref()
                    == Some(request.claimant_participant_id.as_str())
                && existing.claimed_by_device_id.as_deref()
                    == Some(request.claimant_device_id.as_str())
                && existing.claimed_by_device_binding_id.as_deref()
                    == Some(request.claimant_device_binding_id.as_str())
                && existing.claimed_by_device_signing_public_key.as_deref()
                    == Some(request.claimant_device_signing_public_key.as_slice())
                && claimed_invite_request_material_matches(&existing, &request)
            {
                if validate_email_claim_binding(
                    existing.intended_recipient_binding.claim_handle.as_deref(),
                    &request.claimant_verified_email_claim_handles,
                )
                .is_err()
                {
                    return Err(InviteAdmissionError::AuthorityEventConflict);
                }
                return Ok(InviteClaimResult {
                    invite: existing,
                    authority: None,
                    member: None,
                    device: None,
                    provenance: None,
                    welcome_bytes: Vec::new(),
                    commit_bytes: Vec::new(),
                });
            }
            return Err(InviteAdmissionError::AuthorityEventConflict);
        }
        InviteState::Pending => validate_email_claim_binding(
            existing.intended_recipient_binding.claim_handle.as_deref(),
            &request.claimant_verified_email_claim_handles,
        )?,
    }
    if existing.expires_at_unix_ms
        <= facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::InvitesInviteAdmissionSqlClaimInviteAuthorityInTransactionCheckClock, prior_cause: None })?
    {
        return Err(InviteAdmissionError::InviteExpired);
    }
    match authorization {
        InviteClaimAuthorization::LocalSnapshot => {
            let snapshot =
                load_space_capability_snapshot_in_connection(connection, &existing.space_id)?
                    .ok_or(InviteAdmissionError::InviteInvalid {
                        cause: crate::InviteInvalidCause::ClaimInviteAuthorityInTransactionRefusal1,
                    })?;
            validate_space_snapshot_for_invite(
                &snapshot,
                &existing,
                AuthorityClaimEpochMode::BoundedWithWeldedRevocationWalk,
            )?;
            crate::validate_claimant_identity_for_invite(&snapshot, &request)?;
        }
        InviteClaimAuthorization::VerifiedDelivered => {
            let snapshot =
                load_space_capability_snapshot_in_connection(connection, &existing.space_id)?;
            if invite_claim_authorization_for_recipient_admission(
                snapshot.as_ref(),
                &request.claimant_account_subject,
            )? != InviteClaimAuthorization::VerifiedDelivered
            {
                return Err(InviteAdmissionError::AdminAuthorityRequired {
                    cause: crate::InviteAdminAuthorityCause::Direct,
                });
            }
            validate_verified_delivered_stored_invite_record(&existing)?;
        }
    }

    let updated_invite = save_invite_authority_record_in_transaction(
        connection,
        NewInviteAuthorityRecord {
            invite_id: existing.invite_id.clone(),
            space_id: existing.space_id.clone(),
            role: existing.role,
            accepted_epoch: existing.accepted_epoch,
            authority_event_id: request.authority_event_id.clone(),
            canonical_payload_hash: bind_invite_canonical_payload(
                &existing.invite_id,
                &existing.space_id,
                existing.role,
                existing.accepted_epoch,
                &existing.inviter_binding.participant_id,
                &existing.inviter_binding.device_id,
                &existing.inviter_binding.device_binding_id,
                &existing.inviter_binding.account_subject,
                Some(request.claimant_account_subject.as_str()),
                existing.intended_recipient_binding.claim_handle.as_deref(),
                &request.authority_event_id,
                &existing.actor_binding.participant_id,
                &existing.actor_binding.device_id,
                &existing.actor_binding.device_binding_id,
                &existing.actor_binding.account_subject,
                existing.delegation_authority_event_id.as_deref(),
                Some(request.claimant_participant_id.as_str()),
                Some(request.claimant_device_id.as_str()),
                Some(request.claimant_device_binding_id.as_str()),
                Some(request.claimant_device_signing_public_key.as_slice()),
                Some(request.key_package_bytes.as_slice()),
            )?,
            invite_state: claim_target.recorded_invite_state(),
            inviter_binding: existing.inviter_binding.clone(),
            actor_binding: existing.actor_binding.clone(),
            delegation_authority_event_id: existing.delegation_authority_event_id.clone(),
            expected_joiner_bootstrap_control_event_id: existing
                .expected_joiner_bootstrap_control_event_id
                .clone(),
            intended_recipient_binding: IntendedRecipientBinding {
                account_subject: Some(request.claimant_account_subject.clone()),
                claim_handle: existing.intended_recipient_binding.claim_handle.clone(),
            },
            expires_at_unix_ms: existing.expires_at_unix_ms,
            claimed_at_unix_ms: Some(facets_sync::positive_unix_time_ms().ok_or(
                StoreError::NumericRange {
                    field: crate::StoreNumericField::InvitesInviteAdmissionSqlClaimInviteAuthorityInTransactionCheckClockStep2, prior_cause: None },
            )?),
            claimed_by_participant_id: Some(request.claimant_participant_id.clone()),
            claimed_by_device_id: Some(request.claimant_device_id.clone()),
            claimed_by_device_binding_id: Some(request.claimant_device_binding_id),
            claimed_by_device_signing_public_key: Some(request.claimant_device_signing_public_key),
            key_package_bytes: Some(request.key_package_bytes),
            claimant_identity_assertion_bytes: Some(request.claimant_identity_assertion_bytes)
                .filter(|bytes| !bytes.is_empty()),
        },
    )?;
    connection.execute(
        "UPDATE invite_authority SET claimant_profile_key = ?2 WHERE invite_id = ?1",
        params![updated_invite.invite_id, claimant_profile_key],
    )?;
    connection.execute(
        "DELETE FROM invite_claim_sibling_devices WHERE invite_id = ?1",
        params![updated_invite.invite_id],
    )?;
    for sibling in &sibling_devices {
        connection.execute(
            "INSERT INTO invite_claim_sibling_devices
               (invite_id, device_id, device_binding_id, signing_public_key, key_package_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                updated_invite.invite_id,
                sibling.device_id,
                sibling.device_binding_id,
                sibling.signing_public_key,
                sibling.key_package_bytes
            ],
        )?;
    }
    Ok(InviteClaimResult {
        invite: updated_invite,
        authority: None,
        member: None,
        device: None,
        provenance: None,
        welcome_bytes: Vec::new(),
        commit_bytes: Vec::new(),
    })
}

pub(super) fn invite_claim_authorization_for_recipient_admission(
    snapshot: Option<&StoredSpaceCapabilitySnapshot>,
    claimant_account_subject: &str,
) -> Result<InviteClaimAuthorization, InviteAdmissionError> {
    let Some(snapshot) = snapshot else {
        return Ok(InviteClaimAuthorization::VerifiedDelivered);
    };
    let active_admission_count = snapshot
        .members
        .iter()
        .filter(|member| {
            member.account_subject == claimant_account_subject
                && member.membership_state == SpaceMembershipState::Active
                && member.granted_at_epoch <= snapshot.authority.accepted_epoch
                && member.revoked_at_epoch.is_none_or(|revoked_at_epoch| {
                    revoked_at_epoch > snapshot.authority.accepted_epoch
                })
        })
        .count();
    match active_admission_count {
        0 => Ok(InviteClaimAuthorization::VerifiedDelivered),
        1 => Ok(InviteClaimAuthorization::LocalSnapshot),
        _ => Err(InviteAdmissionError::InviteInvalid {
            cause: crate::InviteInvalidCause::InviteClaimAuthorizationForRecipientAdmissionRefusal1,
        }),
    }
}

pub(super) fn load_space_capability_snapshot_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceCapabilitySnapshot>, StoreError> {
    let Some(authority) = load_space_authority_record_from_connection(connection, space_id)? else {
        return Ok(None);
    };
    let members = load_space_member_authority_records_from_connection(connection, space_id)?;
    let devices = load_space_device_authority_records_from_connection(connection, space_id)?;
    Ok(Some(StoredSpaceCapabilitySnapshot {
        authority,
        members,
        devices,
    }))
}

fn stored_invite_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredInviteAuthorityRecord, StoreError> {
    let space_id: facets_sync::SpaceId = row.get::<_, String>("space_id").map(Into::into)?;
    let accepted_epoch = from_i64(
        row.get("accepted_epoch")?,
        crate::StoreNumericField::InvitesInviteAdmissionSqlStoredInviteFromRowReadAcceptedEpoch,
    )?;
    let record = StoredInviteAuthorityRecord {
        invite_id: row.get("invite_id")?,
        space_id: space_id.clone(),
        role: crate::space_role_from_str(&row.get::<_, String>("invite_role")?)?,
        accepted_epoch,
        authority_event_id: row.get("authority_event_id")?,
        canonical_payload_hash: row.get("canonical_payload_hash")?,
        invite_state: InviteState::from_str(&row.get::<_, String>("invite_state")?)?,
        inviter_binding: InviterAuthorityBinding {
            space_id,
            participant_id: row.get("inviter_participant_id")?,
            device_id: row.get("inviter_device_id")?,
            device_binding_id: row.get("inviter_device_binding_id")?,
            account_subject: row.get("inviter_account_subject")?,
            accepted_epoch,
        },
        actor_binding: AuthorityActorBinding {
            participant_id: row.get("actor_participant_id")?,
            device_id: row.get("actor_device_id")?,
            device_binding_id: row.get("actor_device_binding_id")?,
            account_subject: row.get("actor_account_subject")?,
        },
        delegation_authority_event_id: row.get("delegation_authority_event_id")?,
        intended_recipient_binding: IntendedRecipientBinding {
            account_subject: row.get("intended_recipient_account_subject")?,
            claim_handle: row.get("intended_recipient_claim_handle")?,
        },
        expires_at_unix_ms: from_i64(row.get("expires_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredInviteFromRowReadExpiresAtUnixMs)?,
        claimed_at_unix_ms: row
            .get::<_, Option<i64>>("claimed_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredInviteFromRowReadValue))
            .transpose()?,
        claimed_by_participant_id: row.get("claimed_by_participant_id")?,
        claimed_by_device_id: row.get("claimed_by_device_id")?,
        claimed_by_device_binding_id: row.get("claimed_by_device_binding_id")?,
        claimed_by_device_signing_public_key: row.get("claimed_by_device_signing_public_key")?,
        key_package_bytes: row.get("key_package_bytes")?,
        claimant_identity_assertion_bytes: row.get("claimant_identity_assertion_bytes")?,
        expected_joiner_bootstrap_control_event_id: row
            .get("expected_joiner_bootstrap_control_event_id")?,
        membership_active_observed_at_unix_ms: row
            .get::<_, Option<i64>>("membership_active_observed_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredInviteFromRowReadValueStep2))
            .transpose()?,
        retained_material_prune_outcome: row.get("retained_material_prune_outcome")?,
        pruned_key_package_bytes_sha256: row.get("pruned_key_package_bytes_sha256")?,
        pruned_claimant_identity_assertion_bytes_sha256: row
            .get("pruned_claimant_identity_assertion_bytes_sha256")?,
        created_at_unix_ms: from_i64(row.get("created_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredInviteFromRowReadCreatedAtUnixMs)?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredInviteFromRowReadUpdatedAtUnixMs)?,
    };
    validate_loaded_invite_record(record)
}

fn stored_request_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredDeviceAdmissionRequestRecord, StoreError> {
    let record = StoredDeviceAdmissionRequestRecord {
        request_id: row.get("request_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        requesting_account_subject: row.get("requesting_account_subject")?,
        new_device_id: row.get("new_device_id")?,
        new_device_binding_id: row.get("new_device_binding_id")?,
        new_device_signing_public_key: row.get("new_device_signing_public_key")?,
        key_package_bytes: row.get("key_package_bytes")?,
        last_known_device_sequence_frontier: row.get("last_known_device_sequence_frontier")?,
        accepted_epoch: from_i64(row.get("accepted_epoch")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredRequestFromRowReadAcceptedEpoch)?,
        authority_event_id: row.get("authority_event_id")?,
        canonical_payload_hash: row.get("canonical_payload_hash")?,
        admission_state: AdmissionState::from_str(&row.get::<_, String>("admission_state")?)?,
        expires_at_unix_ms: from_i64(row.get("expires_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredRequestFromRowReadExpiresAtUnixMs)?,
        created_at_unix_ms: from_i64(row.get("created_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredRequestFromRowReadCreatedAtUnixMs)?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredRequestFromRowReadUpdatedAtUnixMs)?,
    };
    validate_loaded_request_record(record)
}

fn stored_approval_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredDeviceAdmissionApprovalRecord, StoreError> {
    let record = StoredDeviceAdmissionApprovalRecord {
        approval_id: row.get("approval_id")?,
        request_id: row.get("request_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        approved_account_subject: row.get("approved_account_subject")?,
        new_device_id: row.get("new_device_id")?,
        new_device_binding_id: row.get("new_device_binding_id")?,
        new_device_signing_public_key: row.get("new_device_signing_public_key")?,
        approved_device_sequence_frontier: row.get("approved_device_sequence_frontier")?,
        approver_participant_id: row.get("approver_participant_id")?,
        approver_device_id: row.get("approver_device_id")?,
        approver_device_binding_id: row.get("approver_device_binding_id")?,
        accepted_epoch: from_i64(row.get("accepted_epoch")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredApprovalFromRowReadAcceptedEpoch)?,
        authority_event_id: row.get("authority_event_id")?,
        canonical_payload_hash: row.get("canonical_payload_hash")?,
        actor_binding: AuthorityActorBinding {
            participant_id: row.get("actor_participant_id")?,
            device_id: row.get("actor_device_id")?,
            device_binding_id: row.get("actor_device_binding_id")?,
            account_subject: row.get("actor_account_subject")?,
        },
        delegation_authority_event_id: row.get("delegation_authority_event_id")?,
        admission_state: AdmissionState::from_str(&row.get::<_, String>("admission_state")?)?,
        approved_at_unix_ms: row
            .get::<_, Option<i64>>("approved_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredApprovalFromRowReadValue))
            .transpose()?,
        expires_at_unix_ms: from_i64(row.get("expires_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredApprovalFromRowReadExpiresAtUnixMs)?,
        created_at_unix_ms: from_i64(row.get("created_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredApprovalFromRowReadCreatedAtUnixMs)?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredApprovalFromRowReadUpdatedAtUnixMs)?,
    };
    validate_loaded_approval_record(record)
}

fn stored_provenance_from_row(
    row: &rusqlite::Row<'_>,
) -> Result<StoredAuthorityGrantProvenanceRecord, StoreError> {
    let record = StoredAuthorityGrantProvenanceRecord {
        provenance_id: from_i64(row.get("provenance_id")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredProvenanceFromRowReadProvenanceId)?,
        source_kind: AuthorityGrantSourceKind::from_str(&row.get::<_, String>("source_kind")?)?,
        source_record_id: row.get("source_record_id")?,
        source_authority_event_id: row.get("source_authority_event_id")?,
        claim_authority_event_id: row.get("claim_authority_event_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        minted_account_subject: row.get("minted_account_subject")?,
        minted_participant_id: row.get("minted_participant_id")?,
        minted_device_id: row.get("minted_device_id")?,
        authorized_by_participant_id: row.get("authorized_by_participant_id")?,
        authorized_by_device_id: row.get("authorized_by_device_id")?,
        accepted_epoch: from_i64(row.get("accepted_epoch")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredProvenanceFromRowReadAcceptedEpoch)?,
        trust_pin_entry_id: row.get("trust_pin_entry_id")?,
        trust_grade_at_approval: row.get("trust_grade_at_approval")?,
        authority_generation_at_approval: row
            .get::<_, Option<i64>>("authority_generation_at_approval")?
            .map(|value| from_i64(value, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredProvenanceFromRowReadValue))
            .transpose()?,
        authority_frontier_id: row.get("authority_frontier_id")?,
        device_sequence_frontier: row.get("device_sequence_frontier")?,
        created_at_unix_ms: from_i64(row.get("created_at_unix_ms")?, crate::StoreNumericField::InvitesInviteAdmissionSqlStoredProvenanceFromRowReadCreatedAtUnixMs)?,
    };
    validate_authority_grant_provenance_record(&NewAuthorityGrantProvenanceRecord {
        source_kind: record.source_kind,
        source_record_id: record.source_record_id.clone(),
        source_authority_event_id: record.source_authority_event_id.clone(),
        claim_authority_event_id: record.claim_authority_event_id.clone(),
        space_id: record.space_id.clone(),
        minted_account_subject: record.minted_account_subject.clone(),
        minted_participant_id: record.minted_participant_id.clone(),
        minted_device_id: record.minted_device_id.clone(),
        authorized_by_participant_id: record.authorized_by_participant_id.clone(),
        authorized_by_device_id: record.authorized_by_device_id.clone(),
        accepted_epoch: record.accepted_epoch,
        trust_pin_entry_id: record.trust_pin_entry_id.clone(),
        trust_grade_at_approval: record.trust_grade_at_approval.clone(),
        authority_generation_at_approval: record.authority_generation_at_approval,
        authority_frontier_id: record.authority_frontier_id.clone(),
        device_sequence_frontier: record.device_sequence_frontier.clone(),
    })
    .map_err(|error| StoreError::InvalidInviteAdmissionState {
        cause: crate::StoreInviteAdmissionCause::LoadedProvenance(Box::new(error)),
    })?;
    Ok(record)
}

fn invite_matches(
    existing: &StoredInviteAuthorityRecord,
    record: &NewInviteAuthorityRecord,
) -> bool {
    existing.invite_id == record.invite_id
        && existing.space_id == record.space_id
        && existing.accepted_epoch == record.accepted_epoch
        && existing.authority_event_id == record.authority_event_id
        && existing.canonical_payload_hash == record.canonical_payload_hash
        && existing.invite_state == record.invite_state
        && existing.inviter_binding == record.inviter_binding
        && existing.actor_binding == record.actor_binding
        && existing.delegation_authority_event_id == record.delegation_authority_event_id
        && existing.expected_joiner_bootstrap_control_event_id
            == record.expected_joiner_bootstrap_control_event_id
        && existing.intended_recipient_binding == record.intended_recipient_binding
        && existing.expires_at_unix_ms == record.expires_at_unix_ms
        && existing.claimed_at_unix_ms == record.claimed_at_unix_ms
        && existing.claimed_by_participant_id == record.claimed_by_participant_id
        && existing.claimed_by_device_id == record.claimed_by_device_id
        && existing.claimed_by_device_binding_id == record.claimed_by_device_binding_id
        && existing.claimed_by_device_signing_public_key
            == record.claimed_by_device_signing_public_key
        && claimed_invite_record_material_matches(existing, record)
}

fn claimed_invite_request_material_matches(
    existing: &StoredInviteAuthorityRecord,
    request: &InviteClaimRequest,
) -> bool {
    claimed_invite_material_matches(
        existing,
        Some(request.key_package_bytes.as_slice()),
        Some(request.claimant_identity_assertion_bytes.as_slice())
            .filter(|bytes| !bytes.is_empty()),
    )
}

pub(super) fn validate_verified_delivered_invite_acceptance_intent(
    intent: &VerifiedDeliveredInviteAcceptanceIntent,
) -> Result<(), InviteAdmissionError> {
    if intent.claimant_authority_generation == 0
        || intent.delivered_envelope_package_bytes.is_empty()
        || intent.claim_package_upload.as_ref().is_some_and(|upload| {
            upload.package_kind != InviteRelayPackageUploadKind::Claim
                || upload.invite_id != intent.claim.invite_id
                || upload.recipient_claim_handle.is_some()
                || upload.inviter_display_name.is_some()
        })
        || intent.openmls_key_package_state.account_subject != intent.claim.claimant_account_subject
        || intent.openmls_key_package_state.device_id != intent.claim.claimant_device_id
        || intent.openmls_key_package_state.device_binding_id
            != intent.claim.claimant_device_binding_id
        || intent.openmls_key_package_state.mls_leaf_signing_public_key
            != intent.claim.claimant_device_signing_public_key
        || intent.openmls_key_package_state.key_package_bytes != intent.claim.key_package_bytes
    {
        return Err(InviteAdmissionError::InviteInvalid {
            cause:
                crate::InviteInvalidCause::ValidateVerifiedDeliveredInviteAcceptanceIntentRefusal1,
        });
    }
    validate_new_openmls_key_package_state(&intent.openmls_key_package_state)
        .map_err(InviteAdmissionError::from)?;
    let delivered = facets_crypto::parse_delivered_invite_envelope_package(
        &intent.delivered_envelope_package_bytes,
    )
    .map_err(InviteAdmissionError::InviteInvalidDeliveredInviteMaterial)?;
    if delivered.envelope_id != intent.claim.invite_id {
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    let Some(claim_package_upload) = intent.claim_package_upload.as_ref() else {
        return Ok(());
    };
    validate_new_invite_relay_package_upload(claim_package_upload)
        .map_err(InviteAdmissionError::from)?;
    let claim_package_bytes = claim_package_upload.package_bytes.as_slice();
    let claim = facets_crypto::parse_cross_account_claim_package(claim_package_bytes)
        .map_err(InviteAdmissionError::InviteInvalidCrossAccountClaimPackage)?;
    if claim.envelope_id != intent.claim.invite_id
        || claim.claim_secret_preimage != delivered.claim_secret_preimage
        || claim.claimant_identity_assertion_bytes != intent.claim.claimant_identity_assertion_bytes
        || claim.claimant_key_package_bytes != intent.claim.key_package_bytes
        || claim.claimant_authority_generation != intent.claimant_authority_generation
    {
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    Ok(())
}

fn claimed_invite_record_material_matches(
    existing: &StoredInviteAuthorityRecord,
    record: &NewInviteAuthorityRecord,
) -> bool {
    claimed_invite_material_matches(
        existing,
        record.key_package_bytes.as_deref(),
        record.claimant_identity_assertion_bytes.as_deref(),
    )
}

fn claimed_invite_material_matches(
    existing: &StoredInviteAuthorityRecord,
    key_package_bytes: Option<&[u8]>,
    claimant_identity_assertion_bytes: Option<&[u8]>,
) -> bool {
    if existing.key_package_bytes.as_deref() == key_package_bytes
        && existing.claimant_identity_assertion_bytes.as_deref()
            == claimant_identity_assertion_bytes
    {
        return true;
    }
    existing.key_package_bytes.is_none()
        && existing
            .pruned_key_package_bytes_sha256
            .as_deref()
            .zip(key_package_bytes)
            .is_some_and(|(hash, bytes)| hash == facets_crypto::mls_key_package_sha256_hex(bytes))
        && pruned_assertion_hash_matches(
            existing
                .pruned_claimant_identity_assertion_bytes_sha256
                .as_deref(),
            claimant_identity_assertion_bytes,
        )
}

fn pruned_assertion_hash_matches(
    retained_hash: Option<&str>,
    claimant_identity_assertion_bytes: Option<&[u8]>,
) -> bool {
    match (retained_hash, claimant_identity_assertion_bytes) {
        (None, None) => true,
        (Some(hash), Some(bytes)) => hash == facets_crypto::identity_assertion_sha256_hex(bytes),
        _ => false,
    }
}

fn retained_declined_invite_matches(
    existing: &StoredInviteAuthorityRecord,
    record: &NewInviteAuthorityRecord,
) -> bool {
    existing.invite_state == InviteState::Denied
        && record.invite_state == InviteState::Denied
        && invite_binding_matches(existing, record)
        && existing.claimed_at_unix_ms == record.claimed_at_unix_ms
        && existing.claimed_by_participant_id == record.claimed_by_participant_id
        && existing.claimed_by_device_id == record.claimed_by_device_id
        && existing.claimed_by_device_binding_id == record.claimed_by_device_binding_id
        && existing.claimed_by_device_signing_public_key
            == record.claimed_by_device_signing_public_key
        && existing.key_package_bytes == record.key_package_bytes
        && existing.claimant_identity_assertion_bytes == record.claimant_identity_assertion_bytes
}

fn delivered_invite_relay_material_matches(
    material: &NewDeliveredInviteRelayMaterial,
    existing: &StoredDeliveredInviteRelayMaterial,
) -> bool {
    existing.invite_id == material.invite_id
        && existing.recipient_claim_handle == material.recipient_claim_handle
        && existing.space_display_name == material.space_display_name
        && existing.inviter_display_name == material.inviter_display_name
        && existing.package_bytes == material.package_bytes
        && existing.sealed_admission_welcome == material.sealed_admission_welcome
        && existing.pre_admitted == material.pre_admitted
        && existing.package_sha256
            == facets_crypto::invite_package_sha256_hex(&material.package_bytes)
        && existing.uploaded_at_unix_ms == material.uploaded_at_unix_ms
        && existing.consumed_at_unix_ms == material.consumed_at_unix_ms
}

pub(super) fn validate_required_id(value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value) || value.trim() != value {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(())
}

pub(super) fn exactly_one_row_changed(changed: usize) -> Result<(), StoreError> {
    match changed {
        1 => Ok(()),
        _ => Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        }),
    }
}

fn active_claimed_invite_decline_matches(
    existing: &StoredInviteAuthorityRecord,
    record: &NewInviteAuthorityRecord,
) -> bool {
    existing.invite_state == InviteState::Claimed
        && record.invite_state == InviteState::Denied
        && existing.membership_active_observed_at_unix_ms.is_none()
        && existing.retained_material_prune_outcome.is_none()
        && invite_binding_matches(existing, record)
        && existing.canonical_payload_hash != record.canonical_payload_hash
        && existing.authority_event_id != record.authority_event_id
        && existing.claimed_at_unix_ms == record.claimed_at_unix_ms
        && existing.claimed_by_participant_id == record.claimed_by_participant_id
        && existing.claimed_by_device_id == record.claimed_by_device_id
        && existing.claimed_by_device_binding_id == record.claimed_by_device_binding_id
        && existing.claimed_by_device_signing_public_key
            == record.claimed_by_device_signing_public_key
        && existing.key_package_bytes == record.key_package_bytes
        && existing.claimant_identity_assertion_bytes == record.claimant_identity_assertion_bytes
}

fn request_matches(
    existing: &StoredDeviceAdmissionRequestRecord,
    record: &NewDeviceAdmissionRequestRecord,
) -> bool {
    existing.request_id == record.request_id
        && existing.space_id == record.space_id
        && existing.requesting_account_subject == record.requesting_account_subject
        && existing.new_device_id == record.new_device_id
        && existing.new_device_binding_id == record.new_device_binding_id
        && existing.new_device_signing_public_key == record.new_device_signing_public_key
        && existing.key_package_bytes == record.key_package_bytes
        && existing.last_known_device_sequence_frontier
            == record.last_known_device_sequence_frontier
        && existing.accepted_epoch == record.accepted_epoch
        && existing.authority_event_id == record.authority_event_id
        && existing.canonical_payload_hash == record.canonical_payload_hash
        && existing.admission_state == record.admission_state
        && existing.expires_at_unix_ms == record.expires_at_unix_ms
}

fn approval_matches(
    existing: &StoredDeviceAdmissionApprovalRecord,
    record: &NewDeviceAdmissionApprovalRecord,
) -> bool {
    existing.approval_id == record.approval_id
        && existing.request_id == record.request_id
        && existing.space_id == record.space_id
        && existing.approved_account_subject == record.approved_account_subject
        && existing.new_device_id == record.new_device_id
        && existing.new_device_binding_id == record.new_device_binding_id
        && existing.new_device_signing_public_key == record.new_device_signing_public_key
        && existing.approved_device_sequence_frontier == record.approved_device_sequence_frontier
        && existing.approver_participant_id == record.approver_participant_id
        && existing.approver_device_id == record.approver_device_id
        && existing.approver_device_binding_id == record.approver_device_binding_id
        && existing.accepted_epoch == record.accepted_epoch
        && existing.authority_event_id == record.authority_event_id
        && existing.canonical_payload_hash == record.canonical_payload_hash
        && existing.actor_binding == record.actor_binding
        && existing.delegation_authority_event_id == record.delegation_authority_event_id
        && existing.admission_state == record.admission_state
        && existing.approved_at_unix_ms == record.approved_at_unix_ms
        && existing.expires_at_unix_ms == record.expires_at_unix_ms
}

fn provenance_matches(
    existing: &StoredAuthorityGrantProvenanceRecord,
    record: &NewAuthorityGrantProvenanceRecord,
) -> bool {
    existing.source_kind == record.source_kind
        && existing.source_record_id == record.source_record_id
        && existing.source_authority_event_id == record.source_authority_event_id
        && existing.claim_authority_event_id == record.claim_authority_event_id
        && existing.space_id == record.space_id
        && existing.minted_account_subject == record.minted_account_subject
        && existing.minted_participant_id == record.minted_participant_id
        && existing.minted_device_id == record.minted_device_id
        && existing.authorized_by_participant_id == record.authorized_by_participant_id
        && existing.authorized_by_device_id == record.authorized_by_device_id
        && existing.accepted_epoch == record.accepted_epoch
        && existing.trust_pin_entry_id == record.trust_pin_entry_id
        && existing.trust_grade_at_approval == record.trust_grade_at_approval
        && existing.authority_generation_at_approval == record.authority_generation_at_approval
        && existing.authority_frontier_id == record.authority_frontier_id
        && existing.device_sequence_frontier == record.device_sequence_frontier
}

pub(crate) fn load_invite_admission_rejection_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Option<Vec<u8>>, StoreError> {
    Ok(connection
        .query_row(
            "SELECT admission_rejection_bytes FROM invite_authority WHERE invite_id = ?1",
            params![invite_id],
            |row| row.get::<_, Option<Vec<u8>>>(0),
        )
        .optional()?
        .flatten())
}

pub(crate) fn record_recipient_invite_membership_active_in_connection(
    connection: &mut Connection,
    recipient_account_subject: &str,
    space_id: &facets_sync::SpaceId,
    claimed_by_participant_id: &str,
    observed_at_unix_ms: u64,
) -> Result<bool, StoreError> {
    if required_text_is_invalid(recipient_account_subject)
        || required_text_is_invalid(space_id)
        || required_text_is_invalid(claimed_by_participant_id)
        || observed_at_unix_ms == 0
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let invite_id = transaction
        .query_row(
            "SELECT invite_id FROM invite_authority
             WHERE space_id = ?1
               AND intended_recipient_account_subject = ?2
               AND inviter_account_subject <> ?2
               AND claimed_by_participant_id = ?3
               AND invite_state = 'claimed'
               AND membership_active_observed_at_unix_ms IS NULL
             ORDER BY invite_id
             LIMIT 1",
            params![
                space_id.as_str(),
                recipient_account_subject,
                claimed_by_participant_id
            ],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let Some(invite_id) = invite_id else {
        transaction.commit()?;
        return Ok(false);
    };
    let existing = load_invite_authority_record_from_connection(&transaction, &invite_id)?.ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    prune_invite_retained_material_in_transaction(&transaction, &existing, observed_at_unix_ms)?;
    transaction.commit()?;
    Ok(true)
}

pub(crate) fn load_delivered_invite_authority_records_in_state_from_connection(
    connection: &Connection,
    invite_state: InviteState,
) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError> {
    let invite_ids = connection
        .prepare(
            "SELECT invite.invite_id
             FROM invite_authority invite
             JOIN delivered_invite_relay_material material
               ON material.invite_id = invite.invite_id
             WHERE invite.invite_state = ?1
             ORDER BY invite.updated_at_unix_ms ASC, invite.invite_id ASC",
        )?
        .query_map(params![invite_state.as_str()], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    invite_ids
        .into_iter()
        .map(|invite_id| {
            load_invite_authority_record_from_connection(connection, &invite_id)?.ok_or(
                StoreError::InvalidInviteAdmissionState {
                    cause: crate::StoreInviteAdmissionCause::Direct,
                },
            )
        })
        .collect()
}

pub(super) fn revoke_pending_invite_authority_records_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    inviter_participant_id: Option<&str>,
    now: i64,
) -> Result<(), StoreError> {
    let pending = transaction
        .prepare(
            "SELECT invite_id FROM invite_authority
             WHERE space_id = ?1
               AND (?2 IS NULL OR inviter_participant_id = ?2)
               AND invite_state = 'pending'
             ORDER BY invite_id ASC",
        )?
        .query_map(params![space_id.as_str(), inviter_participant_id], |row| {
            row.get::<_, String>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for invite_id in pending {
        super::invite_state_transition_sql::apply_invite_state_transition_in_connection(
            transaction,
            &invite_id,
            super::invite_state_transition_sql::InviteStateTransition::RevokePending,
            now,
        )?;
    }
    Ok(())
}

pub(super) fn save_invite_admission_rejection_evidence_in_transaction(
    transaction: &Transaction<'_>,
    invite_id: &str,
    rejection_bytes: &[u8],
) -> Result<(), StoreError> {
    transaction.execute(
        "UPDATE invite_authority SET admission_rejection_bytes = ?2 WHERE invite_id = ?1",
        params![invite_id, rejection_bytes],
    )?;
    Ok(())
}

pub(crate) fn revoke_pending_invites_and_terminalize_envelope_uploads_for_removed_inviter_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    inviter_participant_id: &str,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    revoke_pending_invites_and_terminalize_envelope_uploads_in_transaction(
        transaction,
        space_id,
        Some(inviter_participant_id),
        now_unix_ms,
        "inviter-membership-revoked",
    )
}

pub(crate) fn revoke_pending_invites_for_inactive_space_grant_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    inviter_participant_id: &str,
    now_unix_ms: u64,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    validate_required_id(inviter_participant_id)?;
    let has_active_grant = transaction.query_row(
        "SELECT EXISTS(
            SELECT 1
            FROM vault_workspace_grants
            WHERE space_id = ?1 AND grant_state = 'active'
        )",
        params![space_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?;
    if has_active_grant {
        return Ok(());
    }
    revoke_pending_invites_and_terminalize_envelope_uploads_in_transaction(
        transaction,
        space_id,
        Some(inviter_participant_id),
        now_unix_ms,
        "inviter-workspace-grant-inactive",
    )
}

pub(crate) fn revoke_pending_invites_and_terminalize_envelope_uploads_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    inviter_participant_id: Option<&str>,
    now_unix_ms: u64,
    error_class: &str,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    if let Some(participant_id) = inviter_participant_id {
        validate_required_id(participant_id)?;
    }
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::InvitesInviteAdmissionSqlRevokePendingInvitesAndTerminalizeEnvelopeUploadsInTransactionWriteNowUnixMs,
    )?;
    revoke_pending_invite_authority_records_in_transaction(
        transaction,
        space_id,
        inviter_participant_id,
        now,
    )?;
    terminalize_invite_envelope_uploads_in_transaction(
        transaction,
        space_id,
        inviter_participant_id,
        now,
        error_class,
    )?;
    Ok(())
}

pub(super) enum InviteWithdrawalDisposition {
    Unchanged,
    Withdraw,
    Revoke,
}

fn invite_withdrawal_disposition(
    invite: &StoredInviteAuthorityRecord,
    is_inviter: bool,
    rejection_bytes: &[u8],
    upload: Option<&NewInviteRelayPackageUpload>,
) -> Result<InviteWithdrawalDisposition, crate::InviteAdmissionRejectionError> {
    use crate::InviteAdmissionRejectionCause as Cause;
    if !is_inviter {
        if upload.is_some() {
            return Err(Cause::RecipientUploadNotPermitted.into());
        }
        return Ok(
            if matches!(
                invite.invite_state,
                InviteState::Pending | InviteState::Claimed
            ) && invite.membership_active_observed_at_unix_ms.is_none()
            {
                InviteWithdrawalDisposition::Revoke
            } else {
                InviteWithdrawalDisposition::Unchanged
            },
        );
    }
    match upload {
        Some(upload)
            if upload.invite_id == invite.invite_id
                && upload.package_kind == InviteRelayPackageUploadKind::AdmissionRejection
                && upload.package_bytes == rejection_bytes
                && upload.recipient_claim_handle
                    == invite.intended_recipient_binding.claim_handle =>
        {
            Ok(InviteWithdrawalDisposition::Withdraw)
        }
        Some(_) => Err(Cause::UploadBindingMismatch.into()),
        None => Err(Cause::InviterUploadMissing.into()),
    }
}

pub(super) fn revoke_invite_authority_record_with_withdrawal_in_transaction(
    transaction: &Transaction<'_>,
    invite_id: &str,
    withdrawal_bytes: &[u8],
) -> Result<(), StoreError> {
    super::invite_state_transition_sql::apply_invite_state_transition_in_connection(
        transaction,
        invite_id,
        super::invite_state_transition_sql::InviteStateTransition::RevokeWithWithdrawal { withdrawal_bytes },
        to_i64(facets_sync::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::InvitesInviteAdmissionSqlRevokeInviteAuthorityRecordWithWithdrawalInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::InvitesInviteAdmissionSqlRevokeInviteAuthorityRecordWithWithdrawalInTransactionWriteClock)?,
    )?;
    Ok(())
}

pub(super) fn prepare_invite_withdrawal_in_transaction(
    transaction: &Transaction<'_>,
    local_account_subject: &str,
    invite_id: &str,
    signed_envelope_bytes: &[u8],
    withdrawal_bytes: &[u8],
    upload: Option<&NewInviteRelayPackageUpload>,
) -> Result<InviteWithdrawalDisposition, crate::InviteAdmissionRejectionError> {
    use crate::InviteAdmissionRejectionCause as Cause;
    let invite = load_invite_authority_record_from_connection(transaction, invite_id)?
        .ok_or(Cause::InviteRecordMissing)?;
    let inviter = &invite.inviter_binding.account_subject;
    let is_inviter = local_account_subject == inviter;
    if let Some(existing) = load_invite_admission_rejection_from_connection(transaction, invite_id)?
    {
        if existing != withdrawal_bytes {
            return Err(Cause::ConflictingRejectionEvidence.into());
        }
        if matches!(
            invite.invite_state,
            InviteState::Denied | InviteState::Revoked
        ) && !is_inviter
        {
            return Ok(InviteWithdrawalDisposition::Unchanged);
        }
    }
    if !is_inviter
        && invite.intended_recipient_binding.account_subject.as_deref()
            != Some(local_account_subject)
        && !(invite.invite_state == InviteState::Pending
            && invite.intended_recipient_binding.account_subject.is_none())
    {
        return Err(Cause::LocalAccountNotPartyToInvite.into());
    }
    if is_inviter && invite.invite_state != InviteState::Revoked {
        return Err(Cause::InviterClaimNotApplicable.into());
    }
    let (public_key, generation) = if is_inviter {
        (
            load_account_authority_binding_public_key_from_connection(transaction, inviter)?
                .ok_or(Cause::InviterAuthorityBindingMissing)?,
            load_account_authority_generation_from_connection(transaction, inviter)?,
        )
    } else {
        crate::ensure_trust_dependent_operations_allowed_in_connection(
            transaction,
            local_account_subject,
            inviter,
        )
        .map_err(|refusal| match refusal {
            crate::TrustDependentOperationsRefusal::PinQuarantined => {
                crate::InviteAdmissionRejectionError::from(Cause::InviterTrustQuarantined)
            }
            crate::TrustDependentOperationsRefusal::PinHistoryUnreadable(error) => error.into(),
        })?;
        let pin = crate::load_active_trust_pin_from_connection(
            transaction,
            local_account_subject,
            inviter,
        )?
        .ok_or(Cause::InviterTrustPinMissing)?;
        (
            pin.account_binding_public_key,
            pin.last_accepted_authority_generation,
        )
    };
    let verified_invitation_time = match invite.claimed_at_unix_ms {
        Some(time) => time,
        None if is_inviter => invite.updated_at_unix_ms,
        None => {
            load_delivered_invite_relay_material_from_connection(transaction, invite_id)?
                .ok_or(Cause::InvitationTimeUnavailable)?
                .uploaded_at_unix_ms
        }
    };
    let context = facets_crypto::SignedInviteEnvelopeValidationContext {
        pinned_account_binding_public_key: public_key,
        current_authority_generation: generation,
        now_unix_ms: verified_invitation_time,
    };
    let envelope = facets_crypto::verify_signed_invite_envelope(signed_envelope_bytes, &context)
        .map_err(crate::InviteAdmissionRejectionError::SignedEnvelopeUnverified)?;
    if envelope.envelope_id != invite.invite_id
        || envelope.space_id != invite.space_id
        || envelope.accepted_epoch != invite.accepted_epoch
        || envelope.inviter_account_id != *inviter
        || envelope.inviter_participant_id != invite.inviter_binding.participant_id
        || envelope.inviter_device_id != invite.inviter_binding.device_id
        || envelope.inviter_device_binding_id != invite.inviter_binding.device_binding_id
        || Some(envelope.recipient_claim_handle.as_str())
            != invite.intended_recipient_binding.claim_handle.as_deref()
        || envelope.role != invite.role.as_str()
    {
        return Err(Cause::SignedEnvelopeBindingMismatch.into());
    }
    facets_crypto::verify_signed_invite_withdrawal(
        withdrawal_bytes,
        signed_envelope_bytes,
        &context,
    )
    .map_err(crate::InviteAdmissionRejectionError::RejectionSignatureUnverified)?;
    invite_withdrawal_disposition(&invite, is_inviter, withdrawal_bytes, upload)
}

pub(crate) fn load_invite_claim_sibling_devices_from_connection(
    connection: &Connection,
    invite_id: &str,
) -> Result<Vec<crate::InvitedSiblingDevice>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT device_id, device_binding_id, signing_public_key, key_package_bytes
         FROM invite_claim_sibling_devices WHERE invite_id = ?1 ORDER BY device_id",
    )?;
    let rows = statement.query_map(params![invite_id], |row| {
        Ok(crate::InvitedSiblingDevice {
            device_id: row.get(0)?,
            device_binding_id: row.get(1)?,
            signing_public_key: row.get(2)?,
            key_package_bytes: row.get(3)?,
        })
    })?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}
