use crate::spaces::{RuntimeSpaces, SpacesRuntimeHost};

use crate::RuntimeStoreAccessError;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
pub use facets_store::PROJECT_DOCUMENT_BINDING_PREFIX;
use facets_store::{
    MembershipLifecycleMilestone, MembershipLifecycleObserverRole, StoreError,
    StructureSnapshotSurfaceBindingV1,
};
use facets_sync::SPACE_AUTHORITY_STREAM_ID;

impl<H: SpacesRuntimeHost + ?Sized> RuntimeSpaces<'_, H> {
    pub fn document_lane_admission_facts(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<DocumentLaneAdmissionFacts, RuntimeStoreAccessError> {
        let state = self.authority.state();
        let (binding, _) = self
            .host
            .space_grant_authority_context()
            .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: reason.into(),
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let authority = match store
            .load_document_lane_authority_view(&binding.vault_id, space_id)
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
            }) {
            Ok(Some(authority)) => authority,
            Ok(None)
            | Err(
                StoreError::InvalidAuthorityState { .. } | StoreError::DocumentLaneAuthorityGap(_),
            ) => {
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state,
                    reason: crate::SyncGateRefusal::SpaceGrantRequired,
                })
            }
            Err(error) => return Err(error.into()),
        };
        let recipient_evidence = store
            .list_membership_lifecycle_evidence()
            .map_err(RuntimeStoreAccessError::from)?
            .into_iter()
            .find(|evidence| {
                evidence.space_id == *space_id
                    && evidence.participant_id == authority.local_participant_id
                    && MembershipLifecycle::epochs_match(
                        evidence.admitted_at_epoch,
                        authority.local_grant_epoch,
                    )
                    && evidence.observer_role == MembershipLifecycleObserverRole::Recipient
            });
        Ok(DocumentLaneAdmissionFacts {
            awaiting_read_model_materialization: recipient_evidence.is_some_and(|evidence| {
                !evidence
                    .completed_milestones
                    .contains(MembershipLifecycleMilestone::ReadModelMaterialized)
            }),
        })
    }

    pub fn ensure_project_document_baseline_ready(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), RuntimeStoreAccessError> {
        if self
            .host
            .persisted_active_space_grant_for_stream(space_id, SPACE_AUTHORITY_STREAM_ID)?
            .is_none()
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::SpaceGrantRequired,
            });
        }
        let phase = self
            .host
            .spaces_classify_document_lane_admission(self.document_lane_admission_facts(space_id)?);
        use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::DocumentLaneAdmissionPhase;
        match phase {
            DocumentLaneAdmissionPhase::Runnable => Ok(()),
            DocumentLaneAdmissionPhase::AwaitingNativeStructure => {
                Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::Store(
                        facets_store::SyncGateReason::DocumentsNotYetAvailable,
                        facets_store::StoreSyncGateCause::Direct,
                    ),
                })
            }
        }
    }
}

pub(crate) fn validate_snapshot_surface_binding(
    scope_id: &facets_sync::ScopeId,
    binding: &StructureSnapshotSurfaceBindingV1,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Result<(), StoreError> {
    facets_store::validate_structure_snapshot_surface_binding(scope_id, binding).map_err(
        |diagnostic_discard_error| {
            let diagnostic_discard_step =
                crate::RuntimeDiagnosticErrorClass::SPACES_SNAPSHOT_BINDING_VALIDATE;
            diagnostics.record_runtime_local_failure(
                diagnostic_discard_step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                diagnostic_discard_step,
                false,
            );
            diagnostics.record_runtime_local_failure(
                diagnostic_discard_step.as_str(),
                crate::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::spaces_snapshot_binding_validate_diagnostic_class(&diagnostic_discard_error),
                false,
            );
            StoreError::InvalidEnvelope { cause: facets_store::StoreEnvelopeCause::SnapshotSurfaceBindingValidation(diagnostic_discard_error) }
        },
    )
}

pub fn source_project_id_from_binding(
    scope_id: &facets_sync::ScopeId,
    binding: &facets_store::StoredSurfaceBinding,
) -> Option<String> {
    let mut parts = binding.binding_key.split(':');
    let family = parts.next()?;
    let key_scope_id = parts.next()?;
    let source_project_id = parts.next()?;
    let display_id = parts.next()?;
    if family != "project-document"
        || key_scope_id != scope_id
        || display_id != binding.display_id
        || source_project_id.trim().is_empty()
        || parts.next().is_some()
    {
        return None;
    }
    Some(source_project_id.to_string())
}

pub use facets_runtime_foundation::runtime_foundation::spaces_membership_progress_contracts::DocumentLaneAdmissionFacts;
