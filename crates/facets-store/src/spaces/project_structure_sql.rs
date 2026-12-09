use crate::validation::validate_required;
use crate::{
    from_i64, insert_sync_outbox_item_for_update_in_transaction,
    insert_sync_outbox_item_in_transaction, insert_update_in_transaction, read_head_sequence,
    save_space_authority_record_in_connection, save_space_device_authority_record_in_connection,
    save_space_grant_record_in_transaction, save_space_member_authority_record_in_connection,
    save_sync_keying_epoch_and_authority_in_transaction, to_i64, validate_account_subject,
    validate_expected_after_sequence, validate_file_folder_node, validate_new_sync_outbox_item,
    validate_new_update, validate_space_id, validate_update_outbox_locator,
    DocumentBaselineEpochAuthorBinding, DocumentBaselineEpochAuthorSource, NewFileFolderNode,
    NewHostProjectStructureRecord, NewHostSpaceStructureRecord, NewOpaqueUpdate,
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceGrantRecord,
    NewSpaceMemberAuthorityRecord, NewSyncAuthorityState, NewSyncKeyingEpoch, NewSyncOutboxItem,
    StoreError, StoredHostProjectStructureRecord, StoredHostSpaceStructureRecord,
    StoredOpaqueUpdate, StoredSyncOutboxItem, SyncDeviceState, SyncMemberState,
    SyncParticipantPublishAuthority,
};
use facets_crypto::EnvelopeKind;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

pub(crate) fn create_host_space_structure_with_authority_records_to_connection(
    connection: &mut Connection,
    authority: NewSpaceAuthorityRecord,
    member: NewSpaceMemberAuthorityRecord,
    device: NewSpaceDeviceAuthorityRecord,
    structure: NewHostSpaceStructureRecord,
    root_folder: NewFileFolderNode,
) -> Result<StoredHostSpaceStructureRecord, StoreError> {
    validate_host_space_structure_authority_records(&authority, &member, &device, &structure)?;
    validate_file_folder_node(&root_folder)?;
    if root_folder.space_id != structure.space_id || root_folder.parent_folder_id.is_some() {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = create_host_space_structure_with_authority_records_in_transaction(
        &transaction,
        authority,
        member,
        device,
        structure,
        root_folder,
    )?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn create_host_space_structure_with_authority_and_sync_records_to_connection(
    connection: &mut Connection,
    authority: NewSpaceAuthorityRecord,
    member: NewSpaceMemberAuthorityRecord,
    device: NewSpaceDeviceAuthorityRecord,
    structure: NewHostSpaceStructureRecord,
    root_folder: NewFileFolderNode,
    sync_keying_epoch: NewSyncKeyingEpoch,
    sync_authority: NewSyncAuthorityState,
) -> Result<StoredHostSpaceStructureRecord, StoreError> {
    validate_host_space_structure_authority_records(&authority, &member, &device, &structure)?;
    validate_file_folder_node(&root_folder)?;
    validate_created_space_sync_authority_records(
        &authority,
        &member,
        &device,
        &sync_keying_epoch,
        &sync_authority,
    )?;
    if root_folder.space_id != structure.space_id || root_folder.parent_folder_id.is_some() {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    let founder_binding = DocumentBaselineEpochAuthorBinding {
        epoch: authority.accepted_epoch,
        participant_id: member.participant_id.clone(),
        device_id: device.device_id.clone(),
        source: DocumentBaselineEpochAuthorSource::MemberAdmission,
    };
    let (scope_id, stream_id) = (
        sync_authority.authority.scope_id.clone(),
        sync_authority.authority.stream_id.clone(),
    );

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = create_host_space_structure_with_authority_records_in_transaction(
        &transaction,
        authority,
        member,
        device,
        structure,
        root_folder,
    )?;
    save_sync_keying_epoch_and_authority_in_transaction(
        &transaction,
        sync_keying_epoch,
        sync_authority,
    )?;
    crate::record_document_baseline_epoch_author_binding_in_transaction(
        &transaction,
        &scope_id,
        &stream_id,
        &founder_binding,
    )?;
    crate::pin_native_lane_join_position_in_transaction(&transaction, &scope_id, &stream_id, 0)?;
    transaction.commit()?;
    Ok(stored)
}

#[allow(
    clippy::too_many_arguments,
    reason = "one atomic transaction writes every host-space authority row passed here"
)]
pub(crate) fn create_host_space_structure_with_authority_and_space_grant_to_connection(
    connection: &mut Connection,
    authority: NewSpaceAuthorityRecord,
    member: NewSpaceMemberAuthorityRecord,
    device: NewSpaceDeviceAuthorityRecord,
    structure: NewHostSpaceStructureRecord,
    root_folder: NewFileFolderNode,
    space_grant: NewSpaceGrantRecord,
    sync_keying_epoch: NewSyncKeyingEpoch,
    sync_authority: NewSyncAuthorityState,
    initial_control_outbox: NewSyncOutboxItem,
) -> Result<StoredHostSpaceStructureRecord, StoreError> {
    validate_host_space_structure_authority_records(&authority, &member, &device, &structure)?;
    validate_file_folder_node(&root_folder)?;
    validate_created_space_space_grant(&authority, &member, &device, &space_grant)?;
    validate_created_space_sync_authority(
        &authority,
        &member,
        &device,
        &space_grant,
        &sync_keying_epoch,
        &sync_authority,
    )?;
    validate_new_sync_outbox_item(&initial_control_outbox)?;
    if initial_control_outbox.authorship.envelope().scope_id != sync_authority.authority.scope_id
        || initial_control_outbox.authorship.envelope().stream_id
            != sync_authority.authority.stream_id
        || initial_control_outbox.authorship.envelope().epoch
            != sync_authority.authority.accepted_epoch
        || initial_control_outbox.authorship.envelope().lane_sequence != 1
        || initial_control_outbox.authorship.envelope().kind != EnvelopeKind::Control
        || initial_control_outbox.authorship.is_pending()
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    let initial_control_header = facets_authority_judge::parse_relay_signed_header(
        initial_control_outbox.authorship.envelope(),
    )
    .map_err(|error| StoreError::InvalidEnvelope {
        cause: crate::StoreEnvelopeCause::HostInitialControlHeader(error),
    })?;
    if initial_control_header.author_participant_id != member.participant_id
        || initial_control_header.author_device_id != device.device_id
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    let founder_binding = DocumentBaselineEpochAuthorBinding {
        epoch: authority.accepted_epoch,
        participant_id: initial_control_header.author_participant_id,
        device_id: initial_control_header.author_device_id,
        source: DocumentBaselineEpochAuthorSource::MemberAdmission,
    };
    if root_folder.space_id != structure.space_id || root_folder.parent_folder_id.is_some() {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let deletion_pending = transaction.query_row(
        "SELECT EXISTS (SELECT 1 FROM account_deletion_request WHERE facets_account_id = ?1)",
        params![member.account_subject],
        |row| row.get::<_, bool>(0),
    )?;
    if deletion_pending {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::AccountDeletionPending,
        ));
    }
    let stored = create_host_space_structure_with_authority_records_in_transaction(
        &transaction,
        authority,
        member,
        device,
        structure,
        root_folder,
    )?;
    let founder_vault_id = space_grant.vault_id.clone();
    let founder_space_id =
        space_grant
            .space_id
            .clone()
            .ok_or(StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            })?;
    save_space_grant_record_in_transaction(&transaction, space_grant)?;
    crate::spaces::space_member_key_generation_sql::save_space_member_key_generation_to_connection(
        &transaction,
        &founder_vault_id,
        &founder_space_id,
        facets_crypto::INITIAL_SPACE_MEMBER_KEY_GENERATION,
        facets_clock_entropy::positive_unix_time_ms().ok_or(
            StoreError::InvalidSpaceAuthorityState {
                cause: crate::StoreSpaceAuthorityCause::Direct,
            },
        )?,
    )?;
    save_sync_keying_epoch_and_authority_in_transaction(
        &transaction,
        sync_keying_epoch,
        sync_authority,
    )?;
    crate::record_document_baseline_epoch_author_binding_in_transaction(
        &transaction,
        &initial_control_outbox.authorship.envelope().scope_id,
        &initial_control_outbox.authorship.envelope().stream_id,
        &founder_binding,
    )?;
    crate::pin_native_lane_join_position_in_transaction(
        &transaction,
        &initial_control_outbox.authorship.envelope().scope_id,
        &initial_control_outbox.authorship.envelope().stream_id,
        0,
    )?;
    insert_sync_outbox_item_in_transaction(&transaction, initial_control_outbox, None)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn validate_created_space_sync_authority(
    authority: &NewSpaceAuthorityRecord,
    member: &NewSpaceMemberAuthorityRecord,
    device: &NewSpaceDeviceAuthorityRecord,
    space_grant: &NewSpaceGrantRecord,
    sync_keying_epoch: &NewSyncKeyingEpoch,
    sync_authority: &NewSyncAuthorityState,
) -> Result<(), StoreError> {
    validate_created_space_sync_authority_records(
        authority,
        member,
        device,
        sync_keying_epoch,
        sync_authority,
    )?;
    if space_grant.scope_id != authority.sync_scope_id
        || space_grant.stream_id != authority.sync_stream_id
        || space_grant.accepted_epoch != authority.accepted_epoch
        || space_grant.space_id.as_deref() != Some(authority.space_id.as_str())
        || space_grant.account_subject != member.account_subject
        || space_grant.participant_id != member.participant_id
        || space_grant.space_device_label != device.device_id
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_created_space_sync_authority_records(
    authority: &NewSpaceAuthorityRecord,
    member: &NewSpaceMemberAuthorityRecord,
    device: &NewSpaceDeviceAuthorityRecord,
    sync_keying_epoch: &NewSyncKeyingEpoch,
    sync_authority: &NewSyncAuthorityState,
) -> Result<(), StoreError> {
    let sync = &sync_authority.authority;
    if sync.space_id != authority.space_id
        || sync.scope_id != authority.sync_scope_id
        || sync.stream_id != authority.sync_stream_id
        || sync.accepted_epoch != authority.accepted_epoch
        || sync.frontier_epoch != authority.accepted_epoch
        || sync_keying_epoch.epoch.scope_id != authority.sync_scope_id
        || sync_keying_epoch.epoch.stream_id != authority.sync_stream_id
        || sync_keying_epoch.epoch.epoch != authority.accepted_epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if sync.participants.len() != 1
        || sync.devices.len() != 1
        || sync.participants[0].participant_id != member.participant_id
        || sync.participants[0].account_subject != member.account_subject
        || sync.participants[0].member_state != SyncMemberState::Active
        || sync.participants[0].publish_authority != SyncParticipantPublishAuthority::Allowed
        || sync.participants[0].granted_at_epoch != authority.accepted_epoch
        || sync.participants[0].publish_denied_at_epoch.is_some()
        || sync.participants[0].removed_at_epoch.is_some()
        || sync.devices[0].device_id != device.device_id
        || sync.devices[0].participant_id != member.participant_id
        || sync.devices[0].device_binding_id != device.device_binding_id
        || sync.devices[0].signing_public_key != device.signing_public_key
        || sync.devices[0].device_state != SyncDeviceState::Active
        || sync.devices[0].granted_at_epoch != authority.accepted_epoch
        || sync.devices[0].revoked_at_epoch.is_some()
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    Ok(())
}

fn create_host_space_structure_with_authority_records_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    authority: NewSpaceAuthorityRecord,
    member: NewSpaceMemberAuthorityRecord,
    device: NewSpaceDeviceAuthorityRecord,
    structure: NewHostSpaceStructureRecord,
    root_folder: NewFileFolderNode,
) -> Result<StoredHostSpaceStructureRecord, StoreError> {
    save_space_authority_record_in_connection(transaction, authority)?;
    save_space_member_authority_record_in_connection(transaction, member)?;
    save_space_device_authority_record_in_connection(transaction, device)?;
    let stored = upsert_host_space_structure_record_in_connection(transaction, structure)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesProjectStructureSqlCreateHostSpaceStructureWithAuthorityRecordsInTransactionCheckClock, prior_cause: None })?;
    transaction.execute(
        "INSERT INTO file_folder_nodes
            (folder_id, space_id, parent_folder_id, created_at_unix_ms, updated_at_unix_ms)
         VALUES (?1, ?2, NULL, ?3, ?3)",
        params![
            root_folder.folder_id,
            root_folder.space_id.as_str(),
            to_i64(now, crate::StoreNumericField::SpacesProjectStructureSqlCreateHostSpaceStructureWithAuthorityRecordsInTransactionWriteNow)?
        ],
    )?;
    Ok(stored)
}

pub(crate) fn upsert_host_space_structure_record_to_connection(
    connection: &mut Connection,
    record: NewHostSpaceStructureRecord,
) -> Result<StoredHostSpaceStructureRecord, StoreError> {
    let transaction = connection.transaction()?;
    let stored = upsert_host_space_structure_record_in_connection(&transaction, record)?;
    ensure_root_folder_for_host_space_in_connection(&transaction, &stored.space_id)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_host_space_structure_record_in_connection(
    connection: &Connection,
    record: NewHostSpaceStructureRecord,
) -> Result<StoredHostSpaceStructureRecord, StoreError> {
    validate_new_host_space_structure_record(&record)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesProjectStructureSqlUpsertHostSpaceStructureRecordInConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO host_space_structure
            (space_id, display_name, color_tone, is_visible, owner_account_subject,
             created_at_unix_ms, updated_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(space_id)
         DO UPDATE SET
            display_name = excluded.display_name,
            color_tone = excluded.color_tone,
            is_visible = excluded.is_visible,
            owner_account_subject = excluded.owner_account_subject,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            record.space_id.as_str(),
            record.display_name,
            record.color_tone,
            bool_to_i64(record.is_visible),
            record.owner_account_subject,
            to_i64(now, crate::StoreNumericField::SpacesProjectStructureSqlUpsertHostSpaceStructureRecordInConnectionWriteNow)?
        ],
    )?;
    let stored = load_host_space_structure_record_query(connection, &record.space_id)?.ok_or({
        StoreError::InvariantViolation(
            crate::StoreInvariantFailure::SpaceStructureMissingAfterWrite,
        )
    })?;
    Ok(stored)
}

pub(crate) fn load_host_space_structure_record_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredHostSpaceStructureRecord>, StoreError> {
    validate_space_id(space_id)?;
    load_host_space_structure_record_query(connection, space_id)
}

pub(crate) fn ensure_root_folder_for_host_space_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    let existing_root_count = connection.query_row(
        "SELECT COUNT(*)
         FROM file_folder_nodes
         WHERE space_id = ?1 AND parent_folder_id IS NULL",
        params![space_id.as_str()],
        |row| row.get::<_, i64>(0),
    )?;
    if existing_root_count > 0 {
        return Ok(());
    }
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesProjectStructureSqlEnsureRootFolderForHostSpaceInConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO file_folder_nodes
            (folder_id, space_id, parent_folder_id, created_at_unix_ms, updated_at_unix_ms)
         VALUES (?1, ?2, NULL, ?3, ?3)",
        params![
            format!("file-root-{space_id}"),
            space_id.as_str(),
            to_i64(now, crate::StoreNumericField::SpacesProjectStructureSqlEnsureRootFolderForHostSpaceInConnectionWriteNow)?
        ],
    )?;
    Ok(())
}

pub(crate) fn list_visible_host_space_structure_records_from_connection(
    connection: &Connection,
) -> Result<Vec<StoredHostSpaceStructureRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT space_id, display_name, color_tone, is_visible, owner_account_subject,
                created_at_unix_ms, updated_at_unix_ms
         FROM host_space_structure
         WHERE is_visible = 1
         ORDER BY created_at_unix_ms ASC, space_id ASC",
    )?;
    let rows = statement.query_map([], host_space_structure_from_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

pub(crate) fn upsert_host_project_structure_record_to_connection(
    connection: &mut Connection,
    record: NewHostProjectStructureRecord,
) -> Result<StoredHostProjectStructureRecord, StoreError> {
    validate_new_host_project_structure_record(&record)?;
    let transaction = connection.transaction()?;
    crate::reject_space_mutation_for_closure(&transaction, &record.space_id)?;
    let stored = upsert_host_project_structure_record_in_connection(&transaction, record)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn upsert_host_project_structure_record_and_sync_outbox_item_to_connection(
    connection: &mut Connection,
    record: NewHostProjectStructureRecord,
    update: NewOpaqueUpdate,
    outbox_item: NewSyncOutboxItem,
) -> Result<
    (
        StoredHostProjectStructureRecord,
        StoredOpaqueUpdate,
        StoredSyncOutboxItem,
    ),
    StoreError,
> {
    validate_new_host_project_structure_record(&record)?;
    validate_new_update(&update)?;
    validate_new_sync_outbox_item(&outbox_item)?;
    validate_update_outbox_locator(&update, &outbox_item)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_structure_update_scope(&transaction, &record.space_id, &update)?;
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    let local_update_sequence =
        actual_head
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SpacesProjectStructureSqlUpsertHostProjectStructureRecordAndSyncOutboxItemToConnectionCheckRange, prior_cause: None })?;
    let stored_project = upsert_host_project_structure_record_in_connection(&transaction, record)?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update,
        local_update_sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    let stored_outbox = insert_sync_outbox_item_for_update_in_transaction(
        &transaction,
        outbox_item,
        stored_update.sequence,
        &stored_update.stream_id,
    )?;
    transaction.commit()?;
    Ok((stored_project, stored_update, stored_outbox))
}

pub(crate) fn upsert_host_space_project_structure_records_and_append_update_to_connection(
    connection: &mut Connection,
    parent_structure: NewHostSpaceStructureRecord,
    child_structure: NewHostProjectStructureRecord,
    update: NewOpaqueUpdate,
) -> Result<
    (
        StoredHostSpaceStructureRecord,
        StoredHostProjectStructureRecord,
        StoredOpaqueUpdate,
    ),
    StoreError,
> {
    validate_new_host_space_structure_record(&parent_structure)?;
    validate_new_host_project_structure_record(&child_structure)?;
    validate_new_update(&update)?;
    if child_structure.space_id != parent_structure.space_id {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_structure_update_scope(&transaction, &parent_structure.space_id, &update)?;
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    let sequence = actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange {
            field:
                crate::StoreNumericField::SpacesProjectStructureSqlUpsertHostSpaceProjectStructureRecordsAndAppendUpdateToConnectionCheckRange, prior_cause: None })?;
    let stored_space =
        upsert_host_space_structure_record_in_connection(&transaction, parent_structure)?;
    ensure_root_folder_for_host_space_in_connection(&transaction, &stored_space.space_id)?;
    let stored_project =
        upsert_host_project_structure_record_in_connection(&transaction, child_structure)?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update,
        sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    transaction.commit()?;
    Ok((stored_space, stored_project, stored_update))
}

pub(crate) fn commit_received_mls_space_project_structure_records_to_connection(
    connection: &mut Connection,
    state: crate::ReceivedMlsApplicationState,
    parent_structure: NewHostSpaceStructureRecord,
    child_structure: NewHostProjectStructureRecord,
    update: NewOpaqueUpdate,
) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
    validate_new_host_space_structure_record(&parent_structure)?;
    validate_new_host_project_structure_record(&child_structure)?;
    validate_new_update(&update)?;
    if child_structure.space_id != parent_structure.space_id
        || update.scope_id != state.expected_epoch.scope_id
        || update.stream_id != state.logical_stream_id
        || state.logical_kind != facets_crypto::EnvelopeKind::Update
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_structure_update_scope(&transaction, &parent_structure.space_id, &update)?;
    if let Some(outcome) =
        crate::prepare_received_mls_application_in_transaction(&transaction, &state)?
    {
        transaction.commit()?;
        return Ok(outcome);
    }
    let actual_head = read_head_sequence(&transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    let sequence = actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesProjectStructureSqlCommitReceivedMlsSpaceProjectStructureRecordsToConnectionCheckRange, prior_cause: None })?;
    let stored_space =
        upsert_host_space_structure_record_in_connection(&transaction, parent_structure)?;
    ensure_root_folder_for_host_space_in_connection(&transaction, &stored_space.space_id)?;
    upsert_host_project_structure_record_in_connection(&transaction, child_structure)?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update,
        sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    crate::finish_received_mls_application_in_transaction(&transaction, &state)?;
    crate::bind_received_mls_application_effect_in_transaction(
        &transaction,
        &state,
        &stored_update,
    )?;
    crate::release_held_surface_bindings_in_transaction(
        &transaction,
        &stored_update.scope_id,
        &state.expected_epoch.stream_id,
        None,
    )?;
    transaction.commit()?;
    Ok(crate::ReceivedMlsApplicationOutcome::Applied)
}

fn validate_structure_update_scope(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    update: &NewOpaqueUpdate,
) -> Result<(), StoreError> {
    if update.scope_id == facets_sync::ScopeId::for_space(space_id) {
        return Ok(());
    }
    let space = crate::load_space_authority_record_from_connection(connection, space_id)?.ok_or(
        StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        },
    )?;
    if space.sync_scope_id != update.scope_id || space.sync_stream_id != update.stream_id {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn upsert_host_project_structure_record_in_connection(
    connection: &Connection,
    record: NewHostProjectStructureRecord,
) -> Result<StoredHostProjectStructureRecord, StoreError> {
    validate_new_host_project_structure_record(&record)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field: crate::StoreNumericField::SpacesProjectStructureSqlUpsertHostProjectStructureRecordInConnectionCheckClock, prior_cause: None })?;
    connection.execute(
        "INSERT INTO host_project_structure
            (project_id, space_id, display_name, is_pinned, is_accessible, visible_order,
             created_at_unix_ms, updated_at_unix_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
         ON CONFLICT(project_id)
         DO UPDATE SET
            space_id = excluded.space_id,
            display_name = excluded.display_name,
            is_pinned = excluded.is_pinned,
            is_accessible = excluded.is_accessible,
            visible_order = excluded.visible_order,
            updated_at_unix_ms = excluded.updated_at_unix_ms",
        params![
            record.project_id,
            record.space_id.as_str(),
            record.display_name,
            bool_to_i64(record.is_pinned),
            bool_to_i64(record.is_accessible),
            to_i64(record.visible_order, crate::StoreNumericField::SpacesProjectStructureSqlUpsertHostProjectStructureRecordInConnectionWriteRecordVisibleOrder)?,
            to_i64(now, crate::StoreNumericField::SpacesProjectStructureSqlUpsertHostProjectStructureRecordInConnectionWriteNow)?
        ],
    )?;
    let stored =
        load_host_project_structure_record_query(connection, &record.project_id)?.ok_or({
            StoreError::InvariantViolation(
                crate::StoreInvariantFailure::ProjectStructureMissingAfterWrite,
            )
        })?;
    Ok(stored)
}

pub(crate) fn delete_unpublished_local_projects_in_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
    scope_id: &facets_sync::ScopeId,
    groups: &[crate::UnpublishedLogicalUpdateGroup],
) -> Result<(), StoreError> {
    validate_space_id(space_id)?;
    crate::validate_scope_id(scope_id)?;
    for group in groups.iter().filter(|group| !group.is_document) {
        for sequence in group.local_update_sequence..=group.local_update_sequence_through {
            connection.execute(
                "DELETE FROM host_project_structure
                 WHERE space_id = ?1
                   AND project_id IN (
                     SELECT CASE
                       WHEN json_valid(CAST(update_bytes AS TEXT))
                         AND json_extract(CAST(update_bytes AS TEXT), '$.schema')
                           = 'facets.space-project-structure.v1'
                         AND json_extract(CAST(update_bytes AS TEXT), '$.kind') = 'upsert-project'
                         AND json_extract(CAST(update_bytes AS TEXT), '$.project.spaceId') = ?1
                       THEN json_extract(CAST(update_bytes AS TEXT), '$.project.projectId')
                     END
                     FROM opaque_updates
                     WHERE scope_id = ?2
                       AND stream_id = ?3
                       AND sequence = ?4
                       AND origin_id = 'host-project-structure'
                   )",
                params![
                    space_id.as_str(),
                    scope_id.as_str(),
                    &group.logical_stream_id,
                    to_i64(sequence, crate::StoreNumericField::SpacesProjectStructureSqlDeleteUnpublishedLocalProjectsInConnectionWriteSequence)?,
                ],
            )?;
        }
    }
    Ok(())
}

pub(crate) fn reapply_own_pending_project_structure_overlay_in_connection(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    space_id: &facets_sync::SpaceId,
    kept_project_ids: &std::collections::BTreeSet<String>,
) -> Result<u64, StoreError> {
    crate::validate_scope_id(scope_id)?;
    validate_space_id(space_id)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesProjectStructureSqlReapplyOwnPendingProjectStructureOverlayInConnectionCheckClock, prior_cause: None })?;
    let pending = connection
        .prepare(
            "SELECT
                json_extract(CAST(local_update.update_bytes AS TEXT), '$.project.projectId'),
                json_extract(CAST(local_update.update_bytes AS TEXT), '$.project.displayName')
             FROM sync_outbox AS outbox
             JOIN opaque_updates AS local_update
               ON local_update.scope_id = outbox.scope_id
              AND local_update.stream_id
                  = COALESCE(outbox.native_logical_stream_id, outbox.stream_id)
              AND local_update.sequence = outbox.local_update_sequence
             WHERE outbox.scope_id = ?1
               AND COALESCE(outbox.native_logical_stream_id, outbox.stream_id) = ?2
               AND outbox.published_relay_sequence IS NULL
               AND local_update.origin_id = 'host-project-structure'
               AND json_valid(CAST(local_update.update_bytes AS TEXT))
               AND json_extract(CAST(local_update.update_bytes AS TEXT), '$.kind')
                   = 'upsert-project'
               AND json_extract(CAST(local_update.update_bytes AS TEXT), '$.project.spaceId')
                   = ?3
             ORDER BY local_update.sequence ASC",
        )?
        .query_map(
            params![scope_id.as_str(), stream_id, space_id.as_str()],
            |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                ))
            },
        )?
        .collect::<Result<Vec<_>, _>>()?;
    let mut reapplied = 0u64;
    for (project_id, display_name) in pending {
        let (Some(project_id), Some(display_name)) = (project_id, display_name) else {
            continue;
        };
        if !kept_project_ids.contains(project_id.as_str()) {
            continue;
        }
        let changed = connection.execute(
            "UPDATE host_project_structure
             SET display_name = ?2,
                 updated_at_unix_ms = ?3
             WHERE project_id = ?1 AND space_id = ?4",
            params![project_id, display_name, to_i64(now, crate::StoreNumericField::SpacesProjectStructureSqlReapplyOwnPendingProjectStructureOverlayInConnectionWriteNow)?, space_id.as_str()],
        )?;
        if changed > 0 {
            reapplied = reapplied.checked_add(1).ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SpacesProjectStructureSqlReapplyOwnPendingProjectStructureOverlayInConnectionCheckReapplied, prior_cause: None })?;
        }
    }
    Ok(reapplied)
}

pub(crate) fn own_project_outbox_state(
    connection: &Connection,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    project_id: &str,
) -> Result<Option<Option<u64>>, StoreError> {
    crate::validate_scope_id(scope_id)?;
    validate_required(crate::StoreValidationField::ProjectId, project_id)?;
    let (count, pending_count, max_published): (i64, i64, Option<i64>) = connection.query_row(
        "SELECT
            COUNT(*),
            COALESCE(SUM(CASE WHEN outbox.published_relay_sequence IS NULL THEN 1 ELSE 0 END), 0),
            MAX(outbox.published_relay_sequence)
         FROM sync_outbox AS outbox
         JOIN opaque_updates AS local_update
           ON local_update.scope_id = outbox.scope_id
          AND local_update.stream_id
              = COALESCE(outbox.native_logical_stream_id, outbox.stream_id)
          AND local_update.sequence = outbox.local_update_sequence
         WHERE outbox.scope_id = ?1
           AND COALESCE(outbox.native_logical_stream_id, outbox.stream_id) = ?2
           AND local_update.origin_id = 'host-project-structure'
           AND json_valid(CAST(local_update.update_bytes AS TEXT))
           AND json_extract(CAST(local_update.update_bytes AS TEXT), '$.kind')
               = 'upsert-project'
           AND json_extract(CAST(local_update.update_bytes AS TEXT), '$.project.projectId')
               = ?3",
        params![scope_id.as_str(), stream_id, project_id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    if count == 0 {
        return Ok(None);
    }
    if pending_count > 0 {
        return Ok(Some(None));
    }
    match max_published {
        Some(sequence) => Ok(Some(Some(from_i64(
            sequence,
            crate::StoreNumericField::SpacesProjectStructureSqlOwnProjectOutboxStateReadSequence,
        )?))),
        None => Ok(Some(None)),
    }
}

pub(crate) fn load_host_project_structure_record_from_connection(
    connection: &Connection,
    project_id: &str,
) -> Result<Option<StoredHostProjectStructureRecord>, StoreError> {
    validate_required(crate::StoreValidationField::ProjectId, project_id)?;
    load_host_project_structure_record_query(connection, project_id)
}

pub(crate) fn list_host_project_structure_records_from_connection(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredHostProjectStructureRecord>, StoreError> {
    validate_space_id(space_id)?;
    let mut projects = list_host_project_structure_records_query(connection, space_id)?;
    projects.retain(|project| project.is_accessible);
    Ok(projects)
}

pub(crate) fn reorder_host_project_structure_records_to_connection(
    connection: &mut Connection,
    space_id: &facets_sync::SpaceId,
    ordered_project_ids: &[String],
) -> Result<Vec<StoredHostProjectStructureRecord>, StoreError> {
    validate_space_id(space_id)?;
    validate_project_id_list(ordered_project_ids)?;
    let now = facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange {
        field:
            crate::StoreNumericField::SpacesProjectStructureSqlReorderHostProjectStructureRecordsToConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction()?;
    crate::reject_space_mutation_for_closure(&transaction, space_id)?;
    let existing = list_host_project_structure_records_from_connection(&transaction, space_id)?;
    validate_complete_reorder(space_id, &existing, ordered_project_ids)?;
    for (visible_order, project_id) in ordered_project_ids.iter().enumerate() {
        transaction.execute(
            "UPDATE host_project_structure
             SET visible_order = ?1,
                 is_pinned = ?2,
                 updated_at_unix_ms = ?3
             WHERE space_id = ?4 AND project_id = ?5",
            params![
                to_i64(u64::try_from(visible_order).map_err(|std::num::TryFromIntError { .. }| StoreError::NumericRange { field: crate::StoreNumericField::SpacesProjectStructureSqlReorderHostProjectStructureRecordsToConnectionCheckVisibleOrder, prior_cause: None })?, crate::StoreNumericField::SpacesProjectStructureSqlReorderHostProjectStructureRecordsToConnectionWriteValue)?,
                bool_to_i64(visible_order == 0),
                to_i64(now, crate::StoreNumericField::SpacesProjectStructureSqlReorderHostProjectStructureRecordsToConnectionWriteNow)?,
                space_id.as_str(),
                project_id
            ],
        )?;
    }
    let reordered = list_host_project_structure_records_from_connection(&transaction, space_id)?;
    transaction.commit()?;
    Ok(reordered)
}

pub fn validate_new_host_space_structure_record(
    record: &NewHostSpaceStructureRecord,
) -> Result<(), StoreError> {
    validate_space_id(&record.space_id)?;
    validate_required(
        crate::StoreValidationField::DisplayName,
        &record.display_name,
    )?;
    validate_required(crate::StoreValidationField::ColorTone, &record.color_tone)?;
    validate_account_subject(&record.owner_account_subject)?;
    Ok(())
}

pub fn validate_new_host_project_structure_record(
    record: &NewHostProjectStructureRecord,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::ProjectId, &record.project_id)?;
    validate_space_id(&record.space_id)?;
    validate_required(
        crate::StoreValidationField::DisplayName,
        &record.display_name,
    )?;
    Ok(())
}

pub(crate) fn validate_host_space_structure_authority_records(
    authority: &NewSpaceAuthorityRecord,
    member: &NewSpaceMemberAuthorityRecord,
    device: &NewSpaceDeviceAuthorityRecord,
    structure: &NewHostSpaceStructureRecord,
) -> Result<(), StoreError> {
    if member.space_id != authority.space_id
        || device.space_id != authority.space_id
        || structure.space_id != authority.space_id
        || device.participant_id != member.participant_id
        || member.account_subject != structure.owner_account_subject
        || device.account_subject != structure.owner_account_subject
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn validate_created_space_space_grant(
    authority: &NewSpaceAuthorityRecord,
    member: &NewSpaceMemberAuthorityRecord,
    device: &NewSpaceDeviceAuthorityRecord,
    grant: &NewSpaceGrantRecord,
) -> Result<(), StoreError> {
    if grant.space_id.as_deref() != Some(authority.space_id.as_str())
        || grant.scope_id != authority.sync_scope_id
        || grant.stream_id != authority.sync_stream_id
        || grant.account_subject != member.account_subject
        || grant.participant_id != member.participant_id
        || grant.space_device_label != device.device_id
        || grant.accepted_epoch != authority.accepted_epoch
        || grant.grant_epoch != authority.accepted_epoch
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    Ok(())
}

pub(crate) fn validate_complete_reorder(
    space_id: &facets_sync::SpaceId,
    existing: &[StoredHostProjectStructureRecord],
    ordered_project_ids: &[String],
) -> Result<(), StoreError> {
    if existing.len() != ordered_project_ids.len() {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::ChildReorderMustIncludeEveryRecord,
        ));
    }
    let existing_ids = existing
        .iter()
        .map(|record| {
            if record.space_id != *space_id {
                return Err(StoreError::Validation(
                    crate::StoreValidationFailure::ForeignChildInReorderSet,
                ));
            }
            Ok(record.project_id.as_str())
        })
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    let mut requested_ids = std::collections::BTreeSet::new();
    for project_id in ordered_project_ids {
        validate_required(crate::StoreValidationField::ProjectId, project_id)?;
        if !requested_ids.insert(project_id.as_str()) {
            return Err(StoreError::Validation(
                crate::StoreValidationFailure::DuplicateChildIdInReorder,
            ));
        }
        if !existing_ids.contains(project_id.as_str()) {
            return Err(StoreError::Validation(
                crate::StoreValidationFailure::UnknownChildIdInReorder,
            ));
        }
    }
    Ok(())
}

pub(crate) fn load_host_space_structure_record_query(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Option<StoredHostSpaceStructureRecord>, StoreError> {
    connection
        .query_row(
            "SELECT space_id, display_name, color_tone, is_visible, owner_account_subject,
                    created_at_unix_ms, updated_at_unix_ms
             FROM host_space_structure
             WHERE space_id = ?1",
            params![space_id.as_str()],
            host_space_structure_from_row,
        )
        .optional()
        .map_err(StoreError::from)
}

fn load_host_project_structure_record_query(
    connection: &Connection,
    project_id: &str,
) -> Result<Option<StoredHostProjectStructureRecord>, StoreError> {
    connection
        .query_row(
            "SELECT project_id, space_id, display_name, is_pinned, is_accessible,
                    visible_order, created_at_unix_ms, updated_at_unix_ms
             FROM host_project_structure
             WHERE project_id = ?1",
            params![project_id],
            host_project_structure_from_row,
        )
        .optional()
        .map_err(StoreError::from)
}

pub(crate) fn list_host_project_structure_records_query(
    connection: &Connection,
    space_id: &facets_sync::SpaceId,
) -> Result<Vec<StoredHostProjectStructureRecord>, StoreError> {
    let mut statement = connection.prepare(
        "SELECT project_id, space_id, display_name, is_pinned, is_accessible,
                visible_order, created_at_unix_ms, updated_at_unix_ms
         FROM host_project_structure
         WHERE space_id = ?1
         ORDER BY visible_order ASC, created_at_unix_ms ASC, project_id ASC",
    )?;
    let rows = statement.query_map(params![space_id.as_str()], host_project_structure_from_row)?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(StoreError::from)
}

fn host_space_structure_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<StoredHostSpaceStructureRecord> {
    Ok(StoredHostSpaceStructureRecord {
        space_id: row.get::<_, String>(0).map(Into::into)?,
        display_name: row.get(1)?,
        color_tone: row.get(2)?,
        is_visible: row.get::<_, i64>(3)? != 0,
        owner_account_subject: row.get(4)?,
        created_at_unix_ms: from_i64(
            row.get(5)?,
            crate::StoreNumericField::SpacesProjectStructureSqlHostSpaceStructureFromRowReadColumn5,
        )
        .map_err(rusqlite::Error::from)?,
        updated_at_unix_ms: from_i64(
            row.get(6)?,
            crate::StoreNumericField::SpacesProjectStructureSqlHostSpaceStructureFromRowReadColumn6,
        )
        .map_err(rusqlite::Error::from)?,
    })
}

fn host_project_structure_from_row(
    row: &rusqlite::Row<'_>,
) -> rusqlite::Result<StoredHostProjectStructureRecord> {
    Ok(StoredHostProjectStructureRecord {
        project_id: row.get(0)?,
        space_id: row.get::<_, String>(1).map(Into::into)?,
        display_name: row.get(2)?,
        is_pinned: row.get::<_, i64>(3)? != 0,
        is_accessible: row.get::<_, i64>(4)? != 0,
        visible_order: from_i64(
            row.get(5)?,
            crate::StoreNumericField::SpacesProjectStructureSqlHostProjectStructureFromRowReadColumn5,
        )
        .map_err(rusqlite::Error::from)?,
        created_at_unix_ms: from_i64(
            row.get(6)?,
            crate::StoreNumericField::SpacesProjectStructureSqlHostProjectStructureFromRowReadColumn6,
        )
        .map_err(rusqlite::Error::from)?,
        updated_at_unix_ms: from_i64(
            row.get(7)?,
            crate::StoreNumericField::SpacesProjectStructureSqlHostProjectStructureFromRowReadColumn7,
        )
        .map_err(rusqlite::Error::from)?,
    })
}

fn validate_project_id_list(project_ids: &[String]) -> Result<(), StoreError> {
    for project_id in project_ids {
        validate_required(crate::StoreValidationField::ProjectId, project_id)?;
    }
    Ok(())
}

fn bool_to_i64(value: bool) -> i64 {
    if value {
        1
    } else {
        0
    }
}
