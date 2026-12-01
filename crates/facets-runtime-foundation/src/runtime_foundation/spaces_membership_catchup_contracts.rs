use crate::*;
use facets_store::SpaceGrantState;
use facets_sync::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MembershipSyncProgressGrantFact {
    Active,
    RemovalPending,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MembershipSyncProgressObservation {
    pub grant: MembershipSyncProgressGrantFact,
    pub observed_grant: SpaceSyncGrant,
    pub space_id: facets_sync::SpaceId,
    pub authority_transition_pending: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MembershipAuthorityCatchupError {
    ArtifactReceive(MlsArtifactReceiveError),
    Cycle(RuntimeSyncCycleError<RelayClientError>),
}

impl MembershipAuthorityCatchupError {
    pub fn into_membership_authority_catchup_sync_progress_handoff(
        self,
        runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    ) -> crate::SyncProgressExecutorHandoff {
        match self {
            Self::ArtifactReceive(error) => {
                error.into_mls_artifact_receive_sync_progress_handoff(runtime)
            }
            Self::Cycle(error) => {
                crate::runtime_sync_cycle_error_to_sync_progress_handoff(runtime, error)
            }
        }
    }
}

pub enum MembershipAuthorityCatchupProgress {
    ArtifactPending,
    AuthorityControlPending {
        replay: ReplayApplicationReport,
    },
    RemovedMemberCatchupPending,
    SelfRemoved,
    Applied {
        replay: ReplayApplicationReport,
        follow_up_required: bool,
    },
}

pub enum RequiredAuthorityCatchupOutcome {
    Advanced { follow_up_required: bool },
    Waiting,
}

pub enum AuthorityFrontierStepProgress {
    ArtifactPending,
    AuthorityControlPending {
        replay: ReplayApplicationReport,
    },
    TerminalSelfRemovalAuthenticated {
        proof: crate::AuthenticatedTerminalSelfRemovalCommit,
    },
    Applied {
        replay: ReplayApplicationReport,
        follow_up_required: bool,
    },
}

pub struct MembershipAuthorityCatchupContext {
    pub config: ReplayApplyConfig,
    pub authority: SyncAuthorityState,
}

pub struct PersistedSpaceGrantObservation {
    pub grant: SpaceSyncGrant,
    pub state: SpaceGrantState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrozenHeadLane {
    Native,
    Document,
}

impl FrozenHeadLane {
    pub fn of_stream(stream_id: &str) -> Self {
        if stream_id.starts_with(facets_sync::SPACE_DOCUMENT_LANE_STREAM_PREFIX) {
            Self::Document
        } else {
            Self::Native
        }
    }

    pub fn diagnostic_detail(self) -> &'static str {
        match self {
            Self::Native => "space-authority",
            Self::Document => "document-lane",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrozenHeadAhead {
    pub lane: FrozenHeadLane,
    pub relay_sequence: u64,
    pub accepted_cursor_sequence: u64,
}

pub enum ReceivedCommitAuthorizationError {
    Store(facets_store::StoreError),
    Denied,
    ClosureDenied,
}
