use crate::FacetsRuntime;
use facets_runtime_foundation::{
    AuthenticatedTerminalSelfRemovalCommit, MlsArtifactReceiveError, RuntimeSpaceAccessTransition,
    SpaceAccessEvent, SpaceAccessEventDispatch,
};
use facets_runtime_sync_orchestration::sync::space_access_event_reactions::{
    react_to_space_access_event, SpaceAccessEventReactionHost,
};

impl SpaceAccessEventDispatch for FacetsRuntime {
    fn dispatch_space_access_event(
        &self,
        event: SpaceAccessEvent,
    ) -> Result<(), facets_runtime_foundation::RuntimeDiagnosticErrorClass> {
        react_to_space_access_event(self, event)
    }
}

impl SpaceAccessEventReactionHost for FacetsRuntime {
    fn cleanup_space_access_plaintext(
        &self,
        scope_id: &facets_sync::ScopeId,
        reason: &'static str,
    ) -> Result<(), facets_runtime_foundation::FilesRuntimeError> {
        self.files().cleanup_file_plaintext_for_scope(
            Some(scope_id),
            facets_store::FileAuthorityState::WorkspaceGrantRevoked,
            reason,
        )
    }
    fn clear_removed_space_access_selection(&self, space_id: &facets_sync::SpaceId) {
        <Self as crate::spaces::SpacesRuntimeHost>::clear_removed_space_runtime_selection(
            self, space_id,
        )
    }
    fn forget_space_authority_catchup(&self, scope_id: &facets_sync::ScopeId) {
        self.sync.forget_authority_catchup_for_scope(scope_id);
    }
    fn clear_purged_space_access_selection(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<(), facets_runtime_foundation::RuntimeDiagnosticErrorClass> {
        <Self as crate::spaces::SpacesAdmissionExecutionHost>::clear_deleted_space_selection(
            self, space_id,
        )
        .map_err(|_| crate::RuntimeDiagnosticErrorClass::RUNTIME_SELECTION_UNAVAILABLE)
    }
}

impl RuntimeSpaceAccessTransition for FacetsRuntime {
    fn existing_device_access_commit_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
    ) -> Result<bool, MlsArtifactReceiveError> {
        self.mls()
            .mls_existing_device_access_commit_already_applied(scope_id, stream_id, artifact)
    }
    fn record_received_space_access_closure(
        &self,
        proof: &AuthenticatedTerminalSelfRemovalCommit,
        applied: bool,
    ) -> Result<String, MlsArtifactReceiveError> {
        self.mls()
            .mls_record_received_space_access_closure(proof, applied)
    }
    fn load_deferred_space_access_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<AuthenticatedTerminalSelfRemovalCommit>, MlsArtifactReceiveError> {
        self.mls()
            .mls_load_deferred_space_access_closure(scope_id, stream_id)
    }
    fn apply_authenticated_terminal_space_access_commit(
        &self,
        proof: AuthenticatedTerminalSelfRemovalCommit,
    ) -> Result<(), MlsArtifactReceiveError> {
        self.mls()
            .mls_apply_authenticated_terminal_space_access_commit(proof)
    }
}
