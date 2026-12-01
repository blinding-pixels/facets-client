use facets_crypto::{
    load_openmls_group_from_canonical_state, OpenMlsCanonicalGroupState, OpenMlsExporterSecret,
    OpenMlsPersistedEpoch,
};
use rusqlite::{Connection, Transaction, TransactionBehavior};

use crate::{
    canonical_frontier_metadata_v1, compute_authority_frontier_id_v1,
    load_space_grant_record_from_connection, load_sync_authority_state_from_transaction,
    load_sync_keying_epoch_from_transaction, load_sync_mls_group_epoch_from_transaction,
    save_space_grant_record_in_transaction, save_sync_keying_epoch_and_authority_in_transaction,
    validate_account_subject, validate_scope_id, validate_space_id, validate_stream_id,
    validate_vault_id, NewDerivedSyncStreamEnrollment, NewSpaceGrantRecord, NewSyncAuthorityState,
    NewSyncKeyingEpoch, SpaceGrantState, StoreError, StoredDerivedSyncStreamEnrollment,
    StoredSpaceGrantRecord, StoredSyncAuthorityState, StoredSyncKeyingEpoch,
    StoredSyncMlsGroupEpoch, SyncDeviceState, SyncStreamAuthorityState,
};

pub(crate) fn enroll_derived_sync_stream_to_connection(
    connection: &mut Connection,
    enrollment: NewDerivedSyncStreamEnrollment,
) -> Result<StoredDerivedSyncStreamEnrollment, StoreError> {
    validate_derived_sync_stream_enrollment(&enrollment)?;
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let stored = enroll_derived_sync_stream_in_transaction(&transaction, enrollment)?;
    transaction.commit()?;
    Ok(stored)
}

pub(crate) fn enroll_derived_sync_stream_in_transaction(
    transaction: &Transaction<'_>,
    enrollment: NewDerivedSyncStreamEnrollment,
) -> Result<StoredDerivedSyncStreamEnrollment, StoreError> {
    validate_derived_sync_stream_enrollment(&enrollment)?;

    let structure_grant = load_space_grant_record_from_connection(
        transaction,
        &enrollment.vault_id,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        &enrollment.structure_stream_id,
    )?
    .ok_or(StoreError::InvalidVaultAuthorityState {
        cause: crate::StoreVaultAuthorityCause::Direct,
    })?;
    validate_structure_grant_for_derived_enrollment(&enrollment, &structure_grant)?;

    let structure_authority = load_sync_authority_state_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        &enrollment.structure_stream_id,
    )?
    .ok_or(StoreError::InvalidAuthorityState {
        cause: crate::StoreSyncAuthorityCause::Direct,
    })?;
    validate_structure_authority_for_derived_enrollment(
        &enrollment,
        &structure_grant,
        &structure_authority,
    )?;

    let structure_keying = load_sync_keying_epoch_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        &enrollment.structure_stream_id,
        structure_grant.accepted_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;
    let canonical_group = load_sync_mls_group_epoch_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        structure_grant.accepted_epoch,
    )?
    .ok_or(StoreError::InvalidKeyingState)?;

    let rows = derived_sync_stream_rows(
        &enrollment,
        &structure_grant,
        &structure_authority,
        &structure_keying,
        &canonical_group,
    )?;
    validate_idempotent_derived_stream_reenrollment_authority(transaction, &enrollment, &rows)?;
    validate_existing_derived_enrollment_rows(transaction, &enrollment, &rows)?;

    let space_grant = save_space_grant_record_in_transaction(transaction, rows.grant)?;
    let (keying_epoch, authority) = save_sync_keying_epoch_and_authority_in_transaction(
        transaction,
        rows.keying,
        rows.authority,
    )?;

    Ok(StoredDerivedSyncStreamEnrollment {
        space_grant,
        authority,
        keying_epoch,
    })
}

fn validate_idempotent_derived_stream_reenrollment_authority(
    transaction: &Transaction<'_>,
    enrollment: &NewDerivedSyncStreamEnrollment,
    rows: &DerivedSyncStreamRows,
) -> Result<(), StoreError> {
    let Some(existing) = load_sync_authority_state_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        &enrollment.derived_stream_id,
    )?
    else {
        return Ok(());
    };

    if existing.authority != rows.authority.authority {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    Ok(())
}

pub(crate) struct DerivedSyncStreamRows {
    pub(crate) grant: NewSpaceGrantRecord,
    pub(crate) authority: NewSyncAuthorityState,
    pub(crate) keying: NewSyncKeyingEpoch,
}

pub(crate) fn derived_sync_stream_rows(
    enrollment: &NewDerivedSyncStreamEnrollment,
    structure_grant: &StoredSpaceGrantRecord,
    structure_authority: &StoredSyncAuthorityState,
    structure_keying: &StoredSyncKeyingEpoch,
    canonical_group: &StoredSyncMlsGroupEpoch,
) -> Result<DerivedSyncStreamRows, StoreError> {
    validate_derived_sync_stream_enrollment(enrollment)?;
    validate_structure_grant_for_derived_enrollment(enrollment, structure_grant)?;
    validate_structure_authority_for_derived_enrollment(
        enrollment,
        structure_grant,
        structure_authority,
    )?;

    let grant = NewSpaceGrantRecord {
        vault_id: enrollment.vault_id.clone(),
        space_id: Some(enrollment.space_id.clone()),
        scope_id: enrollment.structure_scope_id.clone(),
        stream_id: enrollment.derived_stream_id.clone(),
        account_subject: enrollment.account_subject.clone(),
        participant_id: structure_grant.participant_id.clone(),
        space_device_label: structure_grant.space_device_label.clone(),
        local_device_id: structure_grant.local_device_id.clone(),
        accepted_epoch: structure_grant.accepted_epoch,
        grant_epoch: structure_grant.grant_epoch,
        grant_state: SpaceGrantState::Active,
    };

    let authority = NewSyncAuthorityState {
        authority: mirrored_derived_authority(
            &structure_authority.authority,
            &enrollment.derived_stream_id,
        )?,
    };
    let keying = NewSyncKeyingEpoch {
        epoch: mirrored_derived_keying_epoch(
            &structure_keying.epoch,
            &canonical_group.group,
            &enrollment.derived_stream_id,
        )?,
        created_at_unix_ms: structure_keying.created_at_unix_ms,
    };

    Ok(DerivedSyncStreamRows {
        grant,
        authority,
        keying,
    })
}

pub(crate) fn validate_derived_sync_stream_enrollment(
    enrollment: &NewDerivedSyncStreamEnrollment,
) -> Result<(), StoreError> {
    validate_vault_id(&enrollment.vault_id)?;
    validate_account_subject(&enrollment.account_subject)?;
    validate_space_id(&enrollment.space_id)?;
    validate_scope_id(&facets_sync::ScopeId::from(
        enrollment.structure_scope_id.as_str(),
    ))?;
    validate_stream_id(&enrollment.structure_stream_id)?;
    validate_stream_id(&enrollment.derived_stream_id)?;
    if enrollment.derived_stream_id == enrollment.structure_stream_id {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_structure_grant_for_derived_enrollment(
    enrollment: &NewDerivedSyncStreamEnrollment,
    structure_grant: &StoredSpaceGrantRecord,
) -> Result<(), StoreError> {
    if structure_grant.vault_id != enrollment.vault_id
        || structure_grant.space_id.as_deref() != Some(&enrollment.space_id)
        || structure_grant.scope_id != enrollment.structure_scope_id
        || structure_grant.stream_id != enrollment.structure_stream_id
        || structure_grant.account_subject != enrollment.account_subject
        || structure_grant.grant_state != SpaceGrantState::Active
        || structure_grant.accepted_epoch == 0
    {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn validate_structure_authority_for_derived_enrollment(
    enrollment: &NewDerivedSyncStreamEnrollment,
    structure_grant: &StoredSpaceGrantRecord,
    structure_authority: &StoredSyncAuthorityState,
) -> Result<(), StoreError> {
    let authority = &structure_authority.authority;
    if authority.space_id != enrollment.space_id
        || authority.scope_id != enrollment.structure_scope_id
        || authority.stream_id != enrollment.structure_stream_id
        || authority.accepted_epoch != structure_grant.accepted_epoch
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    if !grant_holder_active_for_structure_authority(structure_grant, authority) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }
    Ok(())
}

fn grant_holder_active_for_structure_authority(
    grant: &StoredSpaceGrantRecord,
    authority: &SyncStreamAuthorityState,
) -> bool {
    let participant_active = authority.participants.iter().any(|participant| {
        participant.participant_id == grant.participant_id
            && participant.account_subject == grant.account_subject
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

fn validate_existing_derived_enrollment_rows(
    transaction: &Transaction<'_>,
    enrollment: &NewDerivedSyncStreamEnrollment,
    rows: &DerivedSyncStreamRows,
) -> Result<(), StoreError> {
    if let Some(existing) = load_space_grant_record_from_connection(
        transaction,
        &enrollment.vault_id,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        &enrollment.derived_stream_id,
    )? {
        if !space_grant_matches_new(&existing, &rows.grant) {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
    }

    if let Some(existing) = load_sync_authority_state_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        &enrollment.derived_stream_id,
    )? {
        if existing.authority != rows.authority.authority {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::Direct,
            });
        }
    }

    if let Some(existing) = load_sync_keying_epoch_from_transaction(
        transaction,
        &facets_sync::ScopeId::from(enrollment.structure_scope_id.as_str()),
        &enrollment.derived_stream_id,
        rows.keying.epoch.epoch,
    )? {
        if existing.epoch != rows.keying.epoch {
            return Err(StoreError::InvalidKeyingState);
        }
    }

    Ok(())
}

pub(crate) fn space_grant_matches_new(
    existing: &StoredSpaceGrantRecord,
    expected: &NewSpaceGrantRecord,
) -> bool {
    existing.vault_id == expected.vault_id
        && existing.space_id == expected.space_id
        && existing.scope_id == expected.scope_id
        && existing.stream_id == expected.stream_id
        && existing.account_subject == expected.account_subject
        && existing.participant_id == expected.participant_id
        && existing.space_device_label == expected.space_device_label
        && existing.accepted_epoch == expected.accepted_epoch
        && existing.grant_epoch == expected.grant_epoch
        && existing.grant_state == expected.grant_state
}

fn mirrored_derived_authority(
    structure_authority: &SyncStreamAuthorityState,
    derived_stream_id: &str,
) -> Result<SyncStreamAuthorityState, StoreError> {
    let mut authority = structure_authority.clone();
    authority.stream_id = derived_stream_id.to_string();
    authority.authority_frontier_id = compute_authority_frontier_id_v1(
        &canonical_frontier_metadata_v1(&authority, authority.accepted_epoch)?,
    )?;
    Ok(authority)
}

pub(crate) fn rotated_derived_authority(
    structure_authority: &SyncStreamAuthorityState,
    previous_derived_authority: &SyncStreamAuthorityState,
) -> Result<SyncStreamAuthorityState, StoreError> {
    if previous_derived_authority.space_id != structure_authority.space_id
        || previous_derived_authority.scope_id != structure_authority.scope_id
        || previous_derived_authority.stream_id == structure_authority.stream_id
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    let mut authority = structure_authority.clone();
    authority.stream_id = previous_derived_authority.stream_id.clone();
    authority.authority_frontier_id = compute_authority_frontier_id_v1(
        &canonical_frontier_metadata_v1(&authority, authority.accepted_epoch)?,
    )?;
    Ok(authority)
}

pub(crate) fn mirrored_derived_keying_epoch(
    structure_epoch: &OpenMlsPersistedEpoch,
    canonical_group: &OpenMlsCanonicalGroupState,
    derived_stream_id: &str,
) -> Result<OpenMlsPersistedEpoch, StoreError> {
    if canonical_group.scope_id != structure_epoch.scope_id
        || canonical_group.epoch != structure_epoch.epoch
        || *canonical_group.serialized_group_state != *structure_epoch.serialized_group_state
    {
        return Err(StoreError::InvalidKeyingState);
    }
    let reloaded = load_openmls_group_from_canonical_state(canonical_group)
        .map_err(StoreError::InvalidKeyingStateCrypto)?;
    let exporter_secret = reloaded
        .exporter_secret_for_stream(derived_stream_id)
        .map_err(StoreError::InvalidKeyingStateCrypto)?;
    Ok(OpenMlsPersistedEpoch {
        scope_id: structure_epoch.scope_id.clone(),
        stream_id: derived_stream_id.to_string(),
        epoch: structure_epoch.epoch,
        serialized_group_state: canonical_group.serialized_group_state.clone(),
        exporter_secret: OpenMlsExporterSecret::from_bytes(exporter_secret)
            .map_err(StoreError::InvalidKeyingStateCrypto)?,
    })
}
