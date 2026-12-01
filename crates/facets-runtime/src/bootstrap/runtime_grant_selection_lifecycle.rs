impl FacetsRuntime {
    pub fn bind_account(&self, binding: RuntimeAccountBinding) -> RuntimeCommandReport {
        if binding.account_id.trim().is_empty() || binding.vault_id.trim().is_empty() {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::INVALID_ACCOUNT_BINDING,
            );
        }

        let Ok(mut state) = self.authority.lock_transition_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        if *state == LocalRuntimeState::Locked {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            );
        }
        if *state == LocalRuntimeState::Error {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR,
            );
        }

        let Ok(stored) = self.authority.lock_transition_binding() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_ACCOUNT_BINDING_UNAVAILABLE,
            );
        };
        if stored.as_ref().is_none_or(|existing| existing != &binding) {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_MISMATCH,
            );
        }

        if *state == LocalRuntimeState::Unlocked {
            *state = LocalRuntimeState::AccountBound;
        }
        RuntimeCommandReport::applied(*state)
    }

    pub fn grant_space_sync(&self, grant: SpaceSyncGrant) -> RuntimeCommandReport {
        if !space_grant_is_valid(&grant) {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::INVALID_WORKSPACE_GRANT,
            );
        }
        let Ok(state) = self.authority.lock_transition_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        let state = match self.provider_available_or_lock_state(state) {
            Ok(state) => state,
            Err((state, reason)) => {
                return RuntimeCommandReport::unavailable(state, reason.diagnostic_class());
            }
        };
        let state_snapshot = *state;
        drop(state);
        if let Some(reason) = grant_space_sync_state_refusal(state_snapshot) {
            return RuntimeCommandReport::unavailable(state_snapshot, reason);
        }
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => {
                return RuntimeCommandReport::unavailable(state_snapshot, error.diagnostic_class());
            }
        };
        let selection_refusal = match self.authority.lock_transition_selection() {
            Ok(selection) => space_grant_selection_refusal(&selection, &grant),
            Err(std::sync::PoisonError { .. }) => {
                return RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
                );
            }
        };
        if let Some(reason) = selection_refusal {
            return RuntimeCommandReport::unavailable(state_snapshot, reason);
        }
        if let Err(error) = self
            .security
            .persist_space_grant(&self.store, &binding, &grant)
        {
            return RuntimeCommandReport::unavailable(
                state_snapshot,
                error.security_failure_diagnostic_class(),
            );
        }

        let Ok(mut state) = self.authority.lock_transition_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        if let Some(reason) = grant_space_sync_state_refusal(*state) {
            return RuntimeCommandReport::unavailable(*state, reason);
        }
        let Ok(mut selection) = self.authority.lock_transition_selection() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
            );
        };
        if let Some(reason) = space_grant_selection_refusal(&selection, &grant) {
            return RuntimeCommandReport::unavailable(*state, reason);
        }
        let active_space_id = grant.space_id.clone();
        let next_state = select_runtime_space(&mut selection, grant, *state);
        *state = next_state;
        drop(selection);
        drop(state);
        let _ = self
            .spaces()
            .reconcile_surface_bindings_for_space(&active_space_id);
        RuntimeCommandReport::applied(next_state)
    }

    pub fn enroll_sync(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> RuntimeCommandReport {
        if validate_sync_locator_ids(scope_id, stream_id).is_err() {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::INVALID_SYNC_ENROLLMENT,
            );
        }
        let state = match self.authority.lock_transition_state() {
            Ok(state) => *state,
            Err(std::sync::PoisonError { .. }) => {
                return RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
                );
            }
        };
        if state == LocalRuntimeState::Locked {
            return RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED,
            );
        }
        if let Err(report) = self.selected_grant_for_locator(state, scope_id, stream_id, None) {
            return report;
        }
        let grant = match self.stored_space_grant_authority_reason(scope_id, stream_id) {
            Ok(grant) => grant,
            Err(reason) => {
                return RuntimeCommandReport::unavailable(state, reason.diagnostic_class());
            }
        };

        let Ok(mut state) = self.authority.lock_transition_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        if !local_store_open_for_selection(*state) {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN,
            );
        }
        let Ok(mut selection) = self.authority.lock_transition_selection() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
            );
        };
        if !selection.space_grant().as_ref().is_some_and(|selected| {
            selected.scope_id == grant.scope_id && selected.stream_id == grant.stream_id
        }) {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH,
            );
        }
        selection.replace_sync_enrolled(Some(RuntimeSyncEnrollment::new(scope_id, stream_id)));
        let current_enrollment = selection.sync_enrolled().clone();
        let current_material = selection.runtime_material().clone();
        record_space_runtime_projection(
            &mut selection,
            &grant,
            current_enrollment,
            current_material,
        );
        if *state == LocalRuntimeState::LocalStoreOpen {
            *state = LocalRuntimeState::SyncEnrolled;
        }
        RuntimeCommandReport::applied(*state)
    }

    pub fn mark_runtime_material_ready(
        &self,
        material: RuntimeMaterialHandle,
    ) -> RuntimeCommandReport {
        if !runtime_material_is_valid(&material) {
            return RuntimeCommandReport::unavailable(
                self.authority.state(),
                crate::RuntimeDiagnosticErrorClass::INVALID_RUNTIME_MATERIAL,
            );
        }
        let Ok(state) = self.authority.lock_transition_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        let state = match self.provider_available_or_lock_state(state) {
            Ok(state) => state,
            Err((state, reason)) => {
                return RuntimeCommandReport::unavailable(state, reason.diagnostic_class());
            }
        };
        let state_snapshot = *state;
        drop(state);
        if let Err(report) = self.selected_grant_for_locator(
            state_snapshot,
            &material.scope_id,
            &material.stream_id,
            None,
        ) {
            return report;
        }
        let grant = match self
            .stored_space_grant_authority_reason(&material.scope_id, &material.stream_id)
        {
            Ok(grant) => grant,
            Err(reason) => {
                return RuntimeCommandReport::unavailable(
                    state_snapshot,
                    reason.diagnostic_class(),
                );
            }
        };
        if grant.accepted_epoch != material.epoch {
            return RuntimeCommandReport::unavailable(
                state_snapshot,
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_EPOCH_MISMATCH,
            );
        }

        let Ok(mut state) = self.authority.lock_transition_state() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_STATE_UNAVAILABLE,
            );
        };
        if !local_store_open_for_selection(*state) {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN,
            );
        }
        let Ok(mut selection) = self.authority.lock_transition_selection() else {
            return RuntimeCommandReport::unavailable(
                LocalRuntimeState::Error,
                crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
            );
        };
        if !selection.space_grant().as_ref().is_some_and(|selected| {
            selected.scope_id == grant.scope_id && selected.stream_id == grant.stream_id
        }) {
            return RuntimeCommandReport::unavailable(
                *state,
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH,
            );
        }
        selection.replace_runtime_material(Some(material));
        let current_enrollment = selection.sync_enrolled().clone();
        let current_material = selection.runtime_material().clone();
        record_space_runtime_projection(
            &mut selection,
            &grant,
            current_enrollment,
            current_material,
        );
        *state = LocalRuntimeState::RuntimeMaterialReady;
        RuntimeCommandReport::applied(*state)
    }

    fn selected_grant_for_locator(
        &self,
        state: LocalRuntimeState,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        accepted_epoch: Option<u64>,
    ) -> Result<SpaceSyncGrant, RuntimeCommandReport> {
        if !self
            .authority
            .space_grant_matches(scope_id, stream_id, accepted_epoch)
        {
            return Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH,
            ));
        }
        let grant = match self.authority.lock_transition_selection() {
            Ok(selection) => selection.space_grant().clone(),
            Err(std::sync::PoisonError { .. }) => {
                return Err(RuntimeCommandReport::unavailable(
                    LocalRuntimeState::Error,
                    crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_UNAVAILABLE,
                ));
            }
        };
        match grant {
            Some(grant)
                if grant.scope_id == *scope_id
                    && grant.stream_id == stream_id
                    && accepted_epoch.is_none_or(|epoch| grant.accepted_epoch == epoch) =>
            {
                Ok(grant)
            }
            _ => Err(RuntimeCommandReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_MISMATCH,
            )),
        }
    }
}

fn space_grant_is_valid(grant: &SpaceSyncGrant) -> bool {
    !grant.space_id.trim().is_empty()
        && !grant.scope_id.trim().is_empty()
        && !grant.stream_id.trim().is_empty()
        && !grant.participant_id.trim().is_empty()
        && !grant.device_id.trim().is_empty()
        && grant.accepted_epoch > 0
        && grant.grant_epoch > 0
}

fn grant_space_sync_state_refusal(
    state: LocalRuntimeState,
) -> Option<crate::RuntimeDiagnosticErrorClass> {
    match state {
        LocalRuntimeState::Locked => {
            Some(crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED)
        }
        LocalRuntimeState::Error => Some(crate::RuntimeDiagnosticErrorClass::RUNTIME_ERROR),
        _ => None,
    }
}

fn space_grant_selection_refusal(
    selection: &RuntimeSelectionState,
    grant: &SpaceSyncGrant,
) -> Option<crate::RuntimeDiagnosticErrorClass> {
    match space_id_for_projection_locator(selection, &grant.scope_id, &grant.stream_id) {
        ProjectionLocatorResolution::Resolved(existing)
            if grant.accepted_epoch < existing.accepted_epoch =>
        {
            Some(crate::RuntimeDiagnosticErrorClass::WORKSPACE_GRANT_ROLLBACK)
        }
        ProjectionLocatorResolution::Ambiguous => {
            Some(crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_PROJECTIONS_AMBIGUOUS)
        }
        ProjectionLocatorResolution::Resolved(_) | ProjectionLocatorResolution::None => None,
    }
}

fn local_store_open_for_selection(state: LocalRuntimeState) -> bool {
    matches!(
        state,
        LocalRuntimeState::LocalStoreOpen
            | LocalRuntimeState::SyncEnrolled
            | LocalRuntimeState::RuntimeMaterialReady
    )
}

fn runtime_material_is_valid(material: &RuntimeMaterialHandle) -> bool {
    !material.material_id.trim().is_empty()
        && !material.scope_id.trim().is_empty()
        && !material.stream_id.trim().is_empty()
        && material.epoch > 0
}
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::runtime_foundation::local_authority_contracts::RuntimeMaterialHandle;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{FacetsRuntime, RuntimeSyncEnrollment};
use facets_crypto::validate_sync_locator_ids;
use facets_runtime_foundation::runtime_authority::selection_lifecycle::select_runtime_space;
use facets_runtime_foundation::runtime_authority::selection_lifecycle::{
    record_space_runtime_projection, space_id_for_projection_locator, ProjectionLocatorResolution,
};
use facets_runtime_foundation::RuntimeSelectionState;
