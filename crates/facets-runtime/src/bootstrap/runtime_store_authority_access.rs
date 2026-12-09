use crate::mls::MlsSyncPublicationHost;
use crate::shared_surfaces::SharedSurfacesRuntimeHost;
use facets_runtime_foundation::RuntimeSpaceAccess;
use std::sync::atomic::{AtomicU64, Ordering};

pub(crate) use super::space_grant_authority::space_authority_in_store;

use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind;
use crate::runtime_foundation::space_grant_contracts::LocalSpaceReadGrant;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{FacetsRuntime, RuntimeStoreAccessError};
use facets_crypto::{validate_sync_locator_ids, EnvelopeShapeError};
use facets_store::{
    NewSurfaceBinding, NewSyncOutboxItem, OpaqueUpdateCompaction, OpaqueUpdateCompactionReport,
    StoreError, StoredDeletedSurfaceStream, StoredOpaqueUpdate, StoredSurfaceBinding,
    StoredSyncOutboxItem,
};

static NEXT_LOCAL_SURFACE_STREAM_ID: AtomicU64 = AtomicU64::new(1);
const MEMBERSHIP_LIFECYCLE_STALL_THRESHOLD_MS: u64 = 60_000;
const MEMBERSHIP_LIFECYCLE_STALL_LOG_LIMIT: usize = 20;

impl FacetsRuntime {
    #[cfg(any(test, feature = "test-support"))]
    pub fn save_sync_relay_history_generation_for_testing(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        history_generation: &str,
    ) -> Result<(), StoreError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .save_sync_relay_history_generation(scope_id, stream_id, history_generation)
    }

    pub fn log_stalled_membership_lifecycles(
        &self,
        now_unix_ms: u64,
    ) -> Result<u64, RuntimeStoreAccessError> {
        let Some(updated_before_unix_ms) =
            now_unix_ms.checked_sub(MEMBERSHIP_LIFECYCLE_STALL_THRESHOLD_MS)
        else {
            return Ok(0);
        };
        let stalled = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .list_stalled_membership_lifecycle_evidence(updated_before_unix_ms)
            .map_err(RuntimeStoreAccessError::from)?;
        for evidence in stalled.iter().take(MEMBERSHIP_LIFECYCLE_STALL_LOG_LIMIT) {
            self.diagnostics.record_runtime_operation_transition(
                crate::diagnostics::RuntimeOperationTransitionDiagnostic {
                    target_epoch: Some(evidence.admitted_at_epoch),
                    ..crate::diagnostics::RuntimeOperationTransitionDiagnostic::stage(
                        "membership-transition",
                        crate::RuntimeDiagnosticStage::MEMBERSHIP_LIFECYCLE_STALLED,
                        "waiting",
                        "space",
                    )
                },
            );
        }
        u64::try_from(stalled.len())
            .map_err(|std::num::TryFromIntError { .. }| RuntimeStoreAccessError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::BootstrapRuntimeStoreAuthorityAccessLogStalledMembershipLifecyclesCheckStalledLen, prior_cause: None }))
    }

    pub fn authorize_local_opaque_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<(), RuntimeStoreAccessError> {
        validate_runtime_sync_locator(scope_id, stream_id)?;
        self.ensure_local_store_open()?;
        if self
            .persisted_active_space_grant_for_sync_path(scope_id, stream_id)?
            .is_some()
        {
            return Ok(());
        }
        if !self.local_surface_stream_is_bound(scope_id, stream_id)? {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        Ok(())
    }

    pub(super) fn authorize_local_opaque_read_path(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<LocalSpaceReadAccessKind, RuntimeStoreAccessError> {
        validate_runtime_sync_locator(scope_id, stream_id)?;
        self.ensure_local_store_open()?;
        let active_grant = self.persisted_active_space_grant_for_sync_path(scope_id, stream_id);
        if matches!(active_grant, Ok(Some(_))) {
            return Ok(LocalSpaceReadAccessKind::ActiveMember);
        }
        if self.local_surface_stream_is_bound(scope_id, stream_id)? {
            return Ok(self.current_local_space_read_grant(space_id)?.access_kind);
        }
        if let Ok(
            access_kind @ (LocalSpaceReadAccessKind::RemovedMember
            | LocalSpaceReadAccessKind::RevokedDevice
            | LocalSpaceReadAccessKind::ClosedSpace),
        ) = self
            .current_local_space_read_grant(space_id)
            .map(|read_grant| read_grant.access_kind)
        {
            return Ok(access_kind);
        }
        match active_grant {
            Ok(_) => Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            }),
            Err(error) => Err(error),
        }
    }

    pub(crate) fn current_space_grant(
        &self,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    > {
        self.ensure_local_store_open()?;
        let authority = self.selected_space_grant_authority()?;
        let lock_error_state = self.authority.state();
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::StoreUnavailable,
                    ),
                }
            }
        })?;
        self.selected_space_grant_in_store(store.as_mut(), authority, lock_error_state)
    }

    pub fn enroll_derived_sync_stream(
        &self,
        space_id: &facets_sync::SpaceId,
        derived_stream_id: &str,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        self.enroll_derived_sync_stream_from_verified_authority(space_id, derived_stream_id)
    }

    pub(crate) fn persisted_active_space_grant_for_stream(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        validate_runtime_sync_locator(&facets_sync::ScopeId::for_space(space_id), stream_id)?;
        let state = self.authority.state();
        let (binding, current_device_binding_id) =
            self.space_grant_authority_context().map_err(|reason| {
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: reason.into(),
                }
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let authority = store
            .load_space_authority_record(space_id)
            .map_err(RuntimeStoreAccessError::from)?;
        let Some(authority) = authority else {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantRequired,
            });
        };
        if authority.space_id != *space_id {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        let stored = store
            .load_space_grant_record(&binding.vault_id, &authority.sync_scope_id, stream_id)
            .map_err(RuntimeStoreAccessError::from)?;
        let Some(stored) = stored else {
            self.authorized_space_grant_for_space_in_store(
                store.as_mut(),
                &binding,
                &current_device_binding_id,
                space_id,
                state,
            )?;
            return Ok(None);
        };
        self.validated_persisted_space_grant(
            store.as_mut(),
            &binding,
            &current_device_binding_id,
            &stored,
            state,
        )
        .map(Some)
    }
    #[cfg(feature = "test-support")]
    pub fn test_support_persisted_active_space_grant_for_stream(
        &self,
        space_id: &facets_sync::SpaceId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        self.persisted_active_space_grant_for_stream(space_id, stream_id)
    }

    pub(crate) fn persisted_active_space_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        validate_runtime_sync_locator(scope_id, stream_id)?;
        if crate::project_documents::space_document_lane_space_id(stream_id).is_some() {
            return self.projected_document_lane_grant_for_sync_path(scope_id, stream_id);
        }
        let state = self.authority.state();
        let (binding, current_device_binding_id) =
            self.space_grant_authority_context().map_err(|reason| {
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: reason.into(),
                }
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let Some(stored) = store
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
            .map_err(RuntimeStoreAccessError::from)?
        else {
            return Ok(None);
        };
        self.validated_persisted_space_grant(
            store.as_mut(),
            &binding,
            &current_device_binding_id,
            &stored,
            state,
        )
        .map(Some)
    }

    pub(crate) fn projected_document_lane_grant_for_sync_path(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        self.projected_document_lane_grant_for_entitlement(
            scope_id,
            stream_id,
            facets_store::DocumentLaneEntitlement::ActiveMember,
        )
    }

    pub(crate) fn projected_document_lane_grant_for_entitlement(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        entitlement: facets_store::DocumentLaneEntitlement,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        validate_runtime_sync_locator(scope_id, stream_id)?;
        let Some(space_id) = crate::project_documents::space_document_lane_space_id(stream_id)
        else {
            return Ok(None);
        };
        let state = self.authority.state();
        let (binding, _) = self.space_grant_authority_context().map_err(|reason| {
            RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: reason.into(),
            }
        })?;
        let view = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics).map_err(RuntimeStoreAccessError::Store)?
            .load_document_lane_authority_view(&binding.vault_id, &space_id)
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
            .map_err(RuntimeStoreAccessError::from)?;
        let Some(view) = view else {
            return Ok(None);
        };
        if view.scope_id != *scope_id
            || view.document_lane_id != stream_id
            || view.local_account_device_id != binding.device_id
            || view.require_document_authority(entitlement).is_err()
        {
            return Ok(None);
        }
        Ok(Some(SpaceSyncGrant {
            space_id: view.space_id,
            scope_id: view.scope_id,
            stream_id: view.document_lane_id,
            accepted_epoch: view.native_epoch,
            participant_id: view.local_participant_id,
            device_id: view.local_device_id,
            grant_epoch: view.local_grant_epoch,
        }))
    }

    fn validated_persisted_space_grant(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        stored: &facets_store::StoredSpaceGrantRecord,
        state: LocalRuntimeState,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        space_authority_in_store(
            &self.security,
            store,
            binding,
            Some(current_device_binding_id),
            crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::StoredGrant {
                scope_id: &stored.scope_id,
                stream_id: &stored.stream_id,
            },
        )
        .space_authority_grant()
        .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
            state,
            reason: reason.into(),
        })
    }

    pub(crate) fn space_grant_authority_context(
        &self,
    ) -> Result<(RuntimeAccountBinding, String), SpaceGrantAuthorityError> {
        let binding = self
            .authority
            .lock_transition_binding()
            .map_err(|std::sync::PoisonError { .. }| {
                SpaceGrantAuthorityError::AccountBindingUnavailable
            })?
            .clone()
            .ok_or(SpaceGrantAuthorityError::AccountBindingRequired)?;
        let provider_context = self
            .security
            .current_context()
            .map_err(|error| SpaceGrantAuthorityError::ProviderContext(error.code().clone()))?;
        if provider_context.account_subject != binding.account_id {
            return Err(SpaceGrantAuthorityError::AccountMismatch);
        }
        Ok((binding, provider_context.device_binding_id))
    }

    pub(crate) fn stored_space_grant_authority_reason(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<SpaceSyncGrant, crate::SyncGateRefusal> {
        let (binding, current_device_binding_id) = self.space_grant_authority_context()?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                crate::SyncGateRefusal::Security(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        space_authority_in_store(
            &self.security,
            store.as_mut(),
            &binding,
            Some(&current_device_binding_id),
            crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::StoredGrant {
                scope_id,
                stream_id,
            },
        )
        .space_authority_grant()
        .map_err(crate::SyncGateRefusal::from)
    }

    pub fn load_deleted_local_surface_stream_by_binding_key(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key: &str,
    ) -> Result<Option<StoredDeletedSurfaceStream>, RuntimeStoreAccessError> {
        let scope_id = &facets_sync::ScopeId::for_space(space_id);
        self.authorize_local_binding_scope(space_id)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        store
            .load_deleted_surface_stream_by_binding_key(scope_id, binding_key)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn load_pending_removal_local_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key: &str,
    ) -> Result<Option<StoredSurfaceBinding>, RuntimeStoreAccessError> {
        let scope_id = &facets_sync::ScopeId::for_space(space_id);
        self.authorize_local_binding_scope(space_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?
            .load_pending_removal_surface_binding(scope_id, binding_key)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn current_local_surface_grant(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<
        crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
        RuntimeStoreAccessError,
    > {
        self.ensure_local_store_open()?;
        self.authorized_space_grant_for_space(space_id)
    }

    pub fn current_local_space_read_grant(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<LocalSpaceReadGrant, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        let state = self.authority.state();
        let (binding, current_device_binding_id) =
            self.space_grant_authority_context().map_err(|reason| {
                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: reason.into(),
                }
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        self.local_space_read_grant_in_store(
            store.as_mut(),
            &binding,
            &current_device_binding_id,
            space_id,
            state,
        )
    }

    pub(super) fn authorized_space_grant_for_space_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        space_id: &facets_sync::SpaceId,
        state: LocalRuntimeState,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        let grant = self.active_space_grant_for_space_in_store(
            store,
            binding,
            current_device_binding_id,
            space_id,
            state,
        )?;
        if facets_runtime_foundation::membership_policy::MembershipLifecycle::space_closure_pending_in_store(
            store, space_id,
        )? {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Store(facets_store::SyncGateReason::SpaceClosing, facets_store::StoreSyncGateCause::Direct),
            });
        }
        Ok(grant)
    }

    pub(super) fn active_space_grant_for_space_in_store(
        &self,
        store: &mut dyn crate::LocalRuntimeStore,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        space_id: &facets_sync::SpaceId,
        state: LocalRuntimeState,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        space_authority_in_store(
            &self.security,
            store,
            binding,
            Some(current_device_binding_id),
            crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::SpaceGrant {
                space_id,
                publish: false,
            },
        )
        .space_authority_grant()
        .map_err(|reason| match reason {
            crate::runtime_foundation::space_grant_contracts::SpaceNotAllowed::RecordLoad(
                error,
            ) => RuntimeStoreAccessError::from(error),
            reason => RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: reason.into(),
            },
        })
    }

    pub fn append_sync_outbox_item(
        &self,
        item: NewSyncOutboxItem,
    ) -> Result<StoredSyncOutboxItem, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .append_sync_outbox_item(item)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(RuntimeStoreAccessError::from)
    }

    pub(crate) fn replay_opaque_updates(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<StoredOpaqueUpdate>, StoreError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .replay_updates(scope_id, stream_id, after_sequence, limit)
    }

    pub fn load_local_opaque_updates(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        after_sequence: Option<u64>,
        limit: Option<usize>,
    ) -> Result<Vec<StoredOpaqueUpdate>, RuntimeStoreAccessError> {
        self.authorize_local_ydoc_stream_read(space_id, scope_id, stream_id)?;
        self.replay_opaque_updates(scope_id, stream_id, after_sequence, limit)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn load_local_composed_ydoc_state(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        held_version: Option<&str>,
    ) -> Result<facets_store::ComposedYdocState, RuntimeStoreAccessError> {
        self.authorize_local_ydoc_stream_read(space_id, scope_id, stream_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .load_composed_ydoc_state(scope_id, stream_id, held_version)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn compact_opaque_update_history(
        &self,
        compaction: OpaqueUpdateCompaction,
    ) -> Result<OpaqueUpdateCompactionReport, RuntimeStoreAccessError> {
        self.authorize_local_opaque_path(&compaction.scope_id, &compaction.stream_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .compact_opaque_update_history(compaction)
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn load_local_opaque_update_by_client_mutation(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        client_mutation_id: &str,
    ) -> Result<Option<StoredOpaqueUpdate>, RuntimeStoreAccessError> {
        self.authorize_local_opaque_read_path(space_id, scope_id, stream_id)?;
        let client_mutation_id = facets_store::validate_client_mutation_id(client_mutation_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .load_idempotent_update(scope_id, stream_id, &client_mutation_id)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn load_latest_local_opaque_update(
        &self,
        space_id: &facets_sync::SpaceId,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<StoredOpaqueUpdate>, RuntimeStoreAccessError> {
        self.authorize_local_opaque_read_path(space_id, scope_id, stream_id)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?;
        let head = store
            .head_sequence(scope_id, stream_id)
            .map_err(RuntimeStoreAccessError::from)?;
        let Some(head_sequence) = head else {
            return Ok(None);
        };
        let after_sequence = head_sequence.checked_sub(1);
        let mut updates = store
            .replay_updates(scope_id, stream_id, after_sequence, Some(1))
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(updates.pop())
    }

    pub fn create_local_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key: &str,
        display_id: &str,
    ) -> Result<StoredSurfaceBinding, RuntimeStoreAccessError> {
        let scope_id = &facets_sync::ScopeId::for_space(space_id);
        self.authorize_local_binding_scope(space_id)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?;
        let existing = store
            .load_surface_binding(scope_id, binding_key)
            .map_err(RuntimeStoreAccessError::from)?;
        if let Some(existing) = existing {
            if existing.display_id != display_id {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvariantViolation(
                        facets_store::StoreInvariantFailure::SurfaceBindingDisplayIdIsImmutable,
                    ),
                ));
            }
            return Ok(existing);
        }
        store
            .upsert_surface_binding(NewSurfaceBinding {
                scope_id: scope_id.clone(),
                binding_key: binding_key.to_string(),
                stream_id: next_local_surface_stream_id(&facets_sync::ScopeId::for_space(
                    space_id,
                ))?,
                display_id: display_id.to_string(),
            })
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn load_local_surface_binding(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key: &str,
    ) -> Result<Option<StoredSurfaceBinding>, RuntimeStoreAccessError> {
        let scope_id = &facets_sync::ScopeId::for_space(space_id);
        self.current_local_space_read_grant(space_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .load_surface_binding(scope_id, binding_key)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn list_local_surface_bindings(
        &self,
        space_id: &facets_sync::SpaceId,
        binding_key_prefix: &str,
    ) -> Result<Vec<StoredSurfaceBinding>, RuntimeStoreAccessError> {
        let scope_id = &facets_sync::ScopeId::for_space(space_id);
        self.current_local_space_read_grant(space_id)?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?
            .list_surface_bindings(scope_id, binding_key_prefix)
            .map_err(RuntimeStoreAccessError::from)
    }

    pub(crate) fn in_open_local_store<T>(
        &self,
        work: impl FnOnce(
            &mut crate::bootstrap::main_store_access::MainStoreGuard<'_>,
        ) -> Result<T, StoreError>,
    ) -> Result<T, RuntimeStoreAccessError> {
        self.ensure_local_store_open()?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(&self.diagnostics)?;
        work(&mut store).map_err(RuntimeStoreAccessError::from)
    }

    pub(crate) fn ensure_local_store_open(&self) -> Result<(), RuntimeStoreAccessError> {
        let state = self.authority.lock_transition_state().map_err(
            |error @ std::sync::PoisonError { .. }| {
                drop(error);
                self.diagnostics
                .record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_STORE_TRANSITION_LOCK_POISONED,
                crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_STORE_TRANSITION_LOCK_POISONED,
                false,
            );
                RuntimeStoreAccessError::LocalStoreNotOpen {
                    state: LocalRuntimeState::Error,
                }
            },
        )?;
        if matches!(
            *state,
            LocalRuntimeState::LocalStoreOpen
                | LocalRuntimeState::SyncEnrolled
                | LocalRuntimeState::RuntimeMaterialReady
        ) {
            let _state =
                self.provider_available_or_lock_state(state)
                    .map_err(|(state, reason)| {
                        self.diagnostics
                        .record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_STORE_PROVIDER_REFUSED,
                        reason.diagnostic_class(),
                        false,
                    );
                        RuntimeStoreAccessError::LocalStoreNotOpen { state }
                    })?;
            Ok(())
        } else {
            let refused_state = *state;
            drop(state);
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_STORE_STATE_REFUSED,crate::RuntimeDiagnosticErrorClass::invite_upload_store_guard_state_diagnostic_class(refused_state),false);
            Err(RuntimeStoreAccessError::LocalStoreNotOpen {
                state: refused_state,
            })
        }
    }
}

pub(super) fn validate_runtime_sync_locator(
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Result<(), RuntimeStoreAccessError> {
    validate_sync_locator_ids(scope_id, stream_id)
        .map_err(runtime_store_error_from_locator_shape)
        .map_err(RuntimeStoreAccessError::from)
}

fn runtime_store_error_from_locator_shape(error: EnvelopeShapeError) -> StoreError {
    match error {
        EnvelopeShapeError::EmptyScopeId => StoreError::EmptyScopeId,
        EnvelopeShapeError::EmptyStreamId => StoreError::EmptyStreamId,
        EnvelopeShapeError::ScopeIdTooLong => StoreError::ScopeIdTooLong,
        EnvelopeShapeError::StreamIdTooLong => StoreError::StreamIdTooLong,
        _ => StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        },
    }
}

pub(crate) fn next_local_surface_stream_id(
    scope_id: &facets_sync::ScopeId,
) -> Result<String, RuntimeStoreAccessError> {
    let millis = facets_clock_entropy::positive_unix_time_ms().ok_or(
        RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
            cause: facets_store::StoreUnavailableCause::Direct,
            prior_cause: None,
        }),
    )?;
    let nonce = NEXT_LOCAL_SURFACE_STREAM_ID.fetch_add(1, Ordering::Relaxed);
    Ok(format!("local-surface:{scope_id}:{millis}-{nonce}"))
}

pub(crate) use facets_runtime_foundation::runtime_foundation::space_grant_contracts::{
    SelectedSpaceGrantAuthority, SpaceGrantAuthorityError,
};
