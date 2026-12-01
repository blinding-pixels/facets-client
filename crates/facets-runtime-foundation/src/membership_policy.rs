#[path = "membership_policy/membership_admission_authority.rs"]
mod membership_admission_authority;
use crate::SecurityFailure;
use facets_crypto::{
    add_members_to_openmls_group, remove_members_from_openmls_group, self_update_openmls_group,
    EnvelopeCryptoError, OpenMlsAddMemberResult, OpenMlsPersistedEpoch, OpenMlsRemoveMembersResult,
    OpenMlsSelfUpdateResult,
};
#[path = "membership_policy/canonical_authority_projection.rs"]
mod canonical_authority_projection;
#[path = "membership_policy/state_machine.rs"]
mod state_machine;
pub use state_machine::PersistedMembershipTransition;

pub struct MembershipLifecycle;
impl MembershipLifecycle {
    pub fn space_closure_pending_in_store(
        store: &mut dyn crate::LocalRuntimeStore,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, facets_store::StoreError> {
        Ok(store
            .list_space_membership_reconciliation_jobs(space_id)?
            .iter()
            .any(|job| {
                job.operation == facets_store::SpaceMembershipReconciliationOperation::CloseSpace
            }))
    }
    pub fn closure_roster_matches_authority(
        expected: &[facets_store::SyncParticipantAuthority],
        actual: &[facets_sync::SpaceMemberRosterEntry],
    ) -> bool {
        let ids = actual
            .iter()
            .map(|member| member.member_id.as_str())
            .collect::<std::collections::BTreeSet<_>>();
        actual.len() == expected.len()
            && ids.len() == actual.len()
            && expected.iter().all(|member| {
                actual.iter().any(|target| {
                    target.member_id == member.participant_id
                        && target.role == member.role
                        && target.state == facets_sync::SpaceMembershipRosterState::Revoked
                        && target.granted_at_epoch == member.granted_at_epoch
                        && target.revoked_at_epoch == member.removed_at_epoch
                        && target.publish_denied_at_epoch == member.publish_denied_at_epoch
                })
            })
    }
    pub fn epoch_is_active(
        granted_at_epoch: u64,
        revoked_at_epoch: Option<u64>,
        effective_epoch: u64,
    ) -> bool {
        granted_at_epoch <= effective_epoch
            && revoked_at_epoch.is_none_or(|revoked_at_epoch| effective_epoch < revoked_at_epoch)
    }
    pub fn sole_participant_admitted_at_epoch(
        authority: &facets_store::SyncStreamAuthorityState,
        epoch: u64,
    ) -> Option<String> {
        let mut admitted = authority.participants.iter().filter(|participant| {
            Self::epochs_match(participant.granted_at_epoch, epoch)
                && participant.member_state == facets_store::SyncMemberState::Active
                && Self::epoch_is_active(
                    participant.granted_at_epoch,
                    participant.removed_at_epoch,
                    epoch,
                )
        });
        let participant = admitted.next()?;
        admitted
            .next()
            .is_none()
            .then(|| participant.participant_id.clone())
    }
    pub fn epochs_match(left: u64, right: u64) -> bool {
        left == right
    }
    pub fn recipient_lifecycle_is_terminal(
        evidence: &facets_store::StoredMembershipLifecycleEvidence,
        space_id: &facets_sync::SpaceId,
        participant_id: Option<&str>,
        admitted_at_epoch: u64,
    ) -> bool {
        evidence.space_id == *space_id
            && participant_id.is_none_or(|participant_id| evidence.participant_id == participant_id)
            && Self::epochs_match(evidence.admitted_at_epoch, admitted_at_epoch)
            && evidence.observer_role == facets_store::MembershipLifecycleObserverRole::Recipient
            && evidence
                .completed_milestones
                .contains(facets_store::MembershipLifecycleMilestone::Terminal)
    }
    pub fn epoch_is_before(value: u64, effective_epoch: u64) -> bool {
        value < effective_epoch
    }
    pub fn optional_epochs_match(left: Option<u64>, right: Option<u64>) -> bool {
        left == right
    }
    pub fn epoch_matches(value: Option<u64>, expected: u64) -> bool {
        value == Some(expected)
    }
    pub fn epoch_is_unset(value: Option<u64>) -> bool {
        value.is_none()
    }
    pub fn effective_terminal_epoch(value: Option<u64>, effective_epoch: u64) -> Option<u64> {
        value.filter(|value| *value <= effective_epoch)
    }
    pub fn terminal_epoch_covers(value: Option<u64>, effective_epoch: u64) -> bool {
        value.is_some_and(|value| effective_epoch <= value)
    }
    pub fn admit_claimed_space_member(
        current_keying: &OpenMlsPersistedEpoch,
        key_packages: &[&[u8]],
    ) -> Result<OpenMlsAddMemberResult, SecurityFailure> {
        Self::admit_members(current_keying, key_packages)
    }
    pub fn admit_member_return_device(
        current_keying: &OpenMlsPersistedEpoch,
        key_package_bytes: &[u8],
    ) -> Result<OpenMlsAddMemberResult, SecurityFailure> {
        Self::admit_member(current_keying, key_package_bytes)
    }
    fn admit_member(
        current_keying: &OpenMlsPersistedEpoch,
        key_package_bytes: &[u8],
    ) -> Result<OpenMlsAddMemberResult, SecurityFailure> {
        Self::admit_members(current_keying, &[key_package_bytes])
    }
    fn admit_members(
        current_keying: &OpenMlsPersistedEpoch,
        key_packages: &[&[u8]],
    ) -> Result<OpenMlsAddMemberResult, SecurityFailure> {
        let result = Self::run_openmls_member_add(current_keying, key_packages)?;
        Self::validate_admission_epoch(current_keying, &result)?;
        Ok(result)
    }
    pub fn advance_by_self_update(
        current_keying: &OpenMlsPersistedEpoch,
    ) -> Result<OpenMlsSelfUpdateResult, EnvelopeCryptoError> {
        self_update_openmls_group(current_keying)
    }
    pub fn remove_for_revocation(
        current_keying: &OpenMlsPersistedEpoch,
        removed_signature_keys: &[Vec<u8>],
    ) -> Result<OpenMlsRemoveMembersResult, EnvelopeCryptoError> {
        Self::remove_openmls_members(current_keying, removed_signature_keys)
    }
    fn remove_openmls_members(
        current_keying: &OpenMlsPersistedEpoch,
        removed_signature_keys: &[Vec<u8>],
    ) -> Result<OpenMlsRemoveMembersResult, EnvelopeCryptoError> {
        remove_members_from_openmls_group(current_keying, removed_signature_keys)
    }
    fn run_openmls_member_add(
        current_keying: &OpenMlsPersistedEpoch,
        key_packages: &[&[u8]],
    ) -> Result<OpenMlsAddMemberResult, SecurityFailure> {
        add_members_to_openmls_group(current_keying, key_packages).map_err(|error| {
            SecurityFailure::with_deferred_cause(
                crate::SecurityFailureCode::OpenmlsAddMemberFailed,
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_OPENMLS_MEMBER_ADD,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            )
        })
    }
    fn validate_admission_epoch(
        current_keying: &OpenMlsPersistedEpoch,
        result: &OpenMlsAddMemberResult,
    ) -> Result<(), SecurityFailure> {
        let admitted = state_machine::MembershipState::Invited {
            effective_epoch: current_keying.epoch,
        }
        .apply(state_machine::MembershipTransition::Admit {
            effective_epoch: result.updated_epoch.epoch,
        })
        .map_err(|error| {
            let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
            SecurityFailure::with_deferred_cause(
                crate::SecurityFailureCode::OpenmlsAddMemberFailed,
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_ADMISSION_TRANSITION,
                diagnostic_error.diagnostic_class(),
                diagnostic_error.diagnostic_retryable(),
            )
        })?;
        admitted
            .apply(state_machine::MembershipTransition::Activate {
                effective_epoch: result.updated_epoch.epoch,
            })
            .map(|_| ())
            .map_err(|error| {
                let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
                SecurityFailure::with_deferred_cause(
                    crate::SecurityFailureCode::OpenmlsAddMemberFailed,
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_MEMBERSHIP_ACTIVATION_TRANSITION,
                    diagnostic_error.diagnostic_class(),
                    diagnostic_error.diagnostic_retryable(),
                )
            })
    }
    pub fn validate_persisted_transition(
        current: &facets_store::NewSpaceMemberAuthorityRecord,
        next: &facets_store::NewSpaceMemberAuthorityRecord,
        transition: PersistedMembershipTransition,
        effective_epoch: u64,
    ) -> Result<(), facets_store::StoreError> {
        state_machine::validate_persisted_transition(current, next, transition, effective_epoch)
    }
}
#[cfg(any(test, feature = "test-support"))]
pub fn test_support_admit_member_through_lifecycle(
    current_keying: &OpenMlsPersistedEpoch,
    key_package_bytes: &[u8],
) -> Result<OpenMlsAddMemberResult, SecurityFailure> {
    MembershipLifecycle::admit_claimed_space_member(current_keying, &[key_package_bytes])
}
#[cfg(any(test, feature = "test-support"))]
pub fn test_support_remove_member_through_lifecycle(
    current_keying: &OpenMlsPersistedEpoch,
    removed_signature_keys: &[Vec<u8>],
) -> Result<OpenMlsRemoveMembersResult, EnvelopeCryptoError> {
    MembershipLifecycle::remove_for_revocation(current_keying, removed_signature_keys)
}
#[path = "membership_policy/authority_epoch_advance.rs"]
pub mod authority_epoch_advance;
#[path = "membership_policy/control_transition_authorization.rs"]
mod control_transition_authorization;
