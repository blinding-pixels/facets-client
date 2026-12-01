#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSpaceRequest {
    pub name: String,
    pub client_mutation_id: String,
    pub color_tone: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateProjectRequest {
    pub space_id: facets_sync::SpaceId,
    pub name: String,
    pub client_mutation_id: String,
    pub is_pinned: Option<bool>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceProjectMutationStatus {
    Applied,
    Replayed,
    Denied,
    Unavailable,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSpaceResult {
    pub status: SpaceProjectMutationStatus,
    pub space_id: Option<facets_sync::SpaceId>,
    pub refusal: Option<SpaceProjectMutationRefusal>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateProjectResult {
    pub status: SpaceProjectMutationStatus,
    pub project_id: Option<String>,
    pub refusal: Option<SpaceProjectMutationRefusal>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceProjectMutationRefusal {
    Access(RuntimeStoreAccessError),
    Gate(crate::SyncGateRefusal),
    Store(StoreError),
    Busy(crate::RuntimeDiagnosticErrorClass),
    AccessEvent(crate::RuntimeDiagnosticErrorClass),
    DisplayNameRequired,
    AuthorityBootstrapFailed,
    ProjectOrderStale,
    ProjectOrderInvalid,
    ActiveMembershipForgetDenied,
    SpaceCleanupInProgress,
    AccountDeletionPending,
}

impl SpaceProjectMutationRefusal {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Access(error) => error.reason(),
            Self::Gate(refusal) => refusal.as_str(),
            Self::Store(error) => {
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_reason(
                    error,
                )
            }
            Self::Busy(class) | Self::AccessEvent(class) => class.as_str(),
            Self::DisplayNameRequired => "display-name-required",
            Self::AuthorityBootstrapFailed => "sync-authority-bootstrap-failed",
            Self::ProjectOrderStale => "project-order-stale",
            Self::ProjectOrderInvalid => "project-order-invalid",
            Self::ActiveMembershipForgetDenied => "active-membership-forget-denied",
            Self::SpaceCleanupInProgress => "space-cleanup-in-progress",
            Self::AccountDeletionPending => "account-deletion-pending",
        }
    }
}

use crate::RuntimeStoreAccessError;
use facets_store::StoreError;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceInviteMutationError {
    Access(RuntimeStoreAccessError),
    Gate(crate::SyncGateRefusal),
    Admission(crate::InviteAdmissionRefusal),
}

impl SpaceInviteMutationError {
    pub fn reason(&self) -> &'static str {
        match self {
            Self::Access(error) => Self::Access(error.public_parent()),
            Self::Gate(refusal) => Self::Gate(refusal.public_parent()),
            Self::Admission(refusal) => Self::Admission(refusal.public_parent()),
        }
        .diagnostic_class()
        .as_str()
    }

    pub fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Access(error) => error.diagnostic_class(),
            Self::Gate(refusal) => refusal.diagnostic_class(),
            Self::Admission(refusal) => refusal.diagnostic_class(),
        }
    }

    pub fn diagnostic_retryable(&self) -> bool {
        match self {
            Self::Access(error) => error.diagnostic_retryable(),
            Self::Gate(refusal) => refusal.is_retryable(),
            Self::Admission(refusal) => refusal.is_retryable(),
        }
    }
}

impl From<crate::InviteAdmissionRefusal> for SpaceInviteMutationError {
    fn from(refusal: crate::InviteAdmissionRefusal) -> Self {
        match refusal {
            crate::InviteAdmissionRefusal::Gate(refusal) => Self::Gate(refusal),
            refusal => Self::Admission(refusal),
        }
    }
}

impl From<RuntimeStoreAccessError> for SpaceInviteMutationError {
    fn from(error: RuntimeStoreAccessError) -> Self {
        Self::Access(error)
    }
}

impl From<StoreError> for SpaceInviteMutationError {
    fn from(error: StoreError) -> Self {
        Self::Access(error.into())
    }
}

use crate::runtime_foundation::command_status::{LocalRuntimeState, RuntimeCommandReport};
use crate::InviteAdmissionRefusal;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceInviteIssuance {
    Issued,
    AdmissionPending,
}

pub struct SpaceInviteIssuanceReport {
    pub state: LocalRuntimeState,
    pub outcome: Result<SpaceInviteIssuance, SpaceInviteMutationError>,
}

impl SpaceInviteIssuanceReport {
    pub fn command(&self) -> RuntimeCommandReport {
        match &self.outcome {
            Ok(SpaceInviteIssuance::Issued) => RuntimeCommandReport::applied(self.state),
            Ok(SpaceInviteIssuance::AdmissionPending) => RuntimeCommandReport::unavailable(
                self.state,
                InviteAdmissionRefusal::IssuanceAdmissionPending.diagnostic_class(),
            ),
            Err(refusal) => {
                RuntimeCommandReport::unavailable(self.state, refusal.diagnostic_class())
            }
        }
    }
}
