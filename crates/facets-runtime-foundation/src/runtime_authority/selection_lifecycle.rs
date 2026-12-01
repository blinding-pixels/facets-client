use crate::runtime_foundation::local_authority_contracts::RuntimeMaterialHandle;
use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{RuntimeSelectionState, RuntimeSyncEnrollment, SpaceRuntimeProjection};

pub struct ProjectionLocatorMatch {
    pub space_id: facets_sync::SpaceId,
    pub accepted_epoch: u64,
}

pub enum ProjectionLocatorResolution {
    None,
    Resolved(ProjectionLocatorMatch),
    Ambiguous,
}

pub fn record_space_runtime_projection(
    selection: &mut RuntimeSelectionState,
    grant: &SpaceSyncGrant,
    sync_enrolled: Option<RuntimeSyncEnrollment>,
    runtime_material: Option<RuntimeMaterialHandle>,
) {
    selection.space_runtime_projections.insert(
        grant.space_id.clone(),
        SpaceRuntimeProjection {
            grant: grant.clone(),
            sync_enrolled,
            runtime_material,
        },
    );
}

pub(super) fn restore_space_runtime_projection(
    selection: &mut RuntimeSelectionState,
    grant: &SpaceSyncGrant,
) -> (Option<RuntimeSyncEnrollment>, Option<RuntimeMaterialHandle>) {
    match selection
        .space_runtime_projections
        .get_mut(grant.space_id.as_str())
    {
        Some(projection) if projection.grant == *grant => (
            projection.sync_enrolled.clone(),
            projection.runtime_material.clone(),
        ),
        Some(projection) => {
            projection.grant = grant.clone();
            projection.sync_enrolled = None;
            projection.runtime_material = None;
            (None, None)
        }
        None => {
            record_space_runtime_projection(selection, grant, None, None);
            (None, None)
        }
    }
}

pub fn space_id_for_projection_locator(
    selection: &RuntimeSelectionState,
    scope_id: &facets_sync::ScopeId,
    stream_id: &str,
) -> ProjectionLocatorResolution {
    let mut resolved = selection
        .space_grant
        .as_ref()
        .filter(|grant| grant.scope_id == *scope_id && grant.stream_id == stream_id)
        .map(|grant| ProjectionLocatorMatch {
            space_id: grant.space_id.clone(),
            accepted_epoch: grant.accepted_epoch,
        });

    for (space_id, projection) in
        selection
            .space_runtime_projections
            .iter()
            .filter(|(_, projection)| {
                projection.grant.scope_id == *scope_id && projection.grant.stream_id == stream_id
            })
    {
        match resolved.as_ref() {
            None => {
                resolved = Some(ProjectionLocatorMatch {
                    space_id: space_id.clone(),
                    accepted_epoch: projection.grant.accepted_epoch,
                });
            }
            Some(existing)
                if existing.space_id == *space_id
                    && existing.accepted_epoch == projection.grant.accepted_epoch => {}
            Some(_) => return ProjectionLocatorResolution::Ambiguous,
        }
    }

    resolved
        .map(ProjectionLocatorResolution::Resolved)
        .unwrap_or(ProjectionLocatorResolution::None)
}

pub fn clear_runtime_material_across_spaces(selection: &mut RuntimeSelectionState) {
    selection.sync_enrolled = None;
    selection.runtime_material = None;
    for projection in selection.space_runtime_projections.values_mut() {
        projection.sync_enrolled = None;
        projection.runtime_material = None;
    }
}

pub fn reset_runtime_space_projections(selection: &mut RuntimeSelectionState) {
    selection.space_grant = None;
    clear_runtime_material_across_spaces(selection);
    selection.space_runtime_projections.clear();
}

pub fn clear_runtime_projection_for_space(
    selection: &mut RuntimeSelectionState,
    space_id: &facets_sync::SpaceId,
) {
    selection.space_runtime_projections.remove(space_id);
}

use crate::runtime_foundation::command_status::LocalRuntimeState;

pub fn select_runtime_space(
    selection: &mut RuntimeSelectionState,
    next_grant: SpaceSyncGrant,
    current_state: LocalRuntimeState,
) -> LocalRuntimeState {
    if matches!(
        current_state,
        LocalRuntimeState::Locked | LocalRuntimeState::Error
    ) {
        return current_state;
    }
    let active_grant = selection.space_grant.clone();
    if let Some(active_grant) = active_grant.as_ref() {
        record_space_runtime_projection(
            selection,
            active_grant,
            selection.sync_enrolled.clone(),
            selection.runtime_material.clone(),
        );
    }

    let (mut restored_enrollment, restored_material) =
        restore_space_runtime_projection(selection, &next_grant);
    if restored_enrollment.is_none()
        && restored_material.is_none()
        && active_grant.as_ref().is_some_and(|active_grant| {
            active_grant.space_id == next_grant.space_id
                && active_grant.scope_id == next_grant.scope_id
                && active_grant.stream_id == next_grant.stream_id
        })
    {
        restored_enrollment = selection.sync_enrolled.clone();
        record_space_runtime_projection(selection, &next_grant, restored_enrollment.clone(), None);
    }
    selection.space_grant = Some(next_grant);
    selection.sync_enrolled = restored_enrollment;
    selection.runtime_material = restored_material;

    selected_space_state(current_state, selection)
}

fn selected_space_state(
    current_state: LocalRuntimeState,
    selection: &RuntimeSelectionState,
) -> LocalRuntimeState {
    if matches!(
        current_state,
        LocalRuntimeState::Paused | LocalRuntimeState::Offline
    ) {
        return current_state;
    }
    if selection.runtime_material.is_some() {
        return LocalRuntimeState::RuntimeMaterialReady;
    }
    if selection.sync_enrolled.is_some() {
        return LocalRuntimeState::SyncEnrolled;
    }
    if matches!(
        current_state,
        LocalRuntimeState::LocalStoreOpen
            | LocalRuntimeState::SyncEnrolled
            | LocalRuntimeState::RuntimeMaterialReady
    ) {
        return LocalRuntimeState::LocalStoreOpen;
    }

    LocalRuntimeState::SpaceGranted
}
