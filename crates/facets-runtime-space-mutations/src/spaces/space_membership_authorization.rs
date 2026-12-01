use super::space_membership_transition::MembershipLifecycle;

mod received_commit_authorization {
    use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
    use facets_crypto::{OpenMlsAuthenticatedSpaceClosure, OpenMlsRemovalProposal};
    use facets_store::{
        SpaceAuthorityState, SpaceDeviceState, SpaceMembershipState, SpaceRole,
        StoredSpaceCapabilitySnapshot, StoredSpaceMemberAuthorityRecord, StoredSyncAuthorityState,
        SyncDeviceAuthority, SyncDeviceState, SyncMemberState,
    };

    use super::MembershipLifecycle;

    pub use facets_runtime_foundation::ReceivedCommitAuthorizationError;

    impl<'a, H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'a, H> {
        pub fn lifecycle_authorize_received_openmls_removals(
            runtime: &Self,
            scope_id: &facets_sync::ScopeId,
            stream_id: &str,
            parent_epoch: u64,
            removals: &[OpenMlsRemovalProposal],
            closure: Option<&OpenMlsAuthenticatedSpaceClosure>,
        ) -> Result<(), ReceivedCommitAuthorizationError> {
            if removals.is_empty() && closure.is_none() {
                return Ok(());
            }

            let (sync_authority, space_snapshot) = {
                let mut store = runtime
                    .store
                    .main_store_handle_lock_or_record_unavailable(runtime.diagnostics)
                    .map_err(ReceivedCommitAuthorizationError::Store)?;
                let sync_authority = store
                    .load_sync_authority_state(scope_id, stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                    .map_err(ReceivedCommitAuthorizationError::Store)?
                    .ok_or(ReceivedCommitAuthorizationError::Denied)?;
                let space_snapshot = store
                    .load_space_capability_snapshot_by_sync(scope_id, stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { runtime.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { runtime.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                    .map_err(ReceivedCommitAuthorizationError::Store)?
                    .ok_or(ReceivedCommitAuthorizationError::Denied)?;
                (sync_authority, space_snapshot)
            };

            validate_parent_authority(
                &sync_authority,
                &space_snapshot,
                scope_id,
                stream_id,
                parent_epoch,
            )?;

            if let Some(closure) = closure {
                return authorize_received_space_closure(
                    &sync_authority,
                    &space_snapshot,
                    parent_epoch,
                    removals,
                    closure,
                )
                .map_err(|error| match error {
                    ReceivedCommitAuthorizationError::Store(error) => {
                        ReceivedCommitAuthorizationError::Store(error)
                    }
                    _ => ReceivedCommitAuthorizationError::ClosureDenied,
                });
            }

            for removal in removals {
                let sender_device = unique_active_sync_device_for_key(
                    &sync_authority,
                    &removal.sender_mls_signature_key,
                    parent_epoch,
                )?;
                let removed_device = unique_active_sync_device_for_key(
                    &sync_authority,
                    &removal.removed_mls_signature_key,
                    parent_epoch,
                )?;
                require_matching_space_device(
                    &space_snapshot,
                    sender_device,
                    &removal.sender_mls_signature_key,
                    parent_epoch,
                )?;
                require_matching_space_device(
                    &space_snapshot,
                    removed_device,
                    &removal.removed_mls_signature_key,
                    parent_epoch,
                )?;
                if sender_device.participant_id == removed_device.participant_id
                    && sender_device.device_id != removed_device.device_id
                {
                    continue;
                }
                let sender_member = unique_member(&space_snapshot, &sender_device.participant_id)?;
                let removed_member =
                    unique_member(&space_snapshot, &removed_device.participant_id)?;
                if !MembershipLifecycle::resolve_member_access(
                    sender_member,
                    removed_member,
                    parent_epoch,
                )
                .can_remove
                {
                    return Err(ReceivedCommitAuthorizationError::Denied);
                }
            }

            Ok(())
        }
    }

    fn authorize_received_space_closure(
        sync: &StoredSyncAuthorityState,
        snapshot: &StoredSpaceCapabilitySnapshot,
        parent_epoch: u64,
        removals: &[OpenMlsRemovalProposal],
        closure: &OpenMlsAuthenticatedSpaceClosure,
    ) -> Result<(), ReceivedCommitAuthorizationError> {
        if snapshot.authority.authority_state != SpaceAuthorityState::Active
            || closure.parent_epoch != parent_epoch
            || closure.marker.space_id() != snapshot.authority.space_id
            || closure.marker.scope_id() != snapshot.authority.sync_scope_id
            || parent_epoch.checked_add(1) != Some(closure.marker.closed_at_epoch())
        {
            return Err(ReceivedCommitAuthorizationError::Denied);
        }
        let committer = unique_active_sync_device_for_key(
            sync,
            &closure.committer_mls_signature_key,
            parent_epoch,
        )?;
        let owner = unique_member(snapshot, &committer.participant_id)?;
        if owner.role != SpaceRole::Owner
            || owner.membership_state != SpaceMembershipState::Active
            || !MembershipLifecycle::epoch_is_active(
                owner.granted_at_epoch,
                owner.revoked_at_epoch,
                parent_epoch,
            )
        {
            return Err(ReceivedCommitAuthorizationError::Denied);
        }
        let mut devices = vec![committer];
        for removal in removals {
            if removal.sender_mls_signature_key != closure.committer_mls_signature_key {
                return Err(ReceivedCommitAuthorizationError::Denied);
            }
            devices.push(unique_active_sync_device_for_key(
                sync,
                &removal.removed_mls_signature_key,
                parent_epoch,
            )?);
        }
        for device in devices {
            let key = device.signing_public_key.as_slice();
            require_matching_space_device(snapshot, device, key, parent_epoch)?;
            let member = unique_member(snapshot, &device.participant_id)?;
            let mut participants = sync.authority.participants.iter().filter(|participant| {
                participant.participant_id == device.participant_id
                    && participant.account_subject == member.account_subject
                    && participant.member_state == SyncMemberState::Active
                    && MembershipLifecycle::epoch_is_active(
                        participant.granted_at_epoch,
                        participant.removed_at_epoch,
                        parent_epoch,
                    )
            });
            if participants.next().is_none()
                || participants.next().is_some()
                || member.membership_state != SpaceMembershipState::Active
                || !MembershipLifecycle::epoch_is_active(
                    member.granted_at_epoch,
                    member.revoked_at_epoch,
                    parent_epoch,
                )
                || !snapshot.devices.iter().any(|canonical| {
                    canonical.device_id == device.device_id
                        && canonical.participant_id == member.participant_id
                        && canonical.account_subject == member.account_subject
                        && canonical.signing_public_key == key
                })
            {
                return Err(ReceivedCommitAuthorizationError::Denied);
            }
        }
        Ok(())
    }

    fn validate_parent_authority(
        sync_authority: &StoredSyncAuthorityState,
        space_snapshot: &StoredSpaceCapabilitySnapshot,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        parent_epoch: u64,
    ) -> Result<(), ReceivedCommitAuthorizationError> {
        let sync = &sync_authority.authority;
        let space = &space_snapshot.authority;
        if sync.scope_id != *scope_id
            || sync.stream_id != stream_id
            || sync.space_id != space.space_id
            || space.sync_scope_id != *scope_id
            || space.sync_stream_id != stream_id
            || sync.accepted_epoch != parent_epoch
            || space.accepted_epoch != parent_epoch
            || space.current_epoch != parent_epoch
        {
            return Err(ReceivedCommitAuthorizationError::Denied);
        }
        Ok(())
    }

    fn unique_active_sync_device_for_key<'a>(
        authority: &'a StoredSyncAuthorityState,
        signing_public_key: &[u8],
        parent_epoch: u64,
    ) -> Result<&'a SyncDeviceAuthority, ReceivedCommitAuthorizationError> {
        let mut matches = authority.authority.devices.iter().filter(|device| {
            device.signing_public_key == signing_public_key
                && device.device_state == SyncDeviceState::Active
                && MembershipLifecycle::epoch_is_active(
                    device.granted_at_epoch,
                    device.revoked_at_epoch,
                    parent_epoch,
                )
        });
        let device = matches
            .next()
            .ok_or(ReceivedCommitAuthorizationError::Denied)?;
        if matches.next().is_some() {
            return Err(ReceivedCommitAuthorizationError::Denied);
        }
        Ok(device)
    }

    fn require_matching_space_device(
        snapshot: &StoredSpaceCapabilitySnapshot,
        sync_device: &SyncDeviceAuthority,
        signing_public_key: &[u8],
        parent_epoch: u64,
    ) -> Result<(), ReceivedCommitAuthorizationError> {
        let mut matches = snapshot.devices.iter().filter(|device| {
            device.device_id == sync_device.device_id
                && device.device_binding_id == sync_device.device_binding_id
                && device.participant_id == sync_device.participant_id
                && device.signing_public_key == signing_public_key
                && device.device_state == SpaceDeviceState::Active
                && MembershipLifecycle::epoch_is_active(
                    device.admitted_at_epoch,
                    device.revoked_at_epoch,
                    parent_epoch,
                )
        });
        if matches.next().is_none() || matches.next().is_some() {
            return Err(ReceivedCommitAuthorizationError::Denied);
        }
        Ok(())
    }

    fn unique_member<'a>(
        snapshot: &'a StoredSpaceCapabilitySnapshot,
        participant_id: &str,
    ) -> Result<&'a StoredSpaceMemberAuthorityRecord, ReceivedCommitAuthorizationError> {
        let mut matches = snapshot
            .members
            .iter()
            .filter(|member| member.participant_id == participant_id);
        let member = matches
            .next()
            .ok_or(ReceivedCommitAuthorizationError::Denied)?;
        if matches.next().is_some() {
            return Err(ReceivedCommitAuthorizationError::Denied);
        }
        Ok(member)
    }
}

pub use received_commit_authorization::ReceivedCommitAuthorizationError;
