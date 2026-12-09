use std::collections::BTreeSet;

use facets_sync::{ScopeId, SpaceId};
use rusqlite::{params, Connection, OptionalExtension, Transaction, TransactionBehavior};

use super::document_full_state_seed_sql::{
    seed_document_full_state_in_transaction, DocumentFullStateSeedOutcome,
};
use super::document_join_bundle_install::{
    CompleteDocumentJoinBundle, DocumentJoinBundleFetchedPart, DocumentJoinBundleInstall,
    DocumentJoinBundleInstallOutcome, DocumentJoinBundleRefusal, DocumentJoinInstall,
    JoinBundleEntrySettlement, JoinBundleEntryStream, SpaceDocumentJoinProgress,
};
use crate::{from_i64, to_i64, validate_scope_id, validate_ydoc_update, StoreError};

pub(crate) struct NewDocumentJoinArrivals<'a> {
    pub(crate) scope_id: &'a ScopeId,
    pub(crate) admission_epoch: u64,
    pub(crate) document_ids: &'a [String],
}

pub(crate) fn record_document_join_arrivals_in_transaction(
    transaction: &Transaction<'_>,
    arrivals: NewDocumentJoinArrivals<'_>,
) -> Result<(), StoreError> {
    validate_scope_id(arrivals.scope_id)?;
    if arrivals.admission_epoch == 0 {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let existing_epoch = transaction
        .query_row(
            "SELECT admission_epoch FROM space_document_join_installs WHERE scope_id = ?1",
            params![arrivals.scope_id.as_str()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|value| from_i64(value, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlRecordDocumentJoinArrivalsInTransactionReadValue))
        .transpose()?;
    if existing_epoch == Some(arrivals.admission_epoch) {
        return Ok(());
    }
    transaction.execute(
        "DELETE FROM space_document_join_installs WHERE scope_id = ?1",
        params![arrivals.scope_id.as_str()],
    )?;
    let now = to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlRecordDocumentJoinArrivalsInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlRecordDocumentJoinArrivalsInTransactionWriteValue)?;
    transaction.execute(
        "INSERT INTO space_document_join_installs
          (scope_id, admission_epoch, recorded_at_unix_ms, next_attempt_unix_ms)
         VALUES (?1, ?2, ?3, ?3)",
        params![
            arrivals.scope_id.as_str(),
            to_i64(arrivals.admission_epoch, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlRecordDocumentJoinArrivalsInTransactionWriteArrivalsAdmissionEpoch)?,
            now,
        ],
    )?;
    let space_id = SpaceId::from(arrivals.scope_id.as_str());
    for stream_id in JoinBundleEntryStream::space_entry_stream_ids(&space_id) {
        insert_join_arrival(transaction, arrivals.scope_id, &stream_id)?;
    }
    record_join_document_arrivals(transaction, arrivals.scope_id, arrivals.document_ids)
}

pub(crate) fn prepare_join_bundle_arrivals_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    document_ids: &[String],
) -> Result<(), StoreError> {
    let space_id = SpaceId::from(scope_id.as_str());
    let pending_documents = transaction
        .prepare(
            "SELECT document_id FROM space_document_join_arrivals
             WHERE scope_id = ?1 AND installed_at_unix_ms IS NULL",
        )?
        .query_map(params![scope_id.as_str()], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|stream_id| {
            JoinBundleEntryStream::of(&space_id, stream_id) == Some(JoinBundleEntryStream::Document)
                && !document_ids.contains(stream_id)
        });
    for stream_id in pending_documents.collect::<Vec<_>>() {
        transaction.execute(
            "DELETE FROM space_document_join_arrivals WHERE scope_id = ?1 AND document_id = ?2",
            params![scope_id.as_str(), stream_id],
        )?;
    }
    for stream_id in JoinBundleEntryStream::space_entry_stream_ids(&space_id) {
        insert_join_arrival(transaction, scope_id, &stream_id)?;
    }
    record_join_document_arrivals(transaction, scope_id, document_ids)
}

fn record_join_document_arrivals(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    document_ids: &[String],
) -> Result<(), StoreError> {
    for document_id in document_ids {
        if !crate::is_deleted_surface_stream_in_connection(transaction, scope_id, document_id)? {
            insert_join_arrival(transaction, scope_id, document_id)?;
        }
    }
    Ok(())
}

fn insert_join_arrival(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    stream_id: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "INSERT INTO space_document_join_arrivals (scope_id, document_id, installed_at_unix_ms)
         VALUES (?1, ?2, NULL)
         ON CONFLICT (scope_id, document_id) DO NOTHING",
        params![scope_id.as_str(), stream_id],
    )?;
    Ok(())
}

pub(crate) fn document_is_arriving_in_connection(
    connection: &Connection,
    scope_id: &ScopeId,
    document_id: &str,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS (
           SELECT 1 FROM space_document_join_arrivals
           WHERE scope_id = ?1 AND document_id = ?2 AND installed_at_unix_ms IS NULL
         )
         AND NOT EXISTS (
           SELECT 1 FROM opaque_updates WHERE scope_id = ?1 AND stream_id = ?2
         )",
        params![scope_id.as_str(), document_id],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn space_join_install_pending_in_connection(
    connection: &Connection,
    scope_id: &ScopeId,
) -> Result<bool, StoreError> {
    Ok(connection.query_row(
        "SELECT EXISTS (
           SELECT 1 FROM space_document_join_arrivals
           WHERE scope_id = ?1 AND installed_at_unix_ms IS NULL
         )",
        params![scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?)
}

pub(crate) fn forget_document_join_arrival_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    document_id: &str,
) -> Result<(), StoreError> {
    transaction.execute(
        "DELETE FROM space_document_join_arrivals WHERE scope_id = ?1 AND document_id = ?2",
        params![scope_id.as_str(), document_id],
    )?;
    Ok(())
}

pub(crate) fn finish_complete_document_join_install_to_connection(
    connection: &mut Connection,
    space_id: &SpaceId,
) -> Result<bool, StoreError> {
    let scope_id = ScopeId::for_space(space_id);
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    finish_document_join_install_if_complete_in_transaction(&transaction, &scope_id)?;
    let finished = !install_exists(&transaction, &scope_id)?;
    transaction.commit()?;
    Ok(finished)
}

pub(crate) fn begin_held_space_document_join_install_to_connection(
    connection: &mut Connection,
    space_id: &SpaceId,
    grant_epoch: u64,
    publication_epoch: u64,
) -> Result<bool, StoreError> {
    let scope_id = ScopeId::for_space(space_id);
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let held_epoch = transaction
        .query_row(
            "SELECT admission_epoch FROM space_document_join_installs WHERE scope_id = ?1",
            params![scope_id.as_str()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .map(|value| from_i64(value, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlBeginHeldSpaceDocumentJoinInstallToConnectionReadValue))
        .transpose()?;
    let begins = held_epoch
        .is_none_or(|held_epoch| held_epoch > grant_epoch && held_epoch < publication_epoch);
    if begins {
        record_document_join_arrivals_in_transaction(
            &transaction,
            crate::NewDocumentJoinArrivals {
                scope_id: &scope_id,
                admission_epoch: publication_epoch,
                document_ids: &[],
            },
        )?;
    }
    transaction.commit()?;
    Ok(begins)
}

fn finish_document_join_install_if_complete_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
) -> Result<(), StoreError> {
    let Some(admission_epoch) = transaction
        .query_row(
            "SELECT admission_epoch FROM space_document_join_installs
             WHERE scope_id = ?1
               AND NOT EXISTS (
                 SELECT 1 FROM space_document_join_arrivals
                 WHERE scope_id = ?1 AND installed_at_unix_ms IS NULL
               )",
            params![scope_id.as_str()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
    else {
        return Ok(());
    };
    let space_id = SpaceId::from(scope_id.as_str());
    for milestone in [
        crate::MembershipLifecycleMilestone::ReadModelMaterialized,
        crate::MembershipLifecycleMilestone::FilesBaselineInstalled,
    ] {
        crate::advance_membership_lifecycle_for_space_epoch_in_connection(
            transaction,
            &space_id,
            from_i64(admission_epoch, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlFinishDocumentJoinInstallIfCompleteInTransactionReadAdmissionEpoch)?,
            crate::MembershipLifecycleObserverRole::Recipient,
            milestone,
        )?;
    }
    transaction.execute(
        "DELETE FROM space_document_join_installs WHERE scope_id = ?1",
        params![scope_id.as_str()],
    )?;
    Ok(())
}

pub(crate) fn load_document_join_install_from_connection(
    connection: &Connection,
    space_id: &SpaceId,
) -> Result<Option<DocumentJoinInstall>, StoreError> {
    let scope_id = ScopeId::for_space(space_id);
    validate_scope_id(&scope_id)?;
    let header = connection
        .query_row(
            "SELECT admission_epoch, recorded_at_unix_ms, next_attempt_unix_ms
             FROM space_document_join_installs WHERE scope_id = ?1",
            params![scope_id.as_str()],
            |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((admission_epoch, recorded_at, next_attempt)) = header else {
        return Ok(None);
    };
    let pending_entries = connection
        .prepare(
            "SELECT arrival.document_id,
                    EXISTS (
                      SELECT 1 FROM opaque_updates
                      WHERE opaque_updates.scope_id = arrival.scope_id
                        AND opaque_updates.stream_id = arrival.document_id
                    )
             FROM space_document_join_arrivals AS arrival
             WHERE arrival.scope_id = ?1 AND arrival.installed_at_unix_ms IS NULL
             ORDER BY arrival.document_id",
        )?
        .query_map(params![scope_id.as_str()], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let arriving_document_ids = pending_entries
        .iter()
        .filter(|(stream_id, held)| {
            !held
                && JoinBundleEntryStream::of(space_id, stream_id)
                    == Some(JoinBundleEntryStream::Document)
        })
        .map(|(stream_id, _)| stream_id.clone())
        .collect();
    let installed_document_count = connection
        .prepare(
            "SELECT document_id FROM space_document_join_arrivals
             WHERE scope_id = ?1 AND installed_at_unix_ms IS NOT NULL",
        )?
        .query_map(params![scope_id.as_str()], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter(|stream_id| {
            JoinBundleEntryStream::of(space_id, stream_id) == Some(JoinBundleEntryStream::Document)
        })
        .count();
    Ok(Some(DocumentJoinInstall {
        space_id: space_id.clone(),
        admission_epoch: from_i64(admission_epoch, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlLoadDocumentJoinInstallFromConnectionReadAdmissionEpoch)?,
        recorded_at_unix_ms: from_i64(recorded_at, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlLoadDocumentJoinInstallFromConnectionReadRecordedAt)?,
        next_attempt_unix_ms: from_i64(next_attempt, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlLoadDocumentJoinInstallFromConnectionReadNextAttempt)?,
        arriving_document_ids,
        pending_entry_ids: pending_entries
            .into_iter()
            .map(|(stream_id, _)| stream_id)
            .collect(),
        installed_document_count: u64::try_from(installed_document_count)
            .map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlLoadDocumentJoinInstallFromConnectionCheckInstalledDocumentCount, prior_cause: None })?,
    }))
}

pub(crate) fn list_space_document_join_progress_from_connection(
    connection: &Connection,
) -> Result<Vec<(SpaceId, SpaceDocumentJoinProgress)>, StoreError> {
    let installs = connection
        .prepare("SELECT scope_id, admission_epoch FROM space_document_join_installs")?
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut progress = std::collections::BTreeMap::<SpaceId, SpaceDocumentJoinProgress>::new();
    for (scope_id, admission_epoch) in installs {
        progress.insert(
            SpaceId::from(scope_id.as_str()),
            SpaceDocumentJoinProgress {
                admission_epoch: from_i64(admission_epoch, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlListSpaceDocumentJoinProgressFromConnectionReadAdmissionEpoch)?,
                installed_document_count: 0,
                total_document_count: 0,
            },
        );
    }
    let arrivals = connection
        .prepare(
            "SELECT arrival.scope_id,
                    arrival.document_id,
                    arrival.installed_at_unix_ms IS NOT NULL
             FROM space_document_join_arrivals AS arrival",
        )?
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    for (scope_id, stream_id, installed) in arrivals {
        let space_id = SpaceId::from(scope_id.as_str());
        if JoinBundleEntryStream::of(&space_id, &stream_id) != Some(JoinBundleEntryStream::Document)
        {
            continue;
        }
        if let Some(entry) = progress.get_mut(&space_id) {
            entry.total_document_count += 1;
            if installed {
                entry.installed_document_count += 1;
            }
        }
    }
    Ok(progress.into_iter().collect())
}

pub(crate) fn load_document_join_bundle_part_digests_from_connection(
    connection: &Connection,
    space_id: &SpaceId,
) -> Result<BTreeSet<[u8; 32]>, StoreError> {
    let scope_id = ScopeId::for_space(space_id);
    connection
        .prepare(
            "SELECT relay_part_sha256 FROM space_document_join_bundle_parts WHERE scope_id = ?1",
        )?
        .query_map(params![scope_id.as_str()], |row| row.get::<_, Vec<u8>>(0))?
        .map(|digest| {
            <[u8; 32]>::try_from(digest?.as_slice()).map_err(
                |std::array::TryFromSliceError { .. }| StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::Direct,
                },
            )
        })
        .collect()
}

pub(crate) fn stage_document_join_bundle_parts_to_connection(
    connection: &mut Connection,
    space_id: &SpaceId,
    parts: Vec<DocumentJoinBundleFetchedPart>,
) -> Result<(), StoreError> {
    let scope_id = ScopeId::for_space(space_id);
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if !install_exists(&transaction, &scope_id)? {
        transaction.commit()?;
        return Ok(());
    }
    let now = to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlStageDocumentJoinBundlePartsToConnectionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlStageDocumentJoinBundlePartsToConnectionWriteValue)?;
    for part in parts {
        match part {
            DocumentJoinBundleFetchedPart::Refused { relay_part_sha256 } => {
                transaction.execute(
                    "INSERT INTO space_document_join_bundle_parts
                      (scope_id, relay_part_sha256, disposition, recorded_at_unix_ms)
                     VALUES (?1, ?2, 'refused', ?3)
                     ON CONFLICT (scope_id, relay_part_sha256) DO NOTHING",
                    params![scope_id.as_str(), relay_part_sha256.as_slice(), now],
                )?;
            }
            DocumentJoinBundleFetchedPart::Verified(part) => {
                if part.part_index == 0
                    || part.part_index > part.part_count
                    || part.encoded_part.is_empty()
                {
                    return Err(StoreError::InvalidEnvelope {
                        cause: crate::StoreEnvelopeCause::Direct,
                    });
                }
                let bundle_installed = transaction.query_row(
                    "SELECT EXISTS (
                       SELECT 1 FROM space_document_join_bundle_parts
                       WHERE scope_id = ?1 AND bundle_id = ?2 AND disposition = 'installed'
                     )",
                    params![scope_id.as_str(), part.bundle_id.as_slice()],
                    |row| row.get::<_, bool>(0),
                )?;
                let index_staged = transaction.query_row(
                    "SELECT EXISTS (
                       SELECT 1 FROM space_document_join_bundle_parts
                       WHERE scope_id = ?1 AND bundle_id = ?2 AND part_index = ?3
                         AND disposition = 'staged'
                     )",
                    params![
                        scope_id.as_str(),
                        part.bundle_id.as_slice(),
                        to_i64(part.part_index, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlStageDocumentJoinBundlePartsToConnectionWritePartPartIndex)?
                    ],
                    |row| row.get::<_, bool>(0),
                )?;
                let (disposition, encoded_part) = if bundle_installed {
                    ("installed", None)
                } else if index_staged {
                    ("redundant", None)
                } else {
                    ("staged", Some(part.encoded_part))
                };
                transaction.execute(
                    "INSERT INTO space_document_join_bundle_parts
                      (scope_id, relay_part_sha256, disposition, bundle_id, part_index,
                       part_count, encoded_part, recorded_at_unix_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                     ON CONFLICT (scope_id, relay_part_sha256) DO NOTHING",
                    params![
                        scope_id.as_str(),
                        part.relay_part_sha256.as_slice(),
                        disposition,
                        part.bundle_id.as_slice(),
                        to_i64(part.part_index, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlStageDocumentJoinBundlePartsToConnectionWritePartPartIndexStep2)?,
                        to_i64(part.part_count, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlStageDocumentJoinBundlePartsToConnectionWritePartPartCount)?,
                        encoded_part,
                        now,
                    ],
                )?;
            }
        }
    }
    transaction.commit()?;
    Ok(())
}

pub(crate) fn load_next_complete_document_join_bundle_from_connection(
    connection: &Connection,
    space_id: &SpaceId,
    held_bundle_ids: &BTreeSet<[u8; 32]>,
) -> Result<Option<CompleteDocumentJoinBundle>, StoreError> {
    let scope_id = ScopeId::for_space(space_id);
    let mut complete = connection.prepare(
        "SELECT bundle_id
         FROM space_document_join_bundle_parts
         WHERE scope_id = ?1 AND disposition = 'staged'
         GROUP BY bundle_id
         HAVING COUNT(DISTINCT part_index) = MAX(part_count)
            AND MIN(part_count) = MAX(part_count)
         ORDER BY MIN(recorded_at_unix_ms), bundle_id",
    )?;
    let mut bundle_ids =
        complete.query_map(params![scope_id.as_str()], |row| row.get::<_, Vec<u8>>(0))?;
    let bundle_id = loop {
        let Some(bundle_id) = bundle_ids.next().transpose()? else {
            return Ok(None);
        };
        let held = <[u8; 32]>::try_from(bundle_id.as_slice())
            .is_ok_and(|bundle_id| held_bundle_ids.contains(&bundle_id));
        if !held {
            break bundle_id;
        }
    };
    drop(bundle_ids);
    let encoded_parts = connection
        .prepare(
            "SELECT encoded_part FROM space_document_join_bundle_parts
             WHERE scope_id = ?1 AND bundle_id = ?2 AND disposition = 'staged'
             ORDER BY part_index",
        )?
        .query_map(params![scope_id.as_str(), &bundle_id], |row| {
            row.get::<_, Vec<u8>>(0)
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Some(CompleteDocumentJoinBundle {
        bundle_id: <[u8; 32]>::try_from(bundle_id.as_slice()).map_err(
            |std::array::TryFromSliceError { .. }| StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            },
        )?,
        encoded_parts,
    }))
}

pub(crate) fn refuse_document_join_bundle_to_connection(
    connection: &mut Connection,
    space_id: &SpaceId,
    bundle_id: &[u8; 32],
) -> Result<(), StoreError> {
    let scope_id = ScopeId::for_space(space_id);
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute(
        "UPDATE space_document_join_bundle_parts
         SET disposition = 'refused', encoded_part = NULL
         WHERE scope_id = ?1 AND bundle_id = ?2 AND disposition = 'staged'",
        params![scope_id.as_str(), bundle_id.as_slice()],
    )?;
    transaction.execute(
        "DELETE FROM space_document_join_bundle_parts
         WHERE scope_id = ?1 AND bundle_id = ?2 AND disposition = 'redundant'",
        params![scope_id.as_str(), bundle_id.as_slice()],
    )?;
    transaction.commit()?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum JoinBundleEntryArrival {
    NoInstall,
    EpochMismatch,
    AwaitingStructure,
    NotRequired,
    Pending,
}

pub(crate) fn join_bundle_entry_arrival_in_transaction(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    target_epoch: u64,
    stream_id: &str,
) -> Result<JoinBundleEntryArrival, StoreError> {
    let Some(admission_epoch) = transaction
        .query_row(
            "SELECT admission_epoch FROM space_document_join_installs WHERE scope_id = ?1",
            params![scope_id.as_str()],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
    else {
        return Ok(JoinBundleEntryArrival::NoInstall);
    };
    if from_i64(admission_epoch, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlJoinBundleEntryArrivalInTransactionReadAdmissionEpoch)? != target_epoch {
        return Ok(JoinBundleEntryArrival::EpochMismatch);
    }
    let pending = |stream_id: &str| {
        transaction.query_row(
            "SELECT EXISTS (
               SELECT 1 FROM space_document_join_arrivals
               WHERE scope_id = ?1 AND document_id = ?2 AND installed_at_unix_ms IS NULL
             )",
            params![scope_id.as_str(), stream_id],
            |row| row.get::<_, bool>(0),
        )
    };
    if stream_id != facets_sync::SPACE_AUTHORITY_STREAM_ID
        && pending(facets_sync::SPACE_AUTHORITY_STREAM_ID)?
    {
        return Ok(JoinBundleEntryArrival::AwaitingStructure);
    }
    Ok(if pending(stream_id)? {
        JoinBundleEntryArrival::Pending
    } else {
        JoinBundleEntryArrival::NotRequired
    })
}

pub(crate) fn settle_join_bundle_entry_in_transaction(
    transaction: &Transaction<'_>,
    settlement: &JoinBundleEntrySettlement,
    applied: bool,
) -> Result<(), StoreError> {
    let scope_id = ScopeId::for_space(&settlement.space_id);
    if applied {
        transaction.execute(
            "UPDATE space_document_join_arrivals
             SET installed_at_unix_ms = ?3
             WHERE scope_id = ?1 AND document_id = ?2 AND installed_at_unix_ms IS NULL",
            params![
                scope_id.as_str(),
                &settlement.stream_id,
                to_i64(facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlSettleJoinBundleEntryInTransactionCheckClock, prior_cause: None })?, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlSettleJoinBundleEntryInTransactionWriteValue)?,
            ],
        )?;
    }
    transaction.execute(
        "UPDATE space_document_join_bundle_parts
         SET disposition = 'installed', encoded_part = NULL
         WHERE scope_id = ?1 AND bundle_id = ?2 AND disposition IN ('staged', 'redundant')",
        params![scope_id.as_str(), settlement.bundle_id.as_slice()],
    )?;
    materialize_read_model_once_space_entries_installed_in_transaction(
        transaction,
        &settlement.space_id,
    )?;
    finish_document_join_install_if_complete_in_transaction(transaction, &scope_id)
}

fn materialize_read_model_once_space_entries_installed_in_transaction(
    transaction: &Transaction<'_>,
    space_id: &SpaceId,
) -> Result<(), StoreError> {
    let Some(install) = load_document_join_install_from_connection(transaction, space_id)? else {
        return Ok(());
    };
    if install.space_entries_pending() {
        return Ok(());
    }
    crate::advance_membership_lifecycle_for_space_epoch_in_connection(
        transaction,
        space_id,
        install.admission_epoch,
        crate::MembershipLifecycleObserverRole::Recipient,
        crate::MembershipLifecycleMilestone::ReadModelMaterialized,
    )?;
    Ok(())
}

pub(crate) fn install_document_join_bundle_to_connection(
    connection: &mut Connection,
    install: DocumentJoinBundleInstall,
) -> Result<DocumentJoinBundleInstallOutcome, StoreError> {
    let scope_id = ScopeId::for_space(&install.space_id);
    validate_scope_id(&scope_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let arrival = join_bundle_entry_arrival_in_transaction(
        &transaction,
        &scope_id,
        install.target_epoch,
        &install.document_id,
    )?;
    let kind = JoinBundleEntryStream::of(&install.space_id, &install.document_id);
    let refusal = match (arrival, kind) {
        (JoinBundleEntryArrival::NoInstall, _) => {
            transaction.commit()?;
            return Ok(DocumentJoinBundleInstallOutcome::NotArriving);
        }
        (JoinBundleEntryArrival::EpochMismatch, _) => {
            Some(DocumentJoinBundleRefusal::AdmissionEpochMismatch)
        }
        (_, Some(JoinBundleEntryStream::Document | JoinBundleEntryStream::Operational)) => {
            validate_ydoc_update(&install.full_state)
                .is_err()
                .then_some(DocumentJoinBundleRefusal::FullStateInvalid { cause: None })
        }
        (_, Some(_)) => {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })
        }
        (_, None) => Some(DocumentJoinBundleRefusal::StreamOutsideSpace),
    };
    if let Some(refusal) = refusal {
        transaction.commit()?;
        return Ok(DocumentJoinBundleInstallOutcome::Refused(refusal));
    }
    let settlement = JoinBundleEntrySettlement {
        space_id: install.space_id.clone(),
        target_epoch: install.target_epoch,
        bundle_id: install.bundle_id,
        stream_id: install.document_id.clone(),
    };
    let outcome = match arrival {
        JoinBundleEntryArrival::AwaitingStructure => {
            transaction.commit()?;
            return Ok(DocumentJoinBundleInstallOutcome::AwaitingStructure);
        }
        JoinBundleEntryArrival::Pending
            if kind == Some(JoinBundleEntryStream::Operational)
                || document_is_bound(&transaction, &scope_id, &install.document_id)? =>
        {
            let seed_origin = format!(
                "document-join-bundle:{}:{}",
                install.target_epoch,
                install
                    .bundle_id
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            );
            match seed_document_full_state_in_transaction(
                &transaction,
                &scope_id,
                &install.document_id,
                &install.full_state,
                &seed_origin,
            )? {
                DocumentFullStateSeedOutcome::Seeded
                | DocumentFullStateSeedOutcome::AlreadySeeded => {}
            }
            settle_join_bundle_entry_in_transaction(&transaction, &settlement, true)?;
            DocumentJoinBundleInstallOutcome::Installed
        }
        JoinBundleEntryArrival::Pending => {
            transaction.execute(
                "DELETE FROM space_document_join_arrivals
                 WHERE scope_id = ?1 AND document_id = ?2",
                params![scope_id.as_str(), &install.document_id],
            )?;
            settle_join_bundle_entry_in_transaction(&transaction, &settlement, false)?;
            DocumentJoinBundleInstallOutcome::NotArriving
        }
        JoinBundleEntryArrival::NotRequired
        | JoinBundleEntryArrival::NoInstall
        | JoinBundleEntryArrival::EpochMismatch => {
            settle_join_bundle_entry_in_transaction(&transaction, &settlement, false)?;
            DocumentJoinBundleInstallOutcome::NotArriving
        }
    };
    transaction.commit()?;
    Ok(outcome)
}

fn document_is_bound(
    transaction: &Transaction<'_>,
    scope_id: &ScopeId,
    document_id: &str,
) -> Result<bool, StoreError> {
    Ok(
        crate::load_surface_binding_by_stream_from_connection(transaction, scope_id, document_id)?
            .is_some_and(|binding| {
                binding
                    .binding_key
                    .starts_with(crate::PROJECT_DOCUMENT_BINDING_PREFIX)
            }),
    )
}

pub(crate) fn schedule_document_join_install_attempt_to_connection(
    connection: &mut Connection,
    space_id: &SpaceId,
    next_attempt_unix_ms: u64,
) -> Result<(), StoreError> {
    if next_attempt_unix_ms == 0 {
        return Err(StoreError::NumericRange { field: crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlScheduleDocumentJoinInstallAttemptToConnectionCheckNextAttemptUnixMs, prior_cause: None });
    }
    connection.execute(
        "UPDATE space_document_join_installs SET next_attempt_unix_ms = ?2 WHERE scope_id = ?1",
        params![
            ScopeId::for_space(space_id).as_str(),
            to_i64(next_attempt_unix_ms, crate::StoreNumericField::SyncDocumentJoinBundleInstallSqlScheduleDocumentJoinInstallAttemptToConnectionWriteNextAttemptUnixMs)?,
        ],
    )?;
    Ok(())
}

fn install_exists(transaction: &Transaction<'_>, scope_id: &ScopeId) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM space_document_join_installs WHERE scope_id = ?1)",
        params![scope_id.as_str()],
        |row| row.get::<_, bool>(0),
    )?)
}
