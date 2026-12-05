use crate::{
    validate_sync_authority_frontier_state, NewDocumentSyncOutboxItem,
    NewLocalAccountBootstrapRecord, NewOpaqueUpdate, NewSpaceAuthorityRecord,
    NewSpaceDeviceAuthorityRecord, NewSpaceGrantRecord, NewSpaceMemberAuthorityRecord,
    NewSyncAuthorityState, NewSyncKeyingEpoch, NewSyncMlsGroupEpoch, NewSyncOutboxItem,
    NewVaultAccountBinding, NewVaultDeviceBinding, NewVaultMetadata, NewVaultRootWrap,
    NewVaultSessionCheckpoint, RootWrapPublicMetadata, SpaceAuthorityState, SpaceDeviceState,
    SpaceGrantState, SpaceMembershipState, StoreError, SyncStreamAuthorityState, VaultLockState,
};
use facets_crypto::{
    validate_openmls_canonical_group_state, validate_openmls_persisted_epoch,
    validate_sync_scope_id, validate_sync_stream_id, EnvelopeShapeError,
};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) fn required_text_is_invalid(value: &str) -> bool {
    value.trim().is_empty() || value.contains('\0')
}

fn text_contains_null(value: &str) -> bool {
    value.contains('\0')
}

pub(crate) fn validate_text(
    field_name: crate::StoreValidationField,
    value: &str,
) -> Result<(), StoreError> {
    if text_contains_null(value) {
        Err(StoreError::Validation(
            crate::StoreValidationFailure::ContainsNull(field_name),
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn validate_required(
    field_name: crate::StoreValidationField,
    value: &str,
) -> Result<(), StoreError> {
    if value.trim().is_empty() {
        Err(StoreError::Validation(
            crate::StoreValidationFailure::Required(field_name),
        ))
    } else {
        validate_text(field_name, value)
    }
}

pub fn validate_required_client_mutation_id(
    value: &str,
) -> Result<facets_crypto::ClientMutationId, StoreError> {
    let Ok(client_mutation_id) = facets_crypto::ClientMutationId::parse(value) else {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::Required(crate::StoreValidationField::ClientMutationId),
        ));
    };
    Ok(client_mutation_id)
}

pub(crate) fn stream_holds_reconstructable_history(stream_id: &str) -> bool {
    matches!(
        facets_sync::SyncStreamKind::classify(stream_id),
        Some(facets_sync::SyncStreamClassification::Kind(kind)) if kind.holds_reconstructable_history()
    )
}

pub(crate) fn local_native_sync_payload_is_too_large(payload: &[u8]) -> bool {
    payload.len() > facets_sync::MAX_MLS_APPLICATION_PAYLOAD_BYTES
}

pub fn validate_local_native_sync_payload(payload: &[u8]) -> Result<(), StoreError> {
    if local_native_sync_payload_is_too_large(payload) {
        return Err(StoreError::SyncPayloadTooLarge);
    }
    Ok(())
}

pub const SYNC_OUTBOX_PUBLISHING_LEASE_MS: u64 = 30_000;
pub const SPACE_EPOCH_REFRESH_INTERVAL_MS: u64 = 15 * 24 * 60 * 60 * 1000;
const SYNC_OUTBOX_CLAIM_OWNER_ID_MAX_BYTES: usize = 128;

pub(crate) struct DeviceAuthorityGrantView<'a> {
    pub participant_id: &'a str,
    pub account_subject: &'a str,
    pub device_id: &'a str,
    pub device_binding_id: &'a str,
    pub signing_public_key: &'a [u8],
    pub granted_at_epoch: u64,
    pub revoked_at_epoch: Option<u64>,
}

pub(crate) fn validate_device_authority_grant_history<'a>(
    grants: impl IntoIterator<Item = DeviceAuthorityGrantView<'a>>,
) -> Result<(), StoreError> {
    let mut grant_keys = BTreeSet::new();
    let mut device_identities = BTreeMap::new();
    let mut intervals_by_device_id = BTreeMap::<&str, Vec<(u64, Option<u64>)>>::new();
    let mut intervals_by_binding = BTreeMap::<&str, Vec<(u64, Option<u64>)>>::new();
    let mut intervals_by_signing_key = BTreeMap::<&[u8], Vec<(u64, Option<u64>)>>::new();

    for grant in grants {
        if !grant_keys.insert((
            grant.participant_id,
            grant.device_id,
            grant.granted_at_epoch,
        )) {
            return Err(StoreError::InvalidAuthorityState {
                cause: crate::StoreSyncAuthorityCause::DeviceGrantHistoryDuplicateGrant,
            });
        }
        if let Some((account_subject, device_binding_id)) = device_identities.insert(
            grant.device_id,
            (grant.account_subject, grant.device_binding_id),
        ) {
            if account_subject != grant.account_subject {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::DeviceGrantHistoryAccountMismatch,
                });
            }
            if device_binding_id != grant.device_binding_id {
                return Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::DeviceGrantHistoryBindingMismatch,
                });
            }
        }
        intervals_by_device_id
            .entry(grant.device_id)
            .or_default()
            .push((grant.granted_at_epoch, grant.revoked_at_epoch));
        intervals_by_binding
            .entry(grant.device_binding_id)
            .or_default()
            .push((grant.granted_at_epoch, grant.revoked_at_epoch));
        intervals_by_signing_key
            .entry(grant.signing_public_key)
            .or_default()
            .push((grant.granted_at_epoch, grant.revoked_at_epoch));
    }

    if !facets_authority_judge::device_grant_intervals_are_disjoint(intervals_by_device_id.values())
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::DeviceGrantHistoryDeviceIntervalsOverlap,
        });
    }
    if !facets_authority_judge::device_grant_intervals_are_disjoint(intervals_by_binding.values()) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::DeviceGrantHistoryBindingIntervalsOverlap,
        });
    }
    if !facets_authority_judge::device_grant_intervals_are_disjoint(
        intervals_by_signing_key.values(),
    ) {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::DeviceGrantHistorySigningKeyIntervalsOverlap,
        });
    }
    Ok(())
}

#[cfg(test)]
mod device_grant_history_tests {
    use super::*;

    fn grant<'a>(
        participant_id: &'a str,
        account_subject: &'a str,
        device_id: &'a str,
        device_binding_id: &'a str,
        signing_public_key: &'a [u8],
        granted_at_epoch: u64,
        revoked_at_epoch: Option<u64>,
    ) -> DeviceAuthorityGrantView<'a> {
        DeviceAuthorityGrantView {
            participant_id,
            account_subject,
            device_id,
            device_binding_id,
            signing_public_key,
            granted_at_epoch,
            revoked_at_epoch,
        }
    }

    #[test]
    fn device_grant_history_property_matrix() {
        type Case = (
            &'static str,
            [DeviceAuthorityGrantView<'static>; 2],
            Result<(), StoreError>,
        );
        let cases: [Case; 5] = [
            (
                "overlapping device id",
                [
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[1],
                        1,
                        Some(4),
                    ),
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[2],
                        3,
                        None,
                    ),
                ],
                Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::DeviceGrantHistoryDeviceIntervalsOverlap,
                }),
            ),
            (
                "overlapping device binding",
                [
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[1],
                        1,
                        Some(4),
                    ),
                    grant(
                        "member-b",
                        "account-b",
                        "device-b",
                        "binding-a",
                        &[2],
                        3,
                        None,
                    ),
                ],
                Err(StoreError::InvalidAuthorityState {
                    cause:
                        crate::StoreSyncAuthorityCause::DeviceGrantHistoryBindingIntervalsOverlap,
                }),
            ),
            (
                "overlapping signing key",
                [
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[1],
                        1,
                        Some(4),
                    ),
                    grant(
                        "member-b",
                        "account-b",
                        "device-b",
                        "binding-b",
                        &[1],
                        3,
                        None,
                    ),
                ],
                Err(StoreError::InvalidAuthorityState {
                    cause:
                        crate::StoreSyncAuthorityCause::DeviceGrantHistorySigningKeyIntervalsOverlap,
                }),
            ),
            (
                "regrant at revocation boundary",
                [
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[1],
                        1,
                        Some(4),
                    ),
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[2],
                        4,
                        None,
                    ),
                ],
                Ok(()),
            ),
            (
                "duplicate grant tuple",
                [
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[1],
                        1,
                        Some(2),
                    ),
                    grant(
                        "member-a",
                        "account-a",
                        "device-a",
                        "binding-a",
                        &[2],
                        1,
                        None,
                    ),
                ],
                Err(StoreError::InvalidAuthorityState {
                    cause: crate::StoreSyncAuthorityCause::DeviceGrantHistoryDuplicateGrant,
                }),
            ),
        ];

        for (name, grants, expected) in cases {
            assert_eq!(
                validate_device_authority_grant_history(grants),
                expected,
                "{name}"
            );
        }
    }
}

pub(crate) fn validate_new_update(update: &NewOpaqueUpdate) -> Result<(), StoreError> {
    validate_locator(&update.scope_id, &update.stream_id)?;
    if update.update_bytes.is_empty() {
        return Err(StoreError::EmptyUpdate);
    }
    if update
        .origin_id
        .as_deref()
        .is_some_and(required_text_is_invalid)
    {
        return Err(StoreError::InvalidAuthorityState {
            cause: crate::StoreSyncAuthorityCause::Direct,
        });
    }

    Ok(())
}

pub(crate) fn validate_new_sync_outbox_item(item: &NewSyncOutboxItem) -> Result<(), StoreError> {
    let envelope = item.authorship.envelope();
    validate_locator(&envelope.scope_id, &envelope.stream_id)?;
    if envelope.epoch == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if envelope.lane_sequence == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    match &item.authorship {
        crate::SyncOutboxAuthorship::PendingAuthorship(pending) => {
            validate_local_native_sync_payload(pending.pending_payload())?;
            if pending.pending_payload().is_empty()
                || envelope.kind == facets_crypto::EnvelopeKind::Control
                || envelope.protection_profile()
                    != facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage
            {
                return Err(StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                });
            }
        }
        crate::SyncOutboxAuthorship::Authored { envelope } => {
            envelope
                .validate_shape()
                .map_err(|error| StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::NewSyncOutboxShape(error),
                })?;
            let sealed = envelope
                .protected_body
                .openmls_private_message_bytes()
                .ok_or(StoreError::InvalidEnvelope {
                    cause: crate::StoreEnvelopeCause::Direct,
                })?;
            if sealed.len() > facets_sync::MAX_SEALED_BODY_BYTES {
                return Err(StoreError::SyncPayloadTooLarge);
            }
        }
    }

    Ok(())
}

pub(crate) fn validate_new_document_sync_outbox_item(
    item: &NewDocumentSyncOutboxItem,
) -> Result<facets_sync::RelaySignedHeader, StoreError> {
    match (&item.update_part, item.body_kind) {
        (Some(part), facets_crypto::ProjectDocumentBodyKind::UpdatePart)
            if part.part_index > 0 && part.part_index <= part.part_count => {}
        (None, kind) if kind != facets_crypto::ProjectDocumentBodyKind::UpdatePart => {}
        _ => {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })
        }
    }
    validate_locator(&item.envelope.scope_id, &item.envelope.stream_id)?;
    validate_stream_id(&item.logical_document_id)?;
    if item.envelope.epoch == 0 || item.envelope.lane_sequence == 0 {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if !matches!(
        item.envelope.protected_body,
        facets_sync::ProtectedSyncBody::SpaceDocumentEpoch { .. }
    ) {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    if item.envelope.kind == facets_crypto::EnvelopeKind::Control {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    match (item.envelope.kind, item.body_kind) {
        (
            facets_crypto::EnvelopeKind::Update,
            facets_crypto::ProjectDocumentBodyKind::Update
            | facets_crypto::ProjectDocumentBodyKind::UpdatePart,
        ) => {}
        _ => {
            return Err(StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::Direct,
            })
        }
    }
    item.envelope
        .validate_shape()
        .map_err(|error| StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::NewDocumentOutboxShape(error),
        })?;
    let header =
        facets_authority_judge::parse_relay_signed_header(&item.envelope).map_err(|error| {
            StoreError::InvalidEnvelope {
                cause: crate::StoreEnvelopeCause::NewDocumentOutboxHeader(error),
            }
        })?;
    if header.protection_profile != facets_sync::SyncProtectionProfile::SpaceDocumentEpoch
        || header.lane_sequence != item.envelope.lane_sequence
    {
        return Err(StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        });
    }
    validate_device_id(&header.author_device_id)?;
    Ok(header)
}

pub(crate) fn validate_new_sync_keying_epoch(epoch: &NewSyncKeyingEpoch) -> Result<(), StoreError> {
    validate_scope_id(&facets_sync::ScopeId::from(epoch.epoch.scope_id.as_str()))?;
    validate_stream_id(&epoch.epoch.stream_id)?;
    if epoch.created_at_unix_ms == 0 {
        return Err(StoreError::InvalidKeyingState);
    }
    validate_openmls_persisted_epoch(&epoch.epoch).map_err(StoreError::InvalidKeyingStateCrypto)
}

pub(crate) fn validate_new_sync_mls_group_epoch(
    group: &NewSyncMlsGroupEpoch,
) -> Result<(), StoreError> {
    validate_scope_id(&facets_sync::ScopeId::from(group.group.scope_id.as_str()))?;
    if group.created_at_unix_ms == 0 {
        return Err(StoreError::InvalidKeyingState);
    }
    validate_openmls_canonical_group_state(&group.group)
        .map_err(StoreError::InvalidKeyingStateCrypto)
}

pub(crate) fn validate_new_sync_authority_state(
    authority: &NewSyncAuthorityState,
) -> Result<(), StoreError> {
    validate_space_id(&authority.authority.space_id)?;
    validate_locator(
        &authority.authority.scope_id,
        &authority.authority.stream_id,
    )?;
    validate_sync_authority_state(&authority.authority)
}

pub(crate) fn validate_sync_authority_state(
    authority: &SyncStreamAuthorityState,
) -> Result<(), StoreError> {
    validate_sync_authority_frontier_state(authority)
}

pub(crate) fn validate_vault_id(vault_id: &str) -> Result<(), StoreError> {
    validate_vault_id_cause(vault_id).map_err(StoreError::from)
}

fn validate_vault_id_cause(vault_id: &str) -> Result<(), crate::StoreVaultValidationCause> {
    if text_contains_null(vault_id) {
        return Err(crate::StoreVaultValidationCause::VaultIdContainsNull);
    }
    if vault_id.trim().is_empty() {
        return Err(crate::StoreVaultValidationCause::VaultIdEmpty);
    }
    Ok(())
}

pub(crate) fn validate_space_id(space_id: &facets_sync::SpaceId) -> Result<(), StoreError> {
    validate_text(crate::StoreValidationField::SpaceId, space_id)?;
    if space_id.trim().is_empty() {
        return Err(StoreError::EmptySpaceId);
    }
    validate_relay_path_id(crate::StoreValidationField::SpaceId, space_id)
}

fn validate_relay_path_id(
    field_name: crate::StoreValidationField,
    value: &str,
) -> Result<(), StoreError> {
    if facets_crypto::is_valid_relay_path_id(value) {
        Ok(())
    } else {
        Err(StoreError::Validation(
            crate::StoreValidationFailure::Malformed(field_name),
        ))
    }
}

pub(crate) fn validate_stream_id(stream_id: &str) -> Result<(), StoreError> {
    validate_sync_stream_id(stream_id).map_err(store_error_from_stream_shape)
}

pub(crate) fn validate_account_subject(account_subject: &str) -> Result<(), StoreError> {
    validate_account_subject_cause(account_subject).map_err(StoreError::from)
}

fn validate_account_subject_cause(
    account_subject: &str,
) -> Result<(), crate::StoreVaultValidationCause> {
    facets_crypto::validate_account_subject(account_subject)
        .map_err(crate::StoreVaultValidationCause::AccountSubject)
}

pub(crate) fn validate_device_binding_id(device_binding_id: &str) -> Result<(), StoreError> {
    validate_device_binding_id_cause(device_binding_id).map_err(StoreError::from)
}

fn validate_device_binding_id_cause(
    device_binding_id: &str,
) -> Result<(), crate::StoreVaultValidationCause> {
    if text_contains_null(device_binding_id) {
        return Err(crate::StoreVaultValidationCause::DeviceBindingIdContainsNull);
    }
    if device_binding_id.trim().is_empty() {
        return Err(crate::StoreVaultValidationCause::DeviceBindingIdEmpty);
    }
    Ok(())
}

pub(crate) fn validate_participant_id(participant_id: &str) -> Result<(), StoreError> {
    validate_text(crate::StoreValidationField::ParticipantId, participant_id)?;
    if participant_id.trim().is_empty() {
        return Err(StoreError::EmptyParticipantId);
    }

    Ok(())
}

pub(crate) fn validate_device_id(device_id: &str) -> Result<(), StoreError> {
    validate_text(crate::StoreValidationField::DeviceId, device_id)?;
    if device_id.trim().is_empty() {
        return Err(StoreError::EmptyDeviceId);
    }
    validate_relay_path_id(crate::StoreValidationField::DeviceId, device_id)
}

pub(crate) fn validate_new_vault_metadata(
    metadata: &NewVaultMetadata,
) -> Result<(), crate::StoreVaultValidationCause> {
    validate_vault_id_cause(&metadata.vault_id)?;
    if metadata.schema_version == 0 {
        return Err(crate::StoreVaultValidationCause::MetadataSchemaVersionZero);
    }

    Ok(())
}

pub(crate) fn validate_new_vault_account_binding(
    binding: &NewVaultAccountBinding,
) -> Result<(), crate::StoreVaultValidationCause> {
    validate_vault_id_cause(&binding.vault_id)?;
    validate_account_subject_cause(&binding.account_subject)?;
    Ok(())
}

pub(crate) fn validate_new_vault_device_binding(
    binding: &NewVaultDeviceBinding,
) -> Result<(), crate::StoreVaultValidationCause> {
    validate_vault_id_cause(&binding.vault_id)?;
    validate_device_binding_id_cause(&binding.device_binding_id)?;
    Ok(())
}

pub(crate) fn validate_new_vault_root_wrap(wrap: &NewVaultRootWrap) -> Result<(), StoreError> {
    validate_loaded_vault_root_wrap(wrap)?;
    match wrap.provider_kind {
        facets_crypto::VaultProviderKind::Recovery
            if wrap
                .recovery_root_binding_mac
                .as_ref()
                .is_some_and(|binding| {
                    binding.len() == facets_crypto::RECOVERY_ROOT_BINDING_MAC_LEN
                }) => {}
        facets_crypto::VaultProviderKind::Recovery => {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            });
        }
        _ if wrap.recovery_root_binding_mac.is_none() => {}
        _ => {
            return Err(StoreError::InvalidVaultAuthorityState {
                cause: crate::StoreVaultAuthorityCause::Direct,
            })
        }
    }
    Ok(())
}

pub(crate) fn validate_loaded_vault_root_wrap(wrap: &NewVaultRootWrap) -> Result<(), StoreError> {
    validate_vault_id(&wrap.vault_id)?;
    validate_text(crate::StoreValidationField::WrapId, &wrap.wrap_id)?;
    if wrap.wrap_id.trim().is_empty() {
        return Err(StoreError::EmptyWrapId);
    }
    if wrap.root_generation == 0 || required_text_is_invalid(&wrap.public_metadata_json) {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    let public_metadata = RootWrapPublicMetadata::from_json(&wrap.public_metadata_json)?;
    if public_metadata.vault_id != wrap.vault_id {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    if wrap.wrapped_root.expose_bytes().is_empty() {
        return Err(StoreError::EmptyWrappedRoot);
    }

    Ok(())
}

pub(crate) fn validate_new_space_grant_record(
    grant: &NewSpaceGrantRecord,
) -> Result<(), StoreError> {
    validate_vault_id(&grant.vault_id)?;
    let Some(space_id) = grant.space_id.as_ref() else {
        return Err(StoreError::EmptySpaceId);
    };
    validate_space_id(space_id)?;
    validate_locator(&grant.scope_id, &grant.stream_id)?;
    validate_account_subject(&grant.account_subject)?;
    validate_participant_id(&grant.participant_id)?;
    validate_device_id(&grant.space_device_label)?;
    if grant.accepted_epoch == 0 || grant.grant_epoch == 0 {
        return Err(StoreError::InvalidVaultAuthorityState {
            cause: crate::StoreVaultAuthorityCause::Direct,
        });
    }
    match grant.grant_state {
        SpaceGrantState::Active
        | SpaceGrantState::RemovalPending
        | SpaceGrantState::Paused
        | SpaceGrantState::Revoked
        | SpaceGrantState::Denied
        | SpaceGrantState::Unavailable => {}
    }
    Ok(())
}

pub(crate) fn validate_new_space_authority_record(
    record: &NewSpaceAuthorityRecord,
) -> Result<(), StoreError> {
    validate_space_id(&record.space_id)?;
    validate_locator(&record.sync_scope_id, &record.sync_stream_id)?;
    match record.authority_state {
        SpaceAuthorityState::Active
        | SpaceAuthorityState::Paused
        | SpaceAuthorityState::Revoked
        | SpaceAuthorityState::Closed
        | SpaceAuthorityState::Denied
        | SpaceAuthorityState::Unavailable => {}
    }
    if record.current_epoch == 0
        || record.accepted_epoch == 0
        || record.current_epoch < record.accepted_epoch
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    if record
        .last_authority_event_id
        .as_ref()
        .is_some_and(|event_id| required_text_is_invalid(event_id))
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }

    Ok(())
}

pub(crate) fn validate_new_space_member_authority_record(
    record: &NewSpaceMemberAuthorityRecord,
) -> Result<(), StoreError> {
    validate_space_id(&record.space_id)?;
    validate_participant_id(&record.participant_id)?;
    validate_account_subject(&record.account_subject)?;
    if record.granted_at_epoch == 0 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    if record
        .publish_denied_at_epoch
        .is_some_and(|denied_at_epoch| denied_at_epoch < record.granted_at_epoch)
    {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    match record.membership_state {
        SpaceMembershipState::Active => {
            if record.revoked_at_epoch.is_some() {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
        }
        SpaceMembershipState::Revoked => {
            let Some(revoked_at_epoch) = record.revoked_at_epoch else {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            };
            if revoked_at_epoch == 0
                || revoked_at_epoch < record.granted_at_epoch
                || record
                    .publish_denied_at_epoch
                    .is_some_and(|denied_at_epoch| denied_at_epoch > revoked_at_epoch)
            {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
        }
    }
    if !crate::space_member_publish_denial_is_valid(
        record.role,
        record.granted_at_epoch,
        record.publish_denied_at_epoch,
        record.revoked_at_epoch,
    ) {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }

    Ok(())
}

pub(crate) fn validate_new_space_device_authority_record(
    record: &NewSpaceDeviceAuthorityRecord,
) -> Result<(), StoreError> {
    validate_space_id(&record.space_id)?;
    validate_participant_id(&record.participant_id)?;
    validate_device_id(&record.device_id)?;
    validate_account_subject(&record.account_subject)?;
    validate_device_binding_id(&record.device_binding_id)?;
    if record.signing_public_key.is_empty() || record.admitted_at_epoch == 0 {
        return Err(StoreError::InvalidSpaceAuthorityState {
            cause: crate::StoreSpaceAuthorityCause::Direct,
        });
    }
    match record.device_state {
        SpaceDeviceState::Active => {
            if record.revoked_at_epoch.is_some() {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
        }
        SpaceDeviceState::Revoked => {
            let Some(revoked_at_epoch) = record.revoked_at_epoch else {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            };
            if revoked_at_epoch == 0 || revoked_at_epoch < record.admitted_at_epoch {
                return Err(StoreError::InvalidSpaceAuthorityState {
                    cause: crate::StoreSpaceAuthorityCause::Direct,
                });
            }
        }
    }

    Ok(())
}

pub(crate) fn validate_new_vault_session_checkpoint(
    checkpoint: &NewVaultSessionCheckpoint,
) -> Result<(), crate::StoreVaultValidationCause> {
    validate_vault_id_cause(&checkpoint.vault_id)?;
    match checkpoint.lock_state {
        VaultLockState::Locked | VaultLockState::Paused => {}
    }
    if checkpoint
        .last_lock_reason
        .as_ref()
        .is_some_and(|reason| required_text_is_invalid(reason))
    {
        return Err(crate::StoreVaultValidationCause::CheckpointLockReasonInvalid);
    }
    Ok(())
}

pub(crate) fn validate_scope_id(scope_id: &facets_sync::ScopeId) -> Result<(), StoreError> {
    validate_sync_scope_id(scope_id).map_err(store_error_from_scope_shape)
}

pub(crate) fn validate_new_local_account_bootstrap_record(
    record: &NewLocalAccountBootstrapRecord,
) -> Result<(), StoreError> {
    validate_account_subject(&record.facets_account_id)?;
    validate_device_id(&record.device_id)?;
    validate_vault_id(&record.vault_id)?;
    if record
        .profile_first_name
        .as_ref()
        .is_some_and(|value| required_text_is_invalid(value))
        || record
            .profile_last_name
            .as_ref()
            .is_some_and(|value| required_text_is_invalid(value))
        || record
            .profile_email
            .as_ref()
            .is_some_and(|value| required_text_is_invalid(value))
        || record
            .profile_picture_ref
            .as_ref()
            .is_some_and(|value| required_text_is_invalid(value))
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record
        .vault_lineage_id
        .as_ref()
        .is_some_and(|lineage_id| required_text_is_invalid(lineage_id))
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record
        .platform_unlock_key_id
        .as_ref()
        .is_some_and(|fingerprint| required_text_is_invalid(fingerprint))
        || record
            .platform_unlock_public_key
            .as_ref()
            .is_some_and(|commitment| required_text_is_invalid(commitment))
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let has_platform_unlock_key_id = record.platform_unlock_key_id.is_some();
    let has_platform_unlock_public_key = record.platform_unlock_public_key.is_some();
    if has_platform_unlock_key_id != has_platform_unlock_public_key {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record
        .binding_public_key_base64
        .as_ref()
        .is_some_and(|value| required_text_is_invalid(value))
        || record
            .binding_payload_base64
            .as_ref()
            .is_some_and(|value| required_text_is_invalid(value))
        || record
            .binding_signature_base64
            .as_ref()
            .is_some_and(|value| required_text_is_invalid(value))
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    let has_binding_public_key = record.binding_public_key_base64.is_some();
    let has_binding_payload = record.binding_payload_base64.is_some();
    let has_binding_signature = record.binding_signature_base64.is_some();
    let has_binding_created_at = record.binding_created_at_unix_ms.is_some();
    if has_binding_public_key != has_binding_payload
        || has_binding_payload != has_binding_signature
        || has_binding_signature != has_binding_created_at
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record.recovery_phrase_confirmed_at_unix_ms.is_some()
        && record.recovery_phrase_revealed_at_unix_ms.is_none()
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record
        .recovery_phrase_confirmed_at_unix_ms
        .zip(record.recovery_phrase_revealed_at_unix_ms)
        .is_some_and(|(confirmed_at, revealed_at)| confirmed_at < revealed_at)
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record.onboarding_completed_at_unix_ms.is_some()
        && record.recovery_phrase_confirmed_at_unix_ms.is_none()
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record
        .onboarding_completed_at_unix_ms
        .zip(record.recovery_phrase_confirmed_at_unix_ms)
        .is_some_and(|(completed_at, confirmed_at)| completed_at < confirmed_at)
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if record.joined_existing_account()
        && (record.onboarding_completed_at_unix_ms.is_none()
            || record.binding_created_at_unix_ms.is_none())
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    if [
        record.account_recovery_completed_at_unix_ms,
        record.device_transfer_completed_at_unix_ms,
        record.device_link_completed_at_unix_ms,
    ]
    .iter()
    .flatten()
    .count()
        > 1
    {
        return Err(StoreError::InvalidLocalAccountState);
    }
    Ok(())
}

pub(crate) fn validate_locator(
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<(), StoreError> {
    validate_scope_id(scope_id)?;
    validate_stream_id(stream_id)
}

fn store_error_from_scope_shape(error: EnvelopeShapeError) -> StoreError {
    match error {
        EnvelopeShapeError::EmptyScopeId => StoreError::EmptyScopeId,
        EnvelopeShapeError::ScopeIdTooLong => StoreError::ScopeIdTooLong,
        _ => StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        },
    }
}

fn store_error_from_stream_shape(error: EnvelopeShapeError) -> StoreError {
    match error {
        EnvelopeShapeError::EmptyStreamId => StoreError::EmptyStreamId,
        EnvelopeShapeError::StreamIdTooLong => StoreError::StreamIdTooLong,
        _ => StoreError::InvalidEnvelope {
            cause: crate::StoreEnvelopeCause::Direct,
        },
    }
}

pub(crate) fn validate_sync_outbox_claim_owner_id(claim_owner_id: &str) -> Result<(), StoreError> {
    if claim_owner_id.trim().is_empty()
        || claim_owner_id.len() > SYNC_OUTBOX_CLAIM_OWNER_ID_MAX_BYTES
        || !claim_owner_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
    {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::InvalidSyncOutboxClaimOwnerId,
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LocalBootstrapState;

    fn valid_local_account_bootstrap_record() -> NewLocalAccountBootstrapRecord {
        NewLocalAccountBootstrapRecord {
            facets_account_id: "account-a".to_string(),
            device_id: "device-a".to_string(),
            vault_id: "vault-a".to_string(),
            bootstrap_state: LocalBootstrapState::BootstrapComplete,
            profile_first_name: Some("Local".to_string()),
            profile_last_name: Some("Builder".to_string()),
            profile_email: Some("local@example.com".to_string()),
            profile_picture_ref: None,
            vault_lineage_id: Some("lineage-a".to_string()),
            platform_unlock_key_id: Some("credential-a".to_string()),
            platform_unlock_public_key: Some("seed-commitment".to_string()),
            binding_public_key_base64: Some("public-key".to_string()),
            binding_payload_base64: Some("payload".to_string()),
            binding_signature_base64: Some("signature".to_string()),
            binding_created_at_unix_ms: Some(10),
            recovery_phrase_revealed_at_unix_ms: Some(11),
            recovery_phrase_confirmed_at_unix_ms: Some(12),
            onboarding_completed_at_unix_ms: Some(13),
            account_recovery_completed_at_unix_ms: None,
            device_transfer_completed_at_unix_ms: None,
            device_link_completed_at_unix_ms: None,
            first_run_step: None,
        }
    }

    #[test]
    fn local_account_bootstrap_validation_property_matrix() {
        type Mutate = fn(&mut NewLocalAccountBootstrapRecord);
        let mut recovered = valid_local_account_bootstrap_record();
        recovered.account_recovery_completed_at_unix_ms = Some(14);
        assert_eq!(
            validate_new_local_account_bootstrap_record(&recovered),
            Ok(())
        );

        let cases: [(&str, Mutate); 8] = [
            ("confirmation before reveal", |record| {
                record.recovery_phrase_revealed_at_unix_ms = None
            }),
            ("onboarding before confirmation", |record| {
                record.recovery_phrase_confirmed_at_unix_ms = Some(15);
                record.onboarding_completed_at_unix_ms = Some(14);
            }),
            ("blank profile picture", |record| {
                record.profile_picture_ref = Some("   ".to_string())
            }),
            ("blank unlock public key", |record| {
                record.platform_unlock_public_key = Some("   ".to_string())
            }),
            ("missing unlock public key", |record| {
                record.platform_unlock_public_key = None
            }),
            ("missing unlock key id", |record| {
                record.platform_unlock_key_id = None
            }),
            ("recovery completion without onboarding", |record| {
                record.onboarding_completed_at_unix_ms = None;
                record.account_recovery_completed_at_unix_ms = Some(14);
            }),
            ("recovery completion without account binding", |record| {
                record.binding_public_key_base64 = None;
                record.binding_payload_base64 = None;
                record.binding_signature_base64 = None;
                record.binding_created_at_unix_ms = None;
                record.account_recovery_completed_at_unix_ms = Some(14);
            }),
        ];

        for (name, mutate) in cases {
            let mut record = valid_local_account_bootstrap_record();
            mutate(&mut record);
            assert_eq!(
                validate_new_local_account_bootstrap_record(&record),
                Err(StoreError::InvalidLocalAccountState),
                "{name}"
            );
        }
    }
}
