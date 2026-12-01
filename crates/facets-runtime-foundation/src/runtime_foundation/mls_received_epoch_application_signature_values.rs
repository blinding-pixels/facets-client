use crate::*;

pub enum TransitionStep {
    Applied,
    WaitingFor(TransitionWait),
    Refused(TransitionRefusal),
    SelfRemoved(AuthenticatedTerminalSelfRemovalCommit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionWait {
    ReplayBehindControl,
    ControlNotReplayed,
    CommitNotPublished,
    RemovalCutoffNotReplayed,
    AdmittedParticipantAssertionUnavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionRefusal {
    CommitHashMismatch,
    TreeDiffersFromAuthority,
    AddedDeviceGenerationStale,
    LeafIdentityChanged,
    RemovalNotAuthorized,
    ClosureNotAuthorized,
    ControlInvalid,
    AdmittedParticipantAssertionMissing,
    AdmittedParticipantAssertionInvalid,
    AdmittedParticipantAccountKeyMismatch,
}

impl TransitionRefusal {
    pub fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::CommitHashMismatch => crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_COMMIT_HASH_MISMATCH,
            Self::TreeDiffersFromAuthority => crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_TREE_DIFFERS_FROM_AUTHORITY,
            Self::AddedDeviceGenerationStale => crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_ADDED_DEVICE_GENERATION_STALE,
            Self::LeafIdentityChanged => crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_LEAF_IDENTITY_CHANGED,
            Self::RemovalNotAuthorized => crate::RuntimeDiagnosticErrorClass::OPENMLS_REMOVAL_APPLICATION_AUTHORIZATION_DENIED,
            Self::ClosureNotAuthorized => crate::RuntimeDiagnosticErrorClass::SPACE_CLOSURE_AUTHORIZATION_DENIED,
            Self::ControlInvalid => crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_CONTROL_INVALID,
            Self::AdmittedParticipantAssertionMissing => {
                crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_ADMITTED_PARTICIPANT_ASSERTION_MISSING
            }
            Self::AdmittedParticipantAssertionInvalid => {
                crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_ADMITTED_PARTICIPANT_ASSERTION_INVALID
            }
            Self::AdmittedParticipantAccountKeyMismatch => {
                crate::RuntimeDiagnosticErrorClass::RECEIVED_EPOCH_ADMITTED_PARTICIPANT_ACCOUNT_KEY_MISMATCH
            }
        }
    }
}
