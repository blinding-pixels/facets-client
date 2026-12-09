use facets_crypto::{OpenMlsExporterSecret, OpenMlsPersistedEpoch};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use super::{
    commit_space_membership_epoch_transition_in_transaction, exactly_one_row_changed,
    insert_space_membership_reconciliation_job_in_connection,
    row_to_space_membership_reconciliation_job, stored_job_matches_new_job, validate_job_id,
    validate_space_membership_epoch_transition_shape,
};
use crate::{
    from_i64, load_space_authority_record_from_connection, to_i64,
    validate_space_membership_reconciliation_failure_for_status, NewSpaceMemberAuthorityRecord,
    NewSyncAuthorityState, NewSyncEpochTransition, NewSyncKeyingEpoch, NewSyncMlsArtifactUpload,
    NewSyncOutboxItem, SpaceAuthorityState, SpaceDeviceState, SpaceMembershipEpochTransition,
    SpaceMembershipReconciliationFailure, SpaceMembershipReconciliationStatus,
    SpaceMembershipState, StoreError, StoredSpaceMembershipReconciliationJob,
    StoredSyncEpochTransition, SyncOutboxAuthorship,
};

pub(crate) fn another_membership_change_holds_space_epoch_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    client_mutation_id: &str,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM space_membership_reconciliation_outbox job
             WHERE job.space_id = ?1 AND job.client_mutation_id <> ?2
               AND job.status IN ('pending', 'publishing', 'failed-retryable')
               AND (job.operation = 'close-space' OR EXISTS(
                     SELECT 1 FROM space_membership_reconciliation_candidates candidate
                     WHERE candidate.job_id = job.job_id))
         )",
        params![space_id.as_str(), client_mutation_id],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn stage_space_membership_epoch_transition_candidate_to_connection(
    connection: &mut Connection,
    mut transition: SpaceMembershipEpochTransition,
) -> Result<(), StoreError> {
    transition
        .members
        .sort_by(|left, right| left.participant_id.cmp(&right.participant_id));
    transition.devices.sort_by(|left, right| {
        (&left.participant_id, &left.device_id).cmp(&(&right.participant_id, &right.device_id))
    });
    transition
        .sync_transition
        .artifact_uploads
        .sort_by(|left, right| left.upload_id.cmp(&right.upload_id));
    validate_space_membership_epoch_transition_shape(&transition)?;
    crate::validate_sync_epoch_transition(&transition.sync_transition)?;
    validate_admission_candidate_shape(&transition)?;
    let staged_admission_provenance = transition
        .admission_candidate
        .as_ref()
        .map(|candidate| &candidate.grant_provenance);
    if transition.sync_transition.outbox_item.is_none()
        || transition.sync_transition.artifact_uploads.is_empty()
        || transition.sync_transition.grant_provenance.as_ref() != staged_admission_provenance
        || transition.sync_transition.capability_projection.is_some()
        || transition
            .sync_transition
            .membership_reconciliation_job
            .is_some()
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let canonical_space = load_space_authority_record_from_connection(
        &transaction,
        &transition.reconciliation_job.space_id,
    )?
    .ok_or(StoreError::InvalidSpaceAuthorityState {
        cause: crate::StoreSpaceAuthorityCause::Direct,
    })?;
    let candidate_epoch = &transition.sync_transition.epoch.epoch;
    if canonical_space.current_epoch != transition.reconciliation_job.base_epoch
        || canonical_space.accepted_epoch != transition.reconciliation_job.base_epoch
        || canonical_space.last_authority_event_id != transition.expected_base_authority_event_id
        || canonical_space.sync_scope_id != candidate_epoch.scope_id
        || canonical_space.sync_stream_id != candidate_epoch.stream_id
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    if transition.reconciliation_job.operation
        == crate::SpaceMembershipReconciliationOperation::CloseSpace
    {
        super::validate_space_closure_candidate_in_transaction(&transaction, &transition)?;
    }
    let canonical_sync = crate::load_sync_authority_state_from_transaction(
        &transaction,
        &canonical_space.sync_scope_id,
        &canonical_space.sync_stream_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if canonical_sync.authority.accepted_epoch != transition.reconciliation_job.base_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    validate_admission_frozen_cut_in_transaction(
        &transaction,
        &transition,
        &canonical_space.sync_scope_id,
        &canonical_space.sync_stream_id,
    )?;
    crate::load_sync_keying_epoch_from_transaction(
        &transaction,
        &canonical_space.sync_scope_id,
        &canonical_space.sync_stream_id,
        transition.reconciliation_job.base_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;
    if another_membership_change_holds_space_epoch_in_connection(
        &transaction,
        &transition.reconciliation_job.space_id,
        &transition.reconciliation_job.client_mutation_id,
    )? {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let mut job = match transaction
        .query_row(
            "SELECT * FROM space_membership_reconciliation_outbox WHERE job_id = ?1",
            params![&transition.reconciliation_job.job_id],
            row_to_space_membership_reconciliation_job,
        )
        .optional()?
    {
        Some(job) => job,
        None => insert_space_membership_reconciliation_job_in_connection(
            &transaction,
            transition.reconciliation_job.clone(),
        )?,
    };
    if !matches!(
        job.status,
        SpaceMembershipReconciliationStatus::Pending
            | SpaceMembershipReconciliationStatus::Publishing
    ) {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    if !(stored_job_matches_new_job(&job, &transition.reconciliation_job)
        || (job.authority_event_id == transition.reconciliation_job.authority_event_id
            && job.matches_closure_attempt(&transition.reconciliation_job)))
    {
        let pending_removal_authority =
            super::queued_space_membership_intent_authority_event_id(job.operation, &job.job_id)
                .ok_or(StoreError::InvalidSpaceMembershipState)?;
        let mut expected_intent = transition.reconciliation_job.clone();
        expected_intent.authority_event_id = pending_removal_authority.clone();
        let rebased = super::queued_space_membership_intent_rebases_to(&job, &expected_intent);
        if job.authority_event_id != pending_removal_authority
            || !(stored_job_matches_new_job(&job, &expected_intent)
                || rebased
                || job.matches_closure_attempt(&expected_intent))
        {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
        let mut staged = if rebased {
            expected_intent
        } else {
            job.intent()
        };
        staged.authority_event_id = transition.reconciliation_job.authority_event_id.clone();
        exactly_one_row_changed(transaction.execute(
            "UPDATE space_membership_reconciliation_outbox
             SET authority_event_id = ?1, from_role = ?2, to_role = ?3, granted_at_epoch = ?4,
                 publish_denied_at_epoch = ?5, revoked_at_epoch = ?6,
                 base_epoch = ?7, resulting_epoch = ?8, updated_at_unix_ms = ?9
             WHERE job_id = ?10 AND authority_event_id = ?11 AND status = 'publishing'",
            params![
                &staged.authority_event_id,
                staged.from_role.as_str(),
                staged.to_role.as_str(),
                to_i64(staged.granted_at_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionValue)?,
                staged.publish_denied_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteValue3)).transpose()?,
                staged.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteValue4)).transpose()?,
                to_i64(staged.base_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionValueStep2)?,
                to_i64(staged.resulting_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionValueStep3)?,
                to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteValue)?,
                &job.job_id,
                &pending_removal_authority,
            ],
        )?)?;
        job = transaction.query_row(
            "SELECT * FROM space_membership_reconciliation_outbox WHERE job_id = ?1",
            params![&job.job_id],
            row_to_space_membership_reconciliation_job,
        )?;
    }
    if let Some(existing) =
        load_space_membership_epoch_transition_candidate_from_connection(&transaction, &job.job_id)?
    {
        if existing == transition {
            transaction.commit()?;
            return Ok(());
        }
        return Err(StoreError::InvalidSpaceMembershipState);
    }

    let outbox = transition
        .sync_transition
        .outbox_item
        .as_ref()
        .ok_or(StoreError::InvalidSpaceMembershipState)?;
    let header = facets_authority_judge::parse_relay_signed_header(outbox.authorship.envelope())
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::CandidateStageHeader(error),
        })?;
    if outbox.authorship.envelope().protection_profile()
        != facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionCheckClockStep2, prior_cause: None })?;
    let native_lane_sequences = vec![outbox.authorship.envelope().lane_sequence];
    crate::reserve_atomic_membership_native_lane_range_in_transaction(
        &transaction,
        &outbox.authorship.envelope().scope_id,
        &outbox.authorship.envelope().stream_id,
        outbox.authorship.envelope().epoch,
        &header.author_device_id,
        &native_lane_sequences,
        now,
    )?;
    let sync_authority_json =
        serde_json::to_vec(&transition.sync_transition.authority).map_err(|_| {
            StoreError::Serialization(
                crate::StoreSerializationFailure::MembershipCandidateAuthorityEncode,
            )
        })?;
    let control_envelope_json = serde_json::to_vec(outbox.authorship.envelope()).map_err(|_| {
        StoreError::Serialization(
            crate::StoreSerializationFailure::MembershipCandidateEnvelopeEncode,
        )
    })?;
    let admission_candidate_json = transition
        .admission_candidate
        .as_ref()
        .map(serde_json::to_vec)
        .transpose()
        .map_err(|_| {
            StoreError::Serialization(
                crate::StoreSerializationFailure::MembershipCandidateAdmissionEncode,
            )
        })?;
    let epoch = &transition.sync_transition.epoch.epoch;
    let authority = &transition.authority;
    let pre_admitted_member_deadline = transition
        .sync_transition
        .pre_admitted_member_deadline
        .as_ref();
    transaction.execute(
        r#"
        INSERT INTO space_membership_reconciliation_candidates
          (job_id, expected_base_authority_event_id, previous_epoch, keying_scope_id,
           keying_stream_id, resulting_epoch, serialized_group_state, exporter_secret,
           sync_authority_json, control_envelope_json, control_author_device_id,
           control_lane_sequence,
           admission_candidate_json,
           authority_state, authority_last_event_id,
           pre_admitted_deadline_space_id, pre_admitted_deadline_participant_id,
           pre_admitted_until_unix_ms, pre_admitted_invited_email,
           created_at_unix_ms, updated_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
           ?15, ?16, ?17, ?18, ?19, ?20, ?20)
        "#,
        params![
            &job.job_id,
            &transition.expected_base_authority_event_id,
            to_i64(transition.sync_transition.previous_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionValueStep4)?,
            epoch.scope_id.as_str(),
            &epoch.stream_id,
            to_i64(epoch.epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteEpochEpoch)?,
            &epoch.serialized_group_state[..],
            epoch.exporter_secret.expose_bytes(),
            sync_authority_json,
            control_envelope_json,
            &header.author_device_id,
            to_i64(outbox.authorship.envelope().lane_sequence, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteValue2)?,
            admission_candidate_json,
            authority.authority_state.as_str(),
            authority
                .last_authority_event_id
                .as_deref()
                .ok_or(StoreError::InvalidSpaceMembershipState,)?,
            pre_admitted_member_deadline.map(|deadline| deadline.space_id.as_str()),
            pre_admitted_member_deadline.map(|deadline| deadline.participant_id.clone()),
            pre_admitted_member_deadline
                .map(|deadline| to_i64(deadline.pre_admitted_until_unix_ms, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionValueStep5))
                .transpose()?,
            pre_admitted_member_deadline.and_then(|deadline| deadline.invited_email.clone()),
            to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteNow)?,
        ],
    )?;
    for member in &transition.members {
        transaction.execute(
            "INSERT INTO space_membership_reconciliation_candidate_members
             (job_id, participant_id, account_subject, role, membership_state,
              granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                &job.job_id,
                &member.participant_id,
                &member.account_subject,
                member.role.as_str(),
                member.membership_state.as_str(),
                to_i64(member.granted_at_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionValueStep6)?,
                member.publish_denied_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteValue5)).transpose()?,
                member.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteValue6)).transpose()?
            ],
        )?;
    }
    for device in &transition.devices {
        transaction.execute(
            r#"
            INSERT INTO space_membership_reconciliation_candidate_devices
              (job_id, participant_id, device_id, account_subject, device_binding_id,
               signing_public_key, key_package_bytes, device_state, admitted_at_epoch,
               revoked_at_epoch)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                &job.job_id,
                &device.participant_id,
                &device.device_id,
                &device.account_subject,
                &device.device_binding_id,
                &device.signing_public_key,
                &device.key_package_bytes,
                device.device_state.as_str(),
                to_i64(device.admitted_at_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionValueStep7)?,
                device.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteValue7)).transpose()?,
            ],
        )?;
    }
    for artifact in &transition.sync_transition.artifact_uploads {
        transaction.execute(
            r#"
            INSERT INTO space_membership_reconciliation_candidate_artifacts
              (job_id, upload_id, space_id, scope_id, stream_id, epoch, commit_bytes,
               welcome_target_device_id, welcome_bytes, removal_head_manifest)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
            "#,
            params![
                &job.job_id,
                &artifact.upload_id,
                artifact.space_id.as_str(),
                artifact.scope_id.as_str(),
                &artifact.stream_id,
                to_i64(artifact.epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStageSpaceMembershipEpochTransitionCandidateToConnectionWriteEpochEpochStep2)?,
                &artifact.commit_bytes,
                &artifact.welcome_target_device_id,
                &artifact.welcome_bytes,
                &artifact.removal_manifest_bytes,
            ],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

fn validate_admission_candidate_shape(
    transition: &SpaceMembershipEpochTransition,
) -> Result<(), StoreError> {
    let Some(admission) = transition.admission_candidate.as_ref() else {
        return Ok(());
    };
    let control = &transition
        .sync_transition
        .outbox_item
        .as_ref()
        .ok_or(StoreError::InvalidSpaceMembershipState)?
        .authorship
        .envelope();
    let job = &transition.reconciliation_job;
    let expected_document_stream = facets_sync::space_document_lane_stream_id(&job.space_id);
    let frozen_native_head = admission
        .frozen_heads
        .iter()
        .find(|head| head.stream_id == control.stream_id);
    let frozen_document_head = admission
        .frozen_heads
        .iter()
        .find(|head| head.stream_id == expected_document_stream);
    if admission.client_mutation_id != job.client_mutation_id
        || admission.lease_expires_at_unix_ms == 0
        || admission.frozen_heads.len() != 2
        || frozen_native_head.is_none()
        || frozen_document_head.is_none()
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    Ok(())
}

fn validate_admission_frozen_cut_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    transition: &SpaceMembershipEpochTransition,
    scope_id: &facets_sync::ScopeId,
    native_stream_id: &str,
) -> Result<(), StoreError> {
    let Some(admission) = transition.admission_candidate.as_ref() else {
        return Ok(());
    };
    let document_stream_id =
        facets_sync::space_document_lane_stream_id(&transition.reconciliation_job.space_id);
    for stream_id in [native_stream_id, document_stream_id.as_str()] {
        let frozen_head = admission
            .frozen_heads
            .iter()
            .find(|head| head.stream_id == stream_id)
            .ok_or(StoreError::InvalidSpaceMembershipState)?
            .relay_sequence;
        let accepted_cursor = if stream_id == document_stream_id {
            crate::load_document_route_cursor_from_connection(transaction, scope_id, stream_id)?
                .map(|cursor| cursor.accepted_cursor_sequence)
                .unwrap_or(0)
        } else {
            transaction
                .query_row(
                    "SELECT accepted_cursor_sequence
                     FROM sync_stream_authority
                     WHERE scope_id = ?1 AND stream_id = ?2",
                    params![scope_id.as_str(), stream_id],
                    |row| row.get::<_, Option<i64>>(0),
                )
                .optional()?
                .flatten()
                .map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlValidateAdmissionFrozenCutInTransactionReadValue))
                .transpose()?
                .unwrap_or(0)
        };
        if accepted_cursor > frozen_head
            || !crate::sync::own_publications_fill_relay_range_from_connection(
                transaction,
                scope_id,
                stream_id,
                accepted_cursor,
                frozen_head,
            )?
        {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
    }
    Ok(())
}

pub(crate) fn refresh_space_membership_removal_manifest_in_connection(
    connection: &mut Connection,
    job_id: &str,
    removal_manifest_bytes: Vec<u8>,
) -> Result<(), StoreError> {
    validate_job_id(job_id)?;
    if removal_manifest_bytes.is_empty() {
        return Err(StoreError::InvalidKeyingState);
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let eligible = transaction.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM space_membership_reconciliation_outbox job
             JOIN space_membership_reconciliation_candidates candidate
               ON candidate.job_id = job.job_id
             WHERE job.job_id = ?1
               AND job.operation IN ('remove-member', 'close-space')
               AND job.status = 'publishing'
               AND (SELECT COUNT(*)
                    FROM space_membership_reconciliation_candidate_artifacts artifact
                    WHERE artifact.job_id = job.job_id) = 1
         )",
        params![job_id],
        |row| row.get::<_, bool>(0),
    )?;
    if !eligible {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    exactly_one_row_changed(transaction.execute(
        "UPDATE space_membership_reconciliation_candidate_artifacts
         SET removal_head_manifest = ?1
         WHERE job_id = ?2",
        params![removal_manifest_bytes, job_id],
    )?)?;
    transaction.commit()?;
    Ok(())
}

fn staged_pre_admitted_member_deadline(
    raw: &RawMembershipCandidate,
) -> Result<Option<crate::PreAdmittedSpaceMemberDeadline>, StoreError> {
    match (
        raw.pre_admitted_deadline_space_id.as_ref(),
        raw.pre_admitted_deadline_participant_id.as_ref(),
        raw.pre_admitted_until_unix_ms,
    ) {
        (None, None, None) => Ok(None),
        (Some(space_id), Some(participant_id), Some(pre_admitted_until_unix_ms)) => {
            Ok(Some(crate::PreAdmittedSpaceMemberDeadline {
                space_id: space_id.clone(),
                participant_id: participant_id.clone(),
                pre_admitted_until_unix_ms: from_i64(pre_admitted_until_unix_ms, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStagedPreAdmittedMemberDeadlineReadPreAdmittedUntilUnixMs)?,
                invited_email: raw.pre_admitted_invited_email.clone(),
            }))
        }
        _ => Err(StoreError::InvalidSpaceMembershipState),
    }
}

struct RawMembershipCandidate {
    expected_base_authority_event_id: Option<String>,
    previous_epoch: i64,
    keying_scope_id: facets_sync::ScopeId,
    keying_stream_id: String,
    resulting_epoch: i64,
    serialized_group_state: Vec<u8>,
    exporter_secret: Vec<u8>,
    sync_authority_json: Vec<u8>,
    control_envelope_json: Vec<u8>,
    admission_candidate_json: Option<Vec<u8>>,
    authority_state: String,
    authority_last_event_id: String,
    pre_admitted_deadline_space_id: Option<facets_sync::SpaceId>,
    pre_admitted_deadline_participant_id: Option<String>,
    pre_admitted_until_unix_ms: Option<i64>,
    pre_admitted_invited_email: Option<String>,
}

pub(crate) fn load_space_membership_epoch_transition_candidate_from_connection(
    connection: &Connection,
    job_id: &str,
) -> Result<Option<SpaceMembershipEpochTransition>, StoreError> {
    validate_job_id(job_id)?;
    let raw = connection
        .query_row(
            "SELECT expected_base_authority_event_id, previous_epoch, keying_scope_id,
                    keying_stream_id, resulting_epoch, serialized_group_state, exporter_secret,
                    sync_authority_json, control_envelope_json, admission_candidate_json,
                    authority_state, authority_last_event_id, pre_admitted_deadline_space_id,
                    pre_admitted_deadline_participant_id, pre_admitted_until_unix_ms,
                    pre_admitted_invited_email
             FROM space_membership_reconciliation_candidates WHERE job_id = ?1",
            params![job_id],
            |row| {
                Ok(RawMembershipCandidate {
                    expected_base_authority_event_id: row.get(0)?,
                    previous_epoch: row.get(1)?,
                    keying_scope_id: row.get::<_, String>(2).map(Into::into)?,
                    keying_stream_id: row.get(3)?,
                    resulting_epoch: row.get(4)?,
                    serialized_group_state: row.get(5)?,
                    exporter_secret: row.get(6)?,
                    sync_authority_json: row.get(7)?,
                    control_envelope_json: row.get(8)?,
                    admission_candidate_json: row.get(9)?,
                    authority_state: row.get(10)?,
                    authority_last_event_id: row.get(11)?,
                    pre_admitted_deadline_space_id: row
                        .get::<_, Option<String>>(12)?
                        .map(Into::into),
                    pre_admitted_deadline_participant_id: row.get(13)?,
                    pre_admitted_until_unix_ms: row.get(14)?,
                    pre_admitted_invited_email: row.get(15)?,
                })
            },
        )
        .optional()?;
    let Some(raw) = raw else { return Ok(None) };
    let pre_admitted_member_deadline = staged_pre_admitted_member_deadline(&raw)?;
    let mut job = connection.query_row(
        "SELECT * FROM space_membership_reconciliation_outbox WHERE job_id = ?1",
        params![job_id],
        row_to_space_membership_reconciliation_job,
    )?;
    if job.operation == crate::SpaceMembershipReconciliationOperation::CloseSpace {
        job.base_epoch = from_i64(raw.previous_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadSpaceMembershipEpochTransitionCandidateFromConnectionValue)?;
        job.resulting_epoch = from_i64(raw.resulting_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadSpaceMembershipEpochTransitionCandidateFromConnectionValueStep2)?;
        job.revoked_at_epoch = Some(job.resulting_epoch);
    }
    let authority: NewSyncAuthorityState = serde_json::from_slice(&raw.sync_authority_json)
        .map_err(|_| {
            StoreError::Serialization(
                crate::StoreSerializationFailure::MembershipCandidateAuthorityDecode,
            )
        })?;
    let envelope = serde_json::from_slice(&raw.control_envelope_json).map_err(|_| {
        StoreError::Serialization(
            crate::StoreSerializationFailure::MembershipCandidateEnvelopeDecode,
        )
    })?;
    let admission_candidate = raw
        .admission_candidate_json
        .map(|bytes| serde_json::from_slice(&bytes))
        .transpose()
        .map_err(|_| {
            StoreError::Serialization(
                crate::StoreSerializationFailure::MembershipCandidateAdmissionDecode,
            )
        })?;
    let grant_provenance = admission_candidate
        .as_ref()
        .map(|candidate: &crate::SpaceAdmissionEpochCandidate| candidate.grant_provenance.clone());
    let devices = load_membership_candidate_devices(connection, &job)?;
    let artifact_uploads = load_membership_candidate_artifacts(connection, job_id)?;
    let transition = SpaceMembershipEpochTransition {
        expected_base_authority_event_id: raw.expected_base_authority_event_id,
        sync_transition: NewSyncEpochTransition {
            previous_epoch: from_i64(raw.previous_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadSpaceMembershipEpochTransitionCandidateFromConnectionValueStep3)?,
            epoch: NewSyncKeyingEpoch {
                epoch: OpenMlsPersistedEpoch {
                    scope_id: raw.keying_scope_id.clone().into_string(),
                    stream_id: raw.keying_stream_id.clone(),
                    epoch: from_i64(raw.resulting_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadSpaceMembershipEpochTransitionCandidateFromConnectionValueStep4)?,
                    serialized_group_state: zeroize::Zeroizing::new(raw.serialized_group_state),
                    exporter_secret: OpenMlsExporterSecret::from_bytes(raw.exporter_secret)
                        .map_err(StoreError::InvalidKeyingStateCrypto)?,
                },
                created_at_unix_ms: job.created_at_unix_ms,
            },
            authority,
            outbox_item: Some(NewSyncOutboxItem {
                authorship: SyncOutboxAuthorship::Authored { envelope },
            }),
            grant_provenance,
            artifact_uploads,
            capability_projection: None,
            pre_admitted_member_deadline,
            membership_reconciliation_job: None,
        },
        authority: crate::NewSpaceAuthorityRecord {
            space_id: job.space_id.clone(),
            authority_state: SpaceAuthorityState::from_str(&raw.authority_state)?,
            current_epoch: job.resulting_epoch,
            accepted_epoch: job.resulting_epoch,
            sync_scope_id: raw.keying_scope_id,
            sync_stream_id: raw.keying_stream_id,
            last_authority_event_id: Some(raw.authority_last_event_id),
        },
        members: load_membership_candidate_members(connection, &job)?,
        devices,
        reconciliation_job: job.intent(),
        admission_candidate,
    };
    validate_space_membership_epoch_transition_shape(&transition)?;
    Ok(Some(transition))
}

fn load_membership_candidate_members(
    connection: &Connection,
    job: &StoredSpaceMembershipReconciliationJob,
) -> Result<Vec<NewSpaceMemberAuthorityRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT participant_id, account_subject, role, membership_state,
                granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch
         FROM space_membership_reconciliation_candidate_members WHERE job_id = ?1 ORDER BY participant_id",
    )?;
    let rows = statement.query_map(params![&job.job_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, i64>(4)?,
            row.get::<_, Option<i64>>(5)?,
            row.get::<_, Option<i64>>(6)?,
        ))
    })?;
    rows.map(|row| {
        let row = row?;
        Ok(NewSpaceMemberAuthorityRecord {
            space_id: job.space_id.clone(),
            participant_id: row.0,
            account_subject: row.1,
            role: crate::space_role_from_str(&row.2)?,
            membership_state: SpaceMembershipState::from_str(&row.3)?,
            granted_at_epoch: from_i64(row.4, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadMembershipCandidateMembersReadRow4)?,
            publish_denied_at_epoch: row.5.map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadMembershipCandidateMembersReadValue)).transpose()?,
            revoked_at_epoch: row.6.map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadMembershipCandidateMembersReadValue2)).transpose()?,
        })
    })
    .collect()
}

fn load_membership_candidate_devices(
    connection: &Connection,
    job: &StoredSpaceMembershipReconciliationJob,
) -> Result<Vec<crate::NewSpaceDeviceAuthorityRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT participant_id, device_id, account_subject, device_binding_id,
                signing_public_key, key_package_bytes, device_state, admitted_at_epoch,
                revoked_at_epoch
         FROM space_membership_reconciliation_candidate_devices
         WHERE job_id = ?1 ORDER BY participant_id, device_id",
    )?;
    let rows = statement.query_map(params![&job.job_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Vec<u8>>(4)?,
            row.get::<_, Vec<u8>>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, i64>(7)?,
            row.get::<_, Option<i64>>(8)?,
        ))
    })?;
    rows.map(|row| {
        let row = row?;
        Ok(crate::NewSpaceDeviceAuthorityRecord {
            space_id: job.space_id.clone(),
            participant_id: row.0,
            device_id: row.1,
            account_subject: row.2,
            device_binding_id: row.3,
            signing_public_key: row.4,
            key_package_bytes: row.5,
            device_state: SpaceDeviceState::from_str(&row.6)?,
            admitted_at_epoch: from_i64(row.7, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadMembershipCandidateDevicesReadRow7)?,
            revoked_at_epoch: row.8.map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadMembershipCandidateDevicesReadValue)).transpose()?,
        })
    })
    .collect()
}

pub(crate) fn staged_space_membership_commit_is_held_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    epoch: u64,
    commit_bytes: &[u8],
) -> Result<bool, StoreError> {
    connection
        .query_row(
            "SELECT EXISTS (
                SELECT 1 FROM space_membership_reconciliation_candidate_artifacts artifact
                JOIN space_membership_reconciliation_candidates candidate
                  ON candidate.job_id = artifact.job_id
                WHERE artifact.scope_id = ?1 AND artifact.epoch = ?2
                  AND artifact.commit_bytes = ?3
             )",
            params![scope_id.as_str(), to_i64(epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlStagedSpaceMembershipCommitIsHeldInConnectionWriteEpoch)?, commit_bytes],
            |row| row.get::<_, bool>(0),
        )
        .map_err(StoreError::from)
}

fn load_membership_candidate_artifacts(
    connection: &Connection,
    job_id: &str,
) -> Result<Vec<NewSyncMlsArtifactUpload>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT upload_id, space_id, scope_id, stream_id, epoch, commit_bytes,
                welcome_target_device_id, welcome_bytes, removal_head_manifest
         FROM space_membership_reconciliation_candidate_artifacts
         WHERE job_id = ?1 ORDER BY upload_id",
    )?;
    let rows = statement.query_map(params![job_id], |row| {
        Ok(NewSyncMlsArtifactUpload {
            upload_id: row.get(0)?,
            space_id: row.get::<_, String>(1).map(Into::into)?,
            scope_id: row.get::<_, String>(2).map(Into::into)?,
            stream_id: row.get(3)?,
            epoch: from_i64(row.get(4)?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlLoadMembershipCandidateArtifactsReadColumn4).map_err(rusqlite::Error::from)?,
            commit_bytes: row.get(5)?,
            welcome_target_device_id: row.get(6)?,
            welcome_bytes: row.get(7)?,
            removal_manifest_bytes: row.get(8)?,
        })
    })?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

pub(crate) fn promote_space_membership_epoch_transition_candidate_to_connection(
    connection: &mut Connection,
    job_id: &str,
    control_relay_sequence: u64,
) -> Result<StoredSyncEpochTransition, StoreError> {
    validate_job_id(job_id)?;
    if control_relay_sequence == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let transition =
        load_space_membership_epoch_transition_candidate_from_connection(&transaction, job_id)?
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
    let closure = if transition.reconciliation_job.operation
        == crate::SpaceMembershipReconciliationOperation::CloseSpace
    {
        let job = &transition.reconciliation_job;
        let vault_id = transaction.query_row(
            "SELECT vault_id FROM vault_workspace_grants WHERE space_id = ?1 AND scope_id = ?2 AND stream_id = ?3
             AND account_subject = ?4 AND participant_id = ?5 AND space_device_label = ?6 AND grant_state = 'active'",
            params![job.space_id.as_str(), transition.authority.sync_scope_id.as_str(), &transition.authority.sync_stream_id,
                &job.actor_account_id, &job.actor_member_id, &job.actor_device_id], |row| row.get::<_, String>(0),
        ).optional()?.ok_or(StoreError::InvalidVaultAuthorityState { cause: crate::StoreVaultAuthorityCause::Direct })?;
        let [artifact] = transition.sync_transition.artifact_uploads.as_slice() else {
            return Err(StoreError::InvalidKeyingState);
        };
        let marker = facets_crypto::OpenMlsSpaceClosureMarker::new(
            &job.space_id,
            &transition.authority.sync_scope_id,
            job.resulting_epoch,
        )
        .map_err(StoreError::InvalidKeyingStateCrypto)?;
        Some((
            crate::LocalSpaceClosureTransition {
                vault_id,
                space_id: job.space_id.clone(),
                scope_id: transition.authority.sync_scope_id.clone(),
                closed_at_epoch: job.resulting_epoch,
            },
            facets_crypto::mls_commit_sha256_hex(&artifact.commit_bytes),
            marker,
        ))
    } else {
        None
    };
    let published_welcome_epoch = transition
        .sync_transition
        .artifact_uploads
        .iter()
        .find(|artifact| artifact.welcome_target_device_id.is_some())
        .map(|artifact| artifact.epoch);
    let space_id = transition.reconciliation_job.space_id.clone();
    let commit_can_be_sent_again = transition.admission_candidate.is_none()
        && transition.reconciliation_job.operation
            != crate::SpaceMembershipReconciliationOperation::CloseSpace;
    let stored =
        commit_space_membership_epoch_transition_in_transaction(&transaction, transition, true)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlPromoteSpaceMembershipEpochTransitionCandidateToConnectionCheckClock, prior_cause: None })?;
    prune_retained_authored_membership_commits_in_transaction(
        &transaction,
        to_i64(
            now.saturating_sub(facets_sync::SYNC_OUTBOX_ACKNOWLEDGED_RETENTION_MS),
            crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlPruneRetainedAuthoredCommitsWriteCutoff,
        )?,
    )?;
    let outbox = stored
        .outbox_item
        .as_ref()
        .ok_or(StoreError::InvalidSpaceMembershipState)?;
    crate::mark_sync_outbox_published_in_transaction(
        &transaction,
        outbox.outbox_id,
        now,
        control_relay_sequence,
    )?;
    crate::confirm_outbox_lane_publication_in_transaction(
        &transaction,
        outbox.outbox_id,
        control_relay_sequence,
    )?;
    if let Some(admitted_at_epoch) = published_welcome_epoch {
        crate::advance_membership_lifecycle_for_space_epoch_in_connection(
            &transaction,
            &space_id,
            admitted_at_epoch,
            crate::MembershipLifecycleObserverRole::Inviter,
            crate::MembershipLifecycleMilestone::WelcomePublished,
        )?;
    }
    if let Some((closure, identity, marker)) = closure {
        crate::record_sync_mls_processed_commit_evidence_in_transaction(
            &transaction,
            &closure.scope_id,
            &stored.authority.authority.stream_id,
            &crate::StoredSyncMlsProcessedCommitEvidence {
                epoch: closure.closed_at_epoch,
                update_path_present: true,
                created_at_unix_ms: now,
                commit_identity: Some(identity),
                authenticated_closure: Some(marker),
                applied: true,
            },
        )?;
        crate::apply_local_space_closure_in_transaction(&transaction, &closure, now)?;
    }
    transaction
        .execute(
            "UPDATE space_membership_reconciliation_outbox
             SET status = 'accepted', next_retry_unix_ms = NULL, wait_kind = NULL, last_error_class = NULL,
                 updated_at_unix_ms = ?1, accepted_at_unix_ms = ?1
             WHERE job_id = ?2 AND status IN ('pending', 'publishing', 'failed-retryable')",
            params![to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlPromoteSpaceMembershipEpochTransitionCandidateToConnectionWriteNow)?, job_id],
        )
        .and_then(exactly_one_row_changed)?;
    if !commit_can_be_sent_again {
        transaction.execute(
            "DELETE FROM space_membership_reconciliation_candidate_artifacts WHERE job_id = ?1",
            params![job_id],
        )?;
    }
    transaction
        .execute(
            "DELETE FROM space_membership_reconciliation_candidates WHERE job_id = ?1",
            params![job_id],
        )
        .and_then(exactly_one_row_changed)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn terminalize_space_membership_epoch_transition_candidate_to_connection(
    connection: &mut Connection,
    job_id: &str,
    failure: SpaceMembershipReconciliationFailure,
) -> Result<(), StoreError> {
    validate_space_membership_reconciliation_failure_for_status(
        &failure,
        SpaceMembershipReconciliationStatus::FailedTerminal,
        None,
    )?;
    discard_space_membership_candidate_to_connection(
        connection,
        job_id,
        CandidateDiscard::Terminal(failure),
    )
    .map(|_| ())
}

pub(crate) fn reset_queued_membership_intent_after_epoch_conflict_to_connection(
    connection: &mut Connection,
    job_id: &str,
) -> Result<(), StoreError> {
    discard_space_membership_candidate_to_connection(
        connection,
        job_id,
        CandidateDiscard::QueuedIntentReauthor,
    )
    .map(|_| ())
}

pub(crate) fn reset_expired_space_admission_candidate_to_connection(
    connection: &mut Connection,
    job_id: &str,
    now_unix_ms: u64,
) -> Result<bool, StoreError> {
    discard_space_membership_candidate_to_connection(
        connection,
        job_id,
        CandidateDiscard::ExpiredAdmissionReauthor { now_unix_ms },
    )
}

enum CandidateDiscard {
    Terminal(SpaceMembershipReconciliationFailure),
    QueuedIntentReauthor,
    ExpiredAdmissionReauthor { now_unix_ms: u64 },
}

fn discard_space_membership_candidate_to_connection(
    connection: &mut Connection,
    job_id: &str,
    discard: CandidateDiscard,
) -> Result<bool, StoreError> {
    validate_job_id(job_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let transition =
        load_space_membership_epoch_transition_candidate_from_connection(&transaction, job_id)?
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
    if let CandidateDiscard::ExpiredAdmissionReauthor { now_unix_ms } = discard {
        let admission = transition
            .admission_candidate
            .as_ref()
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
        if admission.lease_expires_at_unix_ms > now_unix_ms {
            return Ok(false);
        }
    }
    if matches!(discard, CandidateDiscard::QueuedIntentReauthor) {
        let job = &transition.reconciliation_job;
        if super::queued_space_membership_intent_authority_event_id(job.operation, job_id).is_none()
        {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
        let authority = load_space_authority_record_from_connection(&transaction, &job.space_id)?
            .ok_or(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        })?;
        if authority.current_epoch <= job.base_epoch
            || authority.accepted_epoch != authority.current_epoch
        {
            return Err(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            });
        }
        if job.operation == crate::SpaceMembershipReconciliationOperation::CloseSpace {
            let mut current_attempt = job.clone();
            current_attempt.base_epoch = authority.current_epoch;
            current_attempt.resulting_epoch = authority
            .current_epoch
            .checked_add(1)
            .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionCheckCurrentEpoch, prior_cause: None })?;
            current_attempt.revoked_at_epoch = Some(current_attempt.resulting_epoch);
            super::validate_space_closure_actor_in_connection(&transaction, &current_attempt)?;
            for epoch in (job.base_epoch + 1)..=authority.current_epoch {
                let evidence = crate::load_sync_mls_processed_commit_evidence_from_connection(
                    &transaction,
                    &authority.sync_scope_id,
                    &authority.sync_stream_id,
                    epoch,
                )?
                .ok_or(StoreError::InvalidKeyingState)?;
                if evidence.commit_identity.is_none() || evidence.authenticated_closure.is_some() {
                    return Err(StoreError::InvalidKeyingState);
                }
            }
        }
    }
    let control_envelope = &transition
        .sync_transition
        .outbox_item
        .as_ref()
        .ok_or(StoreError::InvalidSpaceMembershipState)?
        .authorship
        .envelope();
    {
        let envelope = control_envelope;
        let header =
            facets_authority_judge::parse_relay_signed_header(envelope).map_err(|error| {
                StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::CandidateDiscardHeader(error),
                }
            })?;
        let protection_profile = envelope.protection_profile();
        let sender = crate::load_sync_lane_sender_state_from_connection(
            &transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            protection_profile,
            match protection_profile {
                facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage => envelope.epoch,
                facets_sync::SyncProtectionProfile::SpaceDocumentEpoch => 0,
            },
            &header.author_device_id,
        )?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
        if sender.highest_allocated_sequence != envelope.lane_sequence
            || sender.confirmed_sequence >= envelope.lane_sequence
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        let canonical_owner_exists = transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM sync_outbox
                 WHERE scope_id = ?1 AND stream_id = ?2 AND epoch = ?3
                   AND lane_sequence = ?4 AND author_device_id = ?5
             )",
            params![
                envelope.scope_id.as_str(),
                &envelope.stream_id,
                to_i64(envelope.epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionWriteEpochEpoch)?,
                to_i64(envelope.lane_sequence, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionWriteValue2)?,
                &header.author_device_id,
            ],
            |row| row.get::<_, bool>(0),
        )?;
        let receipt_exists = transaction.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM sync_lane_publication_receipts
                 WHERE scope_id = ?1 AND lane_id = ?2 AND protection_profile = ?3
                   AND generation_epoch = ?4
                   AND author_device_id = ?5 AND lane_sequence = ?6
             )",
            params![
                envelope.scope_id.as_str(),
                &envelope.stream_id,
                protection_profile.as_str(),
                to_i64(match protection_profile {
                    facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage => envelope.epoch,
                    facets_sync::SyncProtectionProfile::SpaceDocumentEpoch => 0,
                }, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionWriteValue)?,
                &header.author_device_id,
                to_i64(envelope.lane_sequence, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionWriteValue2Step2)?,
            ],
            |row| row.get::<_, bool>(0),
        )?;
        if canonical_owner_exists || receipt_exists {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        crate::rollback_unconfirmed_lane_reservation_in_transaction(
            &transaction,
            &envelope.scope_id,
            &envelope.stream_id,
            protection_profile,
            match protection_profile {
                facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage => envelope.epoch,
                facets_sync::SyncProtectionProfile::SpaceDocumentEpoch => 0,
            },
            &header.author_device_id,
            envelope.lane_sequence,
            facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionCheckClock, prior_cause: None })?,
        )?;
    }
    transaction.execute(
        "DELETE FROM space_membership_reconciliation_candidate_artifacts WHERE job_id = ?1",
        params![job_id],
    )?;
    transaction
        .execute(
            "DELETE FROM space_membership_reconciliation_candidates WHERE job_id = ?1",
            params![job_id],
        )
        .and_then(exactly_one_row_changed)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionCheckClockStep2, prior_cause: None })?;
    match discard {
        CandidateDiscard::QueuedIntentReauthor => transaction.execute(
            "UPDATE space_membership_reconciliation_outbox
             SET authority_event_id = ?1, status = CASE WHEN status = 'publishing' THEN 'publishing' ELSE 'pending' END,
                 next_retry_unix_ms = NULL, wait_kind = NULL,
                 last_error_class = NULL, updated_at_unix_ms = ?2
             WHERE job_id = ?3 AND status IN ('pending', 'publishing', 'failed-retryable')",
            params![super::queued_space_membership_intent_authority_event_id(transition.reconciliation_job.operation, job_id).ok_or(StoreError::InvalidSpaceMembershipState)?, to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionWriteNow)?, job_id],
        ),
        CandidateDiscard::ExpiredAdmissionReauthor { .. } => transaction.execute(
            "DELETE FROM space_membership_reconciliation_outbox
             WHERE job_id = ?1 AND status IN ('pending', 'publishing', 'failed-retryable')",
            params![job_id],
        ),
        CandidateDiscard::Terminal(failure) => transaction.execute(
            "UPDATE space_membership_reconciliation_outbox
             SET status = 'failed-terminal', attempt_count = attempt_count + 1,
                 next_retry_unix_ms = NULL, wait_kind = NULL, last_error_class = ?1,
                 updated_at_unix_ms = ?2, accepted_at_unix_ms = NULL
             WHERE job_id = ?3 AND status IN ('pending', 'publishing', 'failed-retryable')",
            params![&failure.error_class, to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlDiscardSpaceMembershipCandidateToConnectionWriteNowStep2)?, job_id],
        ),
    }
    .and_then(exactly_one_row_changed)?;
    transaction.commit()?;
    Ok(true)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetainedAuthoredMembershipCommit {
    pub job: StoredSpaceMembershipReconciliationJob,
    pub control_envelope: facets_sync::SyncEnvelope,
    pub artifact: NewSyncMlsArtifactUpload,
}

pub(crate) fn load_retained_authored_membership_commits_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<RetainedAuthoredMembershipCommit>, StoreError> {
    crate::validate_space_id(space_id)?;
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlRetainedAuthoredCommitCheckClock,
        prior_cause: None,
    })?;
    let cutoff = to_i64(
        now_unix_ms.saturating_sub(facets_sync::SYNC_OUTBOX_ACKNOWLEDGED_RETENTION_MS),
        crate::StoreNumericField::SpacesSpaceMembershipReconciliationCandidateSqlRetainedAuthoredCommitCutoff,
    )?;
    let mut statement = connection.prepare(
        "SELECT job.*
         FROM space_membership_reconciliation_outbox job
         WHERE job.space_id = ?1
           AND job.status = 'accepted'
           AND job.accepted_at_unix_ms > ?2
           AND EXISTS (
             SELECT 1 FROM space_membership_reconciliation_candidate_artifacts artifact
             WHERE artifact.job_id = job.job_id
           )
           AND NOT EXISTS (
             SELECT 1 FROM space_membership_reconciliation_candidates candidate
             WHERE candidate.job_id = job.job_id
           )
         ORDER BY job.resulting_epoch ASC",
    )?;
    let jobs = statement
        .query_map(
            params![space_id.as_str(), cutoff],
            super::row_to_space_membership_reconciliation_job,
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut retained = Vec::new();
    for job in jobs {
        let mut artifacts = load_membership_candidate_artifacts(connection, &job.job_id)?;
        let (Some(artifact), None) = (artifacts.pop(), artifacts.pop()) else {
            continue;
        };
        if artifact.epoch != job.resulting_epoch {
            continue;
        }
        let Some(control_envelope) =
            crate::sync::load_acknowledged_membership_control_envelope_in_connection(
                connection,
                &artifact.scope_id,
                &artifact.stream_id,
                artifact.epoch,
                &job.actor_device_id,
            )?
        else {
            continue;
        };
        retained.push(RetainedAuthoredMembershipCommit {
            job,
            control_envelope,
            artifact,
        });
    }
    Ok(retained)
}

fn prune_retained_authored_membership_commits_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    acknowledged_cutoff_unix_ms: i64,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM space_membership_reconciliation_candidate_artifacts
         WHERE job_id IN (
           SELECT job_id FROM space_membership_reconciliation_outbox
           WHERE status <> 'accepted' OR accepted_at_unix_ms <= ?1
         )
           AND job_id NOT IN (
             SELECT job_id FROM space_membership_reconciliation_candidates
           )",
        params![acknowledged_cutoff_unix_ms],
    )?;
    Ok(())
}
