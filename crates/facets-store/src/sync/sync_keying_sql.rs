use crate::validation::required_text_is_invalid;
use facets_crypto::{
    validate_openmls_canonical_group_state, validate_openmls_persisted_epoch,
    OpenMlsCanonicalGroupState, OpenMlsExporterSecret, OpenMlsPersistedEpoch,
};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::BTreeSet;
use zeroize::Zeroizing;

use crate::{
    from_i64, insert_sync_outbox_item_in_transaction,
    load_active_space_grant_records_for_space_scope_from_connection,
    load_membership_lifecycle_space_grant_records_for_space_scope_from_connection,
    load_paused_space_grants_for_backup_recovery_catchup_from_connection,
    load_paused_space_grants_for_device_admission_from_connection,
    load_sync_authority_state_from_transaction, mirrored_derived_keying_epoch,
    prepare_received_mls_application_in_transaction,
    record_pre_admitted_space_member_deadline_in_connection,
    replace_space_grant_device_in_transaction, replace_sync_authority_state_in_transaction,
    retire_recovery_bridge_device_if_unused_in_transaction,
    rotate_file_authority_records_in_transaction, rotated_derived_authority,
    save_authority_grant_provenance_record_in_connection,
    save_space_authority_record_in_connection, save_space_device_authority_record_in_connection,
    save_space_grant_record_in_transaction, save_space_member_authority_record_in_connection,
    to_i64, validate_new_sync_authority_state, validate_new_sync_keying_epoch,
    validate_new_sync_mls_group_epoch, validate_new_sync_outbox_item, validate_scope_id,
    validate_stream_id, AuthorityGrantSourceKind, InviteAdmissionError,
    MembershipLifecycleMilestone, MembershipLifecycleMilestones, MembershipLifecycleObserverRole,
    NewAuthorityGrantProvenanceRecord, NewMembershipLifecycleEvidence, NewSpaceGrantRecord,
    NewSyncAuthorityCapabilityProjection, NewSyncAuthorityState, NewSyncEpochTransition,
    NewSyncKeyingEpoch, NewSyncMlsGroupEpoch, NewSyncMlsKeyingTransition, NewSyncOutboxItem,
    PreAdmittedSpaceMemberDeadline, ReceivedMlsApplicationOutcome, ReceivedMlsAuthorityTransition,
    ReceivedMlsAuthorityTransitionOutcome, ReceivedMlsJoinerAuthorityBootstrap, SpaceGrantState,
    SpaceRole, StoreError, StoredAuthorityGrantProvenanceRecord, StoredJoinerAuthorityBootstrap,
    StoredSpaceGrantRecord, StoredSyncAuthorityState, StoredSyncAuthorityTransitionAfterMlsKeying,
    StoredSyncEpochTransition, StoredSyncKeyingEpoch, StoredSyncMlsGroupEpoch,
    StoredSyncMlsProcessedCommitEvidence, StoredSyncOutboxItem, SyncDeviceState, SyncMemberState,
    SyncParticipantAuthority, SyncParticipantPublishAuthority, SyncStreamAuthorityState,
    TrustPinStoreError,
};

pub(crate) fn save_sync_mls_group_epoch_to_connection(
    connection: &mut Connection,
    group: NewSyncMlsGroupEpoch,
) -> Result<StoredSyncMlsGroupEpoch, StoreError> {
    validate_new_sync_mls_group_epoch(&group)?;

    let transaction = connection.transaction()?;
    let stored = insert_sync_mls_group_epoch_in_transaction(&transaction, group)?;
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn load_sync_mls_group_epoch_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    epoch: u64,
) -> Result<Option<StoredSyncMlsGroupEpoch>, StoreError> {
    validate_scope_id(scope_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidKeyingState);
    }

    let transaction = connection.transaction()?;
    let stored = load_sync_mls_group_epoch_from_transaction(&transaction, scope_id, epoch)?;
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn record_sync_mls_processed_commit_evidence_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    evidence: &StoredSyncMlsProcessedCommitEvidence,
) -> Result<(), StoreError> {
    if !evidence.applied && evidence.authenticated_closure.is_none() {
        return Err(StoreError::InvalidKeyingState);
    }
    let identity = evidence
        .commit_identity
        .as_deref()
        .ok_or(StoreError::InvalidKeyingState)?;
    if facets_crypto::Sha256Hex::parse(identity).is_err() {
        return Err(StoreError::InvalidKeyingState);
    }
    let marker = evidence
        .authenticated_closure
        .as_ref()
        .map(|marker| {
            if marker.scope_id() != scope_id || marker.closed_at_epoch() != evidence.epoch {
                return Err(StoreError::InvalidKeyingState);
            }
            marker
                .to_bytes()
                .map_err(StoreError::InvalidKeyingStateCrypto)
        })
        .transpose()?;
    transaction.execute(
        "INSERT INTO sync_mls_processed_commit_evidence
         (scope_id, stream_id, epoch, update_path_present, created_at_unix_ms, commit_sha256, authenticated_closure_marker, applied)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT(scope_id, stream_id, epoch) DO NOTHING",
        params![scope_id.as_str(), stream_id, to_i64(evidence.epoch, crate::StoreNumericField::SyncSyncKeyingSqlRecordSyncMlsProcessedCommitEvidenceInTransactionWriteEvidenceEpoch)?, i64::from(evidence.update_path_present),
            to_i64(evidence.created_at_unix_ms, crate::StoreNumericField::SyncSyncKeyingSqlRecordSyncMlsProcessedCommitEvidenceInTransactionWriteEvidenceCreatedAtUnixMs)?, identity, marker, i64::from(evidence.applied)],
    )?;
    let stored = load_sync_mls_processed_commit_evidence_from_connection(
        transaction,
        scope_id,
        stream_id,
        evidence.epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;
    if stored.update_path_present != evidence.update_path_present
        || stored.commit_identity != evidence.commit_identity
        || stored.authenticated_closure != evidence.authenticated_closure
    {
        return Err(StoreError::InvalidKeyingState);
    }
    if evidence.applied && !stored.applied {
        transaction.execute(
            "UPDATE sync_mls_processed_commit_evidence SET applied = 1
             WHERE scope_id = ?1 AND stream_id = ?2 AND epoch = ?3",
            params![scope_id.as_str(), stream_id, to_i64(evidence.epoch, crate::StoreNumericField::SyncSyncKeyingSqlRecordSyncMlsProcessedCommitEvidenceInTransactionWriteEvidenceEpochStep2)?],
        )?;
    }
    Ok(())
}

pub(crate) fn load_sync_mls_processed_commit_evidence_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    epoch: u64,
) -> Result<Option<StoredSyncMlsProcessedCommitEvidence>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidKeyingState);
    }
    connection
        .query_row(
            r#"
            SELECT epoch, update_path_present, created_at_unix_ms, commit_sha256, authenticated_closure_marker, applied
            FROM sync_mls_processed_commit_evidence
            WHERE scope_id = ?1 AND stream_id = ?2 AND epoch = ?3
            "#,
            params![scope_id.as_str(), stream_id, to_i64(epoch, crate::StoreNumericField::SyncSyncKeyingSqlLoadSyncMlsProcessedCommitEvidenceFromConnectionWriteEvidenceEpoch)?],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, Option<Vec<u8>>>(4)?,
                    row.get::<_, bool>(5)?,
                ))
            },
        )
        .optional()?
        .map(|(stored_epoch, update_path_present, created_at_unix_ms, commit_identity, closure, applied)| {
            let update_path_present = match update_path_present {
                0 => false,
                1 => true,
                _ => return Err(StoreError::InvalidKeyingState),
            };
            Ok(StoredSyncMlsProcessedCommitEvidence {
                epoch: from_i64(stored_epoch, crate::StoreNumericField::SyncSyncKeyingSqlLoadSyncMlsProcessedCommitEvidenceFromConnectionReadStoredEpoch)?,
                commit_identity,
                authenticated_closure: closure.map(|bytes| facets_crypto::OpenMlsSpaceClosureMarker::from_bytes(&bytes).map_err(StoreError::InvalidKeyingStateCrypto)).transpose()?,
                applied,
                update_path_present,
                created_at_unix_ms: from_i64(created_at_unix_ms, crate::StoreNumericField::SyncSyncKeyingSqlLoadSyncMlsProcessedCommitEvidenceFromConnectionReadCreatedAtUnixMs)?,
            })
        })
        .transpose()
}

pub(crate) fn record_removal_frozen_heads_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    removal_epoch: u64,
    frozen_heads: &[facets_sync::ScopeFrozenRelayHead],
) -> Result<(), StoreError> {
    if frozen_heads.is_empty() {
        return Ok(());
    }
    let [native_head, document_head] = frozen_heads else {
        return Err(StoreError::InvalidKeyingState);
    };
    if native_head.stream_id != stream_id {
        return Err(StoreError::InvalidKeyingState);
    }
    transaction.execute(
        "UPDATE sync_mls_processed_commit_evidence
         SET removal_frozen_native_relay_sequence = ?4, removal_frozen_document_relay_sequence = ?5
         WHERE scope_id = ?1 AND stream_id = ?2 AND epoch = ?3 AND applied = 1
           AND removal_frozen_native_relay_sequence IS NULL",
        params![
            scope_id.as_str(),
            stream_id,
            to_i64(removal_epoch, crate::StoreNumericField::SyncSyncKeyingSqlRecordRemovalFrozenHeadsInTransactionWriteRemovalEpoch)?,
            to_i64(native_head.relay_sequence, crate::StoreNumericField::SyncSyncKeyingSqlRecordRemovalFrozenHeadsInTransactionWriteNativeRelaySequence)?,
            to_i64(document_head.relay_sequence, crate::StoreNumericField::SyncSyncKeyingSqlRecordRemovalFrozenHeadsInTransactionWriteDocumentRelaySequence)?,
        ],
    )?;
    if load_applied_removal_frozen_heads_from_connection(transaction, scope_id, removal_epoch)?
        != frozen_heads
    {
        return Err(StoreError::InvalidKeyingState);
    }
    Ok(())
}

pub(crate) fn load_applied_removal_frozen_heads_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    removal_epoch: u64,
) -> Result<Vec<facets_sync::ScopeFrozenRelayHead>, StoreError> {
    validate_scope_id(scope_id)?;
    let stored = connection
        .query_row(
            "SELECT stream_id, removal_frozen_native_relay_sequence, removal_frozen_document_relay_sequence
             FROM sync_mls_processed_commit_evidence
             WHERE scope_id = ?1 AND epoch = ?2 AND applied = 1
               AND removal_frozen_native_relay_sequence IS NOT NULL",
            params![
                scope_id.as_str(),
                to_i64(removal_epoch, crate::StoreNumericField::SyncSyncKeyingSqlLoadAppliedRemovalFrozenHeadsFromConnectionWriteRemovalEpoch)?,
            ],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((native_stream_id, native_relay_sequence, document_relay_sequence)) = stored else {
        return Ok(Vec::new());
    };
    Ok(vec![
        facets_sync::ScopeFrozenRelayHead {
            stream_id: native_stream_id,
            relay_sequence: from_i64(native_relay_sequence, crate::StoreNumericField::SyncSyncKeyingSqlLoadAppliedRemovalFrozenHeadsFromConnectionReadNativeRelaySequence)?,
        },
        facets_sync::ScopeFrozenRelayHead {
            stream_id: facets_sync::space_document_lane_stream_id(&facets_sync::SpaceId::from(
                scope_id.as_str(),
            )),
            relay_sequence: from_i64(document_relay_sequence, crate::StoreNumericField::SyncSyncKeyingSqlLoadAppliedRemovalFrozenHeadsFromConnectionReadDocumentRelaySequence)?,
        },
    ])
}

pub(crate) fn save_sync_keying_epoch_to_connection(
    connection: &mut Connection,
    epoch: NewSyncKeyingEpoch,
) -> Result<StoredSyncKeyingEpoch, StoreError> {
    validate_new_sync_keying_epoch(&epoch)?;

    let transaction = connection.transaction()?;
    let stored = insert_sync_keying_epoch_in_transaction(&transaction, epoch)?;
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn save_sync_keying_epoch_and_outbox_item_to_connection(
    connection: &mut Connection,
    epoch: NewSyncKeyingEpoch,
    item: NewSyncOutboxItem,
) -> Result<(StoredSyncKeyingEpoch, StoredSyncOutboxItem), StoreError> {
    validate_new_sync_keying_epoch(&epoch)?;
    validate_new_sync_outbox_item(&item)?;
    if item.authorship.envelope().scope_id != epoch.epoch.scope_id
        || item.authorship.envelope().stream_id != epoch.epoch.stream_id
        || item.authorship.envelope().epoch != epoch.epoch.epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction()?;
    let stored_epoch = insert_sync_keying_epoch_in_transaction(&transaction, epoch)?;
    let stored_item = insert_sync_outbox_item_in_transaction(&transaction, item, None)?;
    transaction.commit()?;

    Ok((stored_epoch, stored_item))
}

pub(crate) fn save_sync_keying_epoch_and_authority_to_connection(
    connection: &mut Connection,
    epoch: NewSyncKeyingEpoch,
    authority: NewSyncAuthorityState,
) -> Result<(StoredSyncKeyingEpoch, StoredSyncAuthorityState), StoreError> {
    let transaction = connection.transaction()?;
    let stored =
        save_sync_keying_epoch_and_authority_in_transaction(&transaction, epoch, authority)?;
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn save_sync_keying_epoch_and_authority_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    epoch: NewSyncKeyingEpoch,
    authority: NewSyncAuthorityState,
) -> Result<(StoredSyncKeyingEpoch, StoredSyncAuthorityState), StoreError> {
    validate_new_sync_keying_epoch(&epoch)?;
    validate_new_sync_authority_state(&authority)?;
    if epoch.epoch.scope_id != authority.authority.scope_id
        || epoch.epoch.stream_id != authority.authority.stream_id
        || epoch.epoch.epoch != authority.authority.accepted_epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let stored_epoch = insert_sync_keying_epoch_in_transaction(transaction, epoch)?;
    let stored_authority = replace_sync_authority_state_in_transaction(transaction, authority)?;

    Ok((stored_epoch, stored_authority))
}

pub(crate) fn save_sync_keying_epoch_authority_and_outbox_item_to_connection(
    connection: &mut Connection,
    epoch: NewSyncKeyingEpoch,
    authority: NewSyncAuthorityState,
    item: NewSyncOutboxItem,
) -> Result<
    (
        StoredSyncKeyingEpoch,
        StoredSyncAuthorityState,
        StoredSyncOutboxItem,
    ),
    StoreError,
> {
    validate_new_sync_keying_epoch(&epoch)?;
    validate_new_sync_authority_state(&authority)?;
    validate_new_sync_outbox_item(&item)?;
    if epoch.epoch.scope_id != authority.authority.scope_id
        || epoch.epoch.stream_id != authority.authority.stream_id
        || epoch.epoch.epoch != authority.authority.accepted_epoch
        || item.authorship.envelope().scope_id != authority.authority.scope_id
        || item.authorship.envelope().stream_id != authority.authority.stream_id
        || item.authorship.envelope().epoch != authority.authority.accepted_epoch
        || item.authorship.envelope().epoch != epoch.epoch.epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction()?;
    let stored_epoch = insert_sync_keying_epoch_in_transaction(&transaction, epoch)?;
    let stored_authority = replace_sync_authority_state_in_transaction(&transaction, authority)?;
    let stored_item = insert_sync_outbox_item_in_transaction(&transaction, item, None)?;
    transaction.commit()?;

    Ok((stored_epoch, stored_authority, stored_item))
}

pub(crate) fn save_sync_keying_epoch_authority_outbox_item_and_grant_provenance_to_connection(
    connection: &mut Connection,
    epoch: NewSyncKeyingEpoch,
    authority: NewSyncAuthorityState,
    item: NewSyncOutboxItem,
    provenance: NewAuthorityGrantProvenanceRecord,
) -> Result<
    (
        StoredSyncKeyingEpoch,
        StoredSyncAuthorityState,
        StoredSyncOutboxItem,
        StoredAuthorityGrantProvenanceRecord,
    ),
    StoreError,
> {
    validate_new_sync_keying_epoch(&epoch)?;
    validate_new_sync_authority_state(&authority)?;
    validate_new_sync_outbox_item(&item)?;
    if epoch.epoch.scope_id != authority.authority.scope_id
        || epoch.epoch.stream_id != authority.authority.stream_id
        || epoch.epoch.epoch != authority.authority.accepted_epoch
        || item.authorship.envelope().scope_id != authority.authority.scope_id
        || item.authorship.envelope().stream_id != authority.authority.stream_id
        || item.authorship.envelope().epoch != authority.authority.accepted_epoch
        || item.authorship.envelope().epoch != epoch.epoch.epoch
        || provenance.space_id != authority.authority.space_id
        || provenance.accepted_epoch != authority.authority.accepted_epoch
        || provenance.authority_frontier_id.as_deref()
            != Some(authority.authority.authority_frontier_id.as_str())
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction()?;
    let stored_epoch = insert_sync_keying_epoch_in_transaction(&transaction, epoch)?;
    let stored_authority = replace_sync_authority_state_in_transaction(&transaction, authority)?;
    let stored_item = insert_sync_outbox_item_in_transaction(&transaction, item, None)?;
    let stored_provenance =
        save_authority_grant_provenance_record_in_connection(&transaction, provenance)
            .map_err(invite_admission_error_to_store_error)?;
    transaction.commit()?;

    Ok((
        stored_epoch,
        stored_authority,
        stored_item,
        stored_provenance,
    ))
}

pub(crate) fn save_sync_epoch_transition_with_derived_fanout_to_connection(
    connection: &mut Connection,
    transition: NewSyncEpochTransition,
) -> Result<StoredSyncEpochTransition, StoreError> {
    validate_sync_epoch_transition(&transition)?;

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored =
        save_sync_epoch_transition_with_derived_fanout_in_transaction(&transaction, transition)?;
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn save_sync_epoch_transition_with_derived_fanout_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    transition: NewSyncEpochTransition,
) -> Result<StoredSyncEpochTransition, StoreError> {
    save_sync_epoch_transition_with_derived_fanout_and_lane_reservation_in_transaction(
        transaction,
        transition,
        true,
    )
}

pub(crate) fn save_staged_membership_sync_epoch_transition_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    transition: NewSyncEpochTransition,
) -> Result<StoredSyncEpochTransition, StoreError> {
    save_sync_epoch_transition_with_derived_fanout_and_lane_reservation_in_transaction(
        transaction,
        transition,
        false,
    )
}

fn save_sync_epoch_transition_with_derived_fanout_and_lane_reservation_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    transition: NewSyncEpochTransition,
    reserve_outbox_lane: bool,
) -> Result<StoredSyncEpochTransition, StoreError> {
    validate_sync_epoch_transition(&transition)?;
    let next_authority = transition.authority.authority.clone();
    let previous_epoch = transition.previous_epoch;
    let next_epoch = next_authority.accepted_epoch;
    let active_grants = load_active_space_grant_records_for_space_scope_from_connection(
        transaction,
        &next_authority.space_id,
        &next_authority.scope_id,
    )?;
    validate_active_grants_for_transition(&active_grants, &next_authority, previous_epoch)?;

    let current_authority = load_sync_authority_state_from_transaction(
        transaction,
        &next_authority.scope_id,
        &next_authority.stream_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if current_authority.authority.accepted_epoch != previous_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let baseline_epoch_author = transition
        .outbox_item
        .as_ref()
        .filter(|item| item.authorship.envelope().kind == facets_crypto::EnvelopeKind::Control)
        .map(|item| {
            let header =
                facets_authority_judge::parse_relay_signed_header(item.authorship.envelope())
                    .map_err(|error| StoreError::InvalidEnvelope {
                        cause: crate::StoreEnvelopeCause::EpochTransitionHeader(error),
                    })?;
            let binding = document_baseline_epoch_author_binding_for_transition(
                &current_authority.authority,
                &next_authority,
                &header.author_participant_id,
                &header.author_device_id,
            );
            if binding.is_none()
                && !new_sync_participants(&current_authority.authority, &next_authority).is_empty()
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            Ok(binding)
        })
        .transpose()?
        .flatten();
    let baseline_epoch_author = authored_or_carried_document_baseline_epoch_author_binding(
        transaction,
        &current_authority.authority,
        &next_authority,
        baseline_epoch_author,
    )?;
    load_sync_keying_epoch_from_transaction(
        transaction,
        &next_authority.scope_id,
        &next_authority.stream_id,
        previous_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;

    let canonical_group = OpenMlsCanonicalGroupState::from_persisted_epoch(&transition.epoch.epoch);
    let stored_epoch = insert_sync_keying_epoch_in_transaction(transaction, transition.epoch)?;
    let stored_authority =
        replace_sync_authority_state_in_transaction(transaction, transition.authority)?;
    if let Some(binding) = baseline_epoch_author.as_ref() {
        crate::record_document_baseline_epoch_author_binding_in_transaction(
            transaction,
            &next_authority.scope_id,
            &next_authority.stream_id,
            binding,
        )?;
    }
    let stored_item = if let Some(item) = transition.outbox_item {
        Some(if reserve_outbox_lane {
            insert_sync_outbox_item_in_transaction(transaction, item, None)?
        } else {
            crate::insert_lane_reserved_sync_outbox_item_in_transaction(transaction, item)?
        })
    } else {
        None
    };
    let stored_provenance = if let Some(provenance) = transition.grant_provenance {
        Some(
            save_authority_grant_provenance_record_in_connection(transaction, provenance)
                .map_err(invite_admission_error_to_store_error)?,
        )
    } else {
        None
    };
    if let Some(projection) = transition.capability_projection {
        save_sync_authority_capability_projection_in_transaction(transaction, projection)?;
    }
    if let Some(deadline) = transition.pre_admitted_member_deadline.as_ref() {
        record_pre_admitted_member_deadline_for_authority_in_transaction(
            transaction,
            deadline,
            &next_authority,
        )?;
    }
    if let Some(job) = transition.membership_reconciliation_job {
        crate::insert_space_membership_reconciliation_job_in_connection(transaction, job)?;
    }
    if let Some(provenance) = stored_provenance
        .as_ref()
        .filter(|provenance| provenance.source_kind == AuthorityGrantSourceKind::InviteClaim)
    {
        let participant_id = provenance.minted_participant_id.clone().ok_or(
            StoreError::InvalidInviteAdmissionState {
                cause: crate::StoreInviteAdmissionCause::Direct,
            },
        )?;
        crate::record_membership_lifecycle_evidence_in_connection(
            transaction,
            NewMembershipLifecycleEvidence {
                space_id: provenance.space_id.clone(),
                participant_id,
                admitted_at_epoch: provenance.accepted_epoch,
                observer_role: MembershipLifecycleObserverRole::Inviter,
                completed_milestones: MembershipLifecycleMilestones::inviter_started(),
            },
        )?;
    }

    let derived_stream_ids = active_grants
        .iter()
        .filter(|grant| grant_holder_active_at_authority(grant, &next_authority))
        .filter(|grant| grant.stream_id != next_authority.stream_id)
        .map(|grant| grant.stream_id.clone())
        .collect::<BTreeSet<_>>();
    for stream_id in derived_stream_ids {
        let current_derived_authority = load_sync_authority_state_from_transaction(
            transaction,
            &next_authority.scope_id,
            &stream_id,
        )?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
        if current_derived_authority.authority.accepted_epoch != previous_epoch {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        load_sync_keying_epoch_from_transaction(
            transaction,
            &next_authority.scope_id,
            &stream_id,
            previous_epoch,
        )?
        .ok_or(StoreError::InvalidKeyingState)?;
        let derived_authority = NewSyncAuthorityState {
            authority: rotated_derived_authority(
                &next_authority,
                &current_derived_authority.authority,
            )?,
        };
        let derived_keying = NewSyncKeyingEpoch {
            epoch: mirrored_derived_keying_epoch(
                &stored_epoch.epoch,
                &canonical_group,
                &stream_id,
            )?,
            created_at_unix_ms: stored_epoch.created_at_unix_ms,
        };
        save_sync_keying_epoch_and_authority_in_transaction(
            transaction,
            derived_keying,
            derived_authority,
        )?;
    }
    if active_grants
        .iter()
        .any(|grant| grant_holder_active_at_authority(grant, &next_authority))
    {
        rotate_file_authority_records_in_transaction(
            transaction,
            &next_authority.scope_id,
            previous_epoch,
            next_epoch,
        )?;
    }

    for grant in active_grants {
        if grant_holder_active_at_authority(&grant, &next_authority) {
            save_space_grant_record_in_transaction(
                transaction,
                NewSpaceGrantRecord {
                    vault_id: grant.vault_id,
                    space_id: grant.space_id,
                    scope_id: grant.scope_id,
                    stream_id: grant.stream_id,
                    account_subject: grant.account_subject,
                    participant_id: grant.participant_id,
                    space_device_label: grant.space_device_label,
                    local_device_id: grant.local_device_id,
                    accepted_epoch: next_epoch,
                    grant_epoch: grant.grant_epoch,
                    grant_state: grant.grant_state,
                },
            )?;
        }
    }

    Ok(StoredSyncEpochTransition {
        epoch: stored_epoch,
        authority: stored_authority,
        outbox_item: stored_item,
        grant_provenance: stored_provenance,
    })
}

fn install_sync_mls_keying_epoch_with_derived_fanout_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    transition: NewSyncMlsKeyingTransition,
) -> Result<(), StoreError> {
    validate_sync_mls_keying_transition(&transition)?;
    let structure_scope_id = transition.epoch.epoch.scope_id.clone();
    let structure_stream_id = transition.epoch.epoch.stream_id.clone();
    let structure_epoch_number = transition.epoch.epoch.epoch;
    let previous_epoch = transition.previous_epoch;
    let current_authority = load_sync_authority_state_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(structure_scope_id.as_str()),
        &structure_stream_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if current_authority.authority.accepted_epoch != previous_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let active_grants =
        load_membership_lifecycle_space_grant_records_for_space_scope_from_connection(
            transaction,
            &current_authority.authority.space_id,
            &facets_sync::ScopeId::from(structure_scope_id.as_str()),
        )?;
    validate_active_grants_for_keying_install(&active_grants, &current_authority.authority)?;
    load_sync_keying_epoch_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(structure_scope_id.as_str()),
        &structure_stream_id,
        previous_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;

    let canonical_group = OpenMlsCanonicalGroupState::from_persisted_epoch(&transition.epoch.epoch);
    let update_path_present = transition.received_commit_update_path_present;
    let stored_epoch = insert_sync_keying_epoch_in_transaction(transaction, transition.epoch)?;
    record_sync_mls_processed_commit_evidence_in_transaction(
        transaction,
        &facets_sync::ScopeId::from(structure_scope_id.as_str()),
        &structure_stream_id,
        &StoredSyncMlsProcessedCommitEvidence {
            epoch: structure_epoch_number,
            update_path_present,
            created_at_unix_ms: facets_clock_entropy::positive_unix_time_ms()
                .ok_or(StoreError::NumericRange {
                field:
                    crate::StoreNumericField::SyncSyncKeyingSqlInstallSyncMlsKeyingEpochWithDerivedFanoutInTransactionCheckClock, prior_cause: None })?,
            commit_identity: Some(transition.received_commit_identity),
            authenticated_closure: transition.authenticated_closure,
            applied: true,
        },
    )?;
    record_removal_frozen_heads_in_transaction(
        transaction,
        &facets_sync::ScopeId::from(structure_scope_id.as_str()),
        &structure_stream_id,
        structure_epoch_number,
        &transition.removal_frozen_heads,
    )?;

    let derived_stream_ids = active_grants
        .iter()
        .filter(|grant| grant_holder_active_at_authority(grant, &current_authority.authority))
        .filter(|grant| grant.stream_id != structure_stream_id)
        .map(|grant| grant.stream_id.clone())
        .collect::<BTreeSet<_>>();
    for stream_id in derived_stream_ids {
        let derived_authority = load_sync_authority_state_from_transaction(
            transaction,
            &facets_sync::ScopeId::from(structure_scope_id.as_str()),
            &stream_id,
        )?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
        if derived_authority.authority.accepted_epoch != previous_epoch {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        load_sync_keying_epoch_from_transaction(
            transaction,
            &facets_sync::ScopeId::from(structure_scope_id.as_str()),
            &stream_id,
            previous_epoch,
        )?
        .ok_or(StoreError::InvalidKeyingState)?;
        let derived_keying = NewSyncKeyingEpoch {
            epoch: mirrored_derived_keying_epoch(
                &stored_epoch.epoch,
                &canonical_group,
                &stream_id,
            )?,
            created_at_unix_ms: stored_epoch.created_at_unix_ms,
        };
        insert_sync_keying_epoch_in_transaction(transaction, derived_keying)?;
    }
    Ok(())
}

pub(crate) fn commit_received_mls_authority_transition_with_derived_fanout_to_connection(
    connection: &mut Connection,
    mut transition: ReceivedMlsAuthorityTransition,
) -> Result<ReceivedMlsAuthorityTransitionOutcome, TrustPinStoreError> {
    validate_sync_authority_transition_after_mls_keying(
        transition.previous_epoch,
        &transition.received_application,
        &transition.authority,
        transition.device_admission_grant_activation.is_some(),
    )?;
    if let Some(keying) = transition.received_commit_keying.as_ref() {
        validate_sync_mls_keying_transition(keying)?;
        if keying.previous_epoch != transition.previous_epoch
            || keying.epoch.epoch != transition.received_application.expected_epoch
        {
            return Err(StoreError::InvalidKeyingState.into());
        }
    }
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::from)?;
    let installs_received_commit = transition.received_commit_keying.is_some();
    if let Some(keying) = transition.received_commit_keying.take() {
        install_sync_mls_keying_epoch_with_derived_fanout_in_transaction(&transaction, keying)?;
    }
    if let Some(application) = prepare_received_mls_application_in_transaction(
        &transaction,
        &transition.received_application,
    )? {
        if installs_received_commit {
            return Err(StoreError::InvalidKeyingState.into());
        }
        transaction.commit().map_err(StoreError::from)?;
        return Ok(ReceivedMlsAuthorityTransitionOutcome {
            application,
            authority_persisted: false,
            local_publish_lost: false,
        });
    }
    let cursor_scope_id = transition
        .received_application
        .expected_epoch
        .scope_id
        .clone();
    let cursor_stream_id = transition
        .received_application
        .expected_epoch
        .stream_id
        .clone();
    let cursor_authority_epoch = transition.received_application.authority_epoch;
    let cursor_relay_sequence = transition.received_application.relay_sequence;
    let native_receive = transition.received_application.native_receive.clone();
    let capability_projection = transition.capability_projection;
    let device_admission_grant_activation = transition.device_admission_grant_activation.take();
    let backup_recovery_grant_catchup = transition.backup_recovery_grant_catchup.take();
    let pre_admitted_member_deadline = transition.pre_admitted_member_deadline.take();
    let control_author_participant_id = transition.control_author_participant_id;
    let control_author_device_id = transition.control_author_device_id;
    if device_admission_grant_activation.is_some() && backup_recovery_grant_catchup.is_some() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        }
        .into());
    }
    let previous_epoch = transition.previous_epoch;
    let stored = commit_received_mls_authority_transition_with_derived_fanout_in_transaction(
        &transaction,
        previous_epoch,
        transition.received_application,
        transition.authority,
        device_admission_grant_activation.as_ref(),
        backup_recovery_grant_catchup.as_ref(),
        &control_author_participant_id,
        &control_author_device_id,
    )?;
    save_sync_authority_capability_projection_in_transaction(&transaction, capability_projection)?;
    if let Some(deadline) = pre_admitted_member_deadline.as_ref() {
        record_pre_admitted_member_deadline_for_authority_in_transaction(
            &transaction,
            deadline,
            &stored.authority.authority,
        )?;
    }
    if let Some(activation) = device_admission_grant_activation {
        activate_space_grants_after_device_admission_in_transaction(
            &transaction,
            &stored.authority.authority,
            &activation,
            previous_epoch,
        )?;
        crate::record_membership_lifecycle_evidence_in_connection(
            &transaction,
            crate::NewMembershipLifecycleEvidence {
                space_id: activation.space_id,
                participant_id: activation.participant_id,
                admitted_at_epoch: activation.accepted_epoch,
                observer_role: crate::MembershipLifecycleObserverRole::Recipient,
                completed_milestones: crate::MembershipLifecycleMilestones::one(
                    crate::MembershipLifecycleMilestone::InviteClaimed,
                )
                .union(crate::MembershipLifecycleMilestones::one(
                    crate::MembershipLifecycleMilestone::WelcomeInstalled,
                ))
                .union(crate::MembershipLifecycleMilestones::one(
                    crate::MembershipLifecycleMilestone::ControlApplied,
                )),
            },
        )?;
    }
    crate::finish_received_mls_application_coordinates_in_transaction(
        &transaction,
        &facets_sync::ScopeId::from(cursor_scope_id.as_str()),
        &cursor_stream_id,
        cursor_authority_epoch,
        cursor_relay_sequence,
        native_receive.as_ref(),
    )?;
    crate::mark_space_closure_catchup_complete_in_transaction(
        &transaction,
        previous_epoch,
        &stored.authority.authority,
    )?;
    transaction.commit().map_err(StoreError::from)?;

    Ok(ReceivedMlsAuthorityTransitionOutcome {
        application: ReceivedMlsApplicationOutcome::Applied,
        authority_persisted: stored.authority.authority.accepted_epoch == cursor_authority_epoch,
        local_publish_lost: stored.local_publish_lost,
    })
}

fn activate_space_grants_after_device_admission_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    authority: &crate::SyncStreamAuthorityState,
    activation: &crate::NewSpaceGrantDeviceAdmissionActivation,
    previous_epoch: u64,
) -> Result<(), StoreError> {
    if required_text_is_invalid(&activation.vault_id)
        || activation.space_id != authority.space_id
        || activation.scope_id != authority.scope_id
        || activation.accepted_epoch != authority.accepted_epoch
        || activation.prior_device_id == activation.replacement_device_id
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let participant = authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == activation.participant_id)
        .filter(|participant| {
            participant.account_subject == activation.account_subject
                && participant.member_state == SyncMemberState::Active
                && participant.removed_at_epoch.is_none()
        })
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    if participant.granted_at_epoch > activation.accepted_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let prior_active = authority.devices.iter().any(|device| {
        device.device_id == activation.prior_device_id
            && device.participant_id == activation.participant_id
            && device.device_state == SyncDeviceState::Active
            && device
                .revoked_at_epoch
                .is_none_or(|epoch| activation.accepted_epoch < epoch)
    });
    let replacement_active = authority.devices.iter().any(|device| {
        device.device_id == activation.replacement_device_id
            && device.participant_id == activation.participant_id
            && device.device_state == SyncDeviceState::Active
            && device.granted_at_epoch == activation.accepted_epoch
            && device.revoked_at_epoch.is_none()
    });
    if !prior_active || !replacement_active {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let prior_local_device_ids = replace_space_grant_device_in_transaction(
        transaction,
        &activation.vault_id,
        &activation.space_id,
        &activation.scope_id,
        &activation.account_subject,
        &activation.participant_id,
        &activation.prior_device_id,
        &activation.replacement_device_id,
        &activation.replacement_local_device_id,
        previous_epoch,
        activation.accepted_epoch,
    )?;
    for prior_local_device_id in &prior_local_device_ids {
        retire_recovery_bridge_device_if_unused_in_transaction(
            transaction,
            &activation.account_subject,
            prior_local_device_id,
        )?;
    }
    Ok(())
}

pub(crate) fn commit_received_mls_authority_transition_with_derived_fanout_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    previous_epoch: u64,
    received_application: crate::ReceivedMlsApplicationState,
    authority: NewSyncAuthorityState,
    device_admission_grant_activation: Option<&crate::NewSpaceGrantDeviceAdmissionActivation>,
    backup_recovery_grant_catchup: Option<&crate::NewSpaceGrantBackupRecoveryCatchup>,
    control_author_participant_id: &str,
    control_author_device_id: &str,
) -> Result<StoredSyncAuthorityTransitionAfterMlsKeying, StoreError> {
    if device_admission_grant_activation.is_some() && backup_recovery_grant_catchup.is_some() {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    validate_sync_authority_transition_after_mls_keying(
        previous_epoch,
        &received_application,
        &authority,
        device_admission_grant_activation.is_some(),
    )?;
    let next_authority = authority.authority.clone();
    let next_epoch = next_authority.accepted_epoch;
    let active_grants =
        load_membership_lifecycle_space_grant_records_for_space_scope_from_connection(
            transaction,
            &next_authority.space_id,
            &next_authority.scope_id,
        )?;
    validate_active_grants_for_transition(&active_grants, &next_authority, previous_epoch)?;
    let device_admission_grants = match device_admission_grant_activation {
        Some(activation) => {
            let grants = load_paused_space_grants_for_device_admission_from_connection(
                transaction,
                activation,
                previous_epoch,
            )?;
            if grants.is_empty()
                || !grants
                    .iter()
                    .any(|grant| grant.stream_id == next_authority.stream_id)
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            validate_active_grants_for_transition(&grants, &next_authority, previous_epoch)?;
            grants
        }
        None => Vec::new(),
    };
    let backup_recovery_grants = match backup_recovery_grant_catchup {
        Some(catchup) => {
            if required_text_is_invalid(&catchup.vault_id)
                || catchup.space_id != next_authority.space_id
                || catchup.scope_id != next_authority.scope_id
                || catchup.accepted_epoch != next_epoch
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            let grants = load_paused_space_grants_for_backup_recovery_catchup_from_connection(
                transaction,
                catchup,
                previous_epoch,
            )?;
            if grants.is_empty()
                || grants
                    .iter()
                    .any(|grant| grant.vault_id != catchup.vault_id)
                || !grants
                    .iter()
                    .any(|grant| grant.stream_id == next_authority.stream_id)
                || !next_authority.participants.iter().any(|participant| {
                    participant.participant_id == catchup.participant_id
                        && participant.account_subject == catchup.account_subject
                        && participant.member_state == SyncMemberState::Active
                        && participant.removed_at_epoch.is_none()
                })
                || !next_authority.devices.iter().any(|device| {
                    device.device_id == catchup.device_id
                        && device.participant_id == catchup.participant_id
                        && device.device_state == SyncDeviceState::Active
                        && device
                            .revoked_at_epoch
                            .is_none_or(|epoch| next_epoch < epoch)
                })
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            validate_active_grants_for_transition(&grants, &next_authority, previous_epoch)?;
            grants
        }
        None => Vec::new(),
    };

    let current_authority = load_sync_authority_state_from_transaction(
        transaction,
        &next_authority.scope_id,
        &next_authority.stream_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    if current_authority.authority.accepted_epoch != previous_epoch {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let baseline_epoch_author = document_baseline_epoch_author_binding_for_transition(
        &current_authority.authority,
        &next_authority,
        control_author_participant_id,
        control_author_device_id,
    );
    if baseline_epoch_author.is_none()
        && !new_sync_participants(&current_authority.authority, &next_authority).is_empty()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let baseline_epoch_author = authored_or_carried_document_baseline_epoch_author_binding(
        transaction,
        &current_authority.authority,
        &next_authority,
        baseline_epoch_author,
    )?;
    load_sync_keying_epoch_from_transaction(
        transaction,
        &next_authority.scope_id,
        &next_authority.stream_id,
        previous_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;
    let stored_keying = load_sync_keying_epoch_from_transaction(
        transaction,
        &next_authority.scope_id,
        &next_authority.stream_id,
        next_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;
    if stored_keying.epoch != received_application.updated_epoch {
        return Err(StoreError::InvalidKeyingState);
    }

    let canonical_group =
        OpenMlsCanonicalGroupState::from_persisted_epoch(&received_application.updated_epoch);
    let stored_authority = replace_sync_authority_state_in_transaction(transaction, authority)?;
    if let Some(binding) = baseline_epoch_author.as_ref() {
        crate::record_document_baseline_epoch_author_binding_in_transaction(
            transaction,
            &next_authority.scope_id,
            &next_authority.stream_id,
            binding,
        )?;
    }

    let paused_derived_stream_ids = device_admission_grants
        .iter()
        .chain(backup_recovery_grants.iter())
        .filter(|grant| grant_holder_active_at_authority(grant, &next_authority))
        .filter(|grant| grant.stream_id != next_authority.stream_id)
        .map(|grant| grant.stream_id.clone())
        .collect::<BTreeSet<_>>();
    let derived_stream_ids = active_grants
        .iter()
        .filter(|grant| grant_holder_active_at_authority(grant, &next_authority))
        .filter(|grant| grant.stream_id != next_authority.stream_id)
        .map(|grant| grant.stream_id.clone())
        .chain(paused_derived_stream_ids.iter().cloned())
        .collect::<BTreeSet<_>>();
    for stream_id in derived_stream_ids {
        let current_derived_authority = load_sync_authority_state_from_transaction(
            transaction,
            &next_authority.scope_id,
            &stream_id,
        )?
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
        if current_derived_authority.authority.accepted_epoch != previous_epoch {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        load_sync_keying_epoch_from_transaction(
            transaction,
            &next_authority.scope_id,
            &stream_id,
            previous_epoch,
        )?
        .ok_or(StoreError::InvalidKeyingState)?;
        let expected_derived_keying = mirrored_derived_keying_epoch(
            &received_application.updated_epoch,
            &canonical_group,
            &stream_id,
        )?;
        let stored_derived_keying = load_sync_keying_epoch_from_transaction(
            transaction,
            &next_authority.scope_id,
            &stream_id,
            next_epoch,
        )?;
        match stored_derived_keying {
            Some(stored) if stored.epoch == expected_derived_keying => {}
            None if paused_derived_stream_ids.contains(&stream_id) => {
                insert_sync_keying_epoch_in_transaction(
                    transaction,
                    NewSyncKeyingEpoch {
                        epoch: expected_derived_keying,
                        created_at_unix_ms: stored_keying.created_at_unix_ms,
                    },
                )?;
            }
            _ => return Err(StoreError::InvalidKeyingState),
        }
        let derived_authority = NewSyncAuthorityState {
            authority: rotated_derived_authority(
                &next_authority,
                &current_derived_authority.authority,
            )?,
        };
        replace_sync_authority_state_in_transaction(transaction, derived_authority)?;
    }
    if active_grants
        .iter()
        .any(|grant| grant_holder_active_at_authority(grant, &next_authority))
    {
        rotate_file_authority_records_in_transaction(
            transaction,
            &next_authority.scope_id,
            previous_epoch,
            next_epoch,
        )?;
    }

    let local_participant_role = |authority: &SyncStreamAuthorityState, participant_id: &str| {
        authority
            .participants
            .iter()
            .find(|participant| participant.participant_id == participant_id)
            .map(|participant| participant.role)
    };
    let local_participant_lost_publish = active_grants
        .iter()
        .chain(&device_admission_grants)
        .chain(&backup_recovery_grants)
        .any(|grant| {
            local_participant_role(&current_authority.authority, &grant.participant_id)
                .is_some_and(SpaceRole::may_publish)
                && local_participant_role(&next_authority, &grant.participant_id)
                    .is_some_and(|role| !role.may_publish())
        });
    if local_participant_lost_publish {
        crate::discard_unpublishable_space_work_in_transaction(
            transaction,
            &next_authority.space_id,
            &next_authority.scope_id,
            &crate::unpublished_logical_update_groups_in_transaction(
                transaction,
                &next_authority.scope_id,
                true,
            )?,
        )?;
        crate::discard_unfinished_uploads_in_transaction(transaction, &next_authority.space_id)?;
    }

    for grant in active_grants {
        if grant_holder_active_at_authority(&grant, &next_authority) {
            save_space_grant_record_in_transaction(
                transaction,
                NewSpaceGrantRecord {
                    vault_id: grant.vault_id,
                    space_id: grant.space_id,
                    scope_id: grant.scope_id,
                    stream_id: grant.stream_id,
                    account_subject: grant.account_subject,
                    participant_id: grant.participant_id,
                    space_device_label: grant.space_device_label,
                    local_device_id: grant.local_device_id,
                    accepted_epoch: next_epoch,
                    grant_epoch: grant.grant_epoch,
                    grant_state: grant.grant_state,
                },
            )?;
        }
    }
    for grant in backup_recovery_grants {
        if !grant_holder_active_at_authority(&grant, &next_authority) {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        save_space_grant_record_in_transaction(
            transaction,
            NewSpaceGrantRecord {
                vault_id: grant.vault_id,
                space_id: grant.space_id,
                scope_id: grant.scope_id,
                stream_id: grant.stream_id,
                account_subject: grant.account_subject,
                participant_id: grant.participant_id,
                space_device_label: grant.space_device_label,
                local_device_id: grant.local_device_id,
                accepted_epoch: next_epoch,
                grant_epoch: grant.grant_epoch,
                grant_state: SpaceGrantState::Paused,
            },
        )?;
    }
    Ok(StoredSyncAuthorityTransitionAfterMlsKeying {
        keying: stored_keying,
        authority: stored_authority,
        local_publish_lost: local_participant_lost_publish,
    })
}

fn new_sync_participants<'a>(
    current: &SyncStreamAuthorityState,
    next: &'a SyncStreamAuthorityState,
) -> Vec<&'a SyncParticipantAuthority> {
    next.participants
        .iter()
        .filter(|candidate| {
            !current
                .participants
                .iter()
                .any(|participant| participant.participant_id == candidate.participant_id)
        })
        .collect()
}

pub(crate) fn document_baseline_epoch_author_source_for_transition(
    current: &SyncStreamAuthorityState,
    next: &SyncStreamAuthorityState,
) -> Option<crate::DocumentBaselineEpochAuthorSource> {
    if current.space_id != next.space_id
        || current.scope_id != next.scope_id
        || current.stream_id != next.stream_id
        || current.accepted_epoch.checked_add(1) != Some(next.accepted_epoch)
    {
        return None;
    }
    let mut removals = 0_usize;
    let mut role_changes = 0_usize;
    for participant in &current.participants {
        let next_participant = next
            .participants
            .iter()
            .find(|candidate| candidate.participant_id == participant.participant_id)?;
        if participant.member_state == SyncMemberState::Active
            && next_participant.member_state == SyncMemberState::Removed
            && next_participant.removed_at_epoch == Some(next.accepted_epoch)
        {
            removals += 1;
        } else if participant.member_state == SyncMemberState::Active
            && next_participant.member_state == SyncMemberState::Active
            && participant.role != next_participant.role
        {
            role_changes += 1;
        }
    }
    let active_remain = next
        .participants
        .iter()
        .any(|participant| participant.member_state == SyncMemberState::Active);
    let new_participants = new_sync_participants(current, next);
    let participant_additions = new_participants.len();
    if removals == 1 && role_changes == 0 && participant_additions == 0 && active_remain {
        return Some(crate::DocumentBaselineEpochAuthorSource::Removal);
    }
    if removals == 0 && role_changes == 1 && participant_additions == 0 && active_remain {
        return Some(crate::DocumentBaselineEpochAuthorSource::RoleChange);
    }
    let current_participants_unchanged = current.participants.iter().all(|participant| {
        next.participants
            .iter()
            .any(|candidate| candidate.same_membership_as(participant))
    });
    let admitted_participant = new_participants.first().copied();
    if !current_participants_unchanged || new_participants.len() > 1 || !active_remain {
        return None;
    }
    if admitted_participant.is_some_and(|participant| {
        participant.member_state != SyncMemberState::Active
            || participant.granted_at_epoch != next.accepted_epoch
            || participant.removed_at_epoch.is_some()
    }) {
        return None;
    }

    let new_devices = next
        .devices
        .iter()
        .filter(|next_device| {
            !current.devices.iter().any(|current_device| {
                current_device.device_id == next_device.device_id
                    && current_device.participant_id == next_device.participant_id
                    && current_device.granted_at_epoch == next_device.granted_at_epoch
            })
        })
        .collect::<Vec<_>>();
    let changed_devices = current
        .devices
        .iter()
        .filter_map(|current_device| {
            let next_device = next.devices.iter().find(|next_device| {
                next_device.device_id == current_device.device_id
                    && next_device.participant_id == current_device.participant_id
                    && next_device.granted_at_epoch == current_device.granted_at_epoch
            })?;
            (current_device != next_device).then_some((current_device, next_device))
        })
        .collect::<Vec<_>>();
    let retains_all_current_device_identities = current.devices.iter().all(|current_device| {
        next.devices.iter().any(|next_device| {
            next_device.device_id == current_device.device_id
                && next_device.participant_id == current_device.participant_id
                && next_device.granted_at_epoch == current_device.granted_at_epoch
        })
    });
    let unchanged_devices = current.devices.iter().all(|current_device| {
        next.devices
            .iter()
            .any(|next_device| next_device == current_device)
    });
    if (new_devices.len() == 1 || admitted_participant.is_some() && !new_devices.is_empty())
        && changed_devices.is_empty()
        && unchanged_devices
        && new_devices.iter().all(|device| {
            device.device_state == SyncDeviceState::Active
                && device.granted_at_epoch == next.accepted_epoch
                && device.revoked_at_epoch.is_none()
                && device.participant_id == new_devices[0].participant_id
        })
        && admitted_participant
            .is_none_or(|participant| participant.participant_id == new_devices[0].participant_id)
    {
        return Some(if admitted_participant.is_some() {
            crate::DocumentBaselineEpochAuthorSource::MemberAdmission
        } else {
            crate::DocumentBaselineEpochAuthorSource::DeviceAdmission
        });
    }
    if admitted_participant.is_some() {
        return None;
    }
    if new_devices.len() == 1
        && changed_devices.len() == 1
        && changed_devices[0].0.device_state == SyncDeviceState::Active
        && changed_devices[0].1.device_state == SyncDeviceState::Revoked
        && changed_devices[0].1.revoked_at_epoch == Some(next.accepted_epoch)
        && new_devices[0].participant_id == changed_devices[0].0.participant_id
        && new_devices[0].device_state == SyncDeviceState::Active
        && new_devices[0].granted_at_epoch == next.accepted_epoch
        && new_devices[0].revoked_at_epoch.is_none()
    {
        return Some(crate::DocumentBaselineEpochAuthorSource::Recovery);
    }
    let exact_rekey = new_devices.is_empty() && changed_devices.is_empty() && unchanged_devices;
    let own_device_retirement = new_devices.is_empty()
        && retains_all_current_device_identities
        && changed_devices.len() == 1
        && changed_devices[0].0.device_state == SyncDeviceState::Active
        && changed_devices[0].1.device_state == SyncDeviceState::Revoked
        && changed_devices[0].1.revoked_at_epoch == Some(next.accepted_epoch)
        && next.devices.iter().any(|device| {
            device.participant_id == changed_devices[0].1.participant_id
                && device.device_id != changed_devices[0].1.device_id
                && device.device_state == SyncDeviceState::Active
                && device.revoked_at_epoch.is_none()
        });
    if exact_rekey || own_device_retirement {
        Some(crate::DocumentBaselineEpochAuthorSource::Rekey)
    } else {
        None
    }
}

pub(crate) fn document_baseline_epoch_author_binding_for_transition(
    current: &SyncStreamAuthorityState,
    next: &SyncStreamAuthorityState,
    author_participant_id: &str,
    author_device_id: &str,
) -> Option<crate::DocumentBaselineEpochAuthorBinding> {
    let source = document_baseline_epoch_author_source_for_transition(current, next)?;
    let changes_own_devices = match source {
        crate::DocumentBaselineEpochAuthorSource::DeviceAdmission => {
            next.devices.iter().any(|device| {
                device.participant_id == author_participant_id
                    && device.granted_at_epoch == next.accepted_epoch
                    && !current.devices.contains(device)
            })
        }
        crate::DocumentBaselineEpochAuthorSource::Rekey => next.devices.iter().any(|device| {
            device.participant_id == author_participant_id
                && device.revoked_at_epoch == Some(next.accepted_epoch)
                && !current.devices.contains(device)
        }),
        _ => false,
    };
    let participant = current.participants.iter().find(|participant| {
        participant.participant_id == author_participant_id
            && participant.member_state == SyncMemberState::Active
            && (matches!(participant.role, SpaceRole::Owner | SpaceRole::Admin)
                || changes_own_devices && participant.role.may_publish())
            && participant.granted_at_epoch <= current.accepted_epoch
            && participant.removed_at_epoch.is_none()
    })?;
    current.devices.iter().find(|device| {
        device.device_id == author_device_id
            && device.participant_id == participant.participant_id
            && device.device_state == SyncDeviceState::Active
            && device.granted_at_epoch <= current.accepted_epoch
            && device.revoked_at_epoch.is_none()
    })?;
    Some(crate::DocumentBaselineEpochAuthorBinding {
        epoch: next.accepted_epoch,
        participant_id: author_participant_id.to_string(),
        device_id: author_device_id.to_string(),
        source,
    })
}

fn authored_or_carried_document_baseline_epoch_author_binding(
    transaction: &rusqlite::Transaction<'_>,
    current: &SyncStreamAuthorityState,
    next: &SyncStreamAuthorityState,
    authored: Option<crate::DocumentBaselineEpochAuthorBinding>,
) -> Result<Option<crate::DocumentBaselineEpochAuthorBinding>, StoreError> {
    if authored.is_some() {
        return Ok(authored);
    }
    if !matches!(
        document_baseline_epoch_author_source_for_transition(current, next),
        Some(
            crate::DocumentBaselineEpochAuthorSource::DeviceAdmission
                | crate::DocumentBaselineEpochAuthorSource::Rekey
        )
    ) {
        return Ok(None);
    }
    let Some(previous) = crate::load_document_baseline_epoch_author_binding_from_connection(
        transaction,
        &current.scope_id,
        &current.stream_id,
    )?
    else {
        return Ok(None);
    };
    Ok(document_baseline_epoch_author_binding_for_transition(
        current,
        next,
        &previous.participant_id,
        &previous.device_id,
    ))
}

pub(crate) fn commit_received_mls_joiner_authority_bootstrap_to_connection(
    connection: &mut Connection,
    mut bootstrap: ReceivedMlsJoinerAuthorityBootstrap,
) -> Result<ReceivedMlsAuthorityTransitionOutcome, TrustPinStoreError> {
    validate_joiner_authority_bootstrap(&bootstrap)?;

    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(StoreError::from)?;
    if let Some(application) = prepare_received_mls_application_in_transaction(
        &transaction,
        &bootstrap.received_application,
    )? {
        transaction.commit().map_err(StoreError::from)?;
        return Ok(ReceivedMlsAuthorityTransitionOutcome {
            application,
            authority_persisted: false,
            local_publish_lost: false,
        });
    }
    let cursor_scope_id = bootstrap
        .received_application
        .expected_epoch
        .scope_id
        .clone();
    let cursor_stream_id = bootstrap
        .received_application
        .expected_epoch
        .stream_id
        .clone();
    let cursor_authority_epoch = bootstrap.received_application.authority_epoch;
    let cursor_relay_sequence = bootstrap.received_application.relay_sequence;
    let native_receive = bootstrap.received_application.native_receive.clone();
    let joiner_lane_baselines = std::mem::take(&mut bootstrap.joiner_lane_baselines);
    let stored =
        commit_received_mls_joiner_authority_bootstrap_in_transaction(&transaction, bootstrap)?;
    crate::finish_received_mls_joiner_application_coordinates_in_transaction(
        &transaction,
        &facets_sync::ScopeId::from(cursor_scope_id.as_str()),
        &cursor_stream_id,
        cursor_authority_epoch,
        cursor_relay_sequence,
        native_receive.as_ref(),
        &joiner_lane_baselines,
    )?;
    transaction.commit().map_err(StoreError::from)?;

    Ok(ReceivedMlsAuthorityTransitionOutcome {
        application: ReceivedMlsApplicationOutcome::Applied,
        authority_persisted: stored.authority.authority.accepted_epoch == cursor_authority_epoch,
        local_publish_lost: false,
    })
}

pub(crate) fn commit_received_mls_joiner_authority_bootstrap_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    bootstrap: ReceivedMlsJoinerAuthorityBootstrap,
) -> Result<StoredJoinerAuthorityBootstrap, StoreError> {
    validate_joiner_authority_bootstrap(&bootstrap)?;
    let authority = bootstrap.authority.authority.clone();
    if load_sync_authority_state_from_transaction(
        transaction,
        &authority.scope_id,
        &authority.stream_id,
    )?
    .is_some()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let stored_keying = load_sync_keying_epoch_from_transaction(
        transaction,
        &authority.scope_id,
        &authority.stream_id,
        authority.accepted_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;
    if stored_keying.epoch != bootstrap.received_application.updated_epoch {
        return Err(StoreError::InvalidKeyingState);
    }
    let baseline_epoch_author =
        document_baseline_epoch_author_binding_for_joiner_bootstrap(&bootstrap)?;

    let stored_authority =
        replace_sync_authority_state_in_transaction(transaction, bootstrap.authority)?;
    crate::record_document_baseline_epoch_author_binding_in_transaction(
        transaction,
        &authority.scope_id,
        &authority.stream_id,
        &baseline_epoch_author,
    )?;
    let stored_grant = match crate::load_space_grant_record_from_connection(
        transaction,
        &bootstrap.space_grant.vault_id,
        &bootstrap.space_grant.scope_id,
        &bootstrap.space_grant.stream_id,
    )?
    .filter(|existing| {
        existing.grant_state == crate::SpaceGrantState::Paused
            && existing.account_subject == bootstrap.space_grant.account_subject
            && existing.participant_id == bootstrap.space_grant.participant_id
            && existing.space_device_label != bootstrap.space_grant.space_device_label
    }) {
        Some(prior_device_grant) => {
            replace_space_grant_device_in_transaction(
                transaction,
                &bootstrap.space_grant.vault_id,
                &authority.space_id,
                &bootstrap.space_grant.scope_id,
                &bootstrap.space_grant.account_subject,
                &bootstrap.space_grant.participant_id,
                &prior_device_grant.space_device_label,
                &bootstrap.space_grant.space_device_label,
                &bootstrap.space_grant.local_device_id,
                prior_device_grant.accepted_epoch,
                bootstrap.space_grant.accepted_epoch,
            )?;
            crate::load_space_grant_record_from_connection(
                transaction,
                &bootstrap.space_grant.vault_id,
                &bootstrap.space_grant.scope_id,
                &bootstrap.space_grant.stream_id,
            )?
            .ok_or(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            })?
        }
        None => save_space_grant_record_in_transaction(transaction, bootstrap.space_grant)?,
    };
    save_sync_authority_capability_projection_in_transaction(
        transaction,
        bootstrap.capability_projection,
    )?;
    let stored_provenance = save_authority_grant_provenance_record_in_connection(
        transaction,
        bootstrap.grant_provenance,
    )
    .map_err(invite_admission_error_to_store_error)?;
    if stored_provenance.source_kind == AuthorityGrantSourceKind::DeviceAdmissionApproval {
        crate::record_membership_lifecycle_evidence_in_connection(
            transaction,
            NewMembershipLifecycleEvidence {
                space_id: authority.space_id.clone(),
                participant_id: stored_provenance.minted_participant_id.clone().ok_or(
                    StoreError::InvalidInviteAdmissionState {
                        cause: crate::StoreInviteAdmissionCause::Direct,
                    },
                )?,
                admitted_at_epoch: authority.accepted_epoch,
                observer_role: MembershipLifecycleObserverRole::Recipient,
                completed_milestones: MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::InviteClaimed,
                )
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::WelcomeInstalled,
                )),
            },
        )?;
    }
    crate::advance_membership_lifecycle_for_space_epoch_in_connection(
        transaction,
        &authority.space_id,
        authority.accepted_epoch,
        MembershipLifecycleObserverRole::Recipient,
        MembershipLifecycleMilestone::ControlApplied,
    )?;
    crate::record_document_join_arrivals_in_transaction(
        transaction,
        crate::NewDocumentJoinArrivals {
            scope_id: &authority.scope_id,
            admission_epoch: authority.accepted_epoch,
            document_ids: &[],
        },
    )?;
    Ok(StoredJoinerAuthorityBootstrap {
        keying: stored_keying,
        authority: stored_authority,
        space_grant: stored_grant,
        grant_provenance: stored_provenance,
    })
}

fn document_baseline_epoch_author_binding_for_joiner_bootstrap(
    bootstrap: &ReceivedMlsJoinerAuthorityBootstrap,
) -> Result<crate::DocumentBaselineEpochAuthorBinding, StoreError> {
    let authority = &bootstrap.authority.authority;
    let native_receive = bootstrap
        .received_application
        .native_receive
        .as_ref()
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    let participant = authority
        .participants
        .iter()
        .find(|participant| {
            participant.participant_id == bootstrap.control_author_participant_id
                && participant.member_state == SyncMemberState::Active
                && (matches!(participant.role, SpaceRole::Owner | SpaceRole::Admin)
                    || bootstrap.grant_provenance.source_kind
                        == crate::AuthorityGrantSourceKind::DeviceAdmissionApproval)
                && participant.granted_at_epoch <= authority.accepted_epoch
                && participant.removed_at_epoch.is_none()
                && participant.publish_authority == SyncParticipantPublishAuthority::Allowed
                && participant.publish_denied_at_epoch.is_none()
        })
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    authority
        .devices
        .iter()
        .find(|device| {
            device.device_id == bootstrap.control_author_device_id
                && device.participant_id == participant.participant_id
                && device.device_state == SyncDeviceState::Active
                && device.granted_at_epoch <= authority.accepted_epoch
                && device.revoked_at_epoch.is_none()
        })
        .ok_or(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        })?;
    if bootstrap.received_application.logical_kind != facets_crypto::EnvelopeKind::Control
        || native_receive.author_device_id != bootstrap.control_author_device_id
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(crate::DocumentBaselineEpochAuthorBinding {
        epoch: authority.accepted_epoch,
        participant_id: bootstrap.control_author_participant_id.clone(),
        device_id: bootstrap.control_author_device_id.clone(),
        source: crate::DocumentBaselineEpochAuthorSource::DeviceAdmission,
    })
}

fn validate_joiner_authority_bootstrap(
    bootstrap: &ReceivedMlsJoinerAuthorityBootstrap,
) -> Result<(), StoreError> {
    validate_new_sync_authority_state(&bootstrap.authority)?;
    crate::validate_authority_grant_provenance_record(&bootstrap.grant_provenance)
        .map_err(invite_admission_error_to_store_error)?;
    let authority = &bootstrap.authority.authority;
    if bootstrap.received_application.expected_epoch.scope_id != authority.scope_id
        || bootstrap.received_application.expected_epoch.stream_id != authority.stream_id
        || bootstrap.received_application.expected_epoch.epoch != authority.accepted_epoch
        || bootstrap.received_application.authority_epoch != authority.accepted_epoch
        || required_text_is_invalid(&bootstrap.control_author_participant_id)
        || required_text_is_invalid(&bootstrap.control_author_device_id)
        || bootstrap.space_grant.space_id.as_deref() != Some(authority.space_id.as_str())
        || bootstrap.space_grant.scope_id != authority.scope_id
        || bootstrap.space_grant.stream_id != authority.stream_id
        || bootstrap.space_grant.accepted_epoch != authority.accepted_epoch
        || bootstrap.space_grant.grant_epoch != authority.accepted_epoch
        || bootstrap.space_grant.grant_state != SpaceGrantState::Active
        || bootstrap.space_grant.account_subject
            != bootstrap.grant_provenance.minted_account_subject
        || bootstrap.grant_provenance.minted_participant_id.as_deref()
            != Some(bootstrap.space_grant.participant_id.as_str())
        || bootstrap.grant_provenance.minted_device_id.as_deref()
            != Some(bootstrap.space_grant.space_device_label.as_str())
        || bootstrap.grant_provenance.space_id != authority.space_id
        || bootstrap.grant_provenance.accepted_epoch != authority.accepted_epoch
        || bootstrap.grant_provenance.authority_frontier_id.as_deref()
            != Some(authority.authority_frontier_id.as_str())
        || bootstrap.capability_projection.authority.space_id != authority.space_id
        || bootstrap.capability_projection.authority.accepted_epoch != authority.accepted_epoch
        || bootstrap.capability_projection.authority.current_epoch < authority.accepted_epoch
        || bootstrap.capability_projection.authority.sync_scope_id != authority.scope_id
        || bootstrap.capability_projection.authority.sync_stream_id != authority.stream_id
        || bootstrap.capability_projection.members.is_empty()
        || bootstrap.capability_projection.devices.is_empty()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if !bootstrap
        .capability_projection
        .members
        .iter()
        .any(|member| {
            Some(member.participant_id.as_str())
                == bootstrap.grant_provenance.minted_participant_id.as_deref()
                && member.account_subject == bootstrap.space_grant.account_subject
                && match bootstrap.grant_provenance.source_kind {
                    crate::AuthorityGrantSourceKind::InviteClaim => {
                        member.granted_at_epoch == authority.accepted_epoch
                    }
                    crate::AuthorityGrantSourceKind::DeviceAdmissionApproval => {
                        member.membership_state == crate::SpaceMembershipState::Active
                            && member.granted_at_epoch < authority.accepted_epoch
                            && member.revoked_at_epoch.is_none()
                    }
                }
        })
        || !bootstrap
            .capability_projection
            .devices
            .iter()
            .any(|device| {
                Some(device.device_id.as_str())
                    == bootstrap.grant_provenance.minted_device_id.as_deref()
                    && device.participant_id == bootstrap.space_grant.participant_id
                    && device.account_subject == bootstrap.space_grant.account_subject
                    && device.admitted_at_epoch == authority.accepted_epoch
            })
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn validate_sync_epoch_transition(
    transition: &NewSyncEpochTransition,
) -> Result<(), StoreError> {
    if transition.previous_epoch == 0
        || transition.epoch.epoch.epoch != transition.previous_epoch + 1
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    validate_new_sync_keying_epoch(&transition.epoch)?;
    validate_new_sync_authority_state(&transition.authority)?;
    if transition.epoch.epoch.scope_id != transition.authority.authority.scope_id
        || transition.epoch.epoch.stream_id != transition.authority.authority.stream_id
        || transition.epoch.epoch.epoch != transition.authority.authority.accepted_epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    match (&transition.outbox_item, &transition.grant_provenance) {
        (Some(item), provenance) => {
            validate_new_sync_outbox_item(item)?;
            if item.authorship.envelope().scope_id != transition.authority.authority.scope_id
                || item.authorship.envelope().stream_id != transition.authority.authority.stream_id
                || item.authorship.envelope().epoch != transition.authority.authority.accepted_epoch
                || item.authorship.envelope().epoch != transition.epoch.epoch.epoch
            {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                });
            }
            if let Some(provenance) = provenance {
                if provenance.space_id != transition.authority.authority.space_id
                    || provenance.accepted_epoch != transition.authority.authority.accepted_epoch
                    || provenance.authority_frontier_id.as_deref()
                        != Some(
                            transition
                                .authority
                                .authority
                                .authority_frontier_id
                                .as_str(),
                        )
                {
                    return Err(StoreError::InvalidAuthorityState {
                        cause: crate::StoreSyncAuthorityCause::Direct,
                    });
                }
            }
        }
        (None, Some(_)) => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        (None, None) => {}
    }
    for upload in &transition.artifact_uploads {
        crate::validate_new_sync_mls_artifact_upload(upload)?;
        if upload.scope_id != transition.authority.authority.scope_id
            || upload.stream_id != transition.authority.authority.stream_id
            || upload.epoch != transition.authority.authority.accepted_epoch
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    if let Some(projection) = transition.capability_projection.as_ref() {
        if projection.authority.space_id != transition.authority.authority.space_id
            || projection.authority.sync_scope_id != transition.authority.authority.scope_id
            || projection.authority.sync_stream_id != transition.authority.authority.stream_id
            || projection.authority.accepted_epoch != transition.authority.authority.accepted_epoch
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    if let Some(job) = transition.membership_reconciliation_job.as_ref() {
        crate::validate_new_space_membership_reconciliation_job(job)?;
        if job.space_id != transition.authority.authority.space_id
            || !crate::membership_reconciliation_frontier_matches(
                job,
                &transition.authority.authority,
            )?
            || job.base_epoch != transition.previous_epoch
            || job.resulting_epoch != transition.authority.authority.accepted_epoch
        {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
    }
    Ok(())
}

fn validate_sync_mls_keying_transition(
    transition: &NewSyncMlsKeyingTransition,
) -> Result<(), StoreError> {
    if transition.authenticated_closure.is_some() {
        return Err(StoreError::SyncGateFailed {
            reason: crate::SyncGateReason::TerminalCommitAppliedPathDenied,
            cause: crate::StoreSyncGateCause::Direct,
        });
    }
    if transition.previous_epoch == 0
        || transition.epoch.epoch.epoch != transition.previous_epoch + 1
    {
        return Err(StoreError::InvalidKeyingState);
    }
    validate_new_sync_keying_epoch(&transition.epoch)?;
    Ok(())
}

fn validate_sync_authority_transition_after_mls_keying(
    previous_epoch: u64,
    received_application: &crate::ReceivedMlsApplicationState,
    authority: &NewSyncAuthorityState,
    allow_device_admission_epoch_gap: bool,
) -> Result<(), StoreError> {
    if previous_epoch == 0
        || received_application.expected_epoch.epoch <= previous_epoch
        || (!allow_device_admission_epoch_gap
            && received_application.expected_epoch.epoch != previous_epoch + 1)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    validate_new_sync_authority_state(authority)?;
    if received_application.expected_epoch.scope_id != authority.authority.scope_id
        || received_application.expected_epoch.stream_id != authority.authority.stream_id
        || received_application.expected_epoch.epoch != authority.authority.accepted_epoch
        || received_application.authority_epoch != authority.authority.accepted_epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn save_sync_authority_capability_projection_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    projection: NewSyncAuthorityCapabilityProjection,
) -> Result<(), StoreError> {
    save_space_authority_record_in_connection(transaction, projection.authority)?;
    for member in projection.members {
        save_space_member_authority_record_in_connection(transaction, member)?;
    }
    for device in projection.devices {
        save_space_device_authority_record_in_connection(transaction, device)?;
    }
    Ok(())
}

fn validate_active_grants_for_transition(
    grants: &[StoredSpaceGrantRecord],
    authority: &SyncStreamAuthorityState,
    previous_epoch: u64,
) -> Result<(), StoreError> {
    for grant in grants {
        if grant.space_id.as_deref() != Some(authority.space_id.as_str())
            || grant.scope_id != authority.scope_id
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
        let grant_epoch_valid = if grant.stream_id == authority.stream_id {
            grant.accepted_epoch == previous_epoch
                || grant.accepted_epoch == authority.accepted_epoch
        } else {
            grant.accepted_epoch == previous_epoch
        };
        if !grant_epoch_valid {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    Ok(())
}

fn validate_active_grants_for_keying_install(
    grants: &[StoredSpaceGrantRecord],
    authority: &SyncStreamAuthorityState,
) -> Result<(), StoreError> {
    for grant in grants {
        if grant.space_id.as_deref() != Some(authority.space_id.as_str())
            || grant.scope_id != authority.scope_id
            || grant.accepted_epoch != authority.accepted_epoch
        {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }
    Ok(())
}

fn grant_holder_active_at_authority(
    grant: &StoredSpaceGrantRecord,
    authority: &SyncStreamAuthorityState,
) -> bool {
    let participant_active = authority.participants.iter().any(|participant| {
        participant.participant_id == grant.participant_id
            && participant
                .removed_at_epoch
                .is_none_or(|removed_at_epoch| removed_at_epoch > authority.accepted_epoch)
    });
    let device_active = authority.devices.iter().any(|device| {
        device.device_id == grant.space_device_label
            && device.participant_id == grant.participant_id
            && device.granted_at_epoch <= authority.accepted_epoch
            && device
                .revoked_at_epoch
                .is_none_or(|revoked_at_epoch| revoked_at_epoch > authority.accepted_epoch)
            && device.device_state == SyncDeviceState::Active
    });
    participant_active && device_active
}

#[cfg(test)]
mod grant_holder_tests {
    use super::grant_holder_active_at_authority;
    use crate::{
        SpaceGrantState, StoredSpaceGrantRecord, SyncDeviceAuthority, SyncDeviceState,
        SyncMemberState, SyncParticipantAuthority, SyncParticipantPublishAuthority,
        SyncStreamAuthorityState,
    };

    #[test]
    fn newer_active_device_grant_is_not_shadowed_by_older_revoked_history() {
        let grant = StoredSpaceGrantRecord {
            vault_id: "vault-a".to_string(),
            space_id: Some("space-a".into()),
            scope_id: "scope-a".into(),
            stream_id: "stream-a".to_string(),
            account_subject: "account-a".to_string(),
            participant_id: "participant-a".to_string(),
            space_device_label: "device-a".to_string(),
            local_device_id: "device-a".to_string(),
            accepted_epoch: 3,
            grant_epoch: 3,
            grant_state: SpaceGrantState::Active,
            updated_at_unix_ms: 1,
        };
        let authority = SyncStreamAuthorityState {
            space_id: "space-a".into(),
            scope_id: "scope-a".into(),
            stream_id: "stream-a".to_string(),
            accepted_epoch: 3,
            authority_frontier_id: "frontier-a".to_string(),
            frontier_epoch: 3,
            participants: vec![SyncParticipantAuthority {
                participant_id: "participant-a".to_string(),
                account_subject: "account-a".to_string(),
                account_binding_public_key: Vec::new(),
                profile_key: Vec::new(),
                role: crate::SpaceRole::Owner,
                role_history: vec![crate::SyncParticipantRoleAssignment {
                    role: crate::SpaceRole::Owner,
                    effective_at_epoch: 1,
                }],
                member_state: SyncMemberState::Active,
                granted_at_epoch: 1,
                publish_authority: SyncParticipantPublishAuthority::Allowed,
                publish_denied_at_epoch: None,
                removed_at_epoch: None,
            }],
            devices: vec![
                SyncDeviceAuthority {
                    device_id: "device-a".to_string(),
                    device_binding_id: "binding-a".to_string(),
                    participant_id: "participant-a".to_string(),
                    signing_public_key: vec![1],
                    device_state: SyncDeviceState::Revoked,
                    granted_at_epoch: 1,
                    revoked_at_epoch: Some(2),
                },
                SyncDeviceAuthority {
                    device_id: "device-a".to_string(),
                    device_binding_id: "binding-a".to_string(),
                    participant_id: "participant-a".to_string(),
                    signing_public_key: vec![2],
                    device_state: SyncDeviceState::Active,
                    granted_at_epoch: 3,
                    revoked_at_epoch: None,
                },
            ],
        };

        assert!(grant_holder_active_at_authority(&grant, &authority));
    }
}

fn invite_admission_error_to_store_error(error: InviteAdmissionError) -> StoreError {
    match error {
        InviteAdmissionError::InviteInvalidCrypto(error)
        | InviteAdmissionError::DeviceAdmissionDeniedCrypto(error) => {
            StoreError::InvalidInviteAdmissionStateCrypto(error)
        }
        InviteAdmissionError::InviteInvalidDeliveredInviteMaterial(error) => {
            StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial(error)
        }
        InviteAdmissionError::InviteInvalidCrossAccountClaimPackage(error) => {
            StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage(error)
        }
        InviteAdmissionError::Store(error) => error,
        InviteAdmissionError::InviteInvalid { .. }
        | InviteAdmissionError::InviteRequired
        | InviteAdmissionError::InviteRecipientMismatch
        | InviteAdmissionError::InviteEmailMismatch
        | InviteAdmissionError::InviteRevoked
        | InviteAdmissionError::InviteExpired
        | InviteAdmissionError::InviteDenied
        | InviteAdmissionError::InviteSuperseded
        | InviteAdmissionError::InviteAlreadyPreAdmitted
        | InviteAdmissionError::AdminAuthorityRequired { .. }
        | InviteAdmissionError::AuthorityEventConflict
        | InviteAdmissionError::DeviceAdmissionRequired
        | InviteAdmissionError::DeviceAdmissionAccountMismatch
        | InviteAdmissionError::DeviceAdmissionDeviceMismatch
        | InviteAdmissionError::DeviceAdmissionSpaceMismatch
        | InviteAdmissionError::DeviceAdmissionRevoked
        | InviteAdmissionError::DeviceAdmissionExpired
        | InviteAdmissionError::DeviceAdmissionDenied => StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        },
    }
}

pub(crate) fn insert_sync_keying_epoch_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    epoch: NewSyncKeyingEpoch,
) -> Result<StoredSyncKeyingEpoch, StoreError> {
    let created_at_unix_ms = epoch.created_at_unix_ms;
    insert_sync_mls_group_epoch_in_transaction(
        transaction,
        NewSyncMlsGroupEpoch {
            group: OpenMlsCanonicalGroupState::from_persisted_epoch(&epoch.epoch),
            created_at_unix_ms,
        },
    )?;
    let existing = transaction
        .query_row(
            r#"
        SELECT keying.scope_id,
               keying.stream_id,
               keying.epoch,
               canonical.serialized_group_state,
               keying.exporter_secret,
               keying.created_at_unix_ms
        FROM sync_keying_epochs AS keying
        JOIN sync_mls_group_epochs AS canonical
          ON canonical.scope_id = keying.scope_id
         AND canonical.epoch = keying.epoch
        WHERE keying.scope_id = ?1 AND keying.stream_id = ?2 AND keying.epoch = ?3
        "#,
            params![
                &epoch.epoch.scope_id,
                &epoch.epoch.stream_id,
                to_i64(epoch.epoch.epoch, crate::StoreNumericField::SyncSyncKeyingSqlInsertSyncKeyingEpochInTransactionWriteEvidenceEpoch)?
            ],
            |row| {
                Ok((
                    row.get("scope_id")?,
                    row.get("stream_id")?,
                    row.get("epoch")?,
                    row.get("serialized_group_state")?,
                    row.get("exporter_secret")?,
                    row.get("created_at_unix_ms")?,
                ))
            },
        )
        .optional()?
        .map(row_to_sync_keying_epoch_from_raw)
        .transpose()?;
    if let Some(existing) = existing {
        if existing.epoch != epoch.epoch {
            return Err(StoreError::InvalidKeyingState);
        }
        return Ok(existing);
    }

    transaction.execute(
        r#"
        INSERT INTO sync_keying_epochs
          (scope_id, stream_id, epoch, exporter_secret, created_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4, ?5)
        "#,
        params![
            &epoch.epoch.scope_id,
            &epoch.epoch.stream_id,
            to_i64(epoch.epoch.epoch, crate::StoreNumericField::SyncSyncKeyingSqlInsertSyncKeyingEpochInTransactionWriteEvidenceEpochStep2)?,
            &epoch.epoch.exporter_secret.expose_bytes(),
            to_i64(created_at_unix_ms, crate::StoreNumericField::SyncSyncKeyingSqlInsertSyncKeyingEpochInTransactionWriteEvidenceCreatedAtUnixMs)?,
        ],
    )?;

    Ok(StoredSyncKeyingEpoch {
        epoch: epoch.epoch,
        created_at_unix_ms,
    })
}

pub(crate) fn load_latest_sync_keying_epoch_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<Option<StoredSyncKeyingEpoch>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;

    let transaction = connection.transaction()?;
    let stored = {
        let mut statement = transaction.prepare(
            r#"
            SELECT keying.scope_id,
                   keying.stream_id,
                   keying.epoch,
                   canonical.serialized_group_state,
                   keying.exporter_secret,
                   keying.created_at_unix_ms
            FROM sync_keying_epochs AS keying
            JOIN sync_mls_group_epochs AS canonical
              ON canonical.scope_id = keying.scope_id
             AND canonical.epoch = keying.epoch
            WHERE keying.scope_id = ?1 AND keying.stream_id = ?2
            ORDER BY keying.epoch DESC
            LIMIT 1
            "#,
        )?;
        let mut rows = statement.query(params![scope_id.as_str(), stream_id])?;
        rows.next()?.map(row_to_sync_keying_epoch).transpose()?
    };
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn load_sync_keying_epoch_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    epoch: u64,
) -> Result<Option<StoredSyncKeyingEpoch>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidKeyingState);
    }

    let transaction = connection.transaction()?;
    let stored = {
        let mut statement = transaction.prepare(
            r#"
            SELECT keying.scope_id,
                   keying.stream_id,
                   keying.epoch,
                   canonical.serialized_group_state,
                   keying.exporter_secret,
                   keying.created_at_unix_ms
            FROM sync_keying_epochs AS keying
            JOIN sync_mls_group_epochs AS canonical
              ON canonical.scope_id = keying.scope_id
             AND canonical.epoch = keying.epoch
            WHERE keying.scope_id = ?1 AND keying.stream_id = ?2 AND keying.epoch = ?3
            LIMIT 1
            "#,
        )?;
        let mut rows = statement.query(params![scope_id.as_str(), stream_id, to_i64(epoch, crate::StoreNumericField::SyncSyncKeyingSqlLoadSyncKeyingEpochFromConnectionWriteEvidenceEpoch)?])?;
        rows.next()?.map(row_to_sync_keying_epoch).transpose()?
    };
    transaction.commit()?;

    Ok(stored)
}

pub(crate) fn load_sync_keying_epoch_from_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    epoch: u64,
) -> Result<Option<StoredSyncKeyingEpoch>, StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidKeyingState);
    }

    let stored = {
        let mut statement = transaction.prepare(
            r#"
            SELECT keying.scope_id,
                   keying.stream_id,
                   keying.epoch,
                   canonical.serialized_group_state,
                   keying.exporter_secret,
                   keying.created_at_unix_ms
            FROM sync_keying_epochs AS keying
            JOIN sync_mls_group_epochs AS canonical
              ON canonical.scope_id = keying.scope_id
             AND canonical.epoch = keying.epoch
            WHERE keying.scope_id = ?1 AND keying.stream_id = ?2 AND keying.epoch = ?3
            LIMIT 1
            "#,
        )?;
        let mut rows = statement.query(params![scope_id.as_str(), stream_id, to_i64(epoch, crate::StoreNumericField::SyncSyncKeyingSqlLoadSyncKeyingEpochFromTransactionWriteEvidenceEpoch)?])?;
        rows.next()?.map(row_to_sync_keying_epoch).transpose()?
    };
    Ok(stored)
}
pub(crate) fn insert_sync_mls_group_epoch_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    group: NewSyncMlsGroupEpoch,
) -> Result<StoredSyncMlsGroupEpoch, StoreError> {
    validate_new_sync_mls_group_epoch(&group)?;
    crate::reject_admission_to_closed_space(
        transaction,
        None,
        Some(&facets_sync::ScopeId::from(group.group.scope_id.as_str())),
    )?;
    let created_at_unix_ms = group.created_at_unix_ms;
    if let Some(existing) = load_sync_mls_group_epoch_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(group.group.scope_id.as_str()),
        group.group.epoch,
    )? {
        if existing.group != group.group {
            return Err(StoreError::InvalidKeyingState);
        }
        return Ok(existing);
    }

    transaction.execute(
        r#"
        INSERT INTO sync_mls_group_epochs
          (scope_id, epoch, serialized_group_state, created_at_unix_ms)
        VALUES
          (?1, ?2, ?3, ?4)
        "#,
        params![
            &group.group.scope_id,
            to_i64(group.group.epoch, crate::StoreNumericField::SyncSyncKeyingSqlInsertSyncMlsGroupEpochInTransactionWriteEvidenceEpoch)?,
            &group.group.serialized_group_state[..],
            to_i64(created_at_unix_ms, crate::StoreNumericField::SyncSyncKeyingSqlInsertSyncMlsGroupEpochInTransactionWriteEvidenceCreatedAtUnixMs)?,
        ],
    )?;

    Ok(StoredSyncMlsGroupEpoch {
        group: group.group,
        created_at_unix_ms,
    })
}

pub(crate) fn load_sync_mls_group_epoch_from_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    epoch: u64,
) -> Result<Option<StoredSyncMlsGroupEpoch>, StoreError> {
    validate_scope_id(scope_id)?;
    if epoch == 0 {
        return Err(StoreError::InvalidKeyingState);
    }
    transaction
        .query_row(
            r#"
            SELECT scope_id, epoch, serialized_group_state, created_at_unix_ms
            FROM sync_mls_group_epochs
            WHERE scope_id = ?1 AND epoch = ?2
            LIMIT 1
            "#,
            params![scope_id.as_str(), to_i64(epoch, crate::StoreNumericField::SyncSyncKeyingSqlLoadSyncMlsGroupEpochFromTransactionWriteEvidenceEpoch)?],
            |row| {
                Ok((
                    row.get("scope_id")?,
                    row.get("epoch")?,
                    row.get("serialized_group_state")?,
                    row.get("created_at_unix_ms")?,
                ))
            },
        )
        .optional()?
        .map(row_to_sync_mls_group_epoch_from_raw)
        .transpose()
}

pub(crate) fn row_to_sync_keying_epoch(
    row: &rusqlite::Row<'_>,
) -> Result<StoredSyncKeyingEpoch, StoreError> {
    row_to_sync_keying_epoch_from_raw((
        row.get("scope_id")?,
        row.get("stream_id")?,
        row.get("epoch")?,
        row.get("serialized_group_state")?,
        row.get("exporter_secret")?,
        row.get("created_at_unix_ms")?,
    ))
}

fn row_to_sync_mls_group_epoch_from_raw(
    raw: (String, i64, Vec<u8>, i64),
) -> Result<StoredSyncMlsGroupEpoch, StoreError> {
    let group = OpenMlsCanonicalGroupState {
        scope_id: raw.0,
        epoch: from_i64(
            raw.1,
            crate::StoreNumericField::SyncSyncKeyingSqlRowToSyncMlsGroupEpochFromRawReadRaw1,
        )?,
        serialized_group_state: Zeroizing::new(raw.2),
    };
    validate_openmls_canonical_group_state(&group).map_err(StoreError::InvalidKeyingStateCrypto)?;

    Ok(StoredSyncMlsGroupEpoch {
        group,
        created_at_unix_ms: from_i64(
            raw.3,
            crate::StoreNumericField::SyncSyncKeyingSqlRowToSyncMlsGroupEpochFromRawReadRaw3,
        )?,
    })
}

fn row_to_sync_keying_epoch_from_raw(
    raw: (String, String, i64, Vec<u8>, Vec<u8>, i64),
) -> Result<StoredSyncKeyingEpoch, StoreError> {
    let epoch = OpenMlsPersistedEpoch {
        scope_id: raw.0,
        stream_id: raw.1,
        epoch: from_i64(
            raw.2,
            crate::StoreNumericField::SyncSyncKeyingSqlRowToSyncKeyingEpochFromRawReadRaw2,
        )?,
        serialized_group_state: Zeroizing::new(raw.3),
        exporter_secret: OpenMlsExporterSecret::from_bytes(raw.4)
            .map_err(StoreError::InvalidKeyingStateCrypto)?,
    };
    validate_openmls_persisted_epoch(&epoch).map_err(StoreError::InvalidKeyingStateCrypto)?;

    Ok(StoredSyncKeyingEpoch {
        epoch,
        created_at_unix_ms: from_i64(
            raw.5,
            crate::StoreNumericField::SyncSyncKeyingSqlRowToSyncKeyingEpochFromRawReadRaw5,
        )?,
    })
}

fn pre_admitted_deadline_belongs_to_authority(
    deadline: &PreAdmittedSpaceMemberDeadline,
    authority: &SyncStreamAuthorityState,
) -> bool {
    deadline.space_id == authority.space_id
        && authority.participants.iter().any(|participant| {
            participant.participant_id == deadline.participant_id
                && participant.member_state == SyncMemberState::Active
                && participant.removed_at_epoch.is_none()
        })
}

pub(crate) fn record_pre_admitted_member_deadline_for_authority_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    deadline: &PreAdmittedSpaceMemberDeadline,
    authority: &SyncStreamAuthorityState,
) -> Result<(), StoreError> {
    if !pre_admitted_deadline_belongs_to_authority(deadline, authority)
        || !record_pre_admitted_space_member_deadline_in_connection(
            transaction,
            &deadline.space_id,
            &deadline.participant_id,
            deadline.pre_admitted_until_unix_ms,
            deadline.invited_email.as_deref(),
        )?
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn compare_and_swap_sync_mls_group_state_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    expected_epoch: &OpenMlsPersistedEpoch,
    updated_epoch: &OpenMlsPersistedEpoch,
) -> Result<usize, StoreError> {
    transaction
        .execute(
            r#"
        UPDATE sync_mls_group_epochs
        SET serialized_group_state = ?1
        WHERE scope_id = ?2
          AND epoch = ?3
          AND serialized_group_state = ?4
        "#,
            params![
                &updated_epoch.serialized_group_state[..],
                &expected_epoch.scope_id,
                to_i64(expected_epoch.epoch, crate::StoreNumericField::SyncSyncKeyingSqlCompareAndSwapSyncMlsGroupStateInTransactionWriteEvidenceEpoch)?,
                &expected_epoch.serialized_group_state[..],
            ],
        )
        .map_err(StoreError::from)
}
