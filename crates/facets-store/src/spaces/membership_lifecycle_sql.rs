use crate::validation::required_text_is_invalid;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::{
    to_i64, validate_participant_id, validate_space_id, MembershipLifecycleMilestone,
    MembershipLifecycleMilestones, MembershipLifecycleObserverRole, NewMembershipLifecycleEvidence,
    StoreError, StoredMembershipLifecycleEvidence,
};

pub(crate) fn record_membership_lifecycle_evidence_to_connection(
    connection: &mut Connection,
    evidence: NewMembershipLifecycleEvidence,
) -> Result<StoredMembershipLifecycleEvidence, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = record_membership_lifecycle_evidence_in_connection(&transaction, evidence)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn record_membership_lifecycle_evidence_in_connection(
    connection: &Connection,
    evidence: NewMembershipLifecycleEvidence,
) -> Result<StoredMembershipLifecycleEvidence, StoreError> {
    validate_new_membership_lifecycle_evidence(&evidence)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesMembershipLifecycleSqlRecordMembershipLifecycleEvidenceInConnectionCheckClock, prior_cause: None })?;
    let existing = load_membership_lifecycle_evidence_from_connection(
        connection,
        &evidence.space_id,
        &evidence.participant_id,
        evidence.admitted_at_epoch,
    )?;
    if existing
        .as_ref()
        .is_some_and(|stored| stored.observer_role != evidence.observer_role)
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let started_at = existing
        .as_ref()
        .map(|stored| stored.created_at_unix_ms)
        .unwrap_or(now);
    let mut milestones = existing
        .as_ref()
        .map(|stored| stored.completed_milestones)
        .unwrap_or(evidence.completed_milestones)
        .union(evidence.completed_milestones);
    if role_is_locally_complete(evidence.observer_role, milestones) {
        milestones = milestones.union(MembershipLifecycleMilestones::one(
            MembershipLifecycleMilestone::Terminal,
        ));
    }
    connection.execute(
        r#"
        INSERT INTO membership_lifecycle_evidence (
          space_id,
          participant_id,
          admitted_at_epoch,
          observer_role,
          completed_milestones,
          created_at_unix_ms,
          updated_at_unix_ms
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        ON CONFLICT(space_id, participant_id, admitted_at_epoch) DO UPDATE SET
          completed_milestones =
            membership_lifecycle_evidence.completed_milestones
            | excluded.completed_milestones,
          updated_at_unix_ms = CASE
            WHEN (
              membership_lifecycle_evidence.completed_milestones
              | excluded.completed_milestones
            ) = membership_lifecycle_evidence.completed_milestones
            THEN membership_lifecycle_evidence.updated_at_unix_ms
            ELSE excluded.updated_at_unix_ms
          END
        "#,
        params![
            evidence.space_id.as_str(),
            &evidence.participant_id,
            to_i64(evidence.admitted_at_epoch, crate::StoreNumericField::SpacesMembershipLifecycleSqlRecordMembershipLifecycleEvidenceInConnectionWriteEvidenceAdmittedAtEpoch)?,
            evidence.observer_role.as_str(),
            i64::from(milestones.bits()),
            to_i64(started_at, crate::StoreNumericField::SpacesMembershipLifecycleSqlRecordMembershipLifecycleEvidenceInConnectionWriteStartedAt)?,
            to_i64(now, crate::StoreNumericField::SpacesMembershipLifecycleSqlRecordMembershipLifecycleEvidenceInConnectionWriteNow)?,
        ],
    )?;
    load_membership_lifecycle_evidence_from_connection(
        connection,
        &evidence.space_id,
        &evidence.participant_id,
        evidence.admitted_at_epoch,
    )?
    .ok_or(StoreError::InvalidInviteAdmissionState {
        cause: crate::StoreInviteAdmissionCause::Direct,
    })
}

pub(crate) fn record_terminal_membership_lifecycle_evidence_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    admitted_at_epoch: u64,
) -> Result<(), StoreError> {
    let observer_role = load_membership_lifecycle_evidence_from_connection(
        connection,
        space_id,
        participant_id,
        admitted_at_epoch,
    )?
    .map(|evidence| evidence.observer_role)
    .unwrap_or(MembershipLifecycleObserverRole::Recipient);
    let completed_milestones = match observer_role {
        MembershipLifecycleObserverRole::Inviter => {
            MembershipLifecycleMilestones::inviter_started()
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::ControlPublished,
                ))
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::WelcomePublished,
                ))
        }
        MembershipLifecycleObserverRole::Recipient => {
            MembershipLifecycleMilestones::one(MembershipLifecycleMilestone::InviteClaimed)
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::WelcomeInstalled,
                ))
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::ControlApplied,
                ))
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::SpaceOperationalStreamEnrolled,
                ))
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::FilesStreamEnrolled,
                ))
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::ReadModelMaterialized,
                ))
                .union(MembershipLifecycleMilestones::one(
                    MembershipLifecycleMilestone::FilesBaselineInstalled,
                ))
        }
    };
    record_membership_lifecycle_evidence_in_connection(
        connection,
        NewMembershipLifecycleEvidence {
            space_id: space_id.clone(),
            participant_id: participant_id.to_string(),
            admitted_at_epoch,
            observer_role,
            completed_milestones,
        },
    )?;
    Ok(())
}

pub(crate) fn delete_unjoined_recipient_lifecycle_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
) -> Result<(), StoreError> {
    connection.execute(
        "DELETE FROM membership_lifecycle_evidence
          WHERE space_id = ?1
            AND participant_id = ?2
            AND observer_role = ?3",
        params![
            space_id.as_str(),
            participant_id,
            MembershipLifecycleObserverRole::Recipient.as_str(),
        ],
    )?;
    Ok(())
}

pub(crate) fn move_unfinished_recipient_lifecycle_to_welcome_epoch_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    welcome_epoch: u64,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    if required_text_is_invalid(participant_id) || welcome_epoch == 0 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    connection.execute(
        r#"
        UPDATE membership_lifecycle_evidence
        SET admitted_at_epoch = ?3,
            updated_at_unix_ms = ?6
        WHERE space_id = ?1
          AND participant_id = ?2
          AND observer_role = ?4
          AND admitted_at_epoch < ?3
          AND (completed_milestones & ?5) = 0
          AND NOT EXISTS (
            SELECT 1
            FROM membership_lifecycle_evidence AS admitted
            WHERE admitted.space_id = ?1
              AND admitted.participant_id = ?2
              AND admitted.admitted_at_epoch = ?3
          )
        "#,
        params![
            space_id.as_str(),
            participant_id,
            to_i64(welcome_epoch, crate::StoreNumericField::SpacesMembershipLifecycleSqlMoveUnfinishedRecipientLifecycleToWelcomeEpochInConnectionWriteWelcomeEpoch)?,
            MembershipLifecycleObserverRole::Recipient.as_str(),
            i64::from(MembershipLifecycleMilestone::Terminal as u16),
            to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesMembershipLifecycleSqlMoveUnfinishedRecipientLifecycleToWelcomeEpochInConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::SpacesMembershipLifecycleSqlMoveUnfinishedRecipientLifecycleToWelcomeEpochInConnectionWriteValue)?,
        ],
    )?;
    Ok(())
}

pub(crate) fn advance_membership_lifecycle_for_space_epoch_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    admitted_at_epoch: u64,
    observer_role: MembershipLifecycleObserverRole,
    milestone: MembershipLifecycleMilestone,
) -> Result<u64, StoreError> {
    validate_space_id(space_id)?;
    if admitted_at_epoch == 0 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    let rows = list_membership_lifecycle_evidence_query(
        connection,
        "WHERE space_id = ?1 AND admitted_at_epoch = ?2 AND observer_role = ?3",
        params![
            space_id.as_str(),
            to_i64(admitted_at_epoch, crate::StoreNumericField::SpacesMembershipLifecycleSqlAdvanceMembershipLifecycleForSpaceEpochInConnectionWriteEvidenceAdmittedAtEpoch)?,
            observer_role.as_str()
        ],
    )?;
    for row in &rows {
        record_membership_lifecycle_evidence_in_connection(
            connection,
            NewMembershipLifecycleEvidence {
                space_id: row.space_id.clone(),
                participant_id: row.participant_id.clone(),
                admitted_at_epoch: row.admitted_at_epoch,
                observer_role: row.observer_role,
                completed_milestones: MembershipLifecycleMilestones::one(milestone),
            },
        )?;
    }
    u64::try_from(rows.len()).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SpacesMembershipLifecycleSqlAdvanceMembershipLifecycleForSpaceEpochInConnectionCheckRowsLen, prior_cause: None })
}

pub(crate) fn advance_membership_lifecycle_for_space_epoch_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    admitted_at_epoch: u64,
    observer_role: MembershipLifecycleObserverRole,
    milestone: MembershipLifecycleMilestone,
) -> Result<u64, StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let advanced = advance_membership_lifecycle_for_space_epoch_in_connection(
        &transaction,
        space_id,
        admitted_at_epoch,
        observer_role,
        milestone,
    )?;
    transaction.commit()?;
    Ok(advanced)
}

pub(crate) fn list_membership_lifecycle_evidence_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredMembershipLifecycleEvidence>, StoreError> {
    list_membership_lifecycle_evidence_query(
        connection,
        "ORDER BY created_at_unix_ms ASC, space_id ASC, participant_id ASC, admitted_at_epoch ASC",
        [],
    )
}

pub(crate) fn list_stalled_membership_lifecycle_evidence_from_connection(
    connection: &Connection,
    updated_before_unix_ms: u64,
) -> Result<Vec<StoredMembershipLifecycleEvidence>, StoreError> {
    if updated_before_unix_ms == 0 {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    list_membership_lifecycle_evidence_query(
        connection,
        "WHERE updated_at_unix_ms <= ?1
           AND (completed_milestones & ?2) = 0
         ORDER BY updated_at_unix_ms ASC, space_id ASC, participant_id ASC",
        params![
            to_i64(updated_before_unix_ms, crate::StoreNumericField::SpacesMembershipLifecycleSqlListStalledMembershipLifecycleEvidenceFromConnectionWriteUpdatedBeforeUnixMs)?,
            i64::from(MembershipLifecycleMilestone::Terminal as u16),
        ],
    )
}

fn load_membership_lifecycle_evidence_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    participant_id: &str,
    admitted_at_epoch: u64,
) -> Result<Option<StoredMembershipLifecycleEvidence>, StoreError> {
    connection
        .query_row(
            r#"
            SELECT space_id, participant_id, admitted_at_epoch, observer_role,
                   completed_milestones, created_at_unix_ms, updated_at_unix_ms
            FROM membership_lifecycle_evidence
            WHERE space_id = ?1 AND participant_id = ?2 AND admitted_at_epoch = ?3
            "#,
            params![
                space_id.as_str(),
                participant_id,
                to_i64(admitted_at_epoch, crate::StoreNumericField::SpacesMembershipLifecycleSqlLoadMembershipLifecycleEvidenceFromConnectionWriteEvidenceAdmittedAtEpoch)?
            ],
            membership_lifecycle_evidence_from_row,
        )
        .optional()
        .map_err(StoreError::from)
}

fn list_membership_lifecycle_evidence_query<P>(
    connection: &Connection,
    clause: &str,
    params: P,
) -> Result<Vec<StoredMembershipLifecycleEvidence>, StoreError>
where
    P: rusqlite::Params,
{
    let sql = format!(
        "SELECT space_id, participant_id, admitted_at_epoch, observer_role,
                completed_milestones, created_at_unix_ms, updated_at_unix_ms
         FROM membership_lifecycle_evidence
         {clause}"
    );
    connection
        .prepare(&sql)?
        .query_map(params, membership_lifecycle_evidence_from_row)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

fn membership_lifecycle_evidence_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<StoredMembershipLifecycleEvidence> {
    let admitted_at_epoch = row.get::<_, i64>("admitted_at_epoch")?;
    let completed_milestones = row.get::<_, i64>("completed_milestones")?;
    let created_at_unix_ms = row.get::<_, i64>("created_at_unix_ms")?;
    let updated_at_unix_ms = row.get::<_, i64>("updated_at_unix_ms")?;
    let mut milestones = (match u16::try_from(completed_milestones) {
        Ok(value) => Some(value),
        Err(std::num::TryFromIntError { .. }) => None,
    })
    .and_then(MembershipLifecycleMilestones::from_bits)
    .ok_or_else(|| rusqlite::Error::IntegralValueOutOfRange(4, completed_milestones))?;
    let observer_role =
        MembershipLifecycleObserverRole::from_str(&row.get::<_, String>("observer_role")?)
            .ok_or(rusqlite::Error::InvalidQuery)?;
    let terminal_bit = MembershipLifecycleMilestone::Terminal as u16;
    let normalized_bits = if role_is_locally_complete(observer_role, milestones) {
        milestones.bits() | terminal_bit
    } else {
        milestones.bits() & !terminal_bit
    };
    if normalized_bits != milestones.bits() {
        milestones = MembershipLifecycleMilestones::from_bits(normalized_bits)
            .ok_or(rusqlite::Error::InvalidQuery)?;
    }
    Ok(StoredMembershipLifecycleEvidence {
        space_id: row.get::<_, String>("space_id").map(Into::into)?,
        participant_id: row.get("participant_id")?,
        admitted_at_epoch: u64::try_from(admitted_at_epoch).map_err(
            |std::num::TryFromIntError { .. }| {
                rusqlite::Error::IntegralValueOutOfRange(2, admitted_at_epoch)
            },
        )?,
        observer_role,
        completed_milestones: milestones,
        created_at_unix_ms: u64::try_from(created_at_unix_ms).map_err(
            |std::num::TryFromIntError { .. }| {
                rusqlite::Error::IntegralValueOutOfRange(5, created_at_unix_ms)
            },
        )?,
        updated_at_unix_ms: u64::try_from(updated_at_unix_ms).map_err(
            |std::num::TryFromIntError { .. }| {
                rusqlite::Error::IntegralValueOutOfRange(6, updated_at_unix_ms)
            },
        )?,
    })
}

fn validate_new_membership_lifecycle_evidence(
    evidence: &NewMembershipLifecycleEvidence,
) -> Result<(), StoreError> {
    validate_space_id(&evidence.space_id)?;
    validate_participant_id(&evidence.participant_id)?;
    if evidence.admitted_at_epoch == 0
        || MembershipLifecycleMilestones::from_bits(evidence.completed_milestones.bits()).is_none()
        || evidence
            .completed_milestones
            .contains(MembershipLifecycleMilestone::Terminal)
    {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: crate::StoreInviteAdmissionCause::Direct,
        });
    }
    Ok(())
}

fn role_is_locally_complete(
    observer_role: MembershipLifecycleObserverRole,
    milestones: MembershipLifecycleMilestones,
) -> bool {
    let required = match observer_role {
        MembershipLifecycleObserverRole::Inviter => [
            MembershipLifecycleMilestone::InviteClaimed,
            MembershipLifecycleMilestone::MlsCommitAuthored,
            MembershipLifecycleMilestone::AuthorityCommitted,
            MembershipLifecycleMilestone::ControlPublished,
            MembershipLifecycleMilestone::WelcomePublished,
        ]
        .as_slice(),
        MembershipLifecycleObserverRole::Recipient => [
            MembershipLifecycleMilestone::InviteClaimed,
            MembershipLifecycleMilestone::WelcomeInstalled,
            MembershipLifecycleMilestone::ControlApplied,
            MembershipLifecycleMilestone::SpaceOperationalStreamEnrolled,
            MembershipLifecycleMilestone::FilesStreamEnrolled,
            MembershipLifecycleMilestone::ReadModelMaterialized,
            MembershipLifecycleMilestone::FilesBaselineInstalled,
        ]
        .as_slice(),
    };
    required
        .iter()
        .all(|milestone| milestones.contains(*milestone))
}
