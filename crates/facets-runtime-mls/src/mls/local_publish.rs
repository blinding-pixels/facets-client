use super::{MlsRuntimeHost, RuntimeMls};
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{
    sync_authority_from_store, validate_persisted_sync_keying_epoch_alignment,
    RuntimeStoreAccessError,
};
use facets_crypto::{
    create_openmls_application_message_with_persisted_state_for_bound_leaf,
    issue_mls_sync_application_payload, EnvelopeCryptoError, EnvelopeKind,
    MlsSyncApplicationPayloadIssueRequest,
};
use facets_store::{IdempotentOpaqueUpdateAppend, NewOpaqueUpdate, NewSyncOutboxItem, StoreError};
use facets_sync::{ScopeId, SyncDeviceState};
use std::collections::BTreeSet;

impl<H: MlsRuntimeHost + ?Sized> RuntimeMls<'_, H> {
    pub fn append_idempotent_local_opaque_update(
        &self,
        update: NewOpaqueUpdate,
        client_mutation_id: &str,
    ) -> Result<IdempotentOpaqueUpdateAppend, RuntimeStoreAccessError> {
        self.host
            .authorize_local_opaque_path(&update.scope_id, &update.stream_id)?;
        let grant = self.space_grant_for_local_publish(&update)?;
        let Some(grant) = grant else {
            return self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                .append_idempotent_update(
                    update,
                    &facets_store::validate_client_mutation_id(client_mutation_id)?,
                )
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })
                .inspect_err(|error| {
                    if let facets_store::StoreError::Validation(
                        facets_store::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                            cause,
                        },
                    ) = error
                    {
                        if *cause != facets_store::StoreOpaqueBaselineSequenceCause::Direct {
                            self.diagnostics.record_runtime_local_failure(
                                "product-sync",
                                crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                                {
                                    self.diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                                        error,
                                    );
                                    facets_runtime_foundation::runtime_sync_store_error_class(error)
                                },
                                false,
                            );
                        }
                    }
                })
                .map_err(RuntimeStoreAccessError::from);
        };
        self.authorize_local_publish_for_grant(&grant)?;
        self.append_idempotent_publish_authorized_local_opaque_update_for_grant(
            update,
            grant,
            &facets_store::validate_client_mutation_id(client_mutation_id)?,
        )
    }

    pub fn authorize_local_publish_for_grant(
        &self,
        grant: &SpaceSyncGrant,
    ) -> Result<(), RuntimeStoreAccessError> {
        let lock_error_state = self.authority.state();
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|error @ std::sync::PoisonError { .. }| { drop(error);
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHORIZE_LOCAL_PUBLISH_FOR_GRANT_ACCOUNT_BINDING_POISONED_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_POISONED, false);
RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            }
})?
            .clone()
            .ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHORIZE_LOCAL_PUBLISH_FOR_GRANT_ACCOUNT_BINDING_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_ACCOUNT_BINDING_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    facets_runtime_foundation::SecurityFailureCode::AccountBindingRequired,
                ),
            }
})?;
        let refused = |error: facets_runtime_foundation::SecurityFailure| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: error.into(),
            }
        };
        let context = self.host.current_security_context().map_err(refused)?;
        if context.account_subject != binding.account_id {
            return Err(refused(facets_runtime_foundation::SecurityFailure::new(
                facets_runtime_foundation::SecurityFailureCode::AccountMismatch,
            )));
        }
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            refused(facets_runtime_foundation::SecurityFailure::new(
                facets_runtime_foundation::SecurityFailureCode::StoreUnavailable,
            ))
        })?;
        self.host
            .held_store_space_authority(
                store.as_mut(),
                &binding,
                Some(&context.device_binding_id),
                crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::SpaceGrant {
                    space_id: &grant.space_id,
                    publish: true,
                },
            )
            .space_authority_grant()
            .map(|_| ())
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: reason.into(),
            })
    }

    fn space_grant_for_local_publish(
        &self,
        update: &NewOpaqueUpdate,
    ) -> Result<Option<SpaceSyncGrant>, RuntimeStoreAccessError> {
        let selected_grant = self
            .authority
            .lock_runtime_selection()
            .map_err(|error @ std::sync::PoisonError { .. }| { drop(error);
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_SELECT_GRANT_SELECTION_POISONED_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SELECTION_POISONED, false);
RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            }
})?
            .space_grant()
            .clone();

        if let Some(grant) = self
            .host
            .persisted_active_space_grant_for_sync_path(&update.scope_id, &update.stream_id)?
        {
            return self
                .transport_grant_for_local_update(update, grant)
                .map(Some);
        }

        let Some(grant) = selected_grant else {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_SELECT_GRANT_SELECTED_GRANT_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SELECTED_GRANT_ABSENT, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        };

        if grant.scope_id == update.scope_id && grant.stream_id == update.stream_id {
            return self
                .transport_grant_for_local_update(update, grant)
                .map(Some);
        }
        if ScopeId::for_space(&grant.space_id) != update.scope_id
            || (update.stream_id != facets_store::space_operational_stream_id(&grant.space_id)
                && !self
                    .host
                    .local_surface_stream_is_bound(&update.scope_id, &update.stream_id)?)
        {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_SELECT_GRANT_SELECTED_GRANT_SCOPE_OR_ROUTE_MISMATCH_1, if ScopeId::for_space(&grant.space_id) != update.scope_id { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SELECTED_GRANT_SCOPE_MISMATCH } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SELECTED_GRANT_ROUTE_UNBOUND }, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }

        self.host.ensure_local_surface_sync_alignment_for_stream(
            &update.scope_id,
            &update.stream_id,
            grant.accepted_epoch,
        )?;
        Ok(None)
    }

    pub fn local_update_uses_project_document_outer_route(
        &self,
        update: &NewOpaqueUpdate,
    ) -> Result<bool, RuntimeStoreAccessError> {
        let binding = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_surface_binding_by_stream(&update.scope_id, &update.stream_id)
            .map_err(RuntimeStoreAccessError::from)?;
        let Some(binding) = binding else {
            return Ok(false);
        };
        let is_project_document = self
            .host
            .source_project_id_from_binding(&update.scope_id, &binding)
            .is_some();
        if binding
            .binding_key
            .starts_with(self.host.project_document_binding_prefix())
            && !is_project_document
        {
            return Err(RuntimeStoreAccessError::Store(
                StoreError::InvalidEnvelope {
                    cause: facets_store::StoreEnvelopeCause::Direct,
                },
            ));
        }
        Ok(is_project_document)
    }

    fn transport_grant_for_local_update(
        &self,
        update: &NewOpaqueUpdate,
        requested_grant: SpaceSyncGrant,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        if requested_grant.scope_id != update.scope_id {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_TRANSPORT_GRANT_FOR_LOCAL_UPDATE_REQUESTED_SCOPE_MISMATCH_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_REQUESTED_SCOPE_MISMATCH, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        if self.local_update_uses_project_document_outer_route(update)? {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::DocumentLaneBodyRequiresDocumentRoute,
            });
        }
        let native_stream_id = self.native_outer_stream_id_for_space(&requested_grant.space_id)?;
        let grant = self
            .host
            .persisted_active_space_grant_for_sync_path(&update.scope_id, &native_stream_id)?;
        let refusal_state = self.authority.state();
        let grant = grant.ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_TRANSPORT_GRANT_FOR_LOCAL_UPDATE_SPACE_GRANT_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SPACE_GRANT_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                state: refusal_state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            }
})?;
        self.authorize_local_publish_for_grant(&grant)?;
        Ok(grant)
    }

    pub fn native_outer_stream_id_for_space(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<String, RuntimeStoreAccessError> {
        let state = self.authority.state();
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .load_space_authority_record(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .map(|authority| authority.sync_stream_id)
            .ok_or_else(|| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_NATIVE_STREAM_AUTHORITY_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_SPACE_AUTHORITY_ABSENT, false);
RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            }
})
    }

    fn append_idempotent_publish_authorized_local_opaque_update_for_grant(
        &self,
        update: NewOpaqueUpdate,
        grant: SpaceSyncGrant,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<IdempotentOpaqueUpdateAppend, RuntimeStoreAccessError> {
        if let Some(replayed) =
            self.replay_idempotent_local_opaque_update(&update, client_mutation_id)?
        {
            return Ok(replayed);
        }
        let prepared = match self
            .prepare_publish_authorized_local_opaque_update_for_grant(update.clone(), grant)
        {
            Ok(prepared) => prepared,
            Err(RuntimeStoreAccessError::Store(StoreError::SequenceConflict { .. })) => {
                if let Some(replayed) =
                    self.replay_idempotent_local_opaque_update(&update, client_mutation_id)?
                {
                    return Ok(replayed);
                }
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::SequenceConflict {
                        expected: update.expected_after_sequence.unwrap_or(0),
                        actual: self
                            .store
                            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
                            .head_sequence(&update.scope_id, &update.stream_id)
                            .map_err(RuntimeStoreAccessError::from)?
                            .unwrap_or(0),
                    },
                ));
            }
            Err(error) => return Err(error),
        };
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let (stored, _) = store
            .append_idempotent_update_and_sync_outbox_item(
                prepared.update,
                prepared.outbox_item,
                client_mutation_id,
            )
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .inspect_err(|error| {
                if let facets_store::StoreError::Validation(
                    facets_store::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                        cause,
                    },
                ) = error
                {
                    if *cause != facets_store::StoreOpaqueBaselineSequenceCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "product-sync",
                            crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)?;
        Ok(stored)
    }

    fn replay_idempotent_local_opaque_update(
        &self,
        update: &NewOpaqueUpdate,
        client_mutation_id: &facets_crypto::ClientMutationId,
    ) -> Result<Option<IdempotentOpaqueUpdateAppend>, RuntimeStoreAccessError> {
        self.store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .replay_idempotent_update(update, client_mutation_id)
            .inspect_err(|error| {
                if let facets_store::StoreError::Validation(
                    facets_store::StoreValidationFailure::OpaqueUpdateBaselinePrefixInvalid {
                        cause,
                    },
                ) = error
                {
                    if *cause != facets_store::StoreOpaqueBaselineSequenceCause::Direct {
                        self.diagnostics.record_runtime_local_failure(
                            "product-sync",
                            crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                                    error,
                                );
                                facets_runtime_foundation::runtime_sync_store_error_class(error)
                            },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)
    }

    pub fn prepare_publish_authorized_local_opaque_update(
        &self,
        update: NewOpaqueUpdate,
    ) -> Result<PreparedLocalOpaquePublish, RuntimeStoreAccessError> {
        let grant = self.space_grant_for_local_publish(&update)?;
        let Some(grant) = grant else {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_PREPARE_UPDATE_PUBLISH_GRANT_ABSENT_1, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_PUBLISH_GRANT_ABSENT, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        };
        self.authorize_local_publish_for_grant(&grant)?;
        self.prepare_publish_authorized_local_opaque_update_for_grant(update, grant)
    }

    fn prepare_publish_authorized_local_opaque_update_for_grant(
        &self,
        update: NewOpaqueUpdate,
        grant: SpaceSyncGrant,
    ) -> Result<PreparedLocalOpaquePublish, RuntimeStoreAccessError> {
        let grant = self.transport_grant_for_local_update(&update, grant)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let local_head = store
            .head_sequence(&update.scope_id, &update.stream_id)
            .map_err(RuntimeStoreAccessError::from)?;
        if let Some(expected) = update.expected_after_sequence {
            let expected_matches_empty_stream = local_head.is_none() && expected == 0;
            if local_head != Some(expected) && !expected_matches_empty_stream {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::SequenceConflict {
                        expected,
                        actual: local_head.unwrap_or(0),
                    },
                ));
            }
        }
        let sequence = local_head
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(RuntimeStoreAccessError::Store(StoreError::NumericRange { field: facets_store::StoreNumericField::MlsLocalPublishPreparePublishAuthorizedLocalOpaqueUpdateForGrantCheckRange, prior_cause: None }))?;
        drop(store);
        self.prepare_publish_authorized_local_opaque_update_for_grant_at_sequence(
            update, grant, sequence,
        )
    }

    pub fn prepare_publish_authorized_local_opaque_update_for_grant_at_sequence(
        &self,
        update: NewOpaqueUpdate,
        grant: SpaceSyncGrant,
        sequence: u64,
    ) -> Result<PreparedLocalOpaquePublish, RuntimeStoreAccessError> {
        self.prepare_publish_authorized_local_opaque_envelope_for_grant_at_sequence(
            update,
            grant,
            sequence,
            EnvelopeKind::Update,
        )
    }

    pub fn prepare_publish_authorized_local_opaque_snapshot_for_grant_at_sequence(
        &self,
        update: NewOpaqueUpdate,
        grant: SpaceSyncGrant,
        sequence: u64,
    ) -> Result<PreparedLocalOpaquePublish, RuntimeStoreAccessError> {
        self.prepare_publish_authorized_local_opaque_envelope_for_grant_at_sequence(
            update,
            grant,
            sequence,
            EnvelopeKind::Snapshot,
        )
    }

    fn prepare_publish_authorized_local_opaque_envelope_for_grant_at_sequence(
        &self,
        update: NewOpaqueUpdate,
        grant: SpaceSyncGrant,
        sequence: u64,
        kind: EnvelopeKind,
    ) -> Result<PreparedLocalOpaquePublish, RuntimeStoreAccessError> {
        let grant = self.transport_grant_for_local_update(&update, grant)?;
        let state = self.authority.state();
        if sequence == 0 || grant.scope_id != update.scope_id {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_PREPARE_ENVELOPE_COORDINATE_REFUSAL_1, if sequence == 0 { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_SEQUENCE_ZERO } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_SCOPE_MISMATCH }, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        self.authorize_local_publish_for_grant(&grant)?;
        let authorship = facets_store::SyncOutboxAuthorship::pending(
            update.scope_id.clone(),
            grant.stream_id.clone(),
            grant.accepted_epoch,
            sequence,
            kind,
            facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage,
            update.update_bytes.clone(),
        );
        Ok(PreparedLocalOpaquePublish {
            update,
            outbox_item: NewSyncOutboxItem { authorship },
        })
    }

    pub fn author_openmls_application_message_for_grant_at_sequence(
        &self,
        update: NewOpaqueUpdate,
        grant: SpaceSyncGrant,
        lane_sequence: u64,
        logical_sequence: u64,
        logical_kind: EnvelopeKind,
        issued_at_unix_ms: u64,
    ) -> Result<PreparedMlsApplicationOutboxMessage, RuntimeStoreAccessError> {
        let state = self.authority.state();
        if lane_sequence == 0 || logical_sequence == 0 || grant.scope_id != update.scope_id {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_COORDINATE_REFUSAL_1, if lane_sequence == 0 { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_LANE_SEQUENCE_ZERO } else if logical_sequence == 0 { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_LOGICAL_SEQUENCE_ZERO } else { crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_SCOPE_MISMATCH }, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        let (binding, current_device_binding_id) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: reason.into(),
            })?;
        let (signing_public_key, signer) = self.load_local_device_authority_signer(
            &binding.account_id,
            &current_device_binding_id,
            &grant.scope_id,
            state,
        )?;

        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
        let stored_grant = self
            .host
            .held_store_space_authority(
                store.as_mut(),
                &binding,
                Some(&current_device_binding_id),
                crate::runtime_foundation::space_grant_contracts::SpaceAuthorityAction::StoredGrant {
                    scope_id: &grant.scope_id,
                    stream_id: &grant.stream_id,
                },
            )
            .space_authority_grant()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: reason.into(),
            })?;
        let stored_authority = store
            .load_sync_authority_state(&grant.scope_id, &grant.stream_id)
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
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SyncAuthorityRequired,
                ),
            })?;
        let authority = sync_authority_from_store(stored_authority)
            .inspect_err(|error| {
                if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                    if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                        self.diagnostics
                            .record_runtime_local_failure(
                            "sync-authority-frontier",
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) },
                            false,
                        );
                    }
                }
            })
            .map_err(RuntimeStoreAccessError::from)?;
        if stored_grant != grant || authority.accepted_epoch != grant.accepted_epoch {
            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_COORDINATE_REFUSAL_2, crate::RuntimeDiagnosticErrorClass::SYNC_CAUSE_AUTHORING_EPOCH_MISMATCH, false);
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        let current_device = authority
            .devices
            .iter()
            .find(|device| {
                device.device_id == grant.device_id
                    && device.device_binding_id == current_device_binding_id
                    && device.participant_id == grant.participant_id
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                        device.granted_at_epoch,
                        device.revoked_at_epoch,
                        authority.accepted_epoch,
                    )
            })
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SyncAuthority(
                    facets_sync::SyncAuthorityError::DeviceNotGranted,
                ),
            })?;
        if current_device.signing_public_key != signing_public_key {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SyncDeviceSigningKeyMismatch,
            });
        }

        let stored_epoch = store
            .load_sync_keying_epoch(&grant.scope_id, &grant.stream_id, grant.accepted_epoch)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::Store(
                StoreError::InvalidKeyingState,
            ))?;
        validate_persisted_sync_keying_epoch_alignment(
            store.as_mut(),
            &grant.scope_id,
            &grant.stream_id,
            grant.accepted_epoch,
        )
        .map_err(RuntimeStoreAccessError::from)?;
        let expected_epoch = stored_epoch.epoch;
        let active_device_ids = authority
            .devices
            .iter()
            .filter(|device| device.device_state == SyncDeviceState::Active)
            .map(|device| device.device_id.as_str())
            .collect::<BTreeSet<_>>();
        let head_attestation = crate::mls::mls_head_attestation_authoring::author_head_attestation(
            self.diagnostics,
            store.as_mut(),
            &active_device_ids,
            &grant.scope_id,
            &grant.stream_id,
            grant.accepted_epoch,
            &grant.device_id,
            lane_sequence,
            crate::mls::mls_head_attestation_authoring::HeadAttestationCoverage::BoundedBestEffort,
        )
        .map_err(RuntimeStoreAccessError::from)?;
        drop(store);
        let head_attestation_digest =
            head_attestation
                .digest()
                .map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_CRYPTO_AUTHORING_1, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false);
RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::SyncEnvelopeAuthoringFailed,
                }
})?;
        let signed_payload = issue_mls_sync_application_payload(
            &signer,
            MlsSyncApplicationPayloadIssueRequest {
                space_id: authority.space_id.clone().into_string(),
                stream_id: update.stream_id.clone(),
                epoch: grant.accepted_epoch,
                sequence: logical_sequence,
                kind: logical_kind,
                authority_frontier_id: authority.authority_frontier_id.clone(),
                frontier_epoch: authority.frontier_epoch,
                sender_account_id: binding.account_id,
                sender_device_id: grant.device_id.clone(),
                sender_participant_id: grant.participant_id.clone(),
                issued_at_unix_ms,
                payload_bytes: update.update_bytes,
                head_attestation: Some(head_attestation),
            },
        )
        .map_err(|error| {
self.diagnostics
                .record_runtime_local_failure(
                    "sync-envelope-authoring",
                    crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                    crate::diagnostics::runtime_mls_application_message_error_class(&error),
                    false,
                );
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_CRYPTO_AUTHORING_2, facets_runtime_foundation::diagnostics::runtime_mls_application_message_error_class(&error), false);
RuntimeStoreAccessError::SyncGateFailed {
            state,
            reason: crate::SyncGateRefusal::SyncEnvelopeAuthoringFailed,
        }
})?;
        let envelope_kind =
            if grant.stream_id == self.native_outer_stream_id_for_space(&grant.space_id)? {
                match logical_kind {
                    EnvelopeKind::Control => EnvelopeKind::Control,
                    EnvelopeKind::Update | EnvelopeKind::Snapshot => EnvelopeKind::Update,
                }
            } else {
                logical_kind
            };
        let header = facets_sync::RelaySignedHeader {
            author_participant_id: grant.participant_id,
            author_device_id: grant.device_id,
            signed_epoch: grant.accepted_epoch,
            lane_sequence,
            protection_profile: facets_sync::SyncProtectionProfile::OpenMlsPrivateMessage,
            head_attestation_digest: Some(head_attestation_digest),
            commit_sha256: None,
            authority_frontier_id: authority.authority_frontier_id.clone(),
            frontier_epoch: authority.frontier_epoch,
        };
        let authenticated_data = facets_sync::relay_header_authenticated_data(
            &update.scope_id,
            &grant.stream_id,
            grant.accepted_epoch,
            lane_sequence,
            envelope_kind,
            &header,
        );
        let (mls_message_bytes, updated_epoch) =
            create_openmls_application_message_with_persisted_state_for_bound_leaf(
                &expected_epoch,
                &signing_public_key,
                Some(&authenticated_data),
                &signed_payload,
            )
            .map_err(|error| {
self.diagnostics
                    .record_runtime_local_failure(
                        "local-publish",
                        crate::RuntimeDiagnosticStage::CONTROL_ENVELOPE_AUTHORING,
                        crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                        false,
                    );
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_BOUND_LEAF_APPLICATION_1, facets_runtime_foundation::diagnostics::runtime_envelope_crypto_error_class(&error), false);
RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: match error {
                    EnvelopeCryptoError::OpenMlsOwnLeafSigningKeyMismatch => {
                        crate::SyncGateRefusal::SyncOpenmlsOwnLeafSigningKeyMismatch
                    }
                    _ => crate::SyncGateRefusal::SyncEnvelopeAuthoringFailed,
                },
            }
})?;
        let envelope = facets_sync::SyncEnvelope {
            scope_id: update.scope_id,
            stream_id: grant.stream_id.clone(),
            epoch: grant.accepted_epoch,
            lane_sequence,
            kind: envelope_kind,
            protected_body: facets_sync::ProtectedSyncBody::OpenMlsPrivateMessage {
                bytes: mls_message_bytes,
            },
            relay_signed_header_json: serde_json::to_string(&header).map_err(|error| {
self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::REPLAY_APPLICATION_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_MLS_LOCAL_AUTHOR_APPLICATION_HEADER_JSON_1, crate::JsonFailureSite::SyncCauseJson.class(error.classify()), false);

                RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::SyncEnvelopeAuthoringFailed,
                }

})?,
        };
        facets_authority_judge::evaluate_publish_envelope(
            &authority,
            &envelope,
            false,
            &facets_authority_judge::EnvelopeAuthorSignature::AuthenticatedSender {
                signing_public_key: signer.public_key().to_vec(),
            },
        )
        .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
            state,
            reason: error.into(),
        })?;
        Ok(
            PreparedMlsApplicationOutboxMessage::from_authored_native_baseline(
                envelope,
                Some(expected_epoch),
                updated_epoch,
            ),
        )
    }
}

pub use facets_runtime_foundation::runtime_foundation::mls_local_publication_vocabulary::PreparedLocalOpaquePublish;

pub use facets_runtime_foundation::runtime_foundation::spaces_mls_transition_contracts::PreparedMlsApplicationOutboxMessage;
