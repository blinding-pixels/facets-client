use crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant;
use crate::{
    AsyncMembershipReconciliationTransport, MembershipReconciliationDrainError,
    MlsArtifactReceiveError,
};
use facets_sync::{AsyncRelayTransport, RelayClientError, RelayFailureClass};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrozenRelayHeads {
    pub heads: Vec<facets_sync::ScopeFrozenRelayHead>,
}

impl FrozenRelayHeads {
    pub fn native(grant: &SpaceSyncGrant, relay_sequence: u64) -> Self {
        Self {
            heads: vec![facets_sync::ScopeFrozenRelayHead {
                stream_id: grant.stream_id.clone(),
                relay_sequence,
            }],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaughtUpMarker {
    pub frozen_heads: FrozenRelayHeads,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatchUp {
    Reached(CaughtUpMarker),
    NewerEpoch,
    Pending,
}

pub struct RelayAcceptance<T = facets_sync::SpaceMembershipReconciliationResponse> {
    pub response: T,
}

pub struct AuthorityChangeFreezeReceipt {
    pub response: facets_sync::SpaceMembershipFreezeResponse,
}

pub enum AuthorityChangeFreeze {
    Membership(facets_sync::SpaceMembershipFreezeRequest),
    Closure(facets_sync::SpaceClosureFreezeRequest),
}

pub enum ControlPublication {
    Ready,
    Terminal,
    Retryable(String),
}

pub enum AuthorityChangeCatchUp {
    Authoring {
        grant: SpaceSyncGrant,
        frozen_heads: Option<FrozenRelayHeads>,
    },
    Removal {
        scope_id: facets_sync::ScopeId,
        stream_id: String,
        removal_epoch: u64,
        frozen_heads: FrozenRelayHeads,
        removes_this_device: bool,
        live_generation: Option<u64>,
    },
    EntitledReplay {
        config: facets_sync::ReplayApplyConfig,
        authority: facets_sync::SyncAuthorityState,
        live_generation: Option<u64>,
    },
}

pub struct RemovalCommitCutoff {
    pub frozen_heads: Vec<facets_sync::ScopeFrozenRelayHead>,
    pub removes_this_device: bool,
}

pub enum AuthorityChangeCatchUpError {
    Artifact(MlsArtifactReceiveError),
    Replay(facets_sync::ReplayApplyError<RelayClientError, crate::RuntimeStoreAccessError>),
}

pub trait SpaceAuthorityChangeDelivery {
    fn publish_control<T>(
        &self,
        grant: &SpaceSyncGrant,
        transport: &mut T,
        now_unix_ms: u64,
        attempt_count: u64,
    ) -> impl std::future::Future<
        Output = Result<ControlPublication, MembershipReconciliationDrainError<RelayClientError>>,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized;

    fn freeze_for_authority_change<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        request: AuthorityChangeFreeze,
    ) -> impl std::future::Future<Output = Result<AuthorityChangeFreezeReceipt, RelayClientError>>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized;

    fn catch_up_through<T>(
        &self,
        transport: &mut T,
        request: AuthorityChangeCatchUp,
    ) -> impl std::future::Future<Output = Result<CatchUp, AuthorityChangeCatchUpError>>
    where
        T: AsyncRelayTransport<Error = RelayClientError> + ?Sized;

    fn catch_up_through_blocking(
        &self,
        scope_id: &facets_sync::ScopeId,
        frozen_heads: &FrozenRelayHeads,
    ) -> Result<Option<crate::FrozenHeadAhead>, facets_store::StoreError>;

    fn unresolved_authority_change_cutoff(
        &self,
        scope_id: &facets_sync::ScopeId,
        stream_id: &str,
        frozen_heads: &[facets_sync::ScopeFrozenRelayHead],
    ) -> Result<Option<crate::FrozenHeadAhead>, MlsArtifactReceiveError>;

    fn submit_reconciliation<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        request: facets_sync::SpaceMembershipReconciliationRequest,
    ) -> impl std::future::Future<Output = Result<RelayAcceptance, RelayClientError>>
    where
        T: AsyncMembershipReconciliationTransport + ?Sized;

    fn submit_closure_reconciliation<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
        request: facets_sync::SpaceClosureReconciliationRequest,
    ) -> impl std::future::Future<
        Output = Result<
            RelayAcceptance<facets_sync::SpaceClosureReconciliationResponse>,
            RelayClientError,
        >,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized;

    fn fetch_authority_change_roster<T>(
        &self,
        space_id: &facets_sync::SpaceId,
        transport: &mut T,
    ) -> impl std::future::Future<
        Output = Result<facets_sync::SpaceMembershipRosterResponse, RelayClientError>,
    >
    where
        T: AsyncMembershipReconciliationTransport + ?Sized;

    fn classify_authority_change_failure<T>(
        &self,
        transport: &T,
        error: &RelayClientError,
    ) -> RelayFailureClass
    where
        T: AsyncMembershipReconciliationTransport + ?Sized;
    fn reserve_admission_epoch<
        T: crate::cloud_session::transport::BlockingEpochReservationTransport,
    >(
        &self,
        transport: T,
    ) -> Result<facets_sync::ScopeEpochReservationResponse, RelayClientError>;
    fn preflight_admission<
        T: crate::cloud_session::transport::BlockingMembershipPreflightTransport,
    >(
        &self,
        transport: T,
    ) -> Result<facets_sync::SpaceAdmissionPreflightResponse, RelayClientError>;
    fn submit_admission_reconciliation<
        T: crate::cloud_session::transport::BlockingMembershipReconciliationTransport,
    >(
        &self,
        transport: T,
    ) -> Result<facets_sync::SpaceMembershipReconciliationResponse, RelayClientError>;
}
