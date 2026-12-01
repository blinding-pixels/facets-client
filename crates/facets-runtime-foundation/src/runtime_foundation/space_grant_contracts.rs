use facets_sync::{ScopeId, SpaceId};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceSyncGrant {
    pub space_id: SpaceId,
    pub scope_id: ScopeId,
    pub stream_id: String,
    pub accepted_epoch: u64,
    pub participant_id: String,
    pub device_id: String,
    pub grant_epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalSpaceReadAccessKind {
    ActiveMember,
    RemovedMember,
    ClosedSpace,
    RevokedDevice,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalSpaceReadGrant {
    pub grant: SpaceSyncGrant,
    pub access_kind: LocalSpaceReadAccessKind,
}

use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
pub struct SelectedSpaceGrantAuthority {
    grant: SpaceSyncGrant,
    binding: RuntimeAccountBinding,
    current_device_binding_id: String,
}

impl SelectedSpaceGrantAuthority {
    pub fn from_selected_grant(
        grant: SpaceSyncGrant,
        binding: RuntimeAccountBinding,
        current_device_binding_id: String,
    ) -> Self {
        Self {
            grant,
            binding,
            current_device_binding_id,
        }
    }
    pub fn into_parts(self) -> (SpaceSyncGrant, RuntimeAccountBinding, String) {
        (self.grant, self.binding, self.current_device_binding_id)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceGrantAuthorityError {
    AccountBindingUnavailable,
    AccountBindingRequired,
    ProviderContext(crate::SecurityFailureCode),
    AccountMismatch,
}

impl From<SpaceGrantAuthorityError> for crate::SyncGateRefusal {
    fn from(error: SpaceGrantAuthorityError) -> Self {
        match error {
            SpaceGrantAuthorityError::AccountBindingUnavailable => {
                Self::RuntimeAccountBindingUnavailable
            }
            SpaceGrantAuthorityError::AccountBindingRequired => {
                Self::Security(crate::SecurityFailureCode::AccountBindingRequired)
            }
            SpaceGrantAuthorityError::ProviderContext(code) => Self::from(code),
            SpaceGrantAuthorityError::AccountMismatch => {
                Self::Security(crate::SecurityFailureCode::AccountMismatch)
            }
        }
    }
}

use facets_store::{SpaceRole, StoredSpaceCapabilitySnapshot};
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectedSpaceAuthority {
    pub closure_pending: bool,
    pub document_install_pending: bool,
    pub current_participant_id: String,
    pub current_role: SpaceRole,
    pub read_access_kind:
        crate::runtime_foundation::space_grant_contracts::LocalSpaceReadAccessKind,
    pub snapshot: StoredSpaceCapabilitySnapshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceGrantStates {
    Active,
    MembershipLifecycle,
    MembershipLifecycleExpecting(facets_store::SpaceGrantState),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamCapabilityCheck {
    Skip,
    CapabilityAndDelivery,
}

#[derive(Debug, Clone, Copy)]
pub enum SpaceAuthorityAction<'a> {
    StreamGrant {
        scope_id: &'a ScopeId,
        stream_id: &'a str,
        accepted_epoch: Option<u64>,
        states: SpaceGrantStates,
        capability: StreamCapabilityCheck,
    },
    StoredGrant {
        scope_id: &'a ScopeId,
        stream_id: &'a str,
    },
    SpaceGrant {
        space_id: &'a SpaceId,
        publish: bool,
    },
    MembershipLifecycleSpaceGrant {
        space_id: &'a SpaceId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceNotAllowed {
    GrantRequired,
    RecordLoad(facets_store::StoreError),
    GrantRecordUnavailable,
    GrantBindingMismatch(crate::RuntimeDiagnosticErrorClass),
    GrantStateRefused,
    GrantStateUnexpected,
    GrantRevoked,
    GrantMismatch,
    GrantUnreadable(crate::SecurityFailure),
    SpaceClosed,
    Capability(crate::SecurityFailure),
    PublishDenied(crate::SecurityFailure),
    DeviceRevoked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpaceAuthorityAnswer {
    Allowed { grant: SpaceSyncGrant },
    NotAllowed(SpaceNotAllowed),
    Wait(facets_sync::Wait),
}

impl SpaceAuthorityAnswer {
    pub fn space_authority_grant(self) -> Result<SpaceSyncGrant, SpaceNotAllowed> {
        match self {
            Self::Allowed { grant } => Ok(grant),
            Self::NotAllowed(reason) => Err(reason),
            Self::Wait(
                facets_sync::Wait::Data(_)
                | facets_sync::Wait::Process(_)
                | facets_sync::Wait::Gate(_),
            ) => Err(SpaceNotAllowed::Capability(crate::SecurityFailure::new(
                crate::SecurityFailureCode::SpaceCapabilityMismatch,
            ))),
        }
    }
}

impl From<SpaceNotAllowed> for crate::SyncGateRefusal {
    fn from(reason: SpaceNotAllowed) -> Self {
        match reason {
            SpaceNotAllowed::GrantRequired
            | SpaceNotAllowed::GrantStateRefused
            | SpaceNotAllowed::GrantStateUnexpected => Self::SpaceGrantRequired,
            SpaceNotAllowed::RecordLoad(_) | SpaceNotAllowed::GrantRecordUnavailable => {
                Self::Security(crate::SecurityFailureCode::StoreUnavailable)
            }
            SpaceNotAllowed::GrantBindingMismatch(_) | SpaceNotAllowed::GrantMismatch => {
                Self::SpaceGrantMismatch
            }
            SpaceNotAllowed::GrantRevoked => Self::GrantRevoked,
            SpaceNotAllowed::GrantUnreadable(failure)
            | SpaceNotAllowed::Capability(failure)
            | SpaceNotAllowed::PublishDenied(failure) => failure.into(),
            SpaceNotAllowed::SpaceClosed => Self::Store(
                facets_store::SyncGateReason::SpaceClosed,
                facets_store::StoreSyncGateCause::Direct,
            ),
            SpaceNotAllowed::DeviceRevoked => Self::DeviceRevoked,
        }
    }
}
