use std::collections::BTreeMap;

use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};
use crate::RuntimeStoreAccessError;
use facets_store::{
    DerivedStructureRetainedNativeUpdate, DerivedStructureRetainedProjectionEffect,
    DocumentJoinBundleInstallOutcome, JoinBundleStructureInstall, StoreError,
    StoredHostProjectStructureRecord, StoredHostSpaceStructureRecord, StoredSurfaceBinding,
};
use facets_sync::SPACE_AUTHORITY_STREAM_ID;

use super::structure_snapshot_document_baseline::{
    encode_structure_snapshot_v2, prepare_join_bundle_structure_snapshot_v2,
};

struct ConfirmedStructureFold {
    space: StoredHostSpaceStructureRecord,
    projects: BTreeMap<String, StoredHostProjectStructureRecord>,
    bindings: BTreeMap<String, StoredSurfaceBinding>,
}

impl ConfirmedStructureFold {
    fn from_base(
        live_space: StoredHostSpaceStructureRecord,
        base: Option<&facets_store::StructureSnapshotV2>,
    ) -> Self {
        let mut fold = Self {
            space: live_space,
            projects: BTreeMap::new(),
            bindings: BTreeMap::new(),
        };
        let Some(base) = base else {
            return fold;
        };
        fold.space.display_name = base.space.display_name.clone();
        fold.space.color_tone = base.space.color_tone.clone();
        fold.space.is_visible = base.space.is_visible;
        fold.space.owner_account_subject = base.space.owner_account_subject.clone();
        for project in &base.projects {
            fold.projects.insert(
                project.project_id.clone(),
                StoredHostProjectStructureRecord {
                    project_id: project.project_id.clone(),
                    space_id: project.space_id.clone(),
                    display_name: project.display_name.clone(),
                    is_pinned: project.is_pinned,
                    is_accessible: project.is_accessible,
                    visible_order: project.visible_order,
                    created_at_unix_ms: 0,
                    updated_at_unix_ms: 0,
                },
            );
        }
        for binding in &base.surface_bindings {
            fold.bindings.insert(
                binding.binding_key.clone(),
                StoredSurfaceBinding {
                    scope_id: facets_sync::ScopeId::for_space(&base.space_id),
                    binding_key: binding.binding_key.clone(),
                    stream_id: binding.stream_id.clone(),
                    display_id: binding.display_id.clone(),
                    updated_at_unix_ms: 0,
                },
            );
        }
        fold
    }

    fn apply_confirmed_effect(&mut self, effect: DerivedStructureRetainedProjectionEffect) {
        match effect {
            DerivedStructureRetainedProjectionEffect::Carrier => {}
            DerivedStructureRetainedProjectionEffect::UpsertProject { space, project } => {
                self.space.display_name = space.display_name;
                self.space.color_tone = space.color_tone;
                self.space.is_visible = space.is_visible;
                self.space.owner_account_subject = space.owner_account_subject;
                self.projects.insert(
                    project.project_id.clone(),
                    StoredHostProjectStructureRecord {
                        project_id: project.project_id,
                        space_id: project.space_id,
                        display_name: project.display_name,
                        is_pinned: project.is_pinned,
                        is_accessible: project.is_accessible,
                        visible_order: project.visible_order,
                        created_at_unix_ms: 0,
                        updated_at_unix_ms: 0,
                    },
                );
            }
            DerivedStructureRetainedProjectionEffect::AnnounceSurfaceBinding { binding } => {
                self.bindings.insert(
                    binding.binding_key.clone(),
                    StoredSurfaceBinding {
                        scope_id: binding.scope_id,
                        binding_key: binding.binding_key,
                        stream_id: binding.stream_id,
                        display_id: binding.display_id,
                        updated_at_unix_ms: 0,
                    },
                );
            }
            DerivedStructureRetainedProjectionEffect::RemoveSurfaceBinding { binding } => {
                self.bindings.remove(&binding.binding_key);
            }
        }
    }
}

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub(crate) fn join_bundle_confirmed_structure(
        &self,
        vault_id: &str,
        space_id: &facets_sync::SpaceId,
    ) -> Result<facets_store::DerivedStructureSnapshotPublicationSource, RuntimeStoreAccessError>
    {
        let scope_id = facets_sync::ScopeId::for_space(space_id);
        let (mut source, stored_fold) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)?;
            let source = store
                .load_join_bundle_structure_source(vault_id, space_id).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })?
                .ok_or(StoreError::InvalidAuthorityState { cause: facets_store::StoreSyncAuthorityCause::Direct })?;
            let fold = store
                .load_structure_publication_fold(&scope_id)
                .inspect_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        error,
                    );
                })?;
            (source, fold)
        };
        let base = stored_fold.base;
        let confirmed = stored_fold
            .updates
            .into_iter()
            .map(|update| DerivedStructureRetainedNativeUpdate {
                local_sequence: update.sequence,
                update_bytes: update.update_bytes,
            })
            .collect::<Vec<_>>();
        let mut fold = ConfirmedStructureFold::from_base(source.space.clone(), base.as_ref());
        for update in
            self.prepare_derived_structure_retained_projection_updates(space_id, &confirmed)?
        {
            fold.apply_confirmed_effect(update.effect);
        }
        source.space = fold.space;
        source.projects = fold.projects.into_values().collect();
        source.bindings = fold.bindings.into_values().collect();
        Ok(source)
    }

    pub(crate) fn join_bundle_structure_state(
        &self,
        source: &facets_store::DerivedStructureSnapshotPublicationSource,
        seal_epoch: u64,
    ) -> Result<Vec<u8>, RuntimeStoreAccessError> {
        let snapshot = prepare_join_bundle_structure_snapshot_v2(
            source.clone(),
            seal_epoch,
            source.document_receive_cursor,
            self.diagnostics,
        )
        .inspect_err(|error| {
            self.diagnostics.record_store_error_causes(
                facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                error,
            );
        })?;
        Ok(encode_structure_snapshot_v2(&snapshot).map_err(|diagnostic_discard_error| { let diagnostic_discard_cause = crate::RuntimeDiagnosticErrorClass::spaces_join_structure_encode_diagnostic_class(&diagnostic_discard_error);
self.diagnostics.record_runtime_local_failure(diagnostic_discard_cause.as_str(), crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, diagnostic_discard_cause, false,);  { self.diagnostics.record_runtime_local_cause(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, facets_runtime_foundation::RuntimeDiagnosticErrorClass::STORE_ENVELOPE_JOIN_BUNDLE_STRUCTURE_ENCODE, facets_runtime_foundation::runtime_structure_snapshot_v2_codec_error_class(&diagnostic_discard_error), false); StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::Direct } } })?)
    }

    pub fn install_join_bundle_structure_entry(
        &self,
        entry: facets_runtime_foundation::JoinBundleDomainEntry,
    ) -> Result<DocumentJoinBundleInstallOutcome, RuntimeStoreAccessError> {
        let (binding, _) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: reason.into(),
            })?;
        let space_id = entry.settlement.space_id.clone();
        let scope_id = facets_sync::ScopeId::for_space(&space_id);
        let held_native_updates = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .replay_updates(&scope_id, SPACE_AUTHORITY_STREAM_ID, None, None)?
            .into_iter()
            .map(|update| DerivedStructureRetainedNativeUpdate {
                local_sequence: update.sequence,
                update_bytes: update.update_bytes,
            })
            .collect::<Vec<_>>();
        let retained_projection_updates = self
            .prepare_derived_structure_retained_projection_updates(
                &space_id,
                &held_native_updates,
            )?;
        Ok(self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)?
            .install_join_bundle_structure(JoinBundleStructureInstall {
                vault_id: binding.vault_id,
                settlement: entry.settlement,
                seal_epoch: entry.seal_epoch,
                snapshot_bytes: entry.full_state,
                retained_projection_updates,
            }).inspect_err(|error| { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); }).inspect(|outcome| { if let facets_store::DocumentJoinBundleInstallOutcome::Refused(facets_store::DocumentJoinBundleRefusal::FullStateInvalid { cause: Some(cause) }) = outcome { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, facets_runtime_foundation::runtime_structure_snapshot_v2_codec_error_class(cause), false); } })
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
            })?)
    }
}
