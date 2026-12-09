use facets_sync::{ScopeId, SpaceId};
use std::collections::BTreeSet;

use crate::{
    advance_document_route_cursor_to_in_transaction, decode_structure_snapshot_v2_carrier,
    decode_structure_snapshot_v2_carrier_if_present,
    ensure_root_folder_for_host_space_in_connection, from_i64,
    is_finally_deleted_surface_binding_in_transaction, join_bundle_entry_arrival_in_transaction,
    load_document_lane_authority_view_from_transaction,
    load_host_project_structure_record_from_connection, own_project_outbox_state,
    prepare_join_bundle_arrivals_in_transaction,
    reapply_own_pending_project_structure_overlay_in_connection,
    settle_join_bundle_entry_in_transaction, to_i64,
    upsert_host_project_structure_record_in_connection,
    upsert_host_space_structure_record_in_connection, upsert_surface_binding_in_transaction,
    validate_structure_snapshot_surface_binding, DerivedStructureRetainedProjectionEffect,
    DerivedStructureRetainedProjectionUpdate, DocumentJoinBundleInstallOutcome,
    DocumentJoinBundleRefusal, JoinBundleEntryArrival, JoinBundleStructureInstall,
    NewHostProjectStructureRecord, NewHostSpaceStructureRecord, NewSurfaceBinding, StoreError,
    StructureSnapshotV2, PROJECT_DOCUMENT_BINDING_PREFIX,
};
use rusqlite::{params, OptionalExtension, Transaction, TransactionBehavior};

pub(crate) fn install_join_bundle_structure_to_connection(
    connection: &mut rusqlite::Connection,
    install: JoinBundleStructureInstall,
) -> Result<DocumentJoinBundleInstallOutcome, StoreError> {
    let settlement = &install.settlement;
    let scope_id = ScopeId::for_space(&settlement.space_id);
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    match join_bundle_entry_arrival_in_transaction(
        &transaction,
        &scope_id,
        settlement.target_epoch,
        &settlement.stream_id,
    )? {
        JoinBundleEntryArrival::NoInstall => {
            transaction.commit()?;
            return Ok(DocumentJoinBundleInstallOutcome::NotArriving);
        }
        JoinBundleEntryArrival::EpochMismatch => {
            transaction.commit()?;
            return Ok(DocumentJoinBundleInstallOutcome::Refused(
                DocumentJoinBundleRefusal::AdmissionEpochMismatch,
            ));
        }
        JoinBundleEntryArrival::NotRequired | JoinBundleEntryArrival::AwaitingStructure => {
            settle_join_bundle_entry_in_transaction(&transaction, settlement, false)?;
            transaction.commit()?;
            return Ok(DocumentJoinBundleInstallOutcome::NotArriving);
        }
        JoinBundleEntryArrival::Pending => {}
    }
    let (snapshot, refusal_cause) =
        match decode_structure_snapshot_v2_carrier(&install.snapshot_bytes) {
            Ok(snapshot) => (Some(snapshot), None),
            Err(error) => (None, Some(error)),
        };
    let Some(snapshot) = snapshot.filter(|snapshot| {
        snapshot.space_id == settlement.space_id
            && snapshot.snapshot_epoch == install.seal_epoch
            && validate_materialization_space_scope(snapshot).is_ok()
    }) else {
        transaction.commit()?;
        return Ok(DocumentJoinBundleInstallOutcome::Refused(
            DocumentJoinBundleRefusal::FullStateInvalid {
                cause: refusal_cause,
            },
        ));
    };
    let authority = load_document_lane_authority_view_from_transaction(
        &transaction,
        &install.vault_id,
        &settlement.space_id,
    )?
    .ok_or(StoreError::DocumentLaneAuthorityGap(
        crate::DocumentLaneAuthorityGap::SpaceAuthorityMissing,
    ))?;
    if install.seal_epoch < settlement.target_epoch || install.seal_epoch > authority.native_epoch {
        transaction.commit()?;
        return Ok(DocumentJoinBundleInstallOutcome::Refused(
            DocumentJoinBundleRefusal::AdmissionEpochMismatch,
        ));
    }
    require_generation(
        &transaction,
        &authority.scope_id,
        &authority.native_stream_id,
        &snapshot.native_history_generation,
        crate::DocumentLaneAuthorityGap::NativeHistoryGenerationMissing,
    )?;
    require_generation(
        &transaction,
        &authority.scope_id,
        &authority.document_lane_id,
        &snapshot.document_baseline.document_history_generation,
        crate::DocumentLaneAuthorityGap::DocumentHistoryGenerationMissing,
    )?;
    let snapshot = without_tombstoned_bindings(&transaction, &scope_id, snapshot)?;
    apply_structure_snapshot_in_transaction(
        &transaction,
        &snapshot,
        &authority.scope_id,
        &authority.native_stream_id,
        &install.retained_projection_updates,
    )?;
    let fold_base_sequence = crate::read_head_sequence(
        &transaction,
        &authority.scope_id,
        &authority.native_stream_id,
    )?
    .unwrap_or(0)
    .checked_add(1)
    .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlInstallJoinBundleStructureToConnectionCheckRange, prior_cause: None })?;
    crate::insert_update_in_transaction(
        &transaction,
        crate::NewOpaqueUpdate {
            scope_id: authority.scope_id.clone(),
            stream_id: authority.native_stream_id.clone(),
            expected_after_sequence: None,
            update_bytes: install.snapshot_bytes,
            origin_id: Some(format!(
                "join-bundle-structure:{}:{}",
                settlement.target_epoch,
                settlement
                    .bundle_id
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<String>()
            )),
        },
        fold_base_sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    advance_document_route_cursor_to_in_transaction(
        &transaction,
        &authority.scope_id,
        &authority.document_lane_id,
        &snapshot.document_baseline.document_history_generation,
        snapshot.document_baseline.receive_cursor,
    )?;
    prepare_join_bundle_arrivals_in_transaction(
        &transaction,
        &scope_id,
        &snapshot.document_baseline.document_ids,
    )?;
    crate::release_held_surface_bindings_in_transaction(
        &transaction,
        &authority.scope_id,
        &authority.native_stream_id,
        Some(snapshot.native_receive_cursor),
    )?;
    settle_join_bundle_entry_in_transaction(&transaction, settlement, true)?;
    transaction.commit()?;
    Ok(DocumentJoinBundleInstallOutcome::Installed)
}

fn without_tombstoned_bindings(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    mut snapshot: StructureSnapshotV2,
) -> Result<StructureSnapshotV2, StoreError> {
    let mut tombstoned = BTreeSet::new();
    for binding in &snapshot.surface_bindings {
        if crate::is_deleted_surface_stream_in_connection(
            transaction,
            scope_id,
            &binding.stream_id,
        )? {
            tombstoned.insert(binding.stream_id.clone());
        }
    }
    snapshot
        .surface_bindings
        .retain(|binding| !tombstoned.contains(&binding.stream_id));
    snapshot
        .document_baseline
        .document_ids
        .retain(|document_id| !tombstoned.contains(document_id));
    Ok(snapshot)
}

pub(crate) fn validate_materialization_space_scope(
    snapshot: &StructureSnapshotV2,
) -> Result<(), StoreError> {
    let expected_document_prefix = format!("local-surface:{}:", snapshot.space_id);
    if snapshot.space.space_id != snapshot.space_id
        || snapshot
            .projects
            .iter()
            .any(|project| project.space_id != snapshot.space_id)
        || snapshot.surface_bindings.iter().any(|binding| {
            validate_structure_snapshot_surface_binding(
                &facets_sync::ScopeId::for_space(&snapshot.space_id),
                binding,
            )
            .is_err()
        })
        || snapshot
            .document_baseline
            .document_ids
            .iter()
            .any(|document_id| {
                !document_id.starts_with(&expected_document_prefix)
                    || document_id.len() == expected_document_prefix.len()
            })
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

fn apply_structure_snapshot_in_transaction(
    transaction: &Transaction<'_>,
    snapshot: &StructureSnapshotV2,
    scope_id: &facets_sync::ScopeId,
    native_stream_id: &str,
    retained: &[DerivedStructureRetainedProjectionUpdate],
) -> Result<(), StoreError> {
    replace_structure_and_bindings(
        transaction,
        snapshot,
        &snapshot_bindings(snapshot),
        Some(snapshot.native_receive_cursor),
        scope_id,
        native_stream_id,
    )?;
    apply_retained_projection_updates(
        transaction,
        scope_id,
        native_stream_id,
        retained,
        snapshot.native_receive_cursor,
    )
}

fn apply_retained_projection_updates(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    native_stream_id: &str,
    retained: &[DerivedStructureRetainedProjectionUpdate],
    covered_through: u64,
) -> Result<(), StoreError> {
    let persisted = transaction
        .prepare(
            "SELECT sequence, update_bytes FROM opaque_updates
             WHERE scope_id = ?1 AND stream_id = ?2
             ORDER BY sequence",
        )?
        .query_map(params![scope_id.as_str(), native_stream_id], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let retained_gap = StoreError::DocumentLaneAuthorityGap(
        crate::DocumentLaneAuthorityGap::RetainedProjectionDisagrees,
    );
    if persisted.len() != retained.len() {
        return Err(retained_gap);
    }
    let mut applied_through = 0;
    for ((persisted_sequence, persisted_bytes), retained) in persisted.into_iter().zip(retained) {
        let persisted_sequence = from_i64(persisted_sequence, crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlApplyRetainedProjectionUpdatesReadPersistedSequence)?;
        if retained.local_sequence != persisted_sequence
            || retained.update_bytes != persisted_bytes
            || persisted_sequence <= applied_through
        {
            return Err(retained_gap);
        }
        let relay_position = relay_position_for_local_update(
            transaction,
            scope_id,
            native_stream_id,
            persisted_sequence,
        )?;
        let provenance = if relay_position.is_some() {
            crate::SurfaceBindingProvenance::Received
        } else {
            crate::SurfaceBindingProvenance::AuthoredHere
        };
        let reapplies = match relay_position {
            Some(position) => position > covered_through,
            None => local_update_awaits_publication(
                transaction,
                scope_id,
                native_stream_id,
                persisted_sequence,
            )?,
        };
        if !reapplies {
            applied_through = persisted_sequence;
            continue;
        }
        match &retained.effect {
            DerivedStructureRetainedProjectionEffect::Carrier => {
                if decode_structure_snapshot_v2_carrier_if_present(&persisted_bytes)
                    .map_err(|error| StoreError::InvalidEnvelope {
                        cause: crate::StoreEnvelopeCause::RetainedProjectionCarrier(error),
                    })?
                    .is_none()
                {
                    return Err(StoreError::InvalidEnvelope {
                        cause: crate::StoreEnvelopeCause::Direct,
                    });
                }
            }
            DerivedStructureRetainedProjectionEffect::UpsertProject { space, project } => {
                let stored_space =
                    upsert_host_space_structure_record_in_connection(transaction, space.clone())?;
                ensure_root_folder_for_host_space_in_connection(
                    transaction,
                    &stored_space.space_id,
                )?;
                upsert_host_project_structure_record_in_connection(transaction, project.clone())?;
            }
            DerivedStructureRetainedProjectionEffect::AnnounceSurfaceBinding { binding } => {
                if !is_finally_deleted_surface_binding_in_transaction(transaction, binding)? {
                    upsert_surface_binding_in_transaction(
                        transaction,
                        binding,
                        provenance,
                        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlApplyRetainedProjectionUpdatesCheckClock, prior_cause: None })?,
                    )?;
                }
            }
            DerivedStructureRetainedProjectionEffect::RemoveSurfaceBinding { binding } => {
                if relay_position_for_local_update(
                    transaction,
                    scope_id,
                    native_stream_id,
                    persisted_sequence,
                )?
                .is_some()
                {
                    crate::apply_surface_binding_deletion_in_transaction(
                        transaction,
                        binding,
                        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlApplyRetainedProjectionUpdatesCheckClockStep2, prior_cause: None })?,
                    )?;
                }
            }
        }
        applied_through = persisted_sequence;
    }
    Ok(())
}

fn snapshot_bindings(snapshot: &StructureSnapshotV2) -> Vec<NewSurfaceBinding> {
    snapshot
        .surface_bindings
        .iter()
        .map(|binding| NewSurfaceBinding {
            scope_id: ScopeId::for_space(&SpaceId::from(snapshot.space_id.as_str()))
                .into_string()
                .into(),
            binding_key: binding.binding_key.clone(),
            stream_id: binding.stream_id.clone(),
            display_id: binding.display_id.clone(),
        })
        .collect()
}

fn local_update_awaits_publication(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    local_sequence: u64,
) -> Result<bool, StoreError> {
    Ok(transaction.query_row(
        "SELECT EXISTS(
           SELECT 1
           FROM sync_outbox
           WHERE scope_id = ?1
             AND COALESCE(native_logical_stream_id, stream_id) = ?2
             AND local_update_sequence = ?3
             AND published_relay_sequence IS NULL
         )",
        params![scope_id.as_str(), stream_id, to_i64(local_sequence, crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlLocalUpdateAwaitsPublicationWriteLocalSequence)?],
        |row| row.get(0),
    )?)
}

pub(crate) fn relay_position_for_local_update(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    local_sequence: u64,
) -> Result<Option<u64>, StoreError> {
    let received: Option<i64> = transaction
        .query_row(
            "SELECT relay_sequence
             FROM sync_native_receive_receipts
             WHERE scope_id = ?1 AND lane_id = ?2 AND opaque_update_sequence = ?3",
            params![scope_id.as_str(), stream_id, to_i64(local_sequence, crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlRelayPositionForLocalUpdateWriteLocalSequence)?],
            |row| row.get(0),
        )
        .optional()?;
    if let Some(relay_sequence) = received {
        return Ok(Some(from_i64(relay_sequence, crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlRelayPositionForLocalUpdateReadRelaySequence)?));
    }
    let published: Option<Option<i64>> = transaction
        .query_row(
            "SELECT published_relay_sequence
             FROM sync_outbox
             WHERE scope_id = ?1
               AND COALESCE(native_logical_stream_id, stream_id) = ?2
               AND local_update_sequence = ?3",
            params![scope_id.as_str(), stream_id, to_i64(local_sequence, crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlRelayPositionForLocalUpdateWriteLocalSequenceStep2)?],
            |row| row.get(0),
        )
        .optional()?;
    match published {
        Some(Some(relay_sequence)) => Ok(Some(from_i64(relay_sequence, crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlRelayPositionForLocalUpdateReadRelaySequenceStep2)?)),
        _ => Ok(None),
    }
}

fn replace_structure_and_bindings(
    transaction: &Transaction<'_>,
    snapshot: &StructureSnapshotV2,
    bindings: &[NewSurfaceBinding],
    cut: Option<u64>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<(), StoreError> {
    let stored_space = upsert_host_space_structure_record_in_connection(
        transaction,
        NewHostSpaceStructureRecord {
            space_id: snapshot.space.space_id.clone(),
            display_name: snapshot.space.display_name.clone(),
            color_tone: snapshot.space.color_tone.clone(),
            is_visible: snapshot.space.is_visible,
            owner_account_subject: snapshot.space.owner_account_subject.clone(),
        },
    )?;
    ensure_root_folder_for_host_space_in_connection(transaction, &stored_space.space_id)?;
    let project_ids = snapshot
        .projects
        .iter()
        .map(|project| project.project_id.as_str())
        .collect::<BTreeSet<_>>();
    let existing_projects = transaction
        .prepare("SELECT project_id FROM host_project_structure WHERE space_id = ?1")?
        .query_map([snapshot.space_id.as_str()], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut kept_project_ids: BTreeSet<String> = BTreeSet::new();
    for project_id in existing_projects {
        if project_ids.contains(project_id.as_str()) {
            continue;
        }
        let keep = match own_project_outbox_state(transaction, scope_id, stream_id, &project_id)? {
            None => false,
            Some(None) => true,
            Some(Some(sequence)) => match cut {
                Some(cut) => sequence > cut,
                None => true,
            },
        };
        if keep {
            kept_project_ids.insert(project_id);
        } else {
            transaction.execute(
                "DELETE FROM host_project_structure WHERE space_id = ?1 AND project_id = ?2",
                params![snapshot.space_id.as_str(), project_id],
            )?;
        }
    }
    for project in &snapshot.projects {
        if load_host_project_structure_record_from_connection(transaction, &project.project_id)?
            .is_some_and(|stored| stored.space_id != snapshot.space_id)
        {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
        upsert_host_project_structure_record_in_connection(
            transaction,
            NewHostProjectStructureRecord {
                project_id: project.project_id.clone(),
                space_id: project.space_id.clone(),
                display_name: project.display_name.clone(),
                is_pinned: project.is_pinned,
                is_accessible: project.is_accessible,
                visible_order: project.visible_order,
            },
        )?;
    }

    let manifest_binding_keys = bindings
        .iter()
        .map(|binding| binding.binding_key.as_str())
        .collect::<BTreeSet<_>>();
    let mut kept_binding_keys = BTreeSet::new();
    for existing in crate::list_surface_bindings_query(
        transaction,
        &facets_sync::ScopeId::for_space(&snapshot.space_id),
        PROJECT_DOCUMENT_BINDING_PREFIX,
        crate::BindingVisibility::Raw,
    )? {
        if !manifest_binding_keys.contains(existing.binding_key.as_str())
            && transaction.execute(
                "DELETE FROM local_surface_bindings
                 WHERE scope_id = ?1 AND binding_key = ?2
                   AND pending_removal_structure_sequence IS NULL",
                params![snapshot.space_id.as_str(), &existing.binding_key],
            )? == 0
        {
            kept_binding_keys.insert(existing.binding_key);
        }
    }
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlReplaceStructureAndBindingsCheckClock, prior_cause: None })?;
    for binding in bindings {
        upsert_surface_binding_in_transaction(
            transaction,
            binding,
            crate::SurfaceBindingProvenance::Received,
            now,
        )?;
    }
    reapply_own_pending_project_structure_overlay_in_connection(
        transaction,
        scope_id,
        stream_id,
        &snapshot.space_id,
        &kept_project_ids,
    )?;
    require_installed_snapshot_projects_and_bindings(
        transaction,
        snapshot,
        bindings,
        &kept_project_ids,
        &kept_binding_keys,
    )
}

fn require_installed_snapshot_projects_and_bindings(
    transaction: &Transaction<'_>,
    snapshot: &StructureSnapshotV2,
    bindings: &[NewSurfaceBinding],
    kept_project_ids: &BTreeSet<String>,
    kept_binding_keys: &BTreeSet<String>,
) -> Result<(), StoreError> {
    let stored_projects = transaction
        .prepare(
            "SELECT project_id, display_name, is_pinned, is_accessible, visible_order
             FROM host_project_structure WHERE space_id = ?1 ORDER BY project_id",
        )?
        .query_map([snapshot.space_id.as_str()], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, bool>(2)?,
                row.get::<_, bool>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut stored_project_ids = BTreeSet::new();
    for (project_id, display_name, is_pinned, is_accessible, visible_order) in &stored_projects {
        stored_project_ids.insert(project_id.clone());
        match snapshot
            .projects
            .iter()
            .find(|project| &project.project_id == project_id)
        {
            Some(expected) => {
                if display_name != &expected.display_name
                    || is_pinned != &expected.is_pinned
                    || is_accessible != &expected.is_accessible
                    || (match u64::try_from(*visible_order) {
                        Ok(value) => Some(value),
                        Err(std::num::TryFromIntError { .. }) => None,
                    }) != Some(expected.visible_order)
                {
                    return Err(StoreError::InvalidEnvelope {
                        cause: crate::StoreEnvelopeCause::Direct,
                    });
                }
            }
            None => {
                if !kept_project_ids.contains(project_id.as_str()) {
                    return Err(StoreError::InvalidEnvelope {
                        cause: crate::StoreEnvelopeCause::Direct,
                    });
                }
            }
        }
    }
    for project in &snapshot.projects {
        if !stored_project_ids.contains(project.project_id.as_str()) {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }
    for kept in kept_project_ids {
        if !stored_project_ids.contains(kept.as_str()) {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            });
        }
    }
    let stored_bindings = crate::list_surface_bindings_query(
        transaction,
        &facets_sync::ScopeId::for_space(&snapshot.space_id),
        PROJECT_DOCUMENT_BINDING_PREFIX,
        crate::BindingVisibility::Raw,
    )?
    .into_iter()
    .filter(|binding| !kept_binding_keys.contains(&binding.binding_key))
    .collect::<Vec<_>>();
    let mut expected_bindings = bindings.to_vec();
    expected_bindings.sort_by(|left, right| left.binding_key.cmp(&right.binding_key));
    if stored_bindings.len() != expected_bindings.len()
        || stored_bindings
            .iter()
            .zip(&expected_bindings)
            .any(|(stored, expected)| {
                stored.binding_key != expected.binding_key
                    || stored.stream_id != expected.stream_id
                    || stored.display_id != expected.display_id
            })
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let binding_document_ids = stored_bindings
        .iter()
        .map(|binding| binding.stream_id.as_str())
        .collect::<BTreeSet<_>>();
    let manifest_document_ids = snapshot
        .document_baseline
        .document_ids
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();
    if binding_document_ids != manifest_document_ids {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    Ok(())
}

fn require_generation(
    transaction: &Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    expected_generation: &str,
    missing: crate::DocumentLaneAuthorityGap,
) -> Result<u64, StoreError> {
    let row = transaction
        .query_row(
            "SELECT history_generation, accepted_cursor_sequence
             FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![scope_id.as_str(), stream_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?
        .ok_or(StoreError::DocumentLaneAuthorityGap(missing))?;
    if row.0 != expected_generation {
        return Err(StoreError::RelayHistoryReplaced);
    }
    from_i64(
        row.1,
        crate::StoreNumericField::SpacesDerivedStructureSnapshotMaterializationSqlRequireGenerationReadRow1,
    )
}
