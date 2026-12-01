pub(crate) use facets_store::{decode_structure_snapshot_v2, encode_structure_snapshot_v2};

use facets_store::{
    DerivedStructureSnapshotPublicationSource, StoreError, StructureSnapshotDocumentBaselineV2,
    StructureSnapshotProjectV1, StructureSnapshotSpaceV1, StructureSnapshotSurfaceBindingV1,
    StructureSnapshotV2, STRUCTURE_SNAPSHOT_SCHEMA_V2,
};

use super::projection_snapshots::{
    source_project_id_from_binding, validate_snapshot_surface_binding,
};

pub(crate) fn prepare_join_bundle_structure_snapshot_v2(
    source: DerivedStructureSnapshotPublicationSource,
    target_epoch: u64,
    receive_cursor: u64,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<StructureSnapshotV2, StoreError> {
    if target_epoch == 0 || source.own_document_bootstrap_pending {
        return Err(StoreError::InvalidAuthorityState {
            cause: facets_store::StoreSyncAuthorityCause::Direct,
        });
    }
    let document_baseline = StructureSnapshotDocumentBaselineV2 {
        epoch: target_epoch,
        document_history_generation: source.document_history_generation.clone(),
        receive_cursor,
        document_ids: structure_snapshot_document_ids(&source),
    };
    structure_snapshot_v2_with_document_baseline(
        source,
        target_epoch,
        document_baseline,
        diagnostics,
    )
}

fn structure_snapshot_document_ids(
    source: &DerivedStructureSnapshotPublicationSource,
) -> Vec<String> {
    source
        .bindings
        .iter()
        .map(|binding| binding.stream_id.clone())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn structure_snapshot_v2_with_document_baseline(
    source: DerivedStructureSnapshotPublicationSource,
    snapshot_epoch: u64,
    document_baseline: StructureSnapshotDocumentBaselineV2,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<StructureSnapshotV2, StoreError> {
    let mut surface_bindings = Vec::with_capacity(source.bindings.len());
    for binding in source.bindings {
        let source_project_id = source_project_id_from_binding(
            &facets_sync::ScopeId::for_space(&source.space.space_id),
            &binding,
        )
        .ok_or(StoreError::InvalidEnvelope {
            cause: facets_store::StoreEnvelopeCause::Direct,
        })?;
        let snapshot_binding = StructureSnapshotSurfaceBindingV1 {
            binding_key: binding.binding_key,
            stream_id: binding.stream_id,
            display_id: binding.display_id,
            source_project_id,
        };
        validate_snapshot_surface_binding(
            &facets_sync::ScopeId::for_space(&source.space.space_id),
            &snapshot_binding,
            diagnostics,
        )?;
        surface_bindings.push(snapshot_binding);
    }
    Ok(StructureSnapshotV2 {
        schema: STRUCTURE_SNAPSHOT_SCHEMA_V2.to_string(),
        space_id: source.space.space_id.clone(),
        snapshot_epoch,
        native_history_generation: source.native_history_generation,
        native_receive_cursor: source.native_accepted_cursor_sequence,
        space: StructureSnapshotSpaceV1 {
            space_id: source.space.space_id,
            display_name: source.space.display_name,
            color_tone: source.space.color_tone,
            is_visible: source.space.is_visible,
            owner_account_subject: source.space.owner_account_subject,
        },
        projects: source
            .projects
            .into_iter()
            .map(|project| StructureSnapshotProjectV1 {
                project_id: project.project_id,
                space_id: project.space_id,
                display_name: project.display_name,
                is_pinned: project.is_pinned,
                is_accessible: project.is_accessible,
                visible_order: project.visible_order,
            })
            .collect(),
        surface_bindings,
        document_baseline,
    })
}
