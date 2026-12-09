use crate::validation::required_text_is_invalid;
use crate::{
    from_i64, load_invite_authority_record_from_connection,
    load_space_authority_record_from_connection, load_vault_account_binding_from_connection,
    revoke_pending_invites_and_terminalize_envelope_uploads_for_removed_inviter_in_transaction,
    to_i64, FreshRejoinAdmissionPreparation, FreshRejoinAdmissionPreparationOutcome, InviteState,
    LocalRemovalPendingTransition, LocalSpaceClosureTransition, SpaceAuthorityState,
    SpaceClosureOutcome, StoreError,
};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

pub(crate) fn mark_local_removal_pending_to_connection(
    connection: &mut Connection,
    transition: LocalRemovalPendingTransition,
) -> Result<(), StoreError> {
    crate::validate_vault_id(&transition.vault_id)?;
    crate::validate_space_id(&transition.space_id)?;
    crate::validate_account_subject(&transition.account_subject)?;
    if required_text_is_invalid(&transition.participant_id)
        || required_text_is_invalid(&transition.device_id)
        || transition.admitted_at_epoch == 0
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let states = {
        let mut statement = transaction.prepare(
            "SELECT grant_state
             FROM vault_workspace_grants
             WHERE vault_id = ?1
               AND space_id = ?2
               AND account_subject = ?3
               AND participant_id = ?4
               AND space_device_label = ?5
               AND grant_epoch = ?6",
        )?;
        let rows = statement
            .query_map(
                params![
                    &transition.vault_id,
                    transition.space_id.as_str(),
                    &transition.account_subject,
                    &transition.participant_id,
                    &transition.device_id,
                    crate::to_i64(transition.admitted_at_epoch, crate::StoreNumericField::SpacesSpacePurgeCompositionMarkLocalRemovalPendingToConnectionWriteTransitionAdmittedAtEpoch)?,
                ],
                |row| row.get::<_, String>(0),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    if !states
        .iter()
        .any(|state| state == "active" || state == "removal-pending")
        || states
            .iter()
            .any(|state| state != "active" && state != "removal-pending" && state != "paused")
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    if !states.iter().any(|state| state == "active") {
        revoke_pending_invites_and_terminalize_envelope_uploads_for_removed_inviter_in_transaction(
            &transaction,
            &transition.space_id,
            &transition.participant_id,
            facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesSpacePurgeCompositionMarkLocalRemovalPendingToConnectionCheckClock, prior_cause: None })?,
        )?;
        transaction.commit()?;
        return Ok(());
    }

    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesSpacePurgeCompositionMarkLocalRemovalPendingToConnectionCheckClockStep2, prior_cause: None })?;
    let changed = crate::mark_space_grants_removal_pending_in_transaction(
        &transaction,
        &transition.vault_id,
        &transition.space_id,
        &transition.account_subject,
        &transition.participant_id,
        &transition.device_id,
        transition.admitted_at_epoch,
        now_unix_ms,
    )?;
    if changed == 0 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    revoke_pending_invites_and_terminalize_envelope_uploads_for_removed_inviter_in_transaction(
        &transaction,
        &transition.space_id,
        &transition.participant_id,
        now_unix_ms,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn apply_local_self_removal_to_connection(
    connection: &mut Connection,
    transition: crate::LocalSelfRemovalTransition,
) -> Result<(), StoreError> {
    crate::validate_scope_id(&transition.scope_id)?;
    if required_text_is_invalid(&transition.vault_id)
        || required_text_is_invalid(&transition.space_id)
        || required_text_is_invalid(&transition.participant_id)
        || transition.admitted_at_epoch == 0
        || transition.removed_at_epoch <= transition.admitted_at_epoch
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if let Some(authority) =
        crate::load_space_authority_record_from_connection(&transaction, &transition.space_id)?
    {
        if crate::load_sync_mls_processed_commit_evidence_from_connection(
            &transaction,
            &authority.sync_scope_id,
            &authority.sync_stream_id,
            transition.removed_at_epoch,
        )?
        .is_some_and(|evidence| !evidence.applied)
        {
            return Err(StoreError::SyncGateFailed {
                reason: crate::SyncGateReason::SpaceClosureArtifactConflict,
                cause: crate::StoreSyncGateCause::Direct,
            });
        }
    }
    if let Some(retired_device_id) = transition.retired_device_id.as_deref() {
        let already_retired = transaction.query_row(
            "SELECT EXISTS(
               SELECT 1
               FROM space_device_authority device
               JOIN vault_workspace_grants grant
                 ON grant.vault_id = ?1
                AND grant.scope_id = ?2
                AND grant.participant_id = ?3
                AND grant.space_device_label = ?4
               WHERE device.space_id = ?5
                 AND device.participant_id = ?3
                 AND device.device_id = ?4
                 AND device.device_state = 'revoked'
                 AND device.revoked_at_epoch = ?6
                 AND grant.grant_state = 'revoked'
             )",
            params![
                &transition.vault_id,
                transition.scope_id.as_str(),
                &transition.participant_id,
                retired_device_id,
                transition.space_id.as_str(),
                crate::to_i64(transition.removed_at_epoch, crate::StoreNumericField::SpacesSpacePurgeCompositionApplyLocalSelfRemovalToConnectionWriteTransitionRemovedAtEpoch)?,
            ],
            |row| row.get::<_, bool>(0),
        )?;
        if already_retired {
            transaction.commit()?;
            return Ok(());
        }
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SpacesSpacePurgeCompositionApplyLocalSelfRemovalToConnectionCheckClock, prior_cause: None })?;
        crate::apply_local_device_retirement_authority_in_transaction(
            &transaction,
            &transition.space_id,
            &transition.scope_id,
            &transition.participant_id,
            retired_device_id,
            transition.removed_at_epoch,
            now_unix_ms,
        )?;
        if crate::revoke_space_grants_for_participant_in_transaction(
            &transaction,
            &transition.vault_id,
            &transition.scope_id,
            &transition.participant_id,
            now_unix_ms,
        )? == 0
        {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        crate::discard_unpublishable_space_work_in_transaction(
            &transaction,
            &transition.space_id,
            &transition.scope_id,
            &crate::unpublished_logical_update_groups_in_transaction(
                &transaction,
                &transition.scope_id,
                false,
            )?,
        )?;
        crate::delete_unacknowledged_sync_outbox_for_scope_in_transaction(
            &transaction,
            &transition.scope_id,
        )?;
        transaction.commit()?;
        return Ok(());
    }
    let already_applied = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1
           FROM space_authority authority
           JOIN space_member_authority member
             ON member.space_id = authority.space_id
           JOIN vault_workspace_grants grant
             ON grant.vault_id = ?1
            AND grant.scope_id = ?2
            AND grant.participant_id = ?3
           WHERE authority.space_id = ?4
             AND authority.sync_scope_id = ?2
             AND authority.current_epoch = ?5
             AND member.participant_id = ?3
             AND member.granted_at_epoch <= ?6
             AND member.membership_state = 'revoked'
             AND member.revoked_at_epoch = ?5
             AND grant.grant_state = 'revoked'
             AND NOT EXISTS (
               SELECT 1
               FROM vault_workspace_grants unresolved
               WHERE unresolved.vault_id = ?1
                 AND unresolved.scope_id = ?2
                 AND unresolved.participant_id = ?3
                 AND unresolved.grant_state IN ('active', 'removal-pending', 'paused')
             )
         )",
        params![
            &transition.vault_id,
            transition.scope_id.as_str(),
            &transition.participant_id,
            transition.space_id.as_str(),
            crate::to_i64(transition.removed_at_epoch, crate::StoreNumericField::SpacesSpacePurgeCompositionApplyLocalSelfRemovalToConnectionWriteTransitionRemovedAtEpochStep2)?,
            crate::to_i64(transition.admitted_at_epoch, crate::StoreNumericField::SpacesSpacePurgeCompositionApplyLocalSelfRemovalToConnectionWriteTransitionAdmittedAtEpoch)?,
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if already_applied {
        revoke_pending_invites_and_terminalize_envelope_uploads_for_removed_inviter_in_transaction(
            &transaction,
            &transition.space_id,
            &transition.participant_id,
            facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
                field:
                    crate::StoreNumericField::SpacesSpacePurgeCompositionApplyLocalSelfRemovalToConnectionCheckClockStep2, prior_cause: None })?,
        )?;
        transaction.commit()?;
        return Ok(());
    }
    let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesSpacePurgeCompositionApplyLocalSelfRemovalToConnectionCheckClockStep3, prior_cause: None })?;
    crate::apply_local_self_removal_authority_in_transaction(
        &transaction,
        &transition.space_id,
        &transition.scope_id,
        &transition.participant_id,
        transition.admitted_at_epoch,
        transition.removed_at_epoch,
        now_unix_ms,
    )?;
    let grant_changed = crate::revoke_space_grants_for_participant_in_transaction(
        &transaction,
        &transition.vault_id,
        &transition.scope_id,
        &transition.participant_id,
        now_unix_ms,
    )?;
    if grant_changed == 0 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    crate::discard_unpublishable_space_work_in_transaction(
        &transaction,
        &transition.space_id,
        &transition.scope_id,
        &crate::unpublished_logical_update_groups_in_transaction(
            &transaction,
            &transition.scope_id,
            false,
        )?,
    )?;
    crate::delete_unacknowledged_sync_outbox_for_scope_in_transaction(
        &transaction,
        &transition.scope_id,
    )?;
    revoke_pending_invites_and_terminalize_envelope_uploads_for_removed_inviter_in_transaction(
        &transaction,
        &transition.space_id,
        &transition.participant_id,
        now_unix_ms,
    )?;
    crate::record_terminal_membership_lifecycle_evidence_in_connection(
        &transaction,
        &transition.space_id,
        &transition.participant_id,
        transition.admitted_at_epoch,
    )?;
    transaction.commit()?;
    Ok(())
}

pub(crate) fn save_recovered_unlock_key_bootstrap_to_connection(
    connection: &mut Connection,
    vault_id: &str,
    expected_manifest_generation: u64,
    next_manifest_generation: u64,
    paused_space_grants: Vec<crate::NewSpaceGrantRecord>,
    account_record: crate::NewLocalAccountBootstrapRecord,
    expected_account_record: Option<&crate::StoredLocalAccountBootstrapRecord>,
    authority_replacement: Option<crate::VaultRecoveryAuthorityReplacement>,
) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let joined_existing_account =
        authority_replacement.is_some() && account_record.joined_existing_account();
    let device_replaced = crate::apply_recovered_unlock_key_authority_in_transaction(
        &transaction,
        vault_id,
        expected_manifest_generation,
        next_manifest_generation,
        &paused_space_grants,
        &account_record,
        authority_replacement,
    )?;
    if device_replaced {
        let mut purged_scopes = std::collections::BTreeSet::new();
        for grant in &paused_space_grants {
            if purged_scopes.insert(grant.scope_id.clone()) {
                purge_prior_device_space_sync_state_in_transaction(&transaction, &grant.scope_id)?;
                crate::delete_space_grants_for_scope_in_transaction(
                    &transaction,
                    vault_id,
                    &grant.scope_id,
                )?;
            }
        }
    }
    crate::save_recovered_grants_and_account_in_transaction(
        &transaction,
        paused_space_grants,
        account_record,
        expected_account_record,
        device_replaced,
    )?;
    if joined_existing_account {
        crate::sqlite_stores::sync_step_retry_store::mark_account_checks_owed_in_connection(
            &transaction,
            &[crate::AccountCheck::MemberReturn],
        )?;
    }
    transaction.commit()?;
    Ok(())
}

fn purge_prior_device_space_sync_state_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
) -> Result<(), StoreError> {
    let space_id = facets_sync::SpaceId::from(scope_id.as_str());
    crate::purge_space_commit_evidence_in_transaction(transaction, &space_id)?;
    crate::delete_space_membership_reconciliation_jobs_for_space_in_connection(
        transaction,
        &space_id,
    )?;
    crate::discard_unpublishable_space_work_in_transaction(
        transaction,
        &space_id,
        scope_id,
        &crate::unpublished_logical_update_groups_in_transaction(transaction, scope_id, false)?,
    )?;
    crate::sync::delete_sync_outbox_for_scope_in_transaction(transaction, scope_id)?;
    crate::sync::delete_sync_lane_sender_state_for_scope_in_transaction(transaction, scope_id)?;
    crate::sync::purge_fresh_rejoin_delivery_rows_in_transaction(transaction, scope_id)?;
    crate::purge_fresh_rejoin_authority_rows_in_transaction(transaction, scope_id)
}

pub(crate) fn prepare_fresh_rejoin_admission_to_connection(
    connection: &mut Connection,
    preparation: FreshRejoinAdmissionPreparation,
) -> Result<FreshRejoinAdmissionPreparationOutcome, StoreError> {
    if required_text_is_invalid(&preparation.vault_id)
        || required_text_is_invalid(&preparation.invite_id)
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let invite =
        load_invite_authority_record_from_connection(&transaction, &preparation.invite_id)?.ok_or(
            StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            },
        )?;
    crate::reject_admission_to_closed_space(&transaction, Some(&invite.space_id), None)?;
    let recipient_account_subject = invite
        .intended_recipient_binding
        .account_subject
        .as_deref()
        .ok_or(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        })?;
    let fresh_participant_id = invite.claimed_by_participant_id.as_deref().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    if invite.claimed_by_device_id.is_none() {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let fresh_device_binding_id = invite.claimed_by_device_binding_id.as_deref().ok_or(
        StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    )?;
    let fresh_admitted_at_epoch =
        invite
            .accepted_epoch
            .checked_add(1)
            .ok_or(StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            })?;
    let bound_account =
        load_vault_account_binding_from_connection(&transaction, &preparation.vault_id)?.ok_or(
            StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            },
        )?;
    if invite.invite_state != InviteState::Claimed
        || invite.claimed_at_unix_ms.is_none()
        || invite.key_package_bytes.is_none()
        || bound_account.account_subject != recipient_account_subject
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }

    let authority = load_space_authority_record_from_connection(&transaction, &invite.space_id)?
        .ok_or(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        })?;
    if authority.authority_state != SpaceAuthorityState::Active
        || authority.sync_scope_id != facets_sync::ScopeId::for_space(&invite.space_id)
        || invite.accepted_epoch < authority.current_epoch
        || fresh_admitted_at_epoch <= authority.current_epoch
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let fresh_participant_exists = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1
           FROM space_member_authority
           WHERE space_id = ?1 AND participant_id = ?2
         )",
        params![invite.space_id.as_str(), fresh_participant_id],
        |row| row.get::<_, bool>(0),
    )?;
    let active_admission_exists = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1
           FROM space_member_authority
           WHERE space_id = ?1
             AND account_subject = ?2
             AND membership_state = 'active'
             AND revoked_at_epoch IS NULL
         )",
        params![invite.space_id.as_str(), recipient_account_subject],
        |row| row.get::<_, bool>(0),
    )?;
    let prior_revoked_admission = transaction
        .query_row(
            "SELECT participant_id, revoked_at_epoch
             FROM space_member_authority
             WHERE space_id = ?1
               AND account_subject = ?2
               AND participant_id <> ?3
               AND membership_state = 'revoked'
               AND revoked_at_epoch IS NOT NULL
             ORDER BY revoked_at_epoch DESC, granted_at_epoch DESC
             LIMIT 1",
            params![
                invite.space_id.as_str(),
                recipient_account_subject,
                fresh_participant_id
            ],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let Some((prior_participant_id, prior_revoked_at_epoch)) = prior_revoked_admission else {
        return Err(StoreError::InvalidSpaceMembershipState);
    };
    if fresh_participant_exists
        || active_admission_exists
        || from_i64(prior_revoked_at_epoch, crate::StoreNumericField::SpacesSpacePurgeCompositionPrepareFreshRejoinAdmissionToConnectionReadPriorRevokedAtEpoch)? >= fresh_admitted_at_epoch
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let prior_device_admission_exists = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1
           FROM space_device_authority
           WHERE space_id = ?1
             AND participant_id = ?2
             AND account_subject = ?3
             AND device_binding_id = ?4
             AND device_state = 'revoked'
             AND revoked_at_epoch IS NOT NULL
             AND revoked_at_epoch < ?5
         )",
        params![
            invite.space_id.as_str(),
            &prior_participant_id,
            recipient_account_subject,
            fresh_device_binding_id,
            to_i64(fresh_admitted_at_epoch, crate::StoreNumericField::SpacesSpacePurgeCompositionPrepareFreshRejoinAdmissionToConnectionWriteFreshAdmittedAtEpoch)?,
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if !prior_device_admission_exists {
        return Err(StoreError::InvalidSpaceDeviceState);
    }
    let cleanup_already_applied = fresh_rejoin_cleanup_is_empty(
        &transaction,
        &preparation.vault_id,
        &authority.sync_scope_id,
    )?;
    if cleanup_already_applied {
        transaction.commit()?;
        return Ok(FreshRejoinAdmissionPreparationOutcome {
            already_prepared: true,
        });
    }
    let revoked_grants = transaction.query_row(
        "SELECT COUNT(*)
         FROM vault_workspace_grants
         WHERE vault_id = ?1
           AND scope_id = ?2
           AND account_subject = ?3
           AND participant_id = ?4
           AND grant_state = 'revoked'",
        params![
            &preparation.vault_id,
            authority.sync_scope_id.as_str(),
            recipient_account_subject,
            &prior_participant_id,
        ],
        |row| row.get::<_, u64>(0),
    )?;
    let conflicting_grants = transaction.query_row(
        "SELECT COUNT(*)
         FROM vault_workspace_grants
         WHERE vault_id = ?1
           AND scope_id = ?2
           AND (
             account_subject <> ?3
             OR participant_id <> ?4
             OR grant_state <> 'revoked'
           )",
        params![
            &preparation.vault_id,
            authority.sync_scope_id.as_str(),
            recipient_account_subject,
            &prior_participant_id,
        ],
        |row| row.get::<_, u64>(0),
    )?;
    let structure_authority_exists = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1
           FROM sync_stream_authority
           WHERE scope_id = ?1 AND stream_id = ?2
         )",
        params![authority.sync_scope_id.as_str(), &authority.sync_stream_id],
        |row| row.get::<_, bool>(0),
    )?;
    if revoked_grants == 0 || conflicting_grants != 0 || !structure_authority_exists {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let plaintext_artifacts_remain = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM file_access_sessions WHERE scope_id = ?1)
             OR EXISTS(
               SELECT 1 FROM file_materialization_metadata
               WHERE scope_id = ?1 AND materialized_relative_path IS NOT NULL
             )
             OR EXISTS(
               SELECT 1 FROM file_materialization_journal
               WHERE scope_id = ?1
                 AND (staged_relative_path IS NOT NULL OR materialized_relative_path IS NOT NULL)
             )",
        params![authority.sync_scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?;
    if plaintext_artifacts_remain {
        return Err(StoreError::InvalidFileMaterializationState {
            cause: crate::StoreFileMaterializationCause::Direct,
        });
    }

    let outbox_ids = {
        let mut statement = transaction
            .prepare("SELECT id FROM sync_outbox WHERE scope_id = ?1 ORDER BY id ASC")?;
        let rows = statement
            .query_map(params![authority.sync_scope_id.as_str()], |row| {
                row.get::<_, i64>(0)
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    };
    for outbox_id in outbox_ids {
        crate::delete_sync_outbox_item_in_transaction(&transaction, from_i64(outbox_id, crate::StoreNumericField::SpacesSpacePurgeCompositionPrepareFreshRejoinAdmissionToConnectionReadOutboxId)?)?;
    }
    crate::settle_unconfirmed_lane_debt_for_scope_in_transaction(
        &transaction,
        &authority.sync_scope_id,
    )?;
    crate::sync::purge_fresh_rejoin_delivery_rows_in_transaction(
        &transaction,
        &authority.sync_scope_id,
    )?;
    crate::purge_fresh_rejoin_authority_rows_in_transaction(
        &transaction,
        &authority.sync_scope_id,
    )?;
    crate::delete_space_local_content_in_connection(&transaction, &invite.space_id)?;
    crate::delete_space_grants_for_scope_in_transaction(
        &transaction,
        &preparation.vault_id,
        &authority.sync_scope_id,
    )?;
    transaction.commit()?;
    Ok(FreshRejoinAdmissionPreparationOutcome {
        already_prepared: false,
    })
}

fn fresh_rejoin_cleanup_is_empty(
    transaction: &Transaction<'_>,
    vault_id: &str,
    scope_id: &facets_sync::ScopeId,
) -> Result<bool, StoreError> {
    let grant_exists = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM vault_workspace_grants
           WHERE vault_id = ?1 AND scope_id = ?2
         )",
        params![vault_id, scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?;
    if grant_exists {
        return Ok(false);
    }
    let outbox_exists = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_outbox WHERE scope_id = ?1)",
        params![scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?;
    if outbox_exists {
        return Ok(false);
    }
    for table in FRESH_REJOIN_REVOKED_ADMISSION_TABLES {
        let query = format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE scope_id = ?1)");
        let row_exists = transaction.query_row(&query, params![scope_id.as_str()], |row| {
            row.get::<_, bool>(0)
        })?;
        if row_exists {
            return Ok(false);
        }
    }
    let stream_authority_exists = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM sync_stream_authority WHERE scope_id = ?1)",
        params![scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?;
    Ok(!stream_authority_exists)
}

const FRESH_REJOIN_REVOKED_ADMISSION_TABLES: &[&str] = &[
    "sync_lane_publication_receipts",
    "sync_native_receive_receipts",
    "sync_native_receive_frontiers",
    "sync_document_pending_parts",
    "sync_document_route_receipts",
    "sync_relay_history",
    "sync_participant_authority",
    "sync_device_authority",
    "sync_mls_group_epochs",
    "sync_keying_epochs",
];

pub(crate) fn apply_local_space_closure_to_connection(
    connection: &mut Connection,
    transition: LocalSpaceClosureTransition,
) -> Result<SpaceClosureOutcome, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let outcome = crate::apply_local_space_closure_in_transaction(
        &transaction,
        &transition,
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
            field: crate::StoreNumericField::SpacesSpacePurgeCompositionApplyLocalSpaceClosureToConnectionCheckClock, prior_cause: None })?,
    )?;
    transaction.commit()?;
    Ok(outcome)
}

pub(crate) fn record_received_space_closure_to_connection(
    connection: &mut Connection,
    transition: crate::LocalSelfRemovalTransition,
    stream_id: &str,
    evidence: crate::StoredSyncMlsProcessedCommitEvidence,
) -> Result<(), StoreError> {
    crate::validate_space_id(&transition.space_id)?;
    crate::validate_scope_id(&transition.scope_id)?;
    crate::validate_stream_id(stream_id)?;
    crate::validate_vault_id(&transition.vault_id)?;
    let marker = evidence
        .authenticated_closure
        .as_ref()
        .ok_or(StoreError::InvalidKeyingState)?;
    if marker.space_id() != transition.space_id
        || marker.scope_id() != transition.scope_id
        || marker.closed_at_epoch() != transition.removed_at_epoch
        || evidence.epoch != transition.removed_at_epoch
        || transition.admitted_at_epoch == 0
        || transition.removed_at_epoch <= transition.admitted_at_epoch
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let authority =
        crate::load_space_authority_record_from_connection(&transaction, &transition.space_id)?
            .ok_or(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            })?;
    if authority.sync_scope_id != transition.scope_id || authority.sync_stream_id != stream_id {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let stored = crate::load_sync_mls_processed_commit_evidence_from_connection(
        &transaction,
        &transition.scope_id,
        stream_id,
        evidence.epoch,
    )?;
    if authority.authority_state == crate::SpaceAuthorityState::Closed {
        let stored = stored.ok_or(StoreError::InvalidKeyingState)?;
        if authority.current_epoch != evidence.epoch
            || !stored.applied
            || stored.commit_identity != evidence.commit_identity
            || stored.authenticated_closure != evidence.authenticated_closure
            || stored.update_path_present != evidence.update_path_present
        {
            return Err(StoreError::InvalidKeyingState);
        }
        return Ok(());
    }
    if authority.current_epoch != evidence.epoch - 1
        || stored.as_ref().is_some_and(|stored| stored.applied)
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let local_admission_active = transaction.query_row(
        "SELECT EXISTS(
           SELECT 1 FROM vault_workspace_grants grant
           JOIN space_member_authority member
             ON member.space_id = grant.space_id AND member.participant_id = grant.participant_id
           WHERE grant.vault_id = ?1 AND grant.space_id = ?2 AND grant.scope_id = ?3
             AND grant.stream_id = ?4 AND grant.participant_id = ?5 AND grant.grant_epoch = ?6
             AND grant.grant_state IN ('active', 'removal-pending', 'paused')
             AND member.membership_state = 'active' AND member.granted_at_epoch <= ?6
         )",
        params![
            transition.vault_id,
            transition.space_id.as_str(),
            transition.scope_id.as_str(),
            stream_id,
            transition.participant_id,
            to_i64(transition.admitted_at_epoch, crate::StoreNumericField::SpacesSpacePurgeCompositionRecordReceivedSpaceClosureToConnectionWriteTransitionAdmittedAtEpoch)?
        ],
        |row| row.get::<_, bool>(0),
    )?;
    if !local_admission_active {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesSpacePurgeCompositionRecordReceivedSpaceClosureToConnectionCheckClock, prior_cause: None })?;
    if evidence.applied {
        crate::apply_local_self_removal_authority_in_transaction(
            &transaction,
            &transition.space_id,
            &transition.scope_id,
            &transition.participant_id,
            transition.admitted_at_epoch,
            transition.removed_at_epoch,
            now,
        )?;
    }
    crate::record_sync_mls_processed_commit_evidence_in_transaction(
        &transaction,
        &transition.scope_id,
        stream_id,
        &evidence,
    )?;
    if evidence.applied {
        crate::apply_local_space_closure_in_transaction(
            &transaction,
            &LocalSpaceClosureTransition {
                vault_id: transition.vault_id,
                space_id: transition.space_id.clone(),
                scope_id: transition.scope_id,
                closed_at_epoch: transition.removed_at_epoch,
            },
            now,
        )?;
        crate::record_terminal_membership_lifecycle_evidence_in_connection(
            &transaction,
            &transition.space_id,
            &transition.participant_id,
            transition.admitted_at_epoch,
        )?;
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn purge_space_scope_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    crate::purge_space_commit_evidence_in_transaction(transaction, space_id)?;
    crate::sync::purge_space_delivery_rows_in_transaction(transaction, space_id)?;
    crate::purge_space_authority_rows_in_transaction(transaction, space_id)?;
    Ok(())
}
