use super::{status::map_store_failure, SecurityEngine, SecurityFailure};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::LocalStoreHandle;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_store::{
    canonical_frontier_metadata_v1, compute_authority_frontier_id_v1, SpaceAuthorityState,
    SpaceDeviceState, StoredSpaceCapabilitySnapshot, SyncDeviceAuthority, SyncParticipantAuthority,
    SyncStreamAuthorityState, SPACE_DOCUMENT_LANE_STREAM_PREFIX,
};

impl SecurityEngine {
    fn validate_space_capability_for_grant_entitlement(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<StoredSpaceCapabilitySnapshot, SecurityFailure> {
        let context = self.current_context()?;
        if context.account_subject != binding.account_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::AccountMismatch,
            ));
        }
        let mut store = store.main_store_handle_lock().map_err(|error| {
            self.record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        self.validate_space_capability_snapshot_for_grant_entitlement(
            store.as_mut(),
            binding,
            grant,
            &context.device_binding_id,
            entitlement,
        )
        .map_err(SpaceCapabilitySnapshotRefusal::into_security_failure)
    }

    pub fn validate_projected_sync_authority(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
        authority: &facets_sync::SyncAuthorityState,
    ) -> Result<(), SecurityFailure> {
        self.validate_projected_sync_authority_for_entitlement(
            store,
            binding,
            grant,
            authority,
            facets_store::DocumentLaneEntitlement::ActiveMember,
        )
    }

    pub fn validate_projected_sync_authority_for_entitlement(
        &self,
        store: &LocalStoreHandle,
        binding: &RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
        authority: &facets_sync::SyncAuthorityState,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<(), SecurityFailure> {
        let snapshot = self.validate_space_capability_for_grant_entitlement(
            store,
            binding,
            grant,
            entitlement,
        )?;
        let role_for_participant = |participant_id: &str| {
            snapshot
                .members
                .iter()
                .find(|member| member.participant_id == participant_id)
                .map(|member| member.role)
                .unwrap_or(facets_store::SpaceRole::Member)
        };
        let authority_stream_id = if authority
            .stream_id
            .strip_prefix(SPACE_DOCUMENT_LANE_STREAM_PREFIX)
            .is_some_and(|space_id| space_id == grant.space_id)
        {
            snapshot.authority.sync_stream_id.clone()
        } else {
            authority.stream_id.clone()
        };
        self.ensure_projected_sync_authority_matches(
            &snapshot,
            &SyncStreamAuthorityState {
                space_id: authority.space_id.clone(),
                scope_id: authority.scope_id.clone(),
                stream_id: authority_stream_id,
                accepted_epoch: authority.accepted_epoch,
                authority_frontier_id: authority.authority_frontier_id.clone(),
                frontier_epoch: authority.frontier_epoch,
                participants: authority
                    .participants
                    .iter()
                    .map(|participant| SyncParticipantAuthority {
                        participant_id: participant.participant_id.clone(),
                        account_subject: participant.account_subject.clone(),
                        account_binding_public_key: Vec::new(),
                        profile_key: Vec::new(),
                        role: role_for_participant(&participant.participant_id),
                        role_history: vec![facets_store::SyncParticipantRoleAssignment {
                            role: role_for_participant(&participant.participant_id),
                            effective_at_epoch: participant.granted_at_epoch,
                        }],
                        member_state: participant.member_state,
                        granted_at_epoch: participant.granted_at_epoch,
                        publish_authority: participant.publish_authority,
                        publish_denied_at_epoch: participant.publish_denied_at_epoch,
                        removed_at_epoch: participant.removed_at_epoch,
                    })
                    .collect(),
                devices: authority
                    .devices
                    .iter()
                    .map(|device| SyncDeviceAuthority {
                        device_id: device.device_id.clone(),
                        device_binding_id: device.device_binding_id.clone(),
                        participant_id: device.participant_id.clone(),
                        signing_public_key: device.signing_public_key.clone(),
                        device_state: device.device_state,
                        granted_at_epoch: device.granted_at_epoch,
                        revoked_at_epoch: device.revoked_at_epoch,
                    })
                    .collect(),
            },
        )
    }

    pub fn validate_space_publish_on_snapshot(
        &self,
        snapshot: &StoredSpaceCapabilitySnapshot,
        grant: &SpaceSyncGrant,
    ) -> Result<(), SecurityFailure> {
        let member = snapshot
            .members
            .iter()
            .find(|member| member.participant_id == grant.participant_id)
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch)
            })?;
        self.validate_member_publish_access_within_security_engine(
            member,
            snapshot.authority.accepted_epoch,
        )
    }

    pub(crate) fn validate_member_publish_access_within_security_engine(
        &self,
        member: &facets_store::StoredSpaceMemberAuthorityRecord,
        effective_epoch: u64,
    ) -> Result<(), SecurityFailure> {
        let access = MembershipLifecycle::resolve_member_access(member, member, effective_epoch);
        if !access.can_publish {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::SpacePublishDenied,
            ));
        }

        Ok(())
    }

    pub fn validate_space_delivery_on_snapshot(
        &self,
        snapshot: &StoredSpaceCapabilitySnapshot,
        grant: &SpaceSyncGrant,
    ) -> Result<(), SecurityFailure> {
        let member = snapshot
            .members
            .iter()
            .find(|member| member.participant_id == grant.participant_id)
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch)
            })?;
        let access = MembershipLifecycle::resolve_member_access(
            member,
            member,
            snapshot.authority.accepted_epoch,
        );
        if !access.can_read {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::SpaceCapabilityMismatch,
            ));
        }
        Ok(())
    }

    pub fn validate_space_capability_snapshot_for_grant(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
        current_device_binding_id: &str,
    ) -> Result<StoredSpaceCapabilitySnapshot, SecurityFailure> {
        self.space_capability_snapshot_check(store, binding, grant, current_device_binding_id)
            .map_err(SpaceCapabilitySnapshotRefusal::into_security_failure)
    }

    pub fn space_capability_snapshot_check(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
        current_device_binding_id: &str,
    ) -> Result<StoredSpaceCapabilitySnapshot, SpaceCapabilitySnapshotRefusal> {
        self.validate_space_capability_snapshot_for_grant_entitlement(
            store,
            binding,
            grant,
            current_device_binding_id,
            facets_store::DocumentLaneEntitlement::ActiveMember,
        )
    }

    fn validate_space_capability_snapshot_for_grant_entitlement(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        grant: &SpaceSyncGrant,
        current_device_binding_id: &str,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<StoredSpaceCapabilitySnapshot, SpaceCapabilitySnapshotRefusal> {
        let snapshot = store
            .load_space_capability_snapshot(&grant.space_id)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityRequired)
            })?;
        if snapshot.authority.authority_state != SpaceAuthorityState::Active {
            return Err(
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityRequired).into(),
            );
        }
        if snapshot.authority.sync_scope_id != grant.scope_id {
            return Err(
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch).into(),
            );
        }
        if snapshot.authority.accepted_epoch < grant.accepted_epoch {
            return Err(SpaceCapabilitySnapshotRefusal::AuthorityBehindGrant);
        }
        if snapshot.authority.sync_stream_id != grant.stream_id {
            let is_document_lane = grant
                .stream_id
                .strip_prefix(SPACE_DOCUMENT_LANE_STREAM_PREFIX)
                .is_some_and(|space_id| space_id == grant.space_id);
            if is_document_lane {
                let authority = store
                    .load_document_lane_authority_view(&binding.vault_id, &grant.space_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { if let Some(diagnostics) = self.diagnostics_recorder_handle() { diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); } facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                    .map_err(|error| {
                        self.record_deferred_security_failure(map_store_failure(error))
                    })?
                    .ok_or_else(|| {
                        SecurityFailure::new(
                            crate::SecurityFailureCode::SpaceCapabilityMismatch,
                        )
                    })?;
                authority
                    .require_document_authority(entitlement)
                    .map_err(|error| {
                        self.record_deferred_security_failure(map_store_failure(error))
                    })?;
                if authority.vault_id != binding.vault_id
                    || authority.space_id != grant.space_id
                    || authority.scope_id != grant.scope_id
                    || authority.document_lane_id != grant.stream_id
                    || authority.native_epoch != grant.accepted_epoch
                    || authority.local_participant_id != grant.participant_id
                    || authority.local_device_id != grant.device_id
                    || authority.local_grant_epoch != grant.grant_epoch
                {
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::SpaceCapabilityMismatch,
                    )
                    .into());
                }
            } else {
                let derived_authority = store
                    .load_sync_authority_state(&grant.scope_id, &grant.stream_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { if let Some(diagnostics) = self.diagnostics_recorder_handle() { diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); } facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                    .map_err(|error| {
                        self.record_deferred_security_failure(map_store_failure(error))
                    })?
                    .ok_or_else(|| {
                        SecurityFailure::new(
                            crate::SecurityFailureCode::SpaceCapabilityMismatch,
                        )
                    })?;
                if derived_authority.authority.space_id != grant.space_id
                    || derived_authority.authority.scope_id != grant.scope_id
                    || derived_authority.authority.stream_id != grant.stream_id
                    || derived_authority.authority.accepted_epoch != grant.accepted_epoch
                {
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::SpaceCapabilityMismatch,
                    )
                    .into());
                }
                self.ensure_projected_sync_authority_matches(
                    &snapshot,
                    &derived_authority.authority,
                )?;
            }
        }
        let latest_authority_epoch = snapshot.authority.accepted_epoch;

        let member = snapshot
            .members
            .iter()
            .find(|member| member.participant_id == grant.participant_id)
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch)
            })?;
        let access =
            MembershipLifecycle::resolve_member_access(member, member, latest_authority_epoch);
        let grant_access =
            MembershipLifecycle::resolve_member_access(member, member, grant.accepted_epoch);
        if !access.can_read
            || access.account_subject != binding.account_id
            || !grant_access.can_read
        {
            return Err(
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch).into(),
            );
        }

        let device = snapshot
            .devices
            .iter()
            .find(|device| {
                device.device_id == grant.device_id
                    && device.participant_id == grant.participant_id
                    && MembershipLifecycle::epoch_is_active(
                        device.admitted_at_epoch,
                        device.revoked_at_epoch,
                        latest_authority_epoch,
                    )
            })
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch)
            })?;
        if device.device_state != SpaceDeviceState::Active
            || device.account_subject != binding.account_id
            || device.device_binding_id != current_device_binding_id
            || !MembershipLifecycle::epoch_is_active(
                device.admitted_at_epoch,
                device.revoked_at_epoch,
                grant.accepted_epoch,
            )
            || device.signing_public_key.is_empty()
        {
            return Err(
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch).into(),
            );
        }

        Ok(snapshot)
    }

    fn ensure_projected_sync_authority_matches(
        &self,
        snapshot: &StoredSpaceCapabilitySnapshot,
        authority: &SyncStreamAuthorityState,
    ) -> Result<(), SecurityFailure> {
        if snapshot.authority.authority_state != SpaceAuthorityState::Active {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::SpaceCapabilityRequired,
            ));
        }
        let mut projected =
            canonical_sync_authority(snapshot.project_sync_authority_state().map_err(|error| {
                self.record_deferred_security_failure(map_store_failure(error))
            })?);
        projected.scope_id = authority.scope_id.clone();
        projected.stream_id = authority.stream_id.clone();
        MembershipLifecycle::preserve_matching_verified_role_history(&mut projected, authority)
            .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        projected.authority_frontier_id = compute_authority_frontier_id_v1(
            &canonical_frontier_metadata_v1(&projected, projected.frontier_epoch)
                .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?,
        )
        .map_err(|error| self.record_deferred_security_failure(map_store_failure(error)))?;
        let authority = canonical_sync_authority(
            space_capability_comparable_authority(authority)
                .map_err(|failure| self.record_deferred_security_failure(failure))?,
        );
        if projected != authority {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::SpaceCapabilityMismatch,
            ));
        }

        Ok(())
    }
}

fn space_capability_comparable_authority(
    authority: &SyncStreamAuthorityState,
) -> Result<SyncStreamAuthorityState, SecurityFailure> {
    let mut authority = authority.clone();
    authority.authority_frontier_id = compute_authority_frontier_id_v1(
        &canonical_frontier_metadata_v1(&authority, authority.frontier_epoch)
            .map_err(map_store_failure)?,
    )
    .map_err(map_store_failure)?;
    Ok(authority)
}

fn canonical_sync_authority(mut authority: SyncStreamAuthorityState) -> SyncStreamAuthorityState {
    authority.participants.sort_by(|left, right| {
        left.participant_id
            .cmp(&right.participant_id)
            .then(left.account_subject.cmp(&right.account_subject))
            .then(left.granted_at_epoch.cmp(&right.granted_at_epoch))
            .then(left.removed_at_epoch.cmp(&right.removed_at_epoch))
    });
    authority.devices.sort_by(|left, right| {
        left.device_id
            .cmp(&right.device_id)
            .then(left.device_binding_id.cmp(&right.device_binding_id))
            .then(left.participant_id.cmp(&right.participant_id))
            .then(left.signing_public_key.cmp(&right.signing_public_key))
            .then(left.granted_at_epoch.cmp(&right.granted_at_epoch))
            .then(left.revoked_at_epoch.cmp(&right.revoked_at_epoch))
    });
    authority
}

#[derive(Debug)]
pub enum SpaceCapabilitySnapshotRefusal {
    AuthorityBehindGrant,
    Refused(SecurityFailure),
}

impl SpaceCapabilitySnapshotRefusal {
    pub fn into_security_failure(self) -> SecurityFailure {
        match self {
            Self::AuthorityBehindGrant => {
                SecurityFailure::new(crate::SecurityFailureCode::SpaceCapabilityMismatch)
            }
            Self::Refused(failure) => failure,
        }
    }
}

impl From<SecurityFailure> for SpaceCapabilitySnapshotRefusal {
    fn from(failure: SecurityFailure) -> Self {
        Self::Refused(failure)
    }
}
