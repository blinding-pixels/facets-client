use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::{
    from_i64, list_host_project_structure_records_query, list_surface_bindings_query,
    load_document_lane_authority_view_from_transaction, load_host_space_structure_record_query,
    read_head_sequence, to_i64, validate_space_id, validate_vault_id,
    DerivedStructureSnapshotPublicationSource, MembershipLifecycleMilestone,
    MembershipLifecycleObserverRole, StoreError, PROJECT_DOCUMENT_BINDING_PREFIX,
};

pub(crate) fn load_join_bundle_structure_source_from_connection(
    connection: &mut Connection,
    vault_id: &str,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<DerivedStructureSnapshotPublicationSource>, StoreError> {
    validate_vault_id(vault_id)?;
    validate_space_id(space_id)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Deferred)?;
    let Some(authority) =
        load_document_lane_authority_view_from_transaction(&transaction, vault_id, space_id)?
    else {
        transaction.commit()?;
        return Ok(None);
    };
    authority.require_active_document_authority()?;

    let native_history_generation = transaction
        .query_row(
            "SELECT history_generation FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![authority.scope_id.as_str(), &authority.native_stream_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    let document_route = transaction
        .query_row(
            "SELECT history_generation, accepted_cursor_sequence FROM sync_relay_history
             WHERE scope_id = ?1 AND stream_id = ?2",
            params![authority.scope_id.as_str(), &authority.document_lane_id],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
        )
        .optional()?;
    let (Some(native_history_generation), Some((document_history_generation, cursor))) =
        (native_history_generation, document_route)
    else {
        transaction.commit()?;
        return Ok(None);
    };
    let document_receive_cursor = crate::document_route_applied_through_in_connection(
        &transaction,
        &authority.scope_id,
        &authority.document_lane_id,
        &document_history_generation,
        from_i64(cursor, crate::StoreNumericField::SpacesJoinBundleStructureSourceSqlLoadJoinBundleStructureSourceFromConnectionReadCursor)?,
    )?;
    let native_accepted_cursor_sequence = crate::sync::sync_accepted_cursor_sequence_in_connection(
        &transaction,
        &authority.scope_id,
        &authority.native_stream_id,
    )?
    .unwrap_or(0);
    let native_local_head_sequence = read_head_sequence(
        &transaction,
        &authority.scope_id,
        &authority.native_stream_id,
    )?
    .unwrap_or(0);
    let space = match load_host_space_structure_record_query(&transaction, space_id)? {
        Some(space) => space,
        None => {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })
        }
    };
    let projects = list_host_project_structure_records_query(&transaction, space_id)?;
    let bindings = list_surface_bindings_query(
        &transaction,
        &facets_sync::ScopeId::for_space(&authority.space_id),
        PROJECT_DOCUMENT_BINDING_PREFIX,
        crate::BindingVisibility::Raw,
    )?;
    let own_document_bootstrap_pending = transaction.query_row(
        "SELECT EXISTS(
             SELECT 1
             FROM membership_lifecycle_evidence
             WHERE space_id = ?1
               AND participant_id = ?2
               AND admitted_at_epoch = ?3
               AND observer_role = ?4
               AND (completed_milestones & ?5) = 0
         )",
        params![
            authority.space_id.as_str(),
            &authority.local_participant_id,
            to_i64(authority.native_epoch, crate::StoreNumericField::SpacesJoinBundleStructureSourceSqlLoadJoinBundleStructureSourceFromConnectionWriteAuthorityNativeEpoch)?,
            MembershipLifecycleObserverRole::Recipient.as_str(),
            i64::from(MembershipLifecycleMilestone::ReadModelMaterialized as u16),
        ],
        |row| row.get::<_, bool>(0),
    )? || crate::space_join_install_pending_in_connection(
        &transaction,
        &facets_sync::ScopeId::for_space(&authority.space_id),
    )?;
    let source = DerivedStructureSnapshotPublicationSource {
        authority,
        native_local_head_sequence,
        native_accepted_cursor_sequence,
        native_history_generation,
        document_history_generation,
        document_receive_cursor,
        own_document_bootstrap_pending,
        space,
        projects,
        bindings,
    };
    transaction.commit()?;
    Ok(Some(source))
}

pub(crate) fn load_installed_structure_snapshot_from_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<Option<crate::StructureSnapshotV2>, StoreError> {
    Ok(installed_structure_carrier(connection, scope_id)?.map(|(_, snapshot)| snapshot))
}

pub(crate) fn load_structure_publication_fold_from_connection(
    connection: &mut Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<crate::StructurePublicationFold, StoreError> {
    let confirmed = crate::load_confirmed_local_updates_from_connection(
        connection,
        scope_id,
        facets_sync::SPACE_AUTHORITY_STREAM_ID,
    )?;
    let transaction = connection.transaction()?;
    let carrier = installed_structure_carrier(&transaction, scope_id)?;
    let mut updates = Vec::with_capacity(confirmed.len());
    for update in confirmed {
        if crate::decode_structure_snapshot_v2_carrier_if_present(&update.update_bytes)
            .map_err(|error| StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::StructurePublicationFold(error),
            })?
            .is_some()
        {
            continue;
        }
        let position = crate::relay_position_for_local_update(
            &transaction,
            scope_id,
            facets_sync::SPACE_AUTHORITY_STREAM_ID,
            update.sequence,
        )?;
        let folded = match (&carrier, position) {
            (None, _) => true,
            (Some((_, snapshot)), Some(position)) => position > snapshot.native_receive_cursor,
            (Some(_), None) => false,
        };
        if folded {
            updates.push((position.unwrap_or(0), update));
        }
    }
    transaction.commit()?;
    updates.sort_by_key(|(position, update)| (*position, update.sequence));
    Ok(crate::StructurePublicationFold {
        base: carrier.map(|(_, snapshot)| snapshot),
        updates: updates.into_iter().map(|(_, update)| update).collect(),
    })
}

fn installed_structure_carrier(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
) -> Result<Option<(u64, crate::StructureSnapshotV2)>, StoreError> {
    connection
        .query_row(
            "SELECT sequence, update_bytes FROM opaque_updates
             WHERE scope_id = ?1 AND stream_id = ?2
               AND origin_id LIKE 'join-bundle-structure:%'
             ORDER BY sequence DESC
             LIMIT 1",
            params![scope_id.as_str(), facets_sync::SPACE_AUTHORITY_STREAM_ID],
            |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?)),
        )
        .optional()?
        .map(|(sequence, bytes)| {
            Ok((
                from_i64(sequence, crate::StoreNumericField::SpacesJoinBundleStructureSourceSqlInstalledStructureCarrierReadSequence)?,
                crate::decode_structure_snapshot_v2_carrier(&bytes)
                    .map_err(|error| StoreError::InvalidEnvelope { cause: crate::StoreEnvelopeCause::InstalledStructureCarrier(error) })?,
            ))
        })
        .transpose()
}
