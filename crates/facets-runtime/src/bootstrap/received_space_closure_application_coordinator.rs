use facets_store::StoreError;

use crate::{FacetsRuntime, MlsArtifactReceiveError};

impl FacetsRuntime {
    pub(crate) fn apply_local_space_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        closed_at_epoch: u64,
    ) -> Result<(), MlsArtifactReceiveError> {
        let binding = self
            .authority
            .lock_transition_binding()
            .map_err(|std::sync::PoisonError { .. }| {
                MlsArtifactReceiveError::Store(
                    StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    }
                    .into(),
                )
            })?
            .clone()
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidVaultAuthorityState {
                    cause: facets_store::StoreVaultAuthorityCause::Direct,
                }
                .into(),
            ))?;
        let grant = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .load_space_grant_record(&binding.vault_id, scope_id, stream_id)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidVaultAuthorityState {
                    cause: facets_store::StoreVaultAuthorityCause::Direct,
                }
                .into(),
            ))?;
        let space_id = grant
            .space_id
            .clone()
            .ok_or(MlsArtifactReceiveError::Store(
                StoreError::InvalidSpaceAuthorityState {
                    cause: facets_store::StoreSpaceAuthorityCause::Direct,
                }
                .into(),
            ))?;
        self.store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?
            .apply_local_space_closure(facets_store::LocalSpaceClosureTransition {
                vault_id: binding.vault_id,
                space_id: space_id.clone(),
                scope_id: scope_id.clone(),
                closed_at_epoch,
            })
            .map_err(|error| MlsArtifactReceiveError::Store(error.into()))?;
        facets_runtime_foundation::SpaceAccessEventDispatch::dispatch_space_access_event(
            self,
            facets_runtime_foundation::SpaceAccessEvent::Closed {
                scope_id: scope_id.clone(),
                space_id,
            },
        )
        .map_err(|reason| {
            MlsArtifactReceiveError::Store(crate::RuntimeStoreAccessError::SyncGateFailed {
                state: crate::runtime_foundation::command_status::LocalRuntimeState::Error,
                reason: crate::SyncGateRefusal::StoreFailed(reason.into()),
            })
        })
    }
}
