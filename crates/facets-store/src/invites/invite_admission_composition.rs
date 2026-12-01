use super::invite_admission_sql::{
    claim_invite_authority_in_transaction, invite_claim_authorization_for_recipient_admission,
    load_delivered_invite_relay_material_from_connection,
    load_invite_authority_record_from_connection, load_space_capability_snapshot_in_connection,
    prepare_invite_withdrawal_in_transaction,
    revoke_invite_authority_record_with_withdrawal_in_transaction,
    save_device_admission_request_record_without_space_authority_in_connection,
    save_invite_admission_rejection_evidence_in_transaction,
    validate_device_admission_key_package_chain_for_participant_in_connection,
    validate_verified_delivered_invite_acceptance_intent, InviteWithdrawalDisposition,
    MEMBER_RETURN_REQUEST_ID_PREFIX,
};
use super::invite_relay_package_upload_sql::{
    enqueue_invite_relay_package_upload_in_transaction,
    enqueue_open_invite_seat_releases_for_ended_invites_in_connection,
    invite_relay_package_upload_matches_existing,
    load_invite_relay_package_upload_by_id_from_connection,
    load_invite_relay_package_upload_by_invite_and_kind_from_connection,
    terminalize_cancelled_invite_envelope_upload_in_transaction,
};
use crate::to_i64;
use crate::validation::required_text_is_invalid;
use crate::{
    validate_device_admission_request_record, AdmissionState, InviteAdmissionError,
    InviteClaimTarget, InviteRelayPackageUploadKind, InviteRelayPackageUploadStatus,
    NewDeviceAdmissionRequestRecord, NewInviteAuthorityRecord, NewInviteRelayPackageUpload,
    StoredDeliveredInviteAcceptanceIntent, StoredDeviceAdmissionRequestRecord,
    StoredInviteAuthorityRecord, StoredInviteRelayPackageUpload,
    VerifiedDeliveredInviteAcceptanceIntent,
};
use rusqlite::{Connection, TransactionBehavior};

pub(crate) fn save_invite_authority_record_with_relay_package_upload_to_connection(
    connection: &mut Connection,
    record: NewInviteAuthorityRecord,
    upload: NewInviteRelayPackageUpload,
    upload_status: InviteRelayPackageUploadStatus,
    now_unix_ms: u64,
    authorization: super::invite_admission_sql::PendingInviteAuthorization,
) -> Result<(StoredInviteAuthorityRecord, StoredInviteRelayPackageUpload), InviteAdmissionError> {
    if record.invite_id != upload.invite_id {
        return Err(InviteAdmissionError::InviteInvalid { cause: crate::InviteInvalidCause::SaveInviteAuthorityRecordWithRelayPackageUploadToConnectionRefusal1 });
    }
    let candidate_invite_id = record.invite_id.clone();
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored_invite =
        super::invite_admission_sql::save_invite_authority_record_in_connection_with_authorization(
            &transaction,
            record,
            authorization,
        )?;
    enqueue_open_invite_seat_releases_for_ended_invites_in_connection(
        &transaction,
        &stored_invite.space_id,
        to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionCompositionSaveInviteAuthorityRecordWithRelayPackageUploadToConnectionWriteStoredInviteUpdatedAtUnixMs)?,
    )?;
    let stored_upload = if stored_invite.invite_id == candidate_invite_id {
        enqueue_invite_relay_package_upload_in_transaction(
            &transaction,
            upload,
            upload_status,
            now_unix_ms,
        )
        .map_err(InviteAdmissionError::from)?
    } else {
        load_invite_relay_package_upload_by_invite_and_kind_from_connection(
            &transaction,
            &stored_invite.invite_id,
            InviteRelayPackageUploadKind::Envelope,
        )?
        .ok_or(InviteAdmissionError::InviteInvalid { cause: crate::InviteInvalidCause::SaveInviteAuthorityRecordWithRelayPackageUploadToConnectionRefusal2 })?
    };
    transaction.commit()?;
    Ok((stored_invite, stored_upload))
}

pub(crate) fn record_verified_delivered_invite_acceptance_intent_to_connection(
    connection: &mut Connection,
    intent: VerifiedDeliveredInviteAcceptanceIntent,
    now_unix_ms: u64,
) -> Result<StoredDeliveredInviteAcceptanceIntent, InviteAdmissionError> {
    validate_verified_delivered_invite_acceptance_intent(&intent)?;
    let VerifiedDeliveredInviteAcceptanceIntent {
        claim,
        delivered_envelope_package_bytes,
        claimant_authority_generation: _,
        openmls_key_package_state,
        claim_package_upload,
    } = intent;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let delivered =
        load_delivered_invite_relay_material_from_connection(&transaction, &claim.invite_id)?
            .ok_or(InviteAdmissionError::InviteRequired)?;
    if delivered.package_bytes != delivered_envelope_package_bytes {
        return Err(InviteAdmissionError::AuthorityEventConflict);
    }
    let existing_claim_upload = match claim_package_upload.as_ref() {
        Some(claim_package_upload) => {
            if load_invite_relay_package_upload_by_id_from_connection(
                &transaction,
                &claim_package_upload.upload_id,
            )?
            .is_some_and(|existing| {
                !invite_relay_package_upload_matches_existing(claim_package_upload, &existing)
            }) {
                return Err(InviteAdmissionError::AuthorityEventConflict);
            }
            let existing_claim_upload =
                load_invite_relay_package_upload_by_invite_and_kind_from_connection(
                    &transaction,
                    &claim_package_upload.invite_id,
                    claim_package_upload.package_kind,
                )?;
            if existing_claim_upload.as_ref().is_some_and(|existing| {
                !invite_relay_package_upload_matches_existing(claim_package_upload, existing)
            }) {
                return Err(InviteAdmissionError::AuthorityEventConflict);
            }
            existing_claim_upload
        }
        None => None,
    };
    let invite = load_invite_authority_record_from_connection(&transaction, &claim.invite_id)?
        .ok_or(InviteAdmissionError::InviteRequired)?;
    crate::reject_admission_to_closed_space(&transaction, Some(&invite.space_id), None)?;
    let snapshot = load_space_capability_snapshot_in_connection(&transaction, &invite.space_id)?;
    let authorization = invite_claim_authorization_for_recipient_admission(
        snapshot.as_ref(),
        &claim.claimant_account_subject,
    )?;
    let claim = claim_invite_authority_in_transaction(
        &transaction,
        claim,
        authorization,
        InviteClaimTarget::Claimed,
    )?;
    let admitted_at_epoch = claim
        .invite
        .accepted_epoch
        .checked_add(1)
        .ok_or(InviteAdmissionError::InviteInvalid { cause: crate::InviteInvalidCause::RecordVerifiedDeliveredInviteAcceptanceIntentToConnectionRefusal1 })?;
    let participant_id = claim
        .invite
        .claimed_by_participant_id
        .clone()
        .ok_or(InviteAdmissionError::InviteInvalid { cause: crate::InviteInvalidCause::RecordVerifiedDeliveredInviteAcceptanceIntentToConnectionRefusal2 })?;
    crate::record_membership_lifecycle_evidence_in_connection(
        &transaction,
        crate::NewMembershipLifecycleEvidence {
            space_id: claim.invite.space_id.clone(),
            participant_id,
            admitted_at_epoch,
            observer_role: crate::MembershipLifecycleObserverRole::Recipient,
            completed_milestones: crate::MembershipLifecycleMilestones::one(
                crate::MembershipLifecycleMilestone::InviteClaimed,
            ),
        },
    )
    .map_err(InviteAdmissionError::from)?;
    let openmls_key_package_state = crate::save_openmls_key_package_state_to_connection(
        &transaction,
        openmls_key_package_state,
    )
    .map_err(InviteAdmissionError::from)?;
    let claim_package_upload = match (existing_claim_upload, claim_package_upload) {
        (Some(existing), _) => Some(existing),
        (None, Some(claim_package_upload)) => Some(
            enqueue_invite_relay_package_upload_in_transaction(
                &transaction,
                claim_package_upload,
                InviteRelayPackageUploadStatus::Pending,
                now_unix_ms,
            )
            .map_err(InviteAdmissionError::from)?,
        ),
        (None, None) => None,
    };
    transaction.commit()?;
    Ok(StoredDeliveredInviteAcceptanceIntent {
        claim,
        openmls_key_package_state,
        claim_package_upload,
    })
}

pub(crate) fn save_member_return_device_admission_request_with_relay_package_upload_to_connection(
    connection: &mut Connection,
    expected_participant_id: &str,
    record: NewDeviceAdmissionRequestRecord,
    upload: NewInviteRelayPackageUpload,
    now_unix_ms: u64,
) -> Result<
    (
        StoredDeviceAdmissionRequestRecord,
        StoredInviteRelayPackageUpload,
    ),
    InviteAdmissionError,
> {
    if required_text_is_invalid(expected_participant_id)
        || record.admission_state != AdmissionState::Pending
        || !record
            .request_id
            .starts_with(MEMBER_RETURN_REQUEST_ID_PREFIX)
        || record.request_id != upload.invite_id
        || upload.package_kind != InviteRelayPackageUploadKind::DeviceAdmissionRequest
    {
        return Err(InviteAdmissionError::DeviceAdmissionDenied);
    }
    validate_device_admission_request_record(&record)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_device_admission_key_package_chain_for_participant_in_connection(
        &transaction,
        expected_participant_id,
        &record,
    )?;
    let stored_request =
        save_device_admission_request_record_without_space_authority_in_connection(
            &transaction,
            record,
        )?;
    let stored_upload = enqueue_invite_relay_package_upload_in_transaction(
        &transaction,
        upload,
        InviteRelayPackageUploadStatus::Pending,
        now_unix_ms,
    )
    .map_err(InviteAdmissionError::from)?;
    transaction.commit()?;
    Ok((stored_request, stored_upload))
}

pub(crate) fn record_invite_withdrawal_to_connection(
    connection: &mut Connection,
    local_account_subject: &str,
    invite_id: &str,
    signed_envelope_bytes: &[u8],
    withdrawal_bytes: &[u8],
    upload: Option<NewInviteRelayPackageUpload>,
    now_unix_ms: u64,
) -> Result<bool, crate::InviteAdmissionRejectionError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    match prepare_invite_withdrawal_in_transaction(
        &transaction,
        local_account_subject,
        invite_id,
        signed_envelope_bytes,
        withdrawal_bytes,
        upload.as_ref(),
    )? {
        InviteWithdrawalDisposition::Unchanged => Ok(false),
        InviteWithdrawalDisposition::Withdraw => {
            save_invite_admission_rejection_evidence_in_transaction(
                &transaction,
                invite_id,
                withdrawal_bytes,
            )?;
            if let Some(upload) = upload {
                enqueue_invite_relay_package_upload_in_transaction(
                    &transaction,
                    upload,
                    InviteRelayPackageUploadStatus::Pending,
                    now_unix_ms,
                )?;
            }
            transaction.commit()?;
            Ok(true)
        }
        InviteWithdrawalDisposition::Revoke => {
            revoke_invite_authority_record_with_withdrawal_in_transaction(
                &transaction,
                invite_id,
                withdrawal_bytes,
            )?;
            transaction.commit()?;
            Ok(true)
        }
    }
}

pub(crate) fn settle_recipient_invite_ended_in_connection(
    connection: &mut Connection,
    invite_id: &str,
    ended: crate::InviteState,
    now_unix_ms: u64,
) -> Result<bool, crate::StoreError> {
    let transition = match ended {
        crate::InviteState::SpaceClosed => {
            super::invite_state_transition_sql::InviteStateTransition::SpaceClosedBeforeJoin
        }
        crate::InviteState::SentToOldDevice => {
            super::invite_state_transition_sql::InviteStateTransition::SentToOldDevice
        }
        _ => {
            return Err(crate::StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            })
        }
    };
    let now = to_i64(
        now_unix_ms,
        crate::StoreNumericField::InvitesSpaceClosedBeforeJoinWriteNow,
    )?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Some(invite) = load_invite_authority_record_from_connection(&transaction, invite_id)?
    else {
        transaction.commit()?;
        return Ok(false);
    };
    let Some(space_id) =
        super::invite_state_transition_sql::apply_invite_state_transition_in_connection(
            &transaction,
            invite_id,
            transition,
            now,
        )?
    else {
        transaction.commit()?;
        return Ok(false);
    };
    if let Some(participant_id) = invite.claimed_by_participant_id.as_deref() {
        crate::delete_unjoined_recipient_lifecycle_in_connection(
            &transaction,
            &space_id,
            participant_id,
        )?;
    }
    transaction.commit()?;
    Ok(true)
}

pub(crate) fn cancel_invite_authority_record_in_connection(
    connection: &mut Connection,
    invite_id: &str,
    now_unix_ms: u64,
) -> Result<bool, crate::StoreError> {
    if required_text_is_invalid(invite_id) {
        return Err(crate::StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let now = to_i64(now_unix_ms, crate::StoreNumericField::InvitesInviteAdmissionCompositionCancelPendingInviteAuthorityRecordInConnectionWriteNowUnixMs)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let Some(existing) = load_invite_authority_record_from_connection(&transaction, invite_id)?
    else {
        transaction.commit()?;
        return Ok(false);
    };
    if existing.invite_state != crate::InviteState::Revoked
        && super::invite_state_transition_sql::apply_invite_state_transition_in_connection(
            &transaction,
            invite_id,
            super::invite_state_transition_sql::InviteStateTransition::Cancel,
            now,
        )?
        .is_none()
    {
        transaction.commit()?;
        return Ok(false);
    }
    terminalize_cancelled_invite_envelope_upload_in_transaction(
        &transaction,
        &existing.space_id,
        invite_id,
        now,
    )?;
    transaction.commit()?;
    Ok(true)
}
