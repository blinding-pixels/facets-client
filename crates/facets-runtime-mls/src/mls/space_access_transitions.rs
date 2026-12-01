use super::{MlsRuntimeHost, RuntimeMls};
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_runtime_foundation::{
    AuthenticatedTerminalSelfRemovalCommit, MlsArtifactReceiveError, SpaceAccessEvent,
};
use facets_store::StoreError;
use facets_sync::StoredMlsArtifact;

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn mls_existing_device_access_commit_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &StoredMlsArtifact,
    ) -> Result<bool, MlsArtifactReceiveError> {
        if self.closed_space_commit_already_applied(scope_id, stream_id, artifact)? {
            return Ok(true);
        }
        let artifact_epoch = artifact.epoch;
        let latest = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?;
            store
                .ensure_space_scope_not_closed(scope_id)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
            store
                .load_latest_sync_keying_epoch(scope_id, stream_id)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
        };
        if latest.is_some_and(|latest| latest.epoch.epoch >= artifact_epoch) {
            return Ok(true);
        }
        self.local_self_removal_already_applied(scope_id, stream_id, artifact_epoch)
    }

    fn closed_space_commit_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &StoredMlsArtifact,
    ) -> Result<bool, MlsArtifactReceiveError> {
        let space_id = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(|error| {
                    MlsArtifactReceiveError::Store(
                        facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                    )
                })?;
            let Some(authority) = store
                .load_space_authority_record_by_sync(scope_id, stream_id)
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
                .filter(|authority| {
                    authority.authority_state == facets_store::SpaceAuthorityState::Closed
                })
            else {
                return Ok(false);
            };
            if let Some(evidence) = store
                .load_sync_mls_processed_commit_evidence(
                    scope_id,
                    stream_id,
                    authority.current_epoch,
                )
                .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            {
                if artifact.epoch != authority.current_epoch
                    || !evidence.applied
                    || evidence.commit_identity.as_deref()
                        != Some(facets_crypto::mls_commit_sha256_hex(&artifact.payload).as_str())
                    || !evidence
                        .authenticated_closure
                        .as_ref()
                        .is_some_and(|marker| {
                            marker.space_id() == authority.space_id
                                && marker.scope_id() == scope_id
                                && marker.closed_at_epoch() == authority.current_epoch
                        })
                {
                    return Err(MlsArtifactReceiveError::ClosureGate(
                        crate::SyncGateRefusal::Store(
                            facets_store::SyncGateReason::SpaceClosureArtifactConflict,
                            facets_store::StoreSyncGateCause::Direct,
                        ),
                    ));
                }
            }
            authority.space_id
        };
        self.host
            .dispatch_space_access_event(SpaceAccessEvent::Closed {
                space_id,
                scope_id: scope_id.clone(),
            })
            .map_err(space_access_cleanup_error)?;
        Ok(true)
    }

    pub fn mls_record_received_space_access_closure(
        &self,
        proof: &AuthenticatedTerminalSelfRemovalCommit,
        applied: bool,
    ) -> Result<String, MlsArtifactReceiveError> {
        let transition = self.local_self_removal_transition(
            proof.self_removal_coordinates().0,
            proof.self_removal_coordinates().1,
            proof.self_removal_coordinates().2,
            false,
        )?;
        let space_id = transition.space_id.clone();
        let mut evidence = proof.authenticated_closure_evidence().cloned().ok_or(
            MlsArtifactReceiveError::Store(StoreError::InvalidKeyingState.into()),
        )?;
        evidence.applied = applied;
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .record_received_space_closure(transition, proof.self_removal_coordinates().1, evidence)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        Ok(space_id.into_string())
    }

    pub fn mls_load_deferred_space_access_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<AuthenticatedTerminalSelfRemovalCommit>, MlsArtifactReceiveError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?;
        let Some(authority) = store
            .load_space_authority_record_by_sync(scope_id, stream_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
        else {
            return Ok(None);
        };
        if authority.authority_state == facets_store::SpaceAuthorityState::Closed {
            return Ok(None);
        }
        let epoch =
            authority
                .current_epoch
                .checked_add(1)
                .ok_or(MlsArtifactReceiveError::Store(
                    StoreError::NumericRange { field: facets_store::StoreNumericField::MlsSpaceAccessTransitionsMlsLoadDeferredSpaceAccessClosureCheckCurrentEpoch, prior_cause: None }.into(),
                ))?;
        let Some(evidence) = store
            .load_sync_mls_processed_commit_evidence(scope_id, stream_id, epoch)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .filter(|evidence| !evidence.applied)
        else {
            return Ok(None);
        };
        if evidence.commit_identity.is_none()
            || !evidence
                .authenticated_closure
                .as_ref()
                .is_some_and(|marker| {
                    marker.space_id() == authority.space_id
                        && marker.scope_id() == scope_id
                        && marker.closed_at_epoch() == epoch
                })
        {
            return Err(MlsArtifactReceiveError::ClosureGate(
                crate::SyncGateRefusal::SpaceClosureEvidenceMissing,
            ));
        }
        Ok(Some(
            AuthenticatedTerminalSelfRemovalCommit::from_validated_self_removal_commit(
                scope_id.clone(),
                stream_id.to_string(),
                epoch,
                Some(evidence),
                false,
            ),
        ))
    }

    pub fn mls_apply_authenticated_terminal_space_access_commit(
        &self,
        proof: AuthenticatedTerminalSelfRemovalCommit,
    ) -> Result<(), MlsArtifactReceiveError> {
        if proof.authenticated_closure_evidence().is_some() {
            let space_id = self.mls_record_received_space_access_closure(&proof, true)?;
            self.host
                .dispatch_space_access_event(SpaceAccessEvent::Closed {
                    scope_id: proof.self_removal_coordinates().0.clone(),
                    space_id: space_id.into(),
                })
                .map_err(space_access_cleanup_error)?;
            Ok(())
        } else {
            self.apply_local_self_removal(
                proof.self_removal_coordinates().0,
                proof.self_removal_coordinates().1,
                proof.self_removal_coordinates().2,
                proof.retired_by_own_device(),
            )
        }
    }

    fn local_self_removal_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact_epoch: u64,
    ) -> Result<bool, MlsArtifactReceiveError> {
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|std::sync::PoisonError { .. }| {
                MlsArtifactReceiveError::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    }
                    .into(),
                )
            })?
            .clone();
        let Some(binding) = binding else {
            return Ok(false);
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?;
        let Some(grant) = store
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
        else {
            return Ok(false);
        };
        if grant.grant_state != facets_store::SpaceGrantState::Revoked {
            return Ok(false);
        }
        let Some(space_id) = grant.space_id.as_deref() else {
            return Ok(false);
        };
        let member = store
            .load_space_member_authority_record(
                &facets_sync::SpaceId::from(space_id),
                &grant.participant_id,
            )
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        Ok(member.is_some_and(|member| {
            member.membership_state == facets_store::SpaceMembershipState::Revoked
                && MembershipLifecycle::terminal_epoch_covers(
                    member.revoked_at_epoch,
                    artifact_epoch,
                )
        }))
    }

    fn apply_local_self_removal(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removed_at_epoch: u64,
        retired_by_own_device: bool,
    ) -> Result<(), MlsArtifactReceiveError> {
        let transition = self.local_self_removal_transition(
            scope_id,
            stream_id,
            removed_at_epoch,
            retired_by_own_device,
        )?;
        let space_id = transition.space_id.clone();
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .apply_local_self_removal(transition)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        self.host
            .dispatch_space_access_event(SpaceAccessEvent::SelfRemoved {
                space_id,
                scope_id: scope_id.clone(),
            })
            .map_err(space_access_cleanup_error)?;
        Ok(())
    }

    fn local_self_removal_transition(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        removed_at_epoch: u64,
        retired_by_own_device: bool,
    ) -> Result<facets_store::LocalSelfRemovalTransition, MlsArtifactReceiveError> {
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|std::sync::PoisonError { .. }| {
                MlsArtifactReceiveError::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    }
                    .into(),
                )
            })?
            .clone()
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidVaultAuthorityState {
                    cause: facets_store::StoreVaultAuthorityCause::Direct,
                }
                .into(),
            ))?;
        let grant = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(|error| {
                MlsArtifactReceiveError::Store(
                    facets_runtime_foundation::RuntimeStoreAccessError::Store(error),
                )
            })?
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidVaultAuthorityState {
                    cause: facets_store::StoreVaultAuthorityCause::Direct,
                }
                .into(),
            ))?;
        let space_id = grant
            .space_id
            .clone()
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                }
                .into(),
            ))?;
        Ok(facets_store::LocalSelfRemovalTransition {
            vault_id: binding.vault_id,
            space_id: space_id.clone(),
            scope_id: scope_id.clone(),
            participant_id: grant.participant_id,
            admitted_at_epoch: grant.grant_epoch,
            removed_at_epoch,
            retired_device_id: retired_by_own_device.then_some(grant.space_device_label),
        })
    }
}

fn space_access_cleanup_error(
    reason: crate::RuntimeDiagnosticErrorClass,
) -> MlsArtifactReceiveError {
    MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::SyncGateFailed {
        state: crate::runtime_foundation::command_status::LocalRuntimeState::Error,
        reason: crate::SyncGateRefusal::StoreFailed(reason.into()),
    })
}
