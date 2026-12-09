use crate::validation::required_text_is_invalid;
use std::collections::BTreeSet;

#[path = "space_membership_reconciliation_candidate_sql.rs"]
mod candidate_sql;
pub use candidate_sql::RetainedAuthoredMembershipCommit;
pub(crate) use candidate_sql::{
    another_membership_change_holds_space_epoch_in_connection,
    load_retained_authored_membership_commits_from_connection,
    load_space_membership_epoch_transition_candidate_from_connection,
    promote_space_membership_epoch_transition_candidate_to_connection,
    refresh_space_membership_removal_manifest_in_connection,
    reset_expired_space_admission_candidate_to_connection,
    reset_queued_membership_intent_after_epoch_conflict_to_connection,
    stage_space_membership_epoch_transition_candidate_to_connection,
    staged_space_membership_commit_is_held_in_connection,
    terminalize_space_membership_epoch_transition_candidate_to_connection,
};

use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use crate::{
    from_i64, load_space_authority_record_from_connection,
    save_space_authority_record_in_connection, save_space_device_authority_record_in_connection,
    save_space_member_authority_record_in_connection,
    save_sync_epoch_transition_with_derived_fanout_in_transaction, to_i64,
    validate_new_space_membership_reconciliation_job,
    validate_new_space_membership_relay_roster_projection,
    validate_space_membership_reconciliation_failure_for_status,
    NewSpaceMembershipReconciliationJob, NewSpaceMembershipRelayRosterMember,
    NewSpaceMembershipRelayRosterProjection, SpaceAuthorityState, SpaceMembershipEpochTransition,
    SpaceMembershipReconciliationFailure, SpaceMembershipReconciliationOperation,
    SpaceMembershipReconciliationStatus, SpaceMembershipState, StoreError,
    StoredSpaceMembershipReconciliationJob, StoredSpaceMembershipRelayRosterMember,
    StoredSpaceMembershipRelayRosterProjection, StoredSyncEpochTransition,
};

fn validate_space_membership_epoch_transition_shape(
    transition: &SpaceMembershipEpochTransition,
) -> Result<(), StoreError> {
    validate_new_space_membership_reconciliation_job(&transition.reconciliation_job)?;
    let job = &transition.reconciliation_job;
    let next_sync_authority = &transition.sync_transition.authority.authority;
    let reconciliation_frontier_matches =
        membership_reconciliation_frontier_matches(job, next_sync_authority)?;
    let closing = job.operation == SpaceMembershipReconciliationOperation::CloseSpace;
    let admitting = transition.admission_candidate.is_some();
    let member = transition
        .members
        .iter()
        .find(|member| member.participant_id == job.target_member_id)
        .ok_or(StoreError::InvalidSpaceMembershipState)?;
    if (!closing && transition.members.len() != 1)
        || member.space_id != job.space_id
        || member.participant_id != job.target_member_id
        || member.account_subject != job.target_account_subject
        || transition.authority.space_id != job.space_id
        || transition.authority.current_epoch != job.resulting_epoch
        || transition.authority.accepted_epoch != job.resulting_epoch
        || transition.authority.last_authority_event_id.as_deref()
            != Some(next_sync_authority.authority_frontier_id.as_str())
        || next_sync_authority.space_id != job.space_id
        || next_sync_authority.accepted_epoch != job.resulting_epoch
        || !reconciliation_frontier_matches
        || transition.sync_transition.previous_epoch != job.base_epoch
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let admitted_devices_match = (!admitting && transition.devices.is_empty())
        || (admitting
            && !transition.devices.is_empty()
            && transition.devices.iter().all(|device| {
                device.participant_id == job.target_member_id
                    && device.device_state == crate::SpaceDeviceState::Active
                    && device.admitted_at_epoch == job.resulting_epoch
                    && device.revoked_at_epoch.is_none()
            }));
    let own_device_retired = !admitting
        && transition.devices.len() == 1
        && transition.devices[0].participant_id == job.target_member_id
        && transition.devices[0].device_id != job.actor_device_id
        && transition.devices[0].device_state == crate::SpaceDeviceState::Revoked
        && transition.devices[0].revoked_at_epoch == Some(job.resulting_epoch);
    match job.operation {
        SpaceMembershipReconciliationOperation::AdvanceEpoch
            if member.membership_state == SpaceMembershipState::Active
                && member.role == job.to_role
                && job.from_role == job.to_role
                && member.revoked_at_epoch.is_none()
                && (admitted_devices_match || own_device_retired) => {}
        SpaceMembershipReconciliationOperation::RemoveMember
            if member.membership_state == SpaceMembershipState::Revoked
                && member.revoked_at_epoch == Some(job.resulting_epoch) => {}
        SpaceMembershipReconciliationOperation::UpdateMemberRole
            if member.membership_state == SpaceMembershipState::Active
                && member.role == job.to_role
                && member.revoked_at_epoch.is_none()
                && admitted_devices_match => {}
        SpaceMembershipReconciliationOperation::CloseSpace
            if transition.authority.authority_state == SpaceAuthorityState::Closed
                && job.base_epoch.checked_add(1) == Some(job.resulting_epoch)
                && transition.members.iter().all(|member| {
                    member.space_id == job.space_id
                        && member.membership_state == SpaceMembershipState::Revoked
                        && member.revoked_at_epoch == Some(job.resulting_epoch)
                }) => {}
        _ => return Err(StoreError::InvalidSpaceMembershipState),
    }
    if closing
        || admitting
        || matches!(
            job.operation,
            SpaceMembershipReconciliationOperation::RemoveMember
                | SpaceMembershipReconciliationOperation::UpdateMemberRole
        )
    {
        let outbox = transition
            .sync_transition
            .outbox_item
            .as_ref()
            .ok_or(StoreError::InvalidSpaceMembershipState)?;
        let header =
            facets_authority_judge::parse_relay_signed_header(outbox.authorship.envelope())
                .map_err(|error| StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::MembershipTransitionHeader(error),
                })?;
        if header.author_participant_id != job.actor_member_id
            || header.author_device_id != job.actor_device_id
            || (!closing && header.authority_frontier_id != job.authority_event_id)
        {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
    }
    let member_ids = transition
        .members
        .iter()
        .map(|member| member.participant_id.as_str())
        .collect::<BTreeSet<_>>();
    let device_ids = transition
        .devices
        .iter()
        .map(|device| {
            (
                &device.participant_id,
                &device.device_id,
                device.admitted_at_epoch,
            )
        })
        .collect::<BTreeSet<_>>();
    if member_ids.len() != transition.members.len() || device_ids.len() != transition.devices.len()
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    if transition.devices.iter().any(|device| {
        device.space_id != job.space_id
            || !member_ids.contains(device.participant_id.as_str())
            || if admitting {
                device.device_state != crate::SpaceDeviceState::Active
                    || device.admitted_at_epoch != job.resulting_epoch
                    || device.revoked_at_epoch.is_some()
            } else {
                device.device_state != crate::SpaceDeviceState::Revoked
                    || device.revoked_at_epoch != Some(job.resulting_epoch)
            }
    }) {
        return Err(StoreError::InvalidSpaceMembershipState);
    }

    Ok(())
}

fn validate_space_closure_candidate_in_transaction(
    transaction: &Transaction<'_>,
    transition: &SpaceMembershipEpochTransition,
) -> Result<(), StoreError> {
    let job = &transition.reconciliation_job;
    validate_space_closure_actor_in_connection(transaction, job)?;
    let members =
        crate::load_space_member_authority_records_from_connection(transaction, &job.space_id)?;
    let active_members = members
        .iter()
        .filter(|member| member.membership_state == SpaceMembershipState::Active)
        .collect::<Vec<_>>();
    if active_members.len() != transition.members.len()
        || active_members.iter().any(|canonical| {
            !transition.members.iter().any(|member| {
                member.participant_id == canonical.participant_id
                    && member.account_subject == canonical.account_subject
                    && member.role == canonical.role
                    && member.granted_at_epoch == canonical.granted_at_epoch
                    && member.publish_denied_at_epoch == canonical.publish_denied_at_epoch
                    && member.granted_at_epoch < job.resulting_epoch
            })
        })
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let devices =
        crate::load_space_device_authority_records_from_connection(transaction, &job.space_id)?;
    let active_devices = devices
        .iter()
        .filter(|device| device.device_state == crate::SpaceDeviceState::Active)
        .collect::<Vec<_>>();
    if active_devices.len() != transition.devices.len()
        || active_devices.iter().any(|canonical| {
            !transition.devices.iter().any(|device| {
                device.participant_id == canonical.participant_id
                    && device.device_id == canonical.device_id
                    && device.account_subject == canonical.account_subject
                    && device.device_binding_id == canonical.device_binding_id
                    && device.signing_public_key == canonical.signing_public_key
                    && device.key_package_bytes == canonical.key_package_bytes
                    && device.admitted_at_epoch == canonical.admitted_at_epoch
                    && device.admitted_at_epoch < job.resulting_epoch
            })
        })
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let canonical_sync = crate::load_sync_authority_state_from_transaction(
        transaction,
        &transition.authority.sync_scope_id,
        &transition.authority.sync_stream_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    let mut expected_members = canonical_sync.authority.participants;
    for member in &mut expected_members {
        if member.member_state == crate::SyncMemberState::Active {
            member.member_state = crate::SyncMemberState::Removed;
            member.removed_at_epoch = Some(job.resulting_epoch);
        }
    }
    let mut expected_devices = canonical_sync.authority.devices;
    for device in &mut expected_devices {
        if device.device_state == crate::SyncDeviceState::Active {
            device.device_state = crate::SyncDeviceState::Revoked;
            device.revoked_at_epoch = Some(job.resulting_epoch);
        }
    }
    let next = &transition.sync_transition.authority.authority;
    if next.participants.len() != expected_members.len()
        || next.devices.len() != expected_devices.len()
        || expected_members
            .iter()
            .any(|member| !next.participants.contains(member))
        || expected_devices
            .iter()
            .any(|device| !next.devices.contains(device))
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    Ok(())
}

fn validate_space_closure_actor_in_connection(
    connection: &Connection,
    job: &NewSpaceMembershipReconciliationJob,
) -> Result<(), StoreError> {
    let authorized = connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM space_authority authority
         JOIN space_member_authority member ON member.space_id = authority.space_id
         JOIN space_device_authority device ON device.space_id = member.space_id AND device.participant_id = member.participant_id
         WHERE authority.space_id = ?1 AND authority.authority_state = 'active'
           AND authority.current_epoch = ?2 AND authority.accepted_epoch = ?2
           AND member.participant_id = ?3 AND member.account_subject = ?4 AND member.role_label = 'owner'
           AND member.membership_state = 'active' AND member.revoked_at_epoch IS NULL
           AND member.granted_at_epoch = ?6 AND member.granted_at_epoch <= ?2
           AND device.device_id = ?5 AND device.account_subject = ?4 AND device.device_state = 'active'
           AND device.revoked_at_epoch IS NULL AND device.admitted_at_epoch <= ?2)",
        params![job.space_id.as_str(), to_i64(job.base_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlValidateSpaceClosureActorInConnectionWriteJobBaseEpoch)?, &job.actor_member_id, &job.actor_account_id,
            &job.actor_device_id, to_i64(job.granted_at_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlValidateSpaceClosureActorInConnectionWriteJobGrantedAtEpoch)?], |row| row.get::<_, bool>(0),
    )?;
    if !authorized {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn commit_space_membership_epoch_transition_in_transaction(
    transaction: &Transaction<'_>,
    mut transition: SpaceMembershipEpochTransition,
    lane_already_reserved: bool,
) -> Result<StoredSyncEpochTransition, StoreError> {
    let job = &transition.reconciliation_job;
    let reserved = transaction
        .query_row(
            "SELECT *
             FROM space_membership_reconciliation_outbox
             WHERE space_id = ?1 AND client_mutation_id = ?2",
            params![job.space_id.as_str(), &job.client_mutation_id],
            row_to_space_membership_reconciliation_job,
        )
        .optional()?;
    if reserved.as_ref().is_some_and(|reserved| {
        !matches!(
            reserved.status,
            SpaceMembershipReconciliationStatus::Pending
                | SpaceMembershipReconciliationStatus::Publishing
        ) || !(stored_job_matches_new_job(reserved, job)
            || (reserved.authority_event_id == job.authority_event_id
                && reserved.matches_closure_attempt(job)))
    }) {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let existing =
        load_space_authority_record_from_connection(transaction, &transition.authority.space_id)?
            .ok_or(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        })?;
    if existing.current_epoch != job.base_epoch
        || existing.last_authority_event_id != transition.expected_base_authority_event_id
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    if job.operation == SpaceMembershipReconciliationOperation::RemoveMember {
        let submitted_device_grants = transition
            .devices
            .iter()
            .map(|device| {
                (
                    device.participant_id.as_str(),
                    device.device_id.as_str(),
                    device.admitted_at_epoch,
                )
            })
            .collect::<BTreeSet<_>>();
        let mut statement = transaction.prepare(
            "SELECT participant_id, device_id, admitted_at_epoch
             FROM space_device_authority
             WHERE space_id = ?1
               AND participant_id = ?2
               AND device_state = 'active'
               AND revoked_at_epoch IS NULL",
        )?;
        let active_device_grants = statement
            .query_map(
                params![job.space_id.as_str(), &job.target_member_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                },
            )?
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .map(|(participant_id, device_id, admitted_at_epoch)| {
                Ok((participant_id, device_id, from_i64(admitted_at_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlCommitSpaceMembershipEpochTransitionInTransactionReadAdmittedAtEpoch)?))
            })
            .collect::<Result<Vec<_>, StoreError>>()?;
        if active_device_grants.len() != submitted_device_grants.len()
            || active_device_grants.iter().any(|grant| {
                !submitted_device_grants.contains(&(grant.0.as_str(), grant.1.as_str(), grant.2))
            })
        {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
    }

    if job.operation == SpaceMembershipReconciliationOperation::CloseSpace {
        validate_space_closure_candidate_in_transaction(transaction, &transition)?;
    }
    let staged_pre_admitted_member_deadline = lane_already_reserved
        .then(|| {
            transition
                .sync_transition
                .pre_admitted_member_deadline
                .take()
        })
        .flatten();
    let stored_sync = if lane_already_reserved {
        crate::save_staged_membership_sync_epoch_transition_in_transaction(
            transaction,
            transition.sync_transition,
        )?
    } else {
        save_sync_epoch_transition_with_derived_fanout_in_transaction(
            transaction,
            transition.sync_transition,
        )?
    };
    let mut authority = transition.authority;
    if job.operation == SpaceMembershipReconciliationOperation::CloseSpace {
        authority.authority_state = existing.authority_state;
        save_space_authority_record_in_connection(transaction, authority)?;
    } else {
        save_space_authority_record_in_connection(transaction, authority)?;
        for member in transition.members {
            save_space_member_authority_record_in_connection(transaction, member)?;
        }
        for device in transition.devices {
            save_space_device_authority_record_in_connection(transaction, device)?;
        }
        if let Some(deadline) = staged_pre_admitted_member_deadline.as_ref() {
            crate::record_pre_admitted_member_deadline_for_authority_in_transaction(
                transaction,
                deadline,
                &stored_sync.authority.authority,
            )?;
        }
    }
    if reserved.is_some() {
        let updated = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlCommitSpaceMembershipEpochTransitionInTransactionCheckClock, prior_cause: None })?;
        transaction
            .execute(
                "UPDATE space_membership_reconciliation_outbox
                 SET status = 'pending', wait_kind = NULL, updated_at_unix_ms = ?1
                 WHERE job_id = ?2 AND status IN ('pending', 'publishing')",
                params![to_i64(updated, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlCommitSpaceMembershipEpochTransitionInTransactionWriteUpdated)?, &job.job_id],
            )
            .and_then(exactly_one_row_changed)?;
    } else {
        insert_space_membership_reconciliation_job_in_connection(
            transaction,
            transition.reconciliation_job,
        )?;
    }
    Ok(stored_sync)
}

pub(crate) fn membership_reconciliation_frontier_matches(
    job: &NewSpaceMembershipReconciliationJob,
    next_authority: &crate::SyncStreamAuthorityState,
) -> Result<bool, StoreError> {
    Ok(job.authority_event_id == next_authority.authority_frontier_id)
}

pub(crate) fn discard_unpublishable_space_work_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    groups: &[crate::UnpublishedLogicalUpdateGroup],
) -> Result<(), StoreError> {
    let announced_bindings = crate::unpublished_surface_binding_announcements_in_transaction(
        transaction,
        scope_id,
        groups,
    )?;
    crate::delete_unpublished_local_projects_in_connection(
        transaction,
        space_id,
        scope_id,
        groups,
    )?;
    crate::files::discard_unpublished_local_file_tree_work_in_transaction(transaction, space_id)?;
    crate::restore_discarded_surface_binding_removals_in_transaction(
        transaction,
        space_id,
        scope_id,
        groups,
    )?;
    if groups
        .iter()
        .any(|group| group.logical_stream_id == crate::space_operational_stream_id(space_id))
    {
        crate::background::invalidate_space_reminder_projection_in_transaction(
            transaction,
            space_id,
        )?;
    }
    let discarded =
        crate::discard_unpublished_logical_updates_in_transaction(transaction, scope_id, groups)?;
    crate::invalidate_discarded_search_projections_in_transaction(
        transaction,
        space_id,
        scope_id,
        &discarded.document_stream_ids,
        discarded.discarded_native_updates > 0,
    )?;
    for binding in announced_bindings {
        crate::delete_surface_stream_local_rows_in_transaction(transaction, &binding)?;
    }
    Ok(())
}

pub(crate) fn discard_unfinished_uploads_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    for file_id in crate::delete_unfinished_upload_files_in_transaction(transaction, space_id)? {
        crate::search::delete_file_search_rows_for_file_in_transaction(transaction, &file_id)?;
    }
    Ok(())
}

pub(crate) fn reject_local_update_without_publish_authority_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    crate::sqlite_stores::device_retirement_store::reject_edit_on_retired_device_in_connection(
        connection,
    )?;
    if local_publish_denied_in_connection(connection, scope_id)? {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn local_grant_removal_pending_sql(scope_sql: &str) -> String {
    format!(
        "EXISTS (
           SELECT 1 FROM vault_workspace_grants removal_grant
           WHERE removal_grant.scope_id = {scope_sql}
             AND removal_grant.grant_state = 'removal-pending'
         )"
    )
}

pub(crate) fn local_publish_denied_sql(scope_sql: &str) -> String {
    let removal_pending = local_grant_removal_pending_sql(scope_sql);
    let retired = crate::sqlite_stores::device_retirement_store::DEVICE_RETIRED_SQL;
    format!(
        "({retired}
           OR {removal_pending}
           OR EXISTS (
             SELECT 1
             FROM vault_workspace_grants grant
             JOIN space_member_authority member
               ON member.space_id = grant.space_id
              AND member.participant_id = grant.participant_id
             WHERE grant.scope_id = {scope_sql}
               AND grant.grant_state = 'active'
               AND member.publish_denied_at_epoch IS NOT NULL
           ))"
    )
}

pub(crate) fn local_publish_denied_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<bool, StoreError> {
    crate::validate_scope_id(scope_id)?;
    Ok(connection.query_row(
        &format!("SELECT {}", local_publish_denied_sql("?1")),
        params![scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn insert_space_membership_reconciliation_job_in_connection(
    connection: &Connection,
    job: NewSpaceMembershipReconciliationJob,
) -> Result<StoredSpaceMembershipReconciliationJob, StoreError> {
    insert_space_membership_reconciliation_job_with_status_in_connection(
        connection,
        job,
        SpaceMembershipReconciliationStatus::Pending,
    )
}

pub(crate) fn mark_space_closure_catchup_complete_in_transaction(
    transaction: &Transaction<'_>,
    previous_epoch: u64,
    authority: &crate::SyncStreamAuthorityState,
) -> Result<(), StoreError> {
    if previous_epoch.checked_add(1) != Some(authority.accepted_epoch) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let evidence = crate::load_sync_mls_processed_commit_evidence_from_connection(
        transaction,
        &authority.scope_id,
        &authority.stream_id,
        authority.accepted_epoch,
    )?;
    if evidence.is_some_and(|evidence| {
        evidence.commit_identity.is_some() && evidence.authenticated_closure.is_none()
    }) {
        transaction.execute(
            "UPDATE space_membership_reconciliation_outbox SET last_error_class = 'space-closing'
             WHERE space_id = ?1 AND operation = 'close-space' AND base_epoch <= ?2
               AND last_error_class = 'membership-transition-superseded'
               AND status IN ('pending', 'publishing', 'failed-retryable')",
            params![authority.space_id.as_str(), to_i64(previous_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlMarkSpaceClosureCatchupCompleteInTransactionWritePreviousEpoch)?],
        )?;
    }
    Ok(())
}

pub(crate) fn stage_space_membership_reconciliation_intent_in_connection(
    connection: &mut Connection,
    job: NewSpaceMembershipReconciliationJob,
    mutation: Option<crate::NewShellMutationLedgerEntry>,
) -> Result<StoredSpaceMembershipReconciliationJob, StoreError> {
    validate_new_space_membership_reconciliation_job(&job)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(entry) = &mutation {
        crate::validate_shell_mutation_entry(entry)?;
        if job.operation != SpaceMembershipReconciliationOperation::CloseSpace
            || entry.request.mutation_kind != crate::DELETE_SPACE_MUTATION_KIND
            || entry.request.client_mutation_id.as_str() != job.client_mutation_id
        {
            return Err(StoreError::ClientMutationConflict);
        }
    }
    let connection = &transaction;
    let existing = connection
        .query_row(
            "SELECT * FROM space_membership_reconciliation_outbox
             WHERE space_id = ?1 AND client_mutation_id = ?2",
            params![job.space_id.as_str(), &job.client_mutation_id],
            row_to_space_membership_reconciliation_job,
        )
        .optional()?;
    if let Some(existing) = existing {
        return if stored_job_matches_new_job(&existing, &job) {
            Ok(existing)
        } else {
            Err(StoreError::InvalidSpaceMembershipState)
        };
    }
    reject_local_update_without_publish_authority_in_connection(
        connection,
        &facets_sync::ScopeId::for_space(&job.space_id),
    )?;
    let queue_blocks_intent = connection.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM space_membership_reconciliation_outbox
             WHERE space_id = ?1
               AND (operation = 'close-space'
                    OR (?2 AND status IN ('pending', 'publishing', 'failed-retryable')))
         )",
        params![
            job.space_id.as_str(),
            job.operation == SpaceMembershipReconciliationOperation::CloseSpace
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if queue_blocks_intent {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    if job.operation == SpaceMembershipReconciliationOperation::CloseSpace {
        validate_space_closure_actor_in_connection(connection, &job)?;
    }
    let stored = insert_space_membership_reconciliation_job_in_connection(connection, job)?;
    if let Some(entry) = &mutation {
        crate::insert_shell_mutation_ledger_entry_in_transaction(&transaction, entry)?;
    }
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn queued_space_membership_intent_authority_event_id(
    operation: SpaceMembershipReconciliationOperation,
    job_id: &str,
) -> Option<String> {
    match operation {
        SpaceMembershipReconciliationOperation::RemoveMember => {
            Some(format!("pending-removal:{job_id}"))
        }
        SpaceMembershipReconciliationOperation::UpdateMemberRole => {
            Some(format!("pending-role-change:{job_id}"))
        }
        SpaceMembershipReconciliationOperation::CloseSpace => {
            Some(format!("pending-space-closure:{job_id}"))
        }
        SpaceMembershipReconciliationOperation::AdvanceEpoch => None,
    }
}

pub(crate) fn queued_space_membership_intent_rebases_to(
    stored: &StoredSpaceMembershipReconciliationJob,
    rebased: &NewSpaceMembershipReconciliationJob,
) -> bool {
    let mut unchanged = stored.intent();
    unchanged.from_role = rebased.from_role;
    unchanged.to_role = rebased.to_role;
    unchanged.granted_at_epoch = rebased.granted_at_epoch;
    unchanged.publish_denied_at_epoch = rebased.publish_denied_at_epoch;
    unchanged.revoked_at_epoch = rebased.revoked_at_epoch;
    unchanged.base_epoch = rebased.base_epoch;
    unchanged.resulting_epoch = rebased.resulting_epoch;
    unchanged.created_at_unix_ms = rebased.created_at_unix_ms;
    let role_kept = stored.operation != SpaceMembershipReconciliationOperation::UpdateMemberRole
        || stored.to_role == rebased.to_role;
    matches!(
        stored.operation,
        SpaceMembershipReconciliationOperation::RemoveMember
            | SpaceMembershipReconciliationOperation::UpdateMemberRole
    ) && queued_space_membership_intent_authority_event_id(stored.operation, &stored.job_id)
        .as_deref()
        == Some(stored.authority_event_id.as_str())
        && unchanged == *rebased
        && role_kept
        && rebased.base_epoch >= stored.base_epoch
        && rebased.base_epoch.checked_add(1) == Some(rebased.resulting_epoch)
}

fn insert_space_membership_reconciliation_job_with_status_in_connection(
    connection: &Connection,
    job: NewSpaceMembershipReconciliationJob,
    status: SpaceMembershipReconciliationStatus,
) -> Result<StoredSpaceMembershipReconciliationJob, StoreError> {
    validate_new_space_membership_reconciliation_job(&job)?;
    let conflicting_job = connection
        .query_row(
            r#"
            SELECT 1
            FROM space_membership_reconciliation_outbox
            WHERE job_id = ?1
               OR (space_id = ?2 AND authority_event_id = ?3)
               OR (space_id = ?2 AND client_mutation_id = ?4)
            LIMIT 1
            "#,
            params![
                &job.job_id,
                job.space_id.as_str(),
                &job.authority_event_id,
                &job.client_mutation_id,
            ],
            |_| Ok(()),
        )
        .optional()?;
    if conflicting_job.is_some() {
        return Err(StoreError::InvalidSpaceMembershipState);
    }

    let now = job.created_at_unix_ms;
    connection.execute(
        r#"
        INSERT INTO space_membership_reconciliation_outbox
          (job_id, space_id, authority_event_id, client_mutation_id, operation,
           actor_account_id, actor_device_id, actor_member_id, target_member_id,
           target_account_id, target_account_subject, from_role, to_role, target_state,
           granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch, base_epoch,
           resulting_epoch, status, attempt_count, created_at_unix_ms, updated_at_unix_ms,
           target_member_registration_commitment, invite_envelope_id, retired_device_label,
           sealed_invite_welcome, admission_mailbox_capability)
        VALUES
          (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
           ?15, ?16, ?17, ?18, ?19, ?20, 0, ?21, ?21, ?22, ?23, ?24, ?25, ?26)
        "#,
        params![
            &job.job_id,
            job.space_id.as_str(),
            &job.authority_event_id,
            &job.client_mutation_id,
            job.operation.as_str(),
            &job.actor_account_id,
            &job.actor_device_id,
            &job.actor_member_id,
            &job.target_member_id,
            &job.target_account_id,
            &job.target_account_subject,
            job.from_role.as_str(),
            job.to_role.as_str(),
            job.target_state.as_str(),
            to_i64(job.granted_at_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertSpaceMembershipReconciliationJobWithStatusInConnectionWriteJobGrantedAtEpoch)?,
            job.publish_denied_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertSpaceMembershipReconciliationJobWithStatusInConnectionWriteValue)).transpose()?,
            job.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertSpaceMembershipReconciliationJobWithStatusInConnectionWriteValue2)).transpose()?,
            to_i64(job.base_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertSpaceMembershipReconciliationJobWithStatusInConnectionWriteJobBaseEpoch)?,
            to_i64(job.resulting_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertSpaceMembershipReconciliationJobWithStatusInConnectionWriteJobResultingEpoch)?,
            status.as_str(),
            to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertSpaceMembershipReconciliationJobWithStatusInConnectionWriteNow)?,
            job.target_member_registration_commitment
                .map(|commitment| commitment.0.to_vec()),
            &job.invite_envelope_id,
            &job.retired_device_label,
            job.invite_admission_delivery
                .as_ref()
                .map(|delivery| delivery.sealed_welcome.as_slice()),
            job.invite_admission_delivery
                .as_ref()
                .map(|delivery| delivery.mailbox_capability.as_str()),
        ],
    )?;
    Ok(stored_from_new_job(job, status))
}

pub(crate) fn space_membership_queue_head_job_id_sql(space_alias: &str) -> String {
    format!(
        "(SELECT head.job_id FROM space_membership_reconciliation_outbox head
          WHERE head.space_id = {space_alias}
            AND head.status IN ('pending', 'publishing', 'failed-retryable')
          ORDER BY EXISTS(
                     SELECT 1 FROM space_membership_reconciliation_candidates head_candidate
                     WHERE head_candidate.job_id = head.job_id
                   ) DESC,
                   head.rowid ASC
          LIMIT 1)"
    )
}

pub(crate) fn load_space_membership_queue_head_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceMembershipReconciliationJob>, StoreError> {
    crate::validate_space_id(space_id)?;
    connection
        .query_row(
            &format!(
                "SELECT * FROM space_membership_reconciliation_outbox
                 WHERE job_id = {}",
                space_membership_queue_head_job_id_sql("?1")
            ),
            params![space_id.as_str()],
            row_to_space_membership_reconciliation_job,
        )
        .optional()
        .map_err(StoreError::from)
}

pub(crate) struct SpaceMembershipHeadDue {
    pub(crate) job_id: String,
    pub(crate) attention_unix_ms: Option<u64>,
    pub(crate) checked_each_pass: bool,
}

impl SpaceMembershipHeadDue {
    fn due(&self, now_unix_ms: u64) -> bool {
        self.checked_each_pass
            || self
                .attention_unix_ms
                .is_some_and(|attention| attention <= now_unix_ms)
    }
}

pub(crate) fn space_membership_head_due_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Option<SpaceMembershipHeadDue>, StoreError> {
    crate::validate_space_id(space_id)?;
    let head = connection
        .query_row(
            &format!(
                "SELECT job.job_id, {due} AS attention_unix_ms, {each_pass} AS checked_each_pass
                 FROM space_membership_reconciliation_outbox AS job
                 WHERE job.space_id = ?1
                   AND job.job_id = {head}
                   AND job.sealed_invite_welcome IS NULL",
                due = crate::sync::space_membership_reconciliation_due_at("job", "?2", "?3"),
                each_pass = crate::sync::space_membership_job_checked_each_pass_sql("job"),
                head = space_membership_queue_head_job_id_sql("job.space_id"),
            ),
            params![
                space_id.as_str(),
                to_i64(now_unix_ms, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlSpaceMembershipHeadDueWriteNow)?,
                to_i64(crate::SYNC_OUTBOX_PUBLISHING_LEASE_MS, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlSpaceMembershipHeadDueWriteLease)?,
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<i64>>(1)?,
                    row.get::<_, bool>(2)?,
                ))
            },
        )
        .optional()?;
    head.map(|(job_id, attention_unix_ms, checked_each_pass)| {
        Ok(SpaceMembershipHeadDue {
            job_id,
            attention_unix_ms: attention_unix_ms
                .map(|attention| {
                    from_i64(
                        attention,
                        crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlSpaceMembershipHeadDueReadAttention,
                    )
                })
                .transpose()?,
            checked_each_pass,
        })
    })
    .transpose()
}

pub(crate) fn claim_next_space_membership_reconciliation_job_from_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    now_unix_ms: u64,
) -> Result<Option<StoredSpaceMembershipReconciliationJob>, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let job = match space_membership_head_due_from_connection(&transaction, space_id, now_unix_ms)?
        .filter(|head| head.due(now_unix_ms))
    {
        Some(head) => load_space_membership_queue_head_from_connection(&transaction, space_id)?
            .filter(|job| job.job_id == head.job_id),
        None => None,
    };
    let Some(mut job) = job else {
        transaction.commit()?;
        return Ok(None);
    };

    let updated = now_unix_ms;
    let updated_rows = transaction.execute(
        r#"
        UPDATE space_membership_reconciliation_outbox
        SET status = ?1,
            wait_kind = NULL,
            updated_at_unix_ms = ?2
        WHERE job_id = ?3
          AND status IN ('pending', 'publishing', 'failed-retryable')
        "#,
        params![
            SpaceMembershipReconciliationStatus::Publishing.as_str(),
            to_i64(updated, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlClaimNextSpaceMembershipReconciliationJobFromConnectionWriteUpdated)?,
            &job.job_id,
        ],
    )?;
    if updated_rows == 0 {
        transaction.commit()?;
        return Ok(None);
    }
    transaction.commit()?;
    job.status = SpaceMembershipReconciliationStatus::Publishing;
    job.updated_at_unix_ms = updated;
    Ok(Some(job))
}

pub(crate) fn mark_space_membership_reconciliation_accepted_in_connection(
    connection: &mut Connection,
    job_id: &str,
) -> Result<(), StoreError> {
    validate_job_id(job_id)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlMarkSpaceMembershipReconciliationAcceptedInConnectionCheckClock, prior_cause: None })?;
    connection
        .execute(
            r#"
        UPDATE space_membership_reconciliation_outbox
        SET status = ?1,
            next_retry_unix_ms = NULL,
            wait_kind = NULL,
            last_error_class = NULL,
            updated_at_unix_ms = ?2,
            accepted_at_unix_ms = ?2
        WHERE job_id = ?3
          AND status IN ('pending', 'publishing', 'failed-retryable')
        "#,
            params![
                SpaceMembershipReconciliationStatus::Accepted.as_str(),
                to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlMarkSpaceMembershipReconciliationAcceptedInConnectionWriteNow)?,
                job_id,
            ],
        )
        .and_then(exactly_one_row_changed)?;
    Ok(())
}

pub(crate) fn mark_space_membership_reconciliation_failure_in_connection(
    connection: &mut Connection,
    job_id: &str,
    failure: SpaceMembershipReconciliationFailure,
    status: SpaceMembershipReconciliationStatus,
    wait_kind: Option<&str>,
) -> Result<(), StoreError> {
    validate_job_id(job_id)?;
    validate_space_membership_reconciliation_failure_for_status(&failure, status, wait_kind)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlMarkSpaceMembershipReconciliationFailureInConnectionCheckClock, prior_cause: None })?;
    connection
        .execute(
            r#"
        UPDATE space_membership_reconciliation_outbox
        SET status = ?1,
            attempt_count = attempt_count + CASE WHEN ?3 = ?6 THEN 0 ELSE 1 END,
            next_retry_unix_ms = ?2,
            wait_kind = ?7,
            last_error_class = ?3,
            updated_at_unix_ms = ?4
        WHERE job_id = ?5
          AND status IN ('pending', 'publishing', 'failed-retryable')
        "#,
            params![
                status.as_str(),
                failure.next_retry_unix_ms.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlMarkSpaceMembershipReconciliationFailureInConnectionWriteValue)).transpose()?,
                &failure.error_class,
                to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlMarkSpaceMembershipReconciliationFailureInConnectionWriteNow)?,
                job_id,
                crate::REMOVAL_FROZEN_HEAD_CATCH_UP_PENDING,
                wait_kind,
            ],
        )
        .and_then(exactly_one_row_changed)?;
    Ok(())
}

pub(crate) fn list_space_membership_reconciliation_jobs_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredSpaceMembershipReconciliationJob>, StoreError> {
    crate::validate_space_id(space_id)?;
    let mut statement = connection.prepare(
        r#"
        SELECT *
        FROM space_membership_reconciliation_outbox
        WHERE space_id = ?1
        ORDER BY rowid ASC
        "#,
    )?;
    let rows = statement.query_map(
        params![space_id.as_str()],
        row_to_space_membership_reconciliation_job,
    )?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

pub(crate) fn upsert_space_membership_relay_roster_projection_to_connection(
    connection: &mut Connection,
    projection: NewSpaceMembershipRelayRosterProjection,
) -> Result<StoredSpaceMembershipRelayRosterProjection, StoreError> {
    validate_new_space_membership_relay_roster_projection(&projection)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlUpsertSpaceMembershipRelayRosterProjectionToConnectionCheckClock, prior_cause: None })?;
    transaction.execute(
        r#"
        INSERT INTO space_membership_relay_roster_state
          (space_id, accepted_epoch, current_epoch, refreshed_at_unix_ms)
        VALUES (?1, ?2, ?3, ?4)
        ON CONFLICT(space_id) DO UPDATE SET
          accepted_epoch = excluded.accepted_epoch,
          current_epoch = excluded.current_epoch,
          refreshed_at_unix_ms = excluded.refreshed_at_unix_ms
        "#,
        params![
            projection.space_id.as_str(),
            to_i64(projection.accepted_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlUpsertSpaceMembershipRelayRosterProjectionToConnectionWriteProjectionAcceptedEpoch)?,
            to_i64(projection.current_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlUpsertSpaceMembershipRelayRosterProjectionToConnectionWriteProjectionCurrentEpoch)?,
            to_i64(now, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlUpsertSpaceMembershipRelayRosterProjectionToConnectionWriteNow)?,
        ],
    )?;
    transaction.execute(
        "DELETE FROM space_membership_relay_roster_members WHERE space_id = ?1",
        params![projection.space_id.as_str()],
    )?;
    for member in &projection.members {
        insert_roster_member(&transaction, &projection.space_id, member)?;
    }
    transaction.commit()?;
    load_space_membership_relay_roster_projection_from_connection(connection, &projection.space_id)?
        .ok_or(StoreError::InvalidSpaceMembershipState)
}

pub(crate) fn load_space_membership_relay_roster_projection_from_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredSpaceMembershipRelayRosterProjection>, StoreError> {
    crate::validate_space_id(space_id)?;
    let state = connection
        .query_row(
            r#"
            SELECT space_id, accepted_epoch, current_epoch, refreshed_at_unix_ms
            FROM space_membership_relay_roster_state
            WHERE space_id = ?1
            "#,
            params![space_id.as_str()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                ))
            },
        )
        .optional()?;
    let Some((space_id, accepted_epoch, current_epoch, refreshed_at_unix_ms)) = state else {
        return Ok(None);
    };
    let mut statement = connection.prepare(
        r#"
        SELECT member_id, member_key_id, role, member_state,
               granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch
        FROM space_membership_relay_roster_members
        WHERE space_id = ?1
        ORDER BY member_id ASC
        "#,
    )?;
    let members = statement
        .query_map(params![&space_id], row_to_roster_member)?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(StoredSpaceMembershipRelayRosterProjection {
        space_id: space_id.into(),
        accepted_epoch: from_i64(accepted_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlLoadSpaceMembershipRelayRosterProjectionFromConnectionReadAcceptedEpoch)?,
        current_epoch: from_i64(current_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlLoadSpaceMembershipRelayRosterProjectionFromConnectionReadCurrentEpoch)?,
        refreshed_at_unix_ms: from_i64(refreshed_at_unix_ms, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlLoadSpaceMembershipRelayRosterProjectionFromConnectionReadRefreshedAtUnixMs)?,
        members,
    }))
}

fn row_to_space_membership_reconciliation_job(
    row: &rusqlite::Row<'_>,
) -> Result<StoredSpaceMembershipReconciliationJob, rusqlite::Error> {
    Ok(StoredSpaceMembershipReconciliationJob {
        job_id: row.get("job_id")?,
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        authority_event_id: row.get("authority_event_id")?,
        client_mutation_id: row.get("client_mutation_id")?,
        operation: SpaceMembershipReconciliationOperation::from_label(
            &row.get::<_, String>("operation")?,
        )
        .map_err(rusqlite::Error::from)?,
        actor_account_id: row.get("actor_account_id")?,
        actor_device_id: row.get("actor_device_id")?,
        actor_member_id: row.get("actor_member_id")?,
        target_member_id: row.get("target_member_id")?,
        target_account_id: row.get("target_account_id")?,
        target_account_subject: row.get("target_account_subject")?,
        target_member_registration_commitment: row
            .get::<_, Option<Vec<u8>>>("target_member_registration_commitment")?
            .map(|bytes| {
                bytes
                    .as_array::<32>()
                    .copied()
                    .map(facets_sync::SpaceMemberRegistrationCommitment)
                    .ok_or_else(|| rusqlite::Error::from(StoreError::InvalidSpaceMembershipState))
            })
            .transpose()?,
        invite_envelope_id: row.get("invite_envelope_id")?,
        invite_admission_delivery: match (
            row.get::<_, Option<String>>("admission_mailbox_capability")?,
            row.get::<_, Option<Vec<u8>>>("sealed_invite_welcome")?,
        ) {
            (Some(mailbox_capability), Some(sealed_welcome)) => {
                Some(crate::SpaceMembershipInviteAdmissionDelivery {
                    mailbox_capability,
                    sealed_welcome,
                })
            }
            (None, None) => None,
            _ => {
                return Err(rusqlite::Error::from(
                    StoreError::InvalidSpaceMembershipState,
                ))
            }
        },
        retired_device_label: row.get("retired_device_label")?,
        from_role: crate::space_role_from_str(&row.get::<_, String>("from_role")?)
            .map_err(rusqlite::Error::from)?,
        to_role: crate::space_role_from_str(&row.get::<_, String>("to_role")?)
            .map_err(rusqlite::Error::from)?,
        target_state: SpaceMembershipState::from_str(&row.get::<_, String>("target_state")?)
            .map_err(rusqlite::Error::from)?,
        granted_at_epoch: from_i64(row.get("granted_at_epoch")?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadGrantedAtEpoch).map_err(rusqlite::Error::from)?,
        publish_denied_at_epoch: row
            .get::<_, Option<i64>>("publish_denied_at_epoch")?
            .map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadValue))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        revoked_at_epoch: row
            .get::<_, Option<i64>>("revoked_at_epoch")?
            .map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadValueStep2))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        base_epoch: from_i64(row.get("base_epoch")?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadBaseEpoch).map_err(rusqlite::Error::from)?,
        resulting_epoch: from_i64(row.get("resulting_epoch")?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadResultingEpoch).map_err(rusqlite::Error::from)?,
        status: SpaceMembershipReconciliationStatus::from_label(&row.get::<_, String>("status")?)
            .map_err(rusqlite::Error::from)?,
        attempt_count: from_i64(row.get("attempt_count")?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadAttemptCount).map_err(rusqlite::Error::from)?,
        next_retry_unix_ms: row
            .get::<_, Option<i64>>("next_retry_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadValueStep3))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        wait_kind: row.get("wait_kind")?,
        last_error_class: row.get("last_error_class")?,
        created_at_unix_ms: from_i64(row.get("created_at_unix_ms")?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadCreatedAtUnixMs)
            .map_err(rusqlite::Error::from)?,
        updated_at_unix_ms: from_i64(row.get("updated_at_unix_ms")?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadUpdatedAtUnixMs)
            .map_err(rusqlite::Error::from)?,
        accepted_at_unix_ms: row
            .get::<_, Option<i64>>("accepted_at_unix_ms")?
            .map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToSpaceMembershipReconciliationJobReadValueStep4))
            .transpose()
            .map_err(rusqlite::Error::from)?,
    })
}

fn insert_roster_member(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    member: &NewSpaceMembershipRelayRosterMember,
) -> Result<(), StoreError> {
    connection.execute(
        r#"
        INSERT INTO space_membership_relay_roster_members
          (space_id, member_id, member_key_id, role, member_state,
           granted_at_epoch, publish_denied_at_epoch, revoked_at_epoch)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        "#,
        params![
            space_id.as_str(),
            &member.member_id,
            &member.member_key_id,
            member.role.as_str(),
            member.member_state.as_str(),
            to_i64(member.granted_at_epoch, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertRosterMemberWriteJobGrantedAtEpoch)?,
            member.publish_denied_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertRosterMemberWriteValue)).transpose()?,
            member.revoked_at_epoch.map(|value| to_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlInsertRosterMemberWriteValue2)).transpose()?,
        ],
    )?;
    Ok(())
}

fn row_to_roster_member(
    row: &rusqlite::Row<'_>,
) -> Result<StoredSpaceMembershipRelayRosterMember, rusqlite::Error> {
    Ok(StoredSpaceMembershipRelayRosterMember {
        member_id: row.get("member_id")?,
        member_key_id: row.get("member_key_id")?,
        role: crate::space_role_from_str(&row.get::<_, String>("role")?).map_err(rusqlite::Error::from)?,
        member_state: SpaceMembershipState::from_str(&row.get::<_, String>("member_state")?)
            .map_err(rusqlite::Error::from)?,
        granted_at_epoch: from_i64(row.get("granted_at_epoch")?, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToRosterMemberReadGrantedAtEpoch).map_err(rusqlite::Error::from)?,
        publish_denied_at_epoch: row
            .get::<_, Option<i64>>("publish_denied_at_epoch")?
            .map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToRosterMemberReadValue))
            .transpose()
            .map_err(rusqlite::Error::from)?,
        revoked_at_epoch: row
            .get::<_, Option<i64>>("revoked_at_epoch")?
            .map(|value| from_i64(value, crate::StoreNumericField::SpacesSpaceMembershipReconciliationSqlRowToRosterMemberReadValueStep2))
            .transpose()
            .map_err(rusqlite::Error::from)?,
    })
}

fn stored_from_new_job(
    job: NewSpaceMembershipReconciliationJob,
    status: SpaceMembershipReconciliationStatus,
) -> StoredSpaceMembershipReconciliationJob {
    StoredSpaceMembershipReconciliationJob {
        job_id: job.job_id,
        space_id: job.space_id,
        authority_event_id: job.authority_event_id,
        client_mutation_id: job.client_mutation_id,
        operation: job.operation,
        actor_account_id: job.actor_account_id,
        actor_device_id: job.actor_device_id,
        actor_member_id: job.actor_member_id,
        target_member_id: job.target_member_id,
        target_account_id: job.target_account_id,
        target_account_subject: job.target_account_subject,
        target_member_registration_commitment: job.target_member_registration_commitment,
        invite_envelope_id: job.invite_envelope_id,
        invite_admission_delivery: job.invite_admission_delivery,
        retired_device_label: job.retired_device_label,
        from_role: job.from_role,
        to_role: job.to_role,
        target_state: job.target_state,
        granted_at_epoch: job.granted_at_epoch,
        publish_denied_at_epoch: job.publish_denied_at_epoch,
        revoked_at_epoch: job.revoked_at_epoch,
        base_epoch: job.base_epoch,
        resulting_epoch: job.resulting_epoch,
        status,
        attempt_count: 0,
        next_retry_unix_ms: None,
        wait_kind: None,
        last_error_class: None,
        created_at_unix_ms: job.created_at_unix_ms,
        updated_at_unix_ms: job.created_at_unix_ms,
        accepted_at_unix_ms: None,
    }
}

fn stored_job_matches_new_job(
    stored: &StoredSpaceMembershipReconciliationJob,
    new: &NewSpaceMembershipReconciliationJob,
) -> bool {
    stored.job_id == new.job_id && stored_job_payload_matches_new_job(stored, new)
}

fn stored_job_payload_matches_new_job(
    stored: &StoredSpaceMembershipReconciliationJob,
    new: &NewSpaceMembershipReconciliationJob,
) -> bool {
    stored.space_id == new.space_id
        && stored.authority_event_id == new.authority_event_id
        && stored.client_mutation_id == new.client_mutation_id
        && stored.operation == new.operation
        && stored.actor_account_id == new.actor_account_id
        && stored.actor_device_id == new.actor_device_id
        && stored.actor_member_id == new.actor_member_id
        && stored.target_member_id == new.target_member_id
        && stored.target_account_id == new.target_account_id
        && stored.target_account_subject == new.target_account_subject
        && stored.target_member_registration_commitment == new.target_member_registration_commitment
        && stored.invite_envelope_id == new.invite_envelope_id
        && stored.invite_admission_delivery == new.invite_admission_delivery
        && stored.retired_device_label == new.retired_device_label
        && stored.from_role == new.from_role
        && stored.to_role == new.to_role
        && stored.target_state == new.target_state
        && stored.granted_at_epoch == new.granted_at_epoch
        && stored.publish_denied_at_epoch == new.publish_denied_at_epoch
        && stored.revoked_at_epoch == new.revoked_at_epoch
        && stored.base_epoch == new.base_epoch
        && stored.resulting_epoch == new.resulting_epoch
}

pub(crate) fn validate_space_membership_job_id(job_id: &str) -> Result<(), StoreError> {
    validate_job_id(job_id)
}

fn validate_job_id(job_id: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(job_id) {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::MembershipReconciliationJobIdIsRequired,
        ));
    }
    Ok(())
}

fn exactly_one_row_changed(changed: usize) -> Result<(), rusqlite::Error> {
    if changed == 1 {
        Ok(())
    } else {
        Err(rusqlite::Error::InvalidQuery)
    }
}

pub(crate) fn any_outstanding_membership_reconciliation_in_connection(
    connection: &Connection,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS(SELECT 1 FROM space_membership_reconciliation_outbox
                       WHERE status IN ('pending', 'publishing', 'failed-retryable'))",
        [],
        |row| row.get::<_, bool>(0),
    )?)
}
