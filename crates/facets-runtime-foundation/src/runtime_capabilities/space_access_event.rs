use crate::{AuthenticatedTerminalSelfRemovalCommit, MlsArtifactReceiveError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceAccessEvent {
    Closed {
        space_id: facets_sync::SpaceId,
        scope_id: facets_sync::ScopeId,
    },
    SelfRemoved {
        space_id: facets_sync::SpaceId,
        scope_id: facets_sync::ScopeId,
    },
    Forgetting {
        space_id: facets_sync::SpaceId,
        scope_id: facets_sync::ScopeId,
    },
    Purged {
        space_id: facets_sync::SpaceId,
    },
}

pub trait SpaceAccessEventDispatch {
    fn dispatch_space_access_event(
        &self,
        event: SpaceAccessEvent,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass>;
}

pub trait RuntimeSpaceAccessTransition {
    fn existing_device_access_commit_already_applied(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        artifact: &facets_sync::StoredMlsArtifact,
    ) -> Result<bool, MlsArtifactReceiveError>;
    fn record_received_space_access_closure(
        &self,
        proof: &AuthenticatedTerminalSelfRemovalCommit,
        applied: bool,
    ) -> Result<String, MlsArtifactReceiveError>;
    fn load_deferred_space_access_closure(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
    ) -> Result<Option<AuthenticatedTerminalSelfRemovalCommit>, MlsArtifactReceiveError>;
    fn apply_authenticated_terminal_space_access_commit(
        &self,
        proof: AuthenticatedTerminalSelfRemovalCommit,
    ) -> Result<(), MlsArtifactReceiveError>;
}
