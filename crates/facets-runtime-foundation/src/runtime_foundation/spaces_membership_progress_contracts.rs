use crate::*;
use facets_store::StoreError;
use facets_sync::*;
use std::{collections::BTreeSet, fmt, time::Duration};

#[derive(Clone, PartialEq, Eq)]
pub enum ConfiguredSyncProgressScopeSelection {
    AllAuthorizedScopes,
    DueScopes(BTreeSet<RuntimeLiveSyncWakeHint>),
    LiveHintScopes(BTreeSet<RuntimeLiveSyncWakeHint>),
}

impl ConfiguredSyncProgressScopeSelection {
    pub fn selects_account_invite_obligations(&self) -> bool {
        matches!(self, Self::AllAuthorizedScopes)
    }

    pub fn selects_global_invite_package_uploads(&self) -> bool {
        matches!(self, Self::AllAuthorizedScopes | Self::DueScopes(_))
    }

    pub fn hinted_scopes(&self) -> Option<BTreeSet<facets_sync::ScopeId>> {
        match self {
            Self::AllAuthorizedScopes | Self::DueScopes(_) => None,
            Self::LiveHintScopes(hints) => {
                Some(hints.iter().map(|hint| hint.scope_id.clone()).collect())
            }
        }
    }
}

impl fmt::Debug for ConfiguredSyncProgressScopeSelection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AllAuthorizedScopes => formatter.write_str("AllAuthorizedScopes"),
            Self::DueScopes(hints) => formatter
                .debug_struct("DueScopes")
                .field("hint_count", &hints.len())
                .finish(),
            Self::LiveHintScopes(hints) => formatter
                .debug_struct("LiveHintScopes")
                .field("scope_count", &hints.len())
                .finish(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SyncProgressBudget {
    pub max_steps: usize,
    pub max_elapsed: Duration,
}

impl Default for SyncProgressBudget {
    fn default() -> Self {
        Self {
            max_steps: 8,
            max_elapsed: Duration::from_secs(2),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RecoveryWallBudget {
    deadline: tokio::time::Instant,
}

impl RecoveryWallBudget {
    pub fn step_timeout() -> Duration {
        facets_sync::RelayClientConfig::DEFAULT_TIMEOUT
    }

    pub fn wall_budget() -> Duration {
        Self::step_timeout().saturating_mul(3)
    }

    pub fn new() -> Self {
        Self {
            deadline: tokio::time::Instant::now() + Self::wall_budget(),
        }
    }

    pub fn exhausted() -> Self {
        Self {
            deadline: tokio::time::Instant::now(),
        }
    }

    pub fn next_step_timeout(&self) -> Option<Duration> {
        let remaining = self
            .deadline
            .saturating_duration_since(tokio::time::Instant::now());
        (!remaining.is_zero()).then(|| remaining.min(Self::step_timeout()))
    }

    pub async fn step<T, F>(
        &mut self,
        future: F,
    ) -> Result<Option<T>, crate::MembershipAuthorityCatchupError>
    where
        F: std::future::Future<Output = Result<T, crate::MembershipAuthorityCatchupError>>,
    {
        let Some(step_timeout) = self.next_step_timeout() else {
            return Ok(None);
        };
        facets_clock_entropy::timeout(step_timeout, future)
            .await
            .map_err(|facets_clock_entropy::Elapsed { .. }| {
                crate::MembershipAuthorityCatchupError::Cycle(crate::RuntimeSyncCycleError::Replay(
                    facets_sync::ReplayApplyError::Transport(RelayClientError::Transport(
                        "membership-recovery-step-timeout".into(),
                    )),
                ))
            })?
            .map(Some)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentLaneAdmissionPhase {
    AwaitingNativeStructure,
    Runnable,
}

impl DocumentLaneAdmissionPhase {
    pub fn privacy_safe_diagnostic(self) -> RuntimeDocumentLaneDiagnostic {
        let (status, error_category) = match self {
            Self::AwaitingNativeStructure => (
                "deferred",
                Some("document-admission-native-structure-pending"),
            ),
            Self::Runnable => ("ready", None),
        };
        RuntimeDocumentLaneDiagnostic {
            message_code: "document-admission-phase",
            status,
            error_category,
            expected_part_count: None,
            authored_part_count: None,
            receipted_part_count: None,
            fetched_count: None,
            applied_count: None,
            denied_count: None,
            document_count: None,
            outbox_count: None,
            opaque_update_count: None,
            mutation_ledger_count: None,
            search_projection_count: None,
        }
    }
}

pub struct SyncProgressProductTransport<T> {
    pub transport: T,
    pub cloud_session_fence: Option<RuntimeCloudSessionRequestFence>,
}

pub struct SyncProgressInviteTransport<T> {
    pub transport: T,
    pub cloud_session_fence: Option<RuntimeCloudSessionRequestFence>,
}

pub trait SyncProgressProductTransportApi:
    AsyncRelayTransport<Error = RelayClientError>
    + AsyncMembershipReconciliationTransport
    + AsyncMlsArtifactReadTransport
    + Send
{
}

impl<T> SyncProgressProductTransportApi for T where
    T: AsyncRelayTransport<Error = RelayClientError>
        + AsyncMembershipReconciliationTransport
        + AsyncMlsArtifactReadTransport
        + Send
{
}

pub trait SyncProgressTransportProvider: Sync {
    type ProductTransport: SyncProgressProductTransportApi;
    type InviteTransport: InvitePackageRelayTransport<Error = RelayClientError> + Send + 'static;

    fn product_transport(
        &self,
    ) -> Result<SyncProgressProductTransport<Self::ProductTransport>, SyncProgressExecutorHandoff>;

    fn invite_transport(
        &self,
        timeout: Duration,
    ) -> Result<SyncProgressInviteTransport<Self::InviteTransport>, SyncProgressExecutorHandoff>;

    fn sessionless_control_transport(
        &self,
    ) -> Result<Option<facets_sync::HttpRelayClient>, facets_sync::RelayClientError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentLaneAdmissionFacts {
    pub awaiting_read_model_materialization: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovedMemberCatchupPendingReason {
    EntitledReplay,
    RemovalArtifact,
    AuthorityControl,
    IntermediateFrontier,
}
pub const SYNC_PROGRESS_RETRY_ATTENTION_MS: u64 = 1_000;

pub const INVITE_UPLOAD_MAX_RELAY_CALLS_PER_ITEM: u32 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpaceSyncStep {
    Progressed { follow_up: bool },
    Settled,
    Waiting(facets_sync::Wake),
    Removed,
    Handoff(crate::SyncProgressExecutorHandoff),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RemovedMemberCatchupProgress {
    Pending(RemovedMemberCatchupPendingReason),
    SelfRemoved,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MembershipReconciliationDrainReport {
    pub claimed: usize,
    pub accepted: usize,
    pub retryable_failures: usize,
    pub terminal_failures: usize,
    pub refreshed_rosters: usize,
    pub last_roster: Option<SpaceMembershipRosterResponse>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MembershipReconciliationDrainError<T> {
    MissingRelayConfig,
    RelayConfig(T),
    Start(RuntimeSyncStartError),
    Store(StoreError),
    Invariant(&'static str),
    NumericRange,
}

impl MembershipReconciliationDrainError<RelayClientError> {
    pub fn into_membership_reconciliation_sync_progress_handoff(
        self,
        runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
    ) -> crate::SyncProgressExecutorHandoff {
        use crate::SyncProgressExecutorHandoff;

        match self {
            Self::MissingRelayConfig => {
                runtime.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::MEMBERSHIP_RELAY_CLIENT_CREATE,
                        crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_MISSING,
                        true,
                    ),
                );
                SyncProgressExecutorHandoff::ScopeRetry
            }
            Self::RelayConfig(error) => crate::sync_progress_relay_executor_handoff(
                runtime,
                crate::RuntimeDiagnosticStage::MEMBERSHIP_RELAY_CLIENT_CREATE,
                &error,
            ),
            Self::Start(error) => error.into_sync_progress_executor_handoff(
                runtime,
                crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION,
            ),
            Self::Store(error) => crate::sync_progress_store_executor_handoff(
                runtime,
                crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION,
                &crate::RuntimeStoreAccessError::Store(error),
            ),
            Self::Invariant(_) | Self::NumericRange => {
                runtime.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                        crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION,
                        crate::RuntimeDiagnosticErrorClass::MEMBERSHIP_RECONCILIATION_FAILED_CLOSED,
                        false,
                    ),
                );
                SyncProgressExecutorHandoff::ScopeRetry
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NoticeDeliveryError {
    Start(RuntimeSyncStartError),
    Store(StoreError),
    Submit {
        error: RelayClientError,
        failure_class: RelayFailureClass,
    },
}

impl From<crate::bootstrap::main_store_access::MainStoreAccessError> for NoticeDeliveryError {
    fn from(error: crate::bootstrap::main_store_access::MainStoreAccessError) -> Self {
        match crate::RuntimeStoreAccessError::from(error) {
            crate::RuntimeStoreAccessError::Store(error) => Self::Store(error),
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { state }
            | crate::RuntimeStoreAccessError::SyncGateFailed { state, .. } => {
                Self::Start(RuntimeSyncStartError::LocalStoreNotOpen { state })
            }
        }
    }
}

impl From<crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable>
    for NoticeDeliveryError
{
    fn from(
        error: crate::runtime_foundation::local_authority_contracts::HostLocalRootUnavailable,
    ) -> Self {
        Self::Start(RuntimeSyncStartError::LocalStoreNotOpen { state: error.state })
    }
}

impl From<facets_crypto::ScopeClosedNoticeError> for NoticeDeliveryError {
    fn from(error: facets_crypto::ScopeClosedNoticeError) -> Self {
        Self::Store(StoreError::InvalidEnvelopeScopeClosedNotice(error))
    }
}

impl NoticeDeliveryError {
    pub fn record_diagnostic(
        &self,
        runtime: &(impl crate::runtime_capabilities::RuntimeSyncProgressReportingAccess + ?Sized),
        stage: crate::RuntimeDiagnosticStage,
    ) {
        use crate::diagnostics::RuntimeOperationErrorDiagnostic;

        let diagnostic = match self {
            Self::Start(error) => RuntimeOperationErrorDiagnostic::sync_progress(
                stage,
                crate::runtime_foundation::sync_config_types_vocabulary::runtime_sync_start_error_class(error),
                true,
            ),
            Self::Store(error) => RuntimeOperationErrorDiagnostic::sync_progress(
                stage,
                { runtime.record_runtime_store_error_causes(stage, error); crate::runtime_sync_store_error_class(error) },
                true,
            ),
            Self::Submit {
                error,
                failure_class,
            } => {
                let mut diagnostic =
                    RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                        "sync-cycle",
                        stage,
                        error,
                    );
                diagnostic.retryable = matches!(failure_class, RelayFailureClass::Retryable(_))
                    || error.awaits_account();
                diagnostic
            }
        };
        runtime.record_runtime_operation_error(diagnostic);
    }
}
