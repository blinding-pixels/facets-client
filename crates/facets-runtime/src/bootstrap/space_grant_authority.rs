use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::space_grant_contracts::{
    SpaceAuthorityAction, SpaceAuthorityAnswer, SpaceGrantStates, SpaceNotAllowed, SpaceSyncGrant,
    StreamCapabilityCheck,
};
use crate::{LocalRuntimeStore, SecurityEngine, SecurityFailure};
use facets_runtime_security_engine::SpaceCapabilitySnapshotRefusal;
use facets_store::{SpaceAuthorityState, SpaceGrantState, StoredSpaceCapabilitySnapshot};

type Step<T> = Result<T, SpaceAuthorityAnswer>;

pub(crate) fn space_authority_in_store(
    security: &SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    device_binding_id: Option<&str>,
    action: SpaceAuthorityAction<'_>,
) -> SpaceAuthorityAnswer {
    let grant = match action {
        SpaceAuthorityAction::StreamGrant {
            scope_id,
            stream_id,
            accepted_epoch,
            states,
            capability,
        } => stream_grant(
            security,
            store,
            binding,
            device_binding_id,
            scope_id,
            stream_id,
            accepted_epoch,
            states,
            capability,
        ),
        SpaceAuthorityAction::StoredGrant {
            scope_id,
            stream_id,
        } => stored_grant(
            security,
            store,
            binding,
            device_binding_id,
            scope_id,
            stream_id,
        ),
        SpaceAuthorityAction::SpaceGrant { space_id, publish } => space_route_grant(
            security,
            store,
            binding,
            device_binding_id,
            space_id,
            publish,
        ),
        SpaceAuthorityAction::MembershipLifecycleSpaceGrant { space_id } => {
            membership_lifecycle_space_grant(store, binding, space_id)
        }
    };
    match grant {
        Ok(grant) => SpaceAuthorityAnswer::Allowed { grant },
        Err(answer) => answer,
    }
}

fn guard_refusal(reason: SpaceNotAllowed) -> SpaceAuthorityAnswer {
    SpaceAuthorityAnswer::NotAllowed(reason)
}

fn stream_grant(
    security: &SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    device_binding_id: Option<&str>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
    accepted_epoch: Option<u64>,
    states: SpaceGrantStates,
    capability: StreamCapabilityCheck,
) -> Step<SpaceSyncGrant> {
    use crate::RuntimeDiagnosticErrorClass as Class;
    let stored_grant = store
        .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
        .map_err(|error| guard_refusal(SpaceNotAllowed::RecordLoad(error)))?
        .ok_or_else(|| guard_refusal(SpaceNotAllowed::GrantRequired))?;
    let binding_mismatch = if stored_grant.account_subject != binding.account_id {
        Some(Class::WORKSPACE_GRANT_ACCOUNT_MISMATCH)
    } else if stored_grant.local_device_id != binding.device_id {
        Some(Class::WORKSPACE_GRANT_DEVICE_MISMATCH)
    } else if accepted_epoch.is_some_and(|epoch| stored_grant.accepted_epoch != epoch) {
        Some(Class::WORKSPACE_GRANT_EPOCH_MISMATCH)
    } else {
        None
    };
    if let Some(error_class) = binding_mismatch {
        return Err(guard_refusal(SpaceNotAllowed::GrantBindingMismatch(
            error_class,
        )));
    }
    let state = stored_grant.grant_state;
    let state_allowed = match states {
        SpaceGrantStates::Active => state == SpaceGrantState::Active,
        SpaceGrantStates::MembershipLifecycle
        | SpaceGrantStates::MembershipLifecycleExpecting(_) => matches!(
            state,
            SpaceGrantState::Active | SpaceGrantState::RemovalPending
        ),
    };
    if !state_allowed {
        return Err(guard_refusal(SpaceNotAllowed::GrantStateRefused));
    }
    let grant = facets_runtime_security_engine::runtime_grant_from_stored(stored_grant)
        .map_err(|error| guard_refusal(SpaceNotAllowed::GrantUnreadable(error)))?;
    if let SpaceGrantStates::MembershipLifecycleExpecting(expected) = states {
        if state != expected {
            return Err(guard_refusal(SpaceNotAllowed::GrantStateUnexpected));
        }
    }
    if capability == StreamCapabilityCheck::CapabilityAndDelivery {
        let device_binding_id = snapshot_device_binding_id(security, binding, device_binding_id)
            .map_err(|error| guard_refusal(SpaceNotAllowed::Capability(error)))?;
        let snapshot = capability_snapshot(security, store, binding, &grant, &device_binding_id)?;
        security
            .validate_space_delivery_on_snapshot(&snapshot, &grant)
            .map_err(|error| guard_refusal(SpaceNotAllowed::Capability(error)))?;
    }
    Ok(grant)
}

fn stored_grant(
    security: &SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    device_binding_id: Option<&str>,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Step<SpaceSyncGrant> {
    let stored = load_grant_record_for_authority(security, store, binding, scope_id, stream_id)?;
    let grant = facets_runtime_security_engine::runtime_grant_from_stored(stored)
        .map_err(|error| guard_refusal(SpaceNotAllowed::GrantUnreadable(error)))?;
    held_grant_in_store(security, store, binding, device_binding_id, &grant)?;
    Ok(grant)
}

fn space_route_grant(
    security: &SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    device_binding_id: Option<&str>,
    space_id: &facets_sync::SpaceId,
    publish: bool,
) -> Step<SpaceSyncGrant> {
    let authority = store
        .load_space_authority_record(space_id)
        .map_err(|error| guard_refusal(SpaceNotAllowed::RecordLoad(error)))?
        .ok_or_else(|| guard_refusal(SpaceNotAllowed::GrantRequired))?;
    if authority.space_id != *space_id {
        return Err(guard_refusal(SpaceNotAllowed::GrantMismatch));
    }
    let stored = store
        .load_space_grant_record(
            &binding.vault_id,
            &authority.sync_scope_id,
            &authority.sync_stream_id,
        )
        .map_err(|error| guard_refusal(SpaceNotAllowed::RecordLoad(error)))?
        .ok_or_else(|| guard_refusal(SpaceNotAllowed::GrantRequired))?;
    if authority.authority_state == SpaceAuthorityState::Closed {
        return Err(guard_refusal(SpaceNotAllowed::SpaceClosed));
    }
    if stored.grant_state != SpaceGrantState::Active {
        return Err(guard_refusal(SpaceNotAllowed::GrantRevoked));
    }
    let grant = facets_runtime_security_engine::runtime_grant_from_stored(stored)
        .map_err(|error| guard_refusal(SpaceNotAllowed::GrantUnreadable(error)))?;
    if grant.space_id != *space_id
        || grant.scope_id != authority.sync_scope_id
        || grant.stream_id != authority.sync_stream_id
    {
        return Err(guard_refusal(SpaceNotAllowed::GrantMismatch));
    }
    let snapshot = held_grant_in_store(security, store, binding, device_binding_id, &grant)?;
    if publish {
        security
            .validate_space_publish_on_snapshot(&snapshot, &grant)
            .map_err(|error| guard_refusal(SpaceNotAllowed::PublishDenied(error)))?;
    }
    Ok(grant)
}

fn membership_lifecycle_space_grant(
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    space_id: &facets_sync::SpaceId,
) -> Step<SpaceSyncGrant> {
    let authority = store
        .load_space_authority_record(space_id)
        .map_err(|error| guard_refusal(SpaceNotAllowed::RecordLoad(error)))?
        .ok_or_else(|| guard_refusal(SpaceNotAllowed::GrantRequired))?;
    let stored = store
        .load_space_grant_record(
            &binding.vault_id,
            &authority.sync_scope_id,
            &authority.sync_stream_id,
        )
        .map_err(|error| guard_refusal(SpaceNotAllowed::RecordLoad(error)))?
        .ok_or_else(|| guard_refusal(SpaceNotAllowed::GrantRequired))?;
    let state = stored.grant_state;
    if !matches!(
        state,
        SpaceGrantState::Active | SpaceGrantState::RemovalPending
    ) {
        return Err(guard_refusal(SpaceNotAllowed::GrantStateRefused));
    }
    if stored.space_id.as_deref() != Some(space_id)
        || authority.authority_state == SpaceAuthorityState::Closed
        || stored.accepted_epoch != authority.accepted_epoch
    {
        return Err(guard_refusal(SpaceNotAllowed::GrantMismatch));
    }
    let grant = facets_runtime_security_engine::runtime_grant_from_stored(stored)
        .map_err(|error| guard_refusal(SpaceNotAllowed::GrantUnreadable(error)))?;
    Ok(grant)
}

fn held_grant_in_store(
    security: &SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    device_binding_id: Option<&str>,
    grant: &SpaceSyncGrant,
) -> Step<StoredSpaceCapabilitySnapshot> {
    let device_binding_id = snapshot_device_binding_id(security, binding, device_binding_id)
        .map_err(|error| {
            record_space_grant_refusal(security, error.security_failure_diagnostic_class());
            guard_refusal(SpaceNotAllowed::Capability(error))
        })?;
    let snapshot = capability_snapshot(security, store, binding, grant, &device_binding_id)
        .inspect_err(|answer| {
            let class = match answer {
                SpaceAuthorityAnswer::NotAllowed(SpaceNotAllowed::Capability(error)) => {
                    error.security_failure_diagnostic_class()
                }
                _ => SpaceCapabilitySnapshotRefusal::AuthorityBehindGrant
                    .into_security_failure()
                    .security_failure_diagnostic_class(),
            };
            record_space_grant_refusal(security, class);
        })?;
    let stored_grant = load_grant_record_for_authority(
        security,
        store,
        binding,
        &grant.scope_id,
        &grant.stream_id,
    )?;
    if stored_grant.grant_state != SpaceGrantState::Active {
        record_space_grant_refusal(security, crate::RuntimeDiagnosticErrorClass::GRANT_REVOKED);
        return Err(guard_refusal(SpaceNotAllowed::GrantRevoked));
    }
    use crate::RuntimeDiagnosticErrorClass as Class;
    let mismatch = if stored_grant.space_id.as_deref() != Some(grant.space_id.as_str()) {
        Some(Class::WORKSPACE_GRANT_SPACE_MISMATCH)
    } else if stored_grant.account_subject != binding.account_id {
        Some(Class::WORKSPACE_GRANT_ACCOUNT_MISMATCH)
    } else if stored_grant.participant_id != grant.participant_id {
        Some(Class::WORKSPACE_GRANT_PARTICIPANT_MISMATCH)
    } else if stored_grant.space_device_label != grant.device_id {
        Some(Class::WORKSPACE_GRANT_DEVICE_MISMATCH)
    } else if stored_grant.accepted_epoch != grant.accepted_epoch {
        Some(Class::WORKSPACE_GRANT_EPOCH_MISMATCH)
    } else if stored_grant.grant_epoch != grant.grant_epoch {
        Some(Class::WORKSPACE_GRANT_GRANT_EPOCH_MISMATCH)
    } else {
        None
    };
    if let Some(error_class) = mismatch {
        record_space_grant_refusal(security, error_class);
        return Err(guard_refusal(SpaceNotAllowed::GrantMismatch));
    }
    Ok(snapshot)
}

fn load_grant_record_for_authority(
    security: &SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> Step<facets_store::StoredSpaceGrantRecord> {
    store
        .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
        .map_err(|error| {
            security.record_runtime_store_error_causes(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                &error,
            );
            let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
            security.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_GRANT_AUTHORITY_RECORD_LOAD,
                diagnostic_error.diagnostic_class(),
                diagnostic_error.diagnostic_retryable(),
            );
            guard_refusal(SpaceNotAllowed::GrantRecordUnavailable)
        })?
        .ok_or_else(|| guard_refusal(SpaceNotAllowed::GrantRequired))
}

fn snapshot_device_binding_id(
    security: &SecurityEngine,
    binding: &RuntimeAccountBinding,
    device_binding_id: Option<&str>,
) -> Result<String, SecurityFailure> {
    if let Some(device_binding_id) = device_binding_id {
        return Ok(device_binding_id.to_string());
    }
    let context = security.current_context()?;
    if context.account_subject != binding.account_id {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::AccountMismatch,
        ));
    }
    Ok(context.device_binding_id)
}

fn capability_snapshot(
    security: &SecurityEngine,
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
    grant: &SpaceSyncGrant,
    device_binding_id: &str,
) -> Step<StoredSpaceCapabilitySnapshot> {
    security
        .space_capability_snapshot_check(store, binding, grant, device_binding_id)
        .map_err(|refusal| match refusal {
            SpaceCapabilitySnapshotRefusal::AuthorityBehindGrant => SpaceAuthorityAnswer::Wait(
                facets_sync::Wait::Process(facets_sync::ProcessWait::OwnAuthorityCatchUp),
            ),
            SpaceCapabilitySnapshotRefusal::Refused(error) => {
                guard_refusal(SpaceNotAllowed::Capability(error))
            }
        })
}

fn record_space_grant_refusal(
    security: &SecurityEngine,
    error_class: crate::RuntimeDiagnosticErrorClass,
) {
    security.record_runtime_local_failure(
        "sync-authority",
        crate::RuntimeDiagnosticStage::SPACE_GRANT_AUTHORITY,
        error_class,
        false,
    );
}
