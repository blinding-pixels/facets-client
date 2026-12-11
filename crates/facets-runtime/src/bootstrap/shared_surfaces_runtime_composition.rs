use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::shared_surfaces::{RuntimeSharedSurfaces, SharedSurfacesRuntimeHost};
use crate::{FacetsRuntime, RuntimeStoreAccessError};
use facets_store::NewDerivedSyncStreamEnrollment;

impl FacetsRuntime {
    pub fn shared_surfaces(&self) -> RuntimeSharedSurfaces<'_, Self> {
        RuntimeSharedSurfaces::new(self.authority.gate(), &self.store, &self.diagnostics, self)
    }
}

impl SharedSurfacesRuntimeHost for FacetsRuntime {
    fn enroll_derived_sync_stream_from_verified_authority(
        &self,
        space_id: &facets_sync::SpaceId,
        derived_stream_id: &str,
    ) -> Result<SpaceSyncGrant, RuntimeStoreAccessError> {
        let state = self.authority.state();
        if crate::project_documents::space_document_lane_space_id(derived_stream_id).is_some() {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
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
        let structure_grant = self.authorized_space_grant_for_space_in_store(
            store.as_mut(),
            &binding,
            &current_device_binding_id,
            space_id,
            state,
        )?;
        if structure_grant.space_id != *space_id || structure_grant.stream_id == derived_stream_id {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }
        let snapshot = store
            .load_space_capability_snapshot(space_id)
            .map_err(RuntimeStoreAccessError::from)?
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::SpaceCapabilityRequired,
                ),
            })?;
        if snapshot.authority.sync_scope_id != structure_grant.scope_id
            || snapshot.authority.sync_stream_id != structure_grant.stream_id
        {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: crate::SyncGateRefusal::SpaceGrantMismatch,
            });
        }

        let enrollment = store
            .enroll_derived_sync_stream(NewDerivedSyncStreamEnrollment {
                vault_id: binding.vault_id,
                account_subject: binding.account_id,
                space_id: space_id.clone(),
                structure_scope_id: structure_grant.scope_id,
                structure_stream_id: structure_grant.stream_id,
                derived_stream_id: derived_stream_id.to_string(),
            })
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
        facets_runtime_security_engine::runtime_grant_from_stored(enrollment.space_grant).map_err(
            |error| RuntimeStoreAccessError::SyncGateFailed {
                state,
                reason: error.into(),
            },
        )
    }

    fn capture_target_spaces_read_model(
        &self,
    ) -> Result<crate::spaces_read_model::QuerySpacesReadModelResponse, RuntimeStoreAccessError>
    {
        self.spaces_read_model().load_spaces_read_model()
    }

    fn show_arrived_notices(&self, notices: Vec<facets_store::AccountNotification>) {
        for notice in notices {
            let Ok(summary) = serde_json::from_str::<serde_json::Value>(&notice.summary_json)
            else {
                continue;
            };
            let text = |key: &str| summary[key].as_str().map(str::to_string);
            let Some(arrived) = crate::Notice::arrived(
                &notice.reason,
                &text("title").unwrap_or_default(),
                text("displaySpaceName"),
                text("memberName"),
            ) else {
                continue;
            };
            if let Err(denial) = self.background().background_enqueue_product_notification(
                notice.notification_id,
                notice.space_id,
                text("routePath"),
                arrived,
                false,
            ) {
                self.diagnostics.record_runtime_local_failure(
                    "notices-publication",
                    crate::RuntimeDiagnosticStage::NOTICES_PUBLICATION,
                    denial.diagnostic_class(),
                    false,
                );
            }
        }
    }
}
