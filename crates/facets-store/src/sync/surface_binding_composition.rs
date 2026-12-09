use super::surface_binding_sql::{
    upsert_surface_binding_idempotent_in_transaction, validate_surface_binding,
    validate_surface_binding_update_scope, validate_surface_binding_update_stream,
};
use crate::{
    apply_surface_binding_deletion_in_transaction, insert_update_in_transaction,
    read_head_sequence, validate_expected_after_sequence, validate_new_update, NewOpaqueUpdate,
    NewSurfaceBinding, StoreError,
};
use rusqlite::{Connection, TransactionBehavior};

pub(crate) fn commit_received_mls_surface_binding_announcement_to_connection(
    connection: &mut Connection,
    space_id: Option<&facets_sync::SpaceId>,
    state: crate::ReceivedMlsApplicationState,
    source_project_id: &str,
    binding: NewSurfaceBinding,
    update: NewOpaqueUpdate,
) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
    validate_surface_binding(&binding)?;
    validate_new_update(&update)?;
    validate_surface_binding_update_stream(&binding, &update)?;
    if update.scope_id != state.expected_epoch.scope_id
        || update.stream_id != state.logical_stream_id
        || state.logical_kind != facets_crypto::EnvelopeKind::Update
    {
        return Err(StoreError::InvalidKeyingState);
    }

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_surface_binding_update_scope(&transaction, space_id, &binding, &update)?;
    if let Some(outcome) =
        crate::prepare_received_mls_application_in_transaction(&transaction, &state)?
    {
        transaction.commit()?;
        return Ok(outcome);
    }
    if !project_present_in_scope(&transaction, source_project_id, &update.scope_id)? {
        crate::finish_received_mls_application_in_transaction(&transaction, &state)?;
        let native = state
            .native_receive
            .as_ref()
            .ok_or(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            })?;
        crate::hold_native_receive_receipt_for_project_in_transaction(
            &transaction,
            &state.expected_epoch.scope_id,
            &state.expected_epoch.stream_id,
            state.relay_sequence,
            &native.author_device_id,
            &native.body_identity,
            source_project_id,
            &binding,
            &update,
        )?;
        transaction.commit()?;
        return Ok(crate::ReceivedMlsApplicationOutcome::AwaitingDependency(
            crate::ReceiptDependency::Project,
        ));
    }
    let stored_update =
        apply_received_surface_binding_announcement_in_transaction(&transaction, &binding, update)?;
    crate::finish_received_mls_application_in_transaction(&transaction, &state)?;
    crate::bind_received_mls_application_effect_in_transaction(
        &transaction,
        &state,
        &stored_update,
    )?;
    transaction.commit()?;
    Ok(crate::ReceivedMlsApplicationOutcome::Applied)
}

pub(crate) fn commit_received_mls_surface_binding_deletion_to_connection(
    connection: &mut Connection,
    space_id: Option<&facets_sync::SpaceId>,
    state: crate::ReceivedMlsApplicationState,
    binding: NewSurfaceBinding,
    update: NewOpaqueUpdate,
) -> Result<crate::ReceivedMlsApplicationOutcome, StoreError> {
    validate_surface_binding(&binding)?;
    validate_new_update(&update)?;
    validate_surface_binding_update_stream(&binding, &update)?;
    if update.scope_id != state.expected_epoch.scope_id
        || update.stream_id != state.logical_stream_id
        || state.logical_kind != facets_crypto::EnvelopeKind::Update
    {
        return Err(StoreError::InvalidKeyingState);
    }

    let deleted_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSurfaceBindingCompositionCommitReceivedMlsSurfaceBindingDeletionToConnectionCheckClock, prior_cause: None })?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    validate_surface_binding_update_scope(&transaction, space_id, &binding, &update)?;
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
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSurfaceBindingCompositionCommitReceivedMlsSurfaceBindingDeletionToConnectionCheckRange, prior_cause: None })?;
    let stored_update = insert_update_in_transaction(
        &transaction,
        update,
        sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )?;
    apply_surface_binding_deletion_in_transaction(&transaction, &binding, deleted_at_unix_ms)?;
    crate::cancel_held_native_bindings_in_transaction(
        &transaction,
        &binding.scope_id,
        &state.expected_epoch.stream_id,
        &binding.binding_key,
    )?;
    crate::finish_received_mls_application_in_transaction(&transaction, &state)?;
    crate::bind_received_mls_application_effect_in_transaction(
        &transaction,
        &state,
        &stored_update,
    )?;
    transaction.commit()?;
    Ok(crate::ReceivedMlsApplicationOutcome::Applied)
}

fn apply_received_surface_binding_announcement_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    binding: &NewSurfaceBinding,
    update: NewOpaqueUpdate,
) -> Result<crate::StoredOpaqueUpdate, StoreError> {
    let updated_at_unix_ms =
        facets_clock_entropy::positive_unix_time_ms().ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSurfaceBindingCompositionCommitReceivedMlsSurfaceBindingAnnouncementToConnectionCheckClock, prior_cause: None })?;
    upsert_surface_binding_idempotent_in_transaction(
        transaction,
        binding,
        crate::SurfaceBindingProvenance::Received,
        updated_at_unix_ms,
    )?;
    let actual_head = read_head_sequence(transaction, &update.scope_id, &update.stream_id)?;
    validate_expected_after_sequence(actual_head, &update)?;
    let sequence = actual_head
        .unwrap_or(0)
        .checked_add(1)
        .ok_or(StoreError::NumericRange { field: crate::StoreNumericField::SyncSurfaceBindingCompositionCommitReceivedMlsSurfaceBindingAnnouncementToConnectionCheckRange, prior_cause: None })?;
    insert_update_in_transaction(
        transaction,
        update,
        sequence,
        crate::OpaqueUpdateBody::UninterpretedBytes,
    )
}

fn project_present_in_scope(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    scope_id: &facets_sync::ScopeId,
) -> Result<bool, StoreError> {
    Ok(
        crate::load_host_project_structure_record_from_connection(transaction, project_id)?
            .is_some_and(|project| facets_sync::ScopeId::for_space(&project.space_id) == *scope_id),
    )
}

pub(crate) fn release_held_surface_bindings_in_transaction(
    transaction: &rusqlite::Transaction<'_>,
    scope_id: &facets_sync::ScopeId,
    lane_id: &str,
    covered_through: Option<u64>,
) -> Result<(), StoreError> {
    for held in crate::load_held_native_bindings_in_transaction(
        transaction,
        scope_id,
        lane_id,
        covered_through,
    )? {
        if held.covered {
            crate::settle_held_native_binding_in_transaction(
                transaction,
                held.row_id,
                crate::ReceiptSettlement::Applied,
                None,
            )?;
            continue;
        }
        if !project_present_in_scope(transaction, &held.project_id, scope_id)? {
            continue;
        }
        transaction.execute_batch("SAVEPOINT held_surface_binding_release")?;
        match apply_received_surface_binding_announcement_in_transaction(
            transaction,
            &held.binding,
            held.update,
        ) {
            Ok(stored_update) => {
                transaction.execute_batch("RELEASE held_surface_binding_release")?;
                crate::settle_held_native_binding_in_transaction(
                    transaction,
                    held.row_id,
                    crate::ReceiptSettlement::Applied,
                    Some(stored_update.sequence),
                )?;
            }
            Err(error) if release_can_never_pass(&error) => {
                transaction.execute_batch(
                    "ROLLBACK TO held_surface_binding_release; RELEASE held_surface_binding_release",
                )?;
                crate::settle_held_native_binding_in_transaction(
                    transaction,
                    held.row_id,
                    crate::ReceiptSettlement::Refused,
                    None,
                )?;
            }
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

fn release_can_never_pass(error: &StoreError) -> bool {
    match error {
        StoreError::DeletedSurfaceStream
        | StoreError::InvalidEnvelope { .. }
        | StoreError::InvariantViolation { .. }
        | StoreError::InvalidAuthorityState { .. }
        | StoreError::Validation { .. }
        | StoreError::Serialization { .. } => true,
        StoreError::Sqlite(failure, _) => match failure {
            crate::SqliteFailure::Constraint
            | crate::SqliteFailure::TooBig
            | crate::SqliteFailure::ColumnType
            | crate::SqliteFailure::NoRows
            | crate::SqliteFailure::Misuse => true,
            crate::SqliteFailure::DiskFull
            | crate::SqliteFailure::Io
            | crate::SqliteFailure::ReadOnly
            | crate::SqliteFailure::SchemaChanged
            | crate::SqliteFailure::Corrupt
            | crate::SqliteFailure::NotADatabase
            | crate::SqliteFailure::Other => false,
        },
        StoreError::EmptyFileId
        | StoreError::EmptyRevisionId
        | StoreError::EmptyVaultId
        | StoreError::EmptyAccountSubject
        | StoreError::InvalidAccountSubject
        | StoreError::EmptyDeviceBindingId
        | StoreError::EmptyWrapId
        | StoreError::EmptyWrappedRoot
        | StoreError::EmptySpaceId
        | StoreError::EmptyScopeId
        | StoreError::EmptyStreamId
        | StoreError::ScopeIdTooLong
        | StoreError::StreamIdTooLong
        | StoreError::EmptyParticipantId
        | StoreError::EmptyDeviceId
        | StoreError::EmptyUpdate
        | StoreError::SyncPayloadTooLarge
        | StoreError::EmptyClientMutationId
        | StoreError::ClientMutationConflict
        | StoreError::EmptyEncryptionKey
        | StoreError::EncryptionUnavailable { .. }
        | StoreError::InvalidEncryptionKey
        | StoreError::InvalidEnvelopeScopeClosedNotice { .. }
        | StoreError::RetainedPublicationMismatch
        | StoreError::SyncGateFailed { .. }
        | StoreError::SyncLaneWindowExhausted
        | StoreError::SyncSparseReceiptLimitExceeded
        | StoreError::HeadAttestationCoverageExceeded
        | StoreError::JoinerBaselineCoverageInvalid
        | StoreError::InvalidKeyingState
        | StoreError::InvalidKeyingStateCrypto { .. }
        | StoreError::DocumentLaneAuthorityGap { .. }
        | StoreError::RelayHistoryReplaced
        | StoreError::InvalidFileMaterializationState { .. }
        | StoreError::InvalidFileMaterializationStateB2CleanupEnvelope { .. }
        | StoreError::InvalidFileMaterializationStateB2SpaceNamespace { .. }
        | StoreError::InvalidFileAuthorityState
        | StoreError::InvalidSpaceAuthorityState { .. }
        | StoreError::InvalidSpaceAuthorityStateScopeClosedNotice { .. }
        | StoreError::InvalidSpaceMembershipState
        | StoreError::InvalidSpaceRole
        | StoreError::InvalidSpaceBillingState
        | StoreError::InvalidSpaceDeviceState
        | StoreError::InvalidInviteAdmissionState { .. }
        | StoreError::InvalidInviteAdmissionStateCrypto { .. }
        | StoreError::InvalidInviteAdmissionStateDeliveredInviteMaterial { .. }
        | StoreError::InvalidInviteAdmissionStateCrossAccountClaimPackage { .. }
        | StoreError::InvalidTrustPinState
        | StoreError::InvalidClerkKeyHistoryState { .. }
        | StoreError::InvalidLocalAccountState
        | StoreError::LocalAccountBootstrapConflict
        | StoreError::InvalidVaultAuthorityState { .. }
        | StoreError::DeviceRetired { .. }
        | StoreError::SequenceConflict { .. }
        | StoreError::NumericRange { .. }
        | StoreError::SchemaRebaselineRequired
        | StoreError::SchemaMigrationManifestInvalid
        | StoreError::SchemaMigrationHistoryInvalid { .. }
        | StoreError::SchemaMigrationVersionTooNew
        | StoreError::StoreAlreadyExists
        | StoreError::StoreMissing
        | StoreError::StoreUnavailable { .. }
        | StoreError::ProjectOutsideSpace
        | StoreError::Filesystem { .. }
        | StoreError::TimeFormat => false,
    }
}
