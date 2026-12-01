use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::{
    SpaceAuthorityAction, SpaceGrantStates, SpaceNotAllowed, SpaceSyncGrant, StreamCapabilityCheck,
};
use crate::{sync::configured_relay_sync::sync_store_error_to_start_error, RuntimeSyncStartError};
use facets_crypto::validate_sync_locator_ids;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_runtime_foundation::{
    RuntimeSyncAuthorityGrantSource, StreamAuthorityCheck, StreamAuthorityRefusal,
};
use facets_store::{
    SpaceGrantState, StoredSpaceGrantRecord, SyncDeviceAuthority as StoreSyncDeviceAuthority,
    SyncParticipantAuthority as StoreSyncParticipantAuthority,
};
use facets_sync::{
    SyncAuthorityState, SyncDeviceAuthority as RuntimeSyncDeviceAuthority,
    SyncParticipantAuthority as RuntimeSyncParticipantAuthority,
};

impl<H: crate::sync::SyncAuthorityProgressionHost>
    crate::sync::RuntimeSyncAuthorityProgression<'_, H>
{
    pub fn ensure_local_surface_sync_alignment_for_stream(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), crate::RuntimeStoreAccessError> {
        let lock_error_state = self.authority.state();
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let stored_authority = store
            .load_sync_authority_state(scope_id, stream_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(crate::RuntimeStoreAccessError::from)?;
        if stored_authority
            .as_ref()
            .is_some_and(|authority| authority.authority.accepted_epoch != accepted_epoch)
        {
            return Err(crate::RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SurfaceAcceptedEpochStale,
            });
        }

        let has_keying_epoch = store
            .load_latest_sync_keying_epoch(scope_id, stream_id)
            .map_err(crate::RuntimeStoreAccessError::from)?
            .is_some();
        if has_keying_epoch {
            crate::validate_persisted_sync_keying_epoch_alignment(
                &mut **store,
                scope_id,
                stream_id,
                accepted_epoch,
            )
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::KEYING_LOAD, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SURFACE_KEYING_ALIGNMENT, { self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::KEYING_LOAD, &error); crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) }, false); crate::RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::SurfaceAcceptedEpochStale,
            } })?;
        }

        Ok(())
    }

    pub fn report_product_sync_keying_mismatch(&self, stage: crate::RuntimeDiagnosticStage) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "product-sync",
                stage,
                crate::RuntimeDiagnosticErrorClass::SYNC_KEYING_STATE_MISMATCH,
                false,
            ),
        );
    }

    pub fn ensure_product_service_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), RuntimeSyncStartError> {
        validate_sync_locator_ids(scope_id, stream_id).map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::KEYING_LOAD,
                crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_PRODUCT_SERVICE_GATES_LOCATOR,
                facets_runtime_foundation::EnvelopeShapeFailureSite::CryptoEnvelopeShape
                    .class(error),
                false,
            );
            RuntimeSyncStartError::InvalidSyncLocator
        })?;
        {
            let state =
                self.authority
                    .lock_state()
                    .map_err(|std::sync::PoisonError { .. }| {
                        RuntimeSyncStartError::LocalStoreNotOpen {
                            state: LocalRuntimeState::Error,
                        }
                    })?;
            let state = state
                .provider_available_or_lock_state(self.host)
                .map_err(|(state, _)| RuntimeSyncStartError::LocalStoreNotOpen { state })?;
            match *state {
                LocalRuntimeState::Locked => {
                    return Err(RuntimeSyncStartError::LocalStoreNotOpen {
                        state: LocalRuntimeState::Locked,
                    });
                }
                LocalRuntimeState::Paused => return Err(RuntimeSyncStartError::RuntimePaused),
                _ => {}
            }
        }
        self.host.ensure_verified_account_for_remote_authority()?;
        if facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_space_id(stream_id).is_some() {
            let grant = self
                .host
                .projected_document_lane_grant_for_sync_path(scope_id, stream_id)
                .map_err(RuntimeSyncStartError::from)?
                .ok_or(RuntimeSyncStartError::SpaceGrantRequired)?;
            return if grant.accepted_epoch == accepted_epoch {
                Ok(())
            } else {
                Err(RuntimeSyncStartError::SpaceGrantMismatch)
            };
        }
        self.binding_and_persisted_grant_for_path_in_states(
            scope_id,
            stream_id,
            Some(accepted_epoch),
            SpaceGrantStates::Active,
            StreamCapabilityCheck::CapabilityAndDelivery,
        )
        .map(|_| ())
    }

    pub fn ensure_stream_authority(
        &self,
        authority: &SyncAuthorityState,
        check: StreamAuthorityCheck,
    ) -> Result<(), StreamAuthorityRefusal> {
        let (states, common) = match check {
            StreamAuthorityCheck::Replay(source)
                if facets_runtime_foundation::runtime_foundation::project_document_contracts::space_document_lane_space_id(&authority.stream_id).is_some() =>
            {
                return self
                    .document_lane_stream_authority(authority, source.document_lane_entitlement())
                    .map_err(StreamAuthorityRefusal::Capability);
            }
            StreamAuthorityCheck::Replay(RuntimeSyncAuthorityGrantSource::RemovalCutoffReplay) => {
                return Err(StreamAuthorityRefusal::Grant(
                    RuntimeSyncStartError::SpaceGrantRequired,
                ));
            }
            StreamAuthorityCheck::Replay(RuntimeSyncAuthorityGrantSource::Persisted) => {
                (SpaceGrantStates::Active, false)
            }
            StreamAuthorityCheck::PersistedRelay => (SpaceGrantStates::Active, true),
            StreamAuthorityCheck::MembershipLifecycle
            | StreamAuthorityCheck::Replay(RuntimeSyncAuthorityGrantSource::MembershipLifecycle) => {
                (SpaceGrantStates::MembershipLifecycle, true)
            }
        };
        let (binding, grant) = self
            .binding_and_persisted_grant_for_path_in_states(
                &authority.scope_id,
                &authority.stream_id,
                Some(authority.accepted_epoch),
                states,
                StreamCapabilityCheck::Skip,
            )
            .map_err(StreamAuthorityRefusal::Grant)?;
        if common {
            self.ensure_space_grant_authorized_common_for_grant(
                &grant,
                authority.accepted_epoch,
                &authority.participants,
                &authority.devices,
            )
            .map_err(StreamAuthorityRefusal::Grant)?;
        }
        self.host
            .validate_projected_sync_authority(self.store, &binding, &grant, authority)
            .map_err(map_security_failure_to_sync_start_error)
            .map_err(StreamAuthorityRefusal::Capability)
    }

    fn document_lane_stream_authority(
        &self,
        authority: &SyncAuthorityState,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<(), RuntimeSyncStartError> {
        let grant =
            self.validated_projected_document_lane_grant_for_authority(authority, entitlement)?;
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|std::sync::PoisonError { .. }| RuntimeSyncStartError::AccountBindingRequired)?
            .clone()
            .ok_or(RuntimeSyncStartError::AccountBindingRequired)?;
        self.host
            .validate_projected_sync_authority_for_entitlement(
                self.store,
                &binding,
                &grant,
                authority,
                entitlement,
            )
            .map_err(map_security_failure_to_sync_start_error)
    }

    pub fn validated_projected_document_lane_grant_for_authority(
        &self,
        authority: &SyncAuthorityState,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError> {
        let grant = self
            .host
            .projected_document_lane_grant_for_entitlement(
                &authority.scope_id,
                &authority.stream_id,
                entitlement,
            )
            .map_err(RuntimeSyncStartError::from)?
            .ok_or(RuntimeSyncStartError::SpaceGrantRequired)?;
        if grant.space_id != authority.space_id || grant.accepted_epoch != authority.accepted_epoch
        {
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }
        Ok(grant)
    }

    fn ensure_space_grant_authorized_common_for_grant<P, D>(
        &self,
        grant: &SpaceSyncGrant,
        accepted_epoch: u64,
        participants: &[P],
        devices: &[D],
    ) -> Result<(), RuntimeSyncStartError>
    where
        P: AuthorityParticipantView,
        D: AuthorityDeviceView,
    {
        let Some(participant) = participants
            .iter()
            .find(|participant| participant.participant_id() == grant.participant_id)
        else {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_PARTICIPANT_MISSING,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        };
        if !MembershipLifecycle::epoch_is_active(
            participant.granted_at_epoch(),
            participant.removed_at_epoch(),
            accepted_epoch,
        ) {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_PARTICIPANT_INACTIVE,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }
        let Some(device) = devices.iter().find(|device| {
            device.device_id() == grant.device_id && device.participant_id() == grant.participant_id
        }) else {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_AUTHORIZED_DEVICE_MISSING,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        };
        if !MembershipLifecycle::epoch_is_active(
            device.granted_at_epoch(),
            device.revoked_at_epoch(),
            accepted_epoch,
        ) {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_AUTHORIZED_DEVICE_INACTIVE,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }

        Ok(())
    }

    pub fn persisted_space_grant_for_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError> {
        self.binding_and_persisted_grant_for_path_in_states(
            scope_id,
            stream_id,
            Some(accepted_epoch),
            SpaceGrantStates::Active,
            StreamCapabilityCheck::Skip,
        )
        .map(|(_, grant)| grant)
    }

    pub fn current_persisted_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError> {
        self.binding_and_persisted_grant_for_path_in_states(
            scope_id,
            stream_id,
            None,
            SpaceGrantStates::Active,
            StreamCapabilityCheck::Skip,
        )
        .map(|(_, grant)| grant)
    }

    pub(crate) fn observe_persisted_space_grant_for_sync(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<PersistedSpaceGrantObservation, RuntimeSyncStartError> {
        let (_, stored_grant) =
            self.binding_and_persisted_grant_record_for_path(scope_id, stream_id, None)?;
        let state = stored_grant.grant_state;
        let grant = self
            .host
            .runtime_grant_from_stored(stored_grant)
            .map_err(map_security_failure_to_sync_start_error)?;
        Ok(PersistedSpaceGrantObservation { grant, state })
    }

    pub(crate) fn persisted_membership_lifecycle_grant_for_authority(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError> {
        self.binding_and_persisted_grant_for_path_in_states(
            scope_id,
            stream_id,
            Some(accepted_epoch),
            SpaceGrantStates::MembershipLifecycle,
            StreamCapabilityCheck::Skip,
        )
        .map(|(_, grant)| grant)
    }

    pub fn membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<SpaceSyncGrant, RuntimeSyncStartError> {
        let observation = self.observe_membership_lifecycle_space_grant_for_space(space_id)?;
        if !matches!(
            observation.state,
            SpaceGrantState::Active | SpaceGrantState::RemovalPending
        ) {
            return Err(RuntimeSyncStartError::SpaceGrantRequired);
        }
        Ok(observation.grant)
    }

    pub fn observe_membership_lifecycle_space_grant_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<PersistedSpaceGrantObservation, RuntimeSyncStartError> {
        let binding = self.authority.required_account_binding()?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            }
        })?;
        let authority = store
            .load_space_authority_record(space_id)
            .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
            .ok_or(RuntimeSyncStartError::SpaceGrantRequired)?;
        let stored_grant = store
            .load_space_grant_record(
                &binding.vault_id,
                &authority.sync_scope_id,
                &authority.sync_stream_id,
            )
            .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
            .ok_or(RuntimeSyncStartError::SpaceGrantRequired)?;
        let state = stored_grant.grant_state;
        let active = matches!(
            state,
            SpaceGrantState::Active | SpaceGrantState::RemovalPending
        );
        if stored_grant.space_id.as_deref() != Some(space_id)
            || (authority.authority_state == facets_store::SpaceAuthorityState::Closed
                && state != SpaceGrantState::Revoked)
            || (active && stored_grant.accepted_epoch != authority.accepted_epoch)
        {
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }
        let grant = self
            .host
            .runtime_grant_from_stored(stored_grant.clone())
            .map_err(map_security_failure_to_sync_start_error)?;
        if active {
            self.host
                .held_store_space_authority(
                    store.as_mut(),
                    &binding,
                    None,
                    SpaceAuthorityAction::MembershipLifecycleSpaceGrant { space_id },
                )
                .space_authority_grant()
                .map_err(|reason| self.stream_grant_refusal(reason))?;
        }
        drop(store);
        self.validate_persisted_grant_binding(&binding, &stored_grant, None)?;
        let current_binding = self.authority.lock_account_binding().map_err(
            |std::sync::PoisonError { .. }| RuntimeSyncStartError::UnknownSyncGate {
                state: LocalRuntimeState::Error,
                reason: crate::SyncGateRefusal::RuntimeAccountBindingUnavailable,
            },
        )?;
        match current_binding.as_ref() {
            None => return Err(RuntimeSyncStartError::AccountBindingRequired),
            Some(current) if current != &binding => {
                return Err(RuntimeSyncStartError::SpaceGrantMismatch);
            }
            Some(_) => {}
        }
        Ok(PersistedSpaceGrantObservation { grant, state })
    }

    pub fn ensure_membership_lifecycle_sync_gates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), RuntimeSyncStartError> {
        let expected_recovery_state =
            match self.ensure_product_service_sync_gates(scope_id, stream_id, accepted_epoch) {
                Ok(()) => return Ok(()),
                Err(RuntimeSyncStartError::SpaceGrantRequired) => SpaceGrantState::RemovalPending,
                Err(RuntimeSyncStartError::SyncKeyingStateMismatch) => SpaceGrantState::Active,
                Err(error) => return Err(error),
            };
        let report_unavailable = |error: &RuntimeSyncStartError| {
            self.report_membership_sync_gate_failure(
                crate::RuntimeDiagnosticStage::WORKSPACE_GRANT_UNAVAILABLE,
                error,
            );
        };
        let binding = self
            .authority
            .required_account_binding()
            .inspect_err(report_unavailable)?;
        let mut store = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            })
            .inspect_err(report_unavailable)?;
        let lifecycle_grant = |store: &mut dyn crate::LocalRuntimeStore,
                               capability: StreamCapabilityCheck| {
            self.host.held_store_space_authority(
                store,
                &binding,
                None,
                SpaceAuthorityAction::StreamGrant {
                    scope_id,
                    stream_id,
                    accepted_epoch: Some(accepted_epoch),
                    states: SpaceGrantStates::MembershipLifecycleExpecting(expected_recovery_state),
                    capability,
                },
            )
        };
        match lifecycle_grant(store.as_mut(), StreamCapabilityCheck::Skip).space_authority_grant() {
            Ok(_) => {}
            Err(SpaceNotAllowed::GrantStateUnexpected) => {
                return Err(RuntimeSyncStartError::SpaceGrantRequired);
            }
            Err(reason) => {
                let error = self.stream_grant_refusal(reason);
                report_unavailable(&error);
                return Err(error);
            }
        }
        if expected_recovery_state == SpaceGrantState::Active {
            let expected_next_epoch = accepted_epoch
                .checked_add(1)
                .ok_or(RuntimeSyncStartError::SyncKeyingStateMismatch)?;
            let latest_epoch = store
                .load_latest_sync_keying_epoch(scope_id, stream_id)
                .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
                .ok_or(RuntimeSyncStartError::SyncKeyingStateMismatch)
                .inspect_err(|error| {
                    self.report_membership_sync_gate_failure(
                        crate::RuntimeDiagnosticStage::REPLAY_KEYING_EPOCH_CHECK,
                        error,
                    );
                })?;
            if latest_epoch.epoch.epoch != expected_next_epoch {
                self.report_membership_sync_gate_failure(
                    crate::RuntimeDiagnosticStage::REPLAY_KEYING_EPOCH_CHECK,
                    &RuntimeSyncStartError::SyncKeyingStateMismatch,
                );
                return Err(RuntimeSyncStartError::SyncKeyingStateMismatch);
            }
        }
        lifecycle_grant(store.as_mut(), StreamCapabilityCheck::CapabilityAndDelivery)
            .space_authority_grant()
            .map(|_| ())
            .map_err(|reason| self.stream_grant_refusal(reason))
            .inspect_err(|error| {
                self.report_membership_sync_gate_failure(
                    crate::RuntimeDiagnosticStage::CATCHUP_PERSISTED_SPACE_CAPABILITY,
                    error,
                );
            })
    }

    pub(crate) fn report_membership_sync_gate_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: &RuntimeSyncStartError,
    ) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "membership-authority-catchup",
                stage,
                crate::runtime_sync_start_error_class(error),
                false,
            ),
        );
    }

    pub fn ensure_active_space_capability(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: u64,
    ) -> Result<(), RuntimeSyncStartError> {
        let binding = self.authority.required_account_binding()?;
        let context = self
            .host
            .current_context()
            .map_err(map_security_failure_to_sync_start_error)?;
        if context.account_subject != binding.account_id {
            return Err(map_security_failure_to_sync_start_error(
                crate::SecurityFailure::new(crate::SecurityFailureCode::AccountMismatch),
            ));
        }
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            map_security_failure_to_sync_start_error(crate::SecurityFailure::new(
                crate::SecurityFailureCode::StoreUnavailable,
            ))
        })?;
        let grant = self
            .host
            .held_store_space_authority(
                store.as_mut(),
                &binding,
                Some(&context.device_binding_id),
                SpaceAuthorityAction::StoredGrant {
                    scope_id,
                    stream_id,
                },
            )
            .space_authority_grant()
            .map_err(|reason| self.stream_grant_refusal(reason))?;
        if grant.accepted_epoch != accepted_epoch {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_EPOCH_MISMATCH,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }
        Ok(())
    }

    fn binding_and_persisted_grant_for_path_in_states(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: Option<u64>,
        states: SpaceGrantStates,
        capability: StreamCapabilityCheck,
    ) -> Result<(RuntimeAccountBinding, SpaceSyncGrant), RuntimeSyncStartError> {
        let binding = self.authority.required_account_binding()?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            RuntimeSyncStartError::LocalStoreNotOpen {
                state: LocalRuntimeState::Error,
            }
        })?;
        let grant = self
            .host
            .held_store_space_authority(
                store.as_mut(),
                &binding,
                None,
                SpaceAuthorityAction::StreamGrant {
                    scope_id,
                    stream_id,
                    accepted_epoch,
                    states,
                    capability,
                },
            )
            .space_authority_grant()
            .map_err(|reason| self.stream_grant_refusal(reason))?;
        Ok((binding, grant))
    }

    fn stream_grant_refusal(&self, reason: SpaceNotAllowed) -> RuntimeSyncStartError {
        match reason {
            SpaceNotAllowed::RecordLoad(error) => {
                sync_store_error_to_start_error(self.diagnostics, error)
            }
            SpaceNotAllowed::GrantRequired
            | SpaceNotAllowed::GrantStateRefused
            | SpaceNotAllowed::GrantStateUnexpected => RuntimeSyncStartError::SpaceGrantRequired,
            SpaceNotAllowed::GrantBindingMismatch(error_class) => {
                self.record_space_grant_mismatch(error_class);
                RuntimeSyncStartError::SpaceGrantMismatch
            }
            SpaceNotAllowed::GrantUnreadable(failure)
            | SpaceNotAllowed::Capability(failure)
            | SpaceNotAllowed::PublishDenied(failure) => {
                map_security_failure_to_sync_start_error(failure)
            }
            reason => map_sync_gate_reason_to_start_error(reason.into()),
        }
    }

    fn binding_and_persisted_grant_record_for_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: Option<u64>,
    ) -> Result<(RuntimeAccountBinding, StoredSpaceGrantRecord), RuntimeSyncStartError> {
        let binding = self.authority.required_account_binding()?;
        let stored_grant = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                RuntimeSyncStartError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            })?
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
            .map_err(|error| sync_store_error_to_start_error(self.diagnostics, error))?
            .ok_or(RuntimeSyncStartError::SpaceGrantRequired)?;
        self.validate_persisted_grant_binding(&binding, &stored_grant, accepted_epoch)?;
        Ok((binding, stored_grant))
    }

    fn validate_persisted_grant_binding(
        &self,
        binding: &RuntimeAccountBinding,
        stored_grant: &StoredSpaceGrantRecord,
        accepted_epoch: Option<u64>,
    ) -> Result<(), RuntimeSyncStartError> {
        if stored_grant.account_subject != binding.account_id {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_ACCOUNT_MISMATCH,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }
        if stored_grant.local_device_id != binding.device_id {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_DEVICE_MISMATCH,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }
        if accepted_epoch.is_some_and(|epoch| stored_grant.accepted_epoch != epoch) {
            self.record_space_grant_mismatch(
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_EPOCH_MISMATCH,
            );
            return Err(RuntimeSyncStartError::SpaceGrantMismatch);
        }
        Ok(())
    }

    pub(crate) fn record_space_grant_mismatch(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                crate::RuntimeDiagnosticStage::WORKSPACE_GRANT_OBSERVATION,
                error_class,
                false,
            ),
        );
    }
}

fn map_security_failure_to_sync_start_error(
    error: crate::SecurityFailure,
) -> RuntimeSyncStartError {
    map_sync_gate_reason_to_start_error(error.into())
}

fn map_sync_gate_reason_to_start_error(reason: crate::SyncGateRefusal) -> RuntimeSyncStartError {
    use crate::{SecurityFailureCode as Code, SyncGateRefusal as Gate};
    match reason {
        Gate::Security(Code::SpaceCapabilityRequired) => {
            RuntimeSyncStartError::SpaceCapabilityRequired
        }
        Gate::Security(
            Code::SpaceCapabilityMismatch | Code::AccountMismatch | Code::DeviceMismatch,
        ) => RuntimeSyncStartError::SpaceCapabilityMismatch,
        Gate::Security(Code::AccountBindingRequired) => {
            RuntimeSyncStartError::AccountBindingRequired
        }
        Gate::InvalidSyncLocator => RuntimeSyncStartError::InvalidSyncLocator,
        Gate::SpaceGrantRequired | Gate::GrantRevoked => RuntimeSyncStartError::SpaceGrantRequired,
        Gate::SpaceGrantMismatch | Gate::DeviceRevoked => RuntimeSyncStartError::SpaceGrantMismatch,
        reason => RuntimeSyncStartError::UnknownSyncGate {
            state: crate::runtime_foundation::command_status::LocalRuntimeState::Error,
            reason,
        },
    }
}

trait AuthorityParticipantView {
    fn participant_id(&self) -> &str;
    fn granted_at_epoch(&self) -> u64;
    fn removed_at_epoch(&self) -> Option<u64>;
}

impl AuthorityParticipantView for RuntimeSyncParticipantAuthority {
    fn participant_id(&self) -> &str {
        &self.participant_id
    }

    fn granted_at_epoch(&self) -> u64 {
        self.granted_at_epoch
    }

    fn removed_at_epoch(&self) -> Option<u64> {
        self.removed_at_epoch
    }
}

impl AuthorityParticipantView for StoreSyncParticipantAuthority {
    fn participant_id(&self) -> &str {
        &self.participant_id
    }

    fn granted_at_epoch(&self) -> u64 {
        self.granted_at_epoch
    }

    fn removed_at_epoch(&self) -> Option<u64> {
        self.removed_at_epoch
    }
}

trait AuthorityDeviceView {
    fn device_id(&self) -> &str;
    fn participant_id(&self) -> &str;
    fn granted_at_epoch(&self) -> u64;
    fn revoked_at_epoch(&self) -> Option<u64>;
}

impl AuthorityDeviceView for RuntimeSyncDeviceAuthority {
    fn device_id(&self) -> &str {
        &self.device_id
    }

    fn participant_id(&self) -> &str {
        &self.participant_id
    }

    fn granted_at_epoch(&self) -> u64 {
        self.granted_at_epoch
    }

    fn revoked_at_epoch(&self) -> Option<u64> {
        self.revoked_at_epoch
    }
}

impl AuthorityDeviceView for StoreSyncDeviceAuthority {
    fn device_id(&self) -> &str {
        &self.device_id
    }

    fn participant_id(&self) -> &str {
        &self.participant_id
    }

    fn granted_at_epoch(&self) -> u64 {
        self.granted_at_epoch
    }

    fn revoked_at_epoch(&self) -> Option<u64> {
        self.revoked_at_epoch
    }
}

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_catchup_contracts::PersistedSpaceGrantObservation;

pub(crate) fn header_named_device_signing_key(
    authority: &SyncAuthorityState,
    header: &facets_sync::RelaySignedHeader,
    epoch: u64,
) -> Option<Vec<u8>> {
    let mut named = authority.devices.iter().filter(|device| {
        device.device_id == header.author_device_id
            && device.participant_id == header.author_participant_id
            && facets_authority_judge::device_grant_is_valid_at(device, epoch)
    });
    let device = named.next()?;
    named
        .next()
        .is_none()
        .then(|| device.signing_public_key.clone())
}

pub(crate) fn outbox_envelope_author_signature(
    diagnostics: Option<&crate::diagnostics::RuntimeDiagnosticsHandle>,
    store: &crate::LocalStoreHandle,
    authority: &SyncAuthorityState,
    envelope: &facets_sync::SyncEnvelope,
) -> Result<facets_authority_judge::EnvelopeAuthorSignature, crate::RuntimeStoreAccessError> {
    let sealed_in_body =
        envelope.protection_profile() == facets_sync::SyncProtectionProfile::SpaceDocumentEpoch;
    let header = match facets_authority_judge::parse_relay_signed_header(envelope) {
        Ok(header) => header,
        Err(error) => return Ok(unreadable_header_author_signature(sealed_in_body, error)),
    };
    if !sealed_in_body {
        return Ok(
            header_named_device_signing_key(authority, &header, envelope.epoch).map_or(
                facets_authority_judge::EnvelopeAuthorSignature::Unauthenticated,
                |signing_public_key| {
                    facets_authority_judge::EnvelopeAuthorSignature::AuthenticatedSender {
                        signing_public_key,
                    }
                },
            ),
        );
    }
    let Some(group) = store
        .main_store_handle_lock()
        .map_err(|error| {
            if let Some(diagnostics) = diagnostics {
                diagnostics.record_runtime_operation_error(error.diagnostic());
            }
            crate::RuntimeStoreAccessError::Store(facets_store::StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            })
        })?
        .load_sync_mls_group_epoch(&envelope.scope_id, envelope.epoch)
        .map_err(crate::RuntimeStoreAccessError::from)?
    else {
        return Ok(unsealed_author_signature());
    };
    let key = match facets_crypto::space_document_epoch_key_from_canonical_state(&group.group) {
        Ok(key) => key,
        Err(error) => {
            return Ok(unreadable_body_author_signature(
                diagnostics,
                facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error),
            ))
        }
    };
    let opened =
        match facets_sync::open_space_document_epoch_envelope(&key, envelope, &header) {
            Ok(opened) => opened,
            Err(error) => return Ok(unreadable_body_author_signature(
                diagnostics,
                facets_runtime_foundation::diagnostics::runtime_document_epoch_envelope_error_class(
                    &error,
                ),
            )),
        };
    Ok(
        facets_authority_judge::EnvelopeAuthorSignature::sealed_in(&opened)
            .unwrap_or_else(undigested_body_author_signature),
    )
}

fn unsealed_author_signature() -> facets_authority_judge::EnvelopeAuthorSignature {
    facets_authority_judge::EnvelopeAuthorSignature::SealedInBody {
        plaintext_body_sha256: [0; 32],
        signature: Vec::new(),
    }
}

fn unreadable_header_author_signature(
    sealed_in_body: bool,
    _: facets_sync::SyncAuthorityError,
) -> facets_authority_judge::EnvelopeAuthorSignature {
    if sealed_in_body {
        unsealed_author_signature()
    } else {
        facets_authority_judge::EnvelopeAuthorSignature::Unauthenticated
    }
}

fn undigested_body_author_signature(
    _: facets_sync::SyncAuthorityError,
) -> facets_authority_judge::EnvelopeAuthorSignature {
    unsealed_author_signature()
}

fn unreadable_body_author_signature(
    diagnostics: Option<&crate::diagnostics::RuntimeDiagnosticsHandle>,
    class: crate::RuntimeDiagnosticErrorClass,
) -> facets_authority_judge::EnvelopeAuthorSignature {
    if let Some(diagnostics) = diagnostics {
        diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "product-sync",
                crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                class,
                false,
            ),
        );
    }
    unsealed_author_signature()
}
