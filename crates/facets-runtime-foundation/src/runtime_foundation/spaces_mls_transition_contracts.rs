use crate::*;
use facets_crypto::OpenMlsPersistedEpoch;
use facets_store::NewSyncEpochTransition;
use facets_store::{
    NewAuthorityGrantProvenanceRecord, NewSpaceMembershipReconciliationJob, NewSyncAuthorityState,
};

pub struct PreparedRuntimeControlEpochTransition {
    transition: NewSyncEpochTransition,
    pre_admitted_member_deadline: Option<facets_store::PreAdmittedSpaceMemberDeadline>,
    projected_next_grant: SpaceSyncGrant,
    expected_current_keying: facets_crypto::OpenMlsPersistedEpoch,
}

pub struct PreparedMlsApplicationOutboxMessage {
    envelope: facets_sync::SyncEnvelope,
    expected_epoch: Option<OpenMlsPersistedEpoch>,
    updated_epoch: OpenMlsPersistedEpoch,
}

impl PreparedMlsApplicationOutboxMessage {
    pub fn from_authored_native_baseline(
        envelope: facets_sync::SyncEnvelope,
        expected_epoch: Option<OpenMlsPersistedEpoch>,
        updated_epoch: OpenMlsPersistedEpoch,
    ) -> Self {
        Self {
            envelope,
            expected_epoch,
            updated_epoch,
        }
    }
    pub fn into_baseline_envelope_parts(
        self,
    ) -> (
        facets_sync::SyncEnvelope,
        Option<OpenMlsPersistedEpoch>,
        OpenMlsPersistedEpoch,
    ) {
        (self.envelope, self.expected_epoch, self.updated_epoch)
    }
}

impl PreparedRuntimeControlEpochTransition {
    pub fn from_prepared_control_epoch_material(
        transition: NewSyncEpochTransition,
        pre_admitted_member_deadline: Option<facets_store::PreAdmittedSpaceMemberDeadline>,
        projected_next_grant: SpaceSyncGrant,
        expected_current_keying: facets_crypto::OpenMlsPersistedEpoch,
    ) -> Self {
        Self {
            transition,
            pre_admitted_member_deadline,
            projected_next_grant,
            expected_current_keying,
        }
    }
}

impl PreparedRuntimeControlEpochTransition {
    pub fn mls_control_validation_inputs(
        &self,
    ) -> (
        &SpaceSyncGrant,
        &facets_crypto::OpenMlsPersistedEpoch,
        &NewSyncEpochTransition,
    ) {
        (
            &self.projected_next_grant,
            &self.expected_current_keying,
            &self.transition,
        )
    }
    pub fn take_control_transition(self) -> NewSyncEpochTransition {
        self.transition
    }
    pub fn apply_control_admission_deadline(&mut self) {
        self.transition.pre_admitted_member_deadline = self.pre_admitted_member_deadline.take();
    }
    pub fn control_transition_authority(&self) -> &facets_store::NewSyncAuthorityState {
        &self.transition.authority
    }
}
pub struct AtomicAdmissionAuthoring<'a> {
    binding: &'a RuntimeAccountBinding,
    space_id: &'a facets_sync::SpaceId,
    epoch_transition: facets_crypto::OpenMlsVerifiedEpochAdvance,
    next_authority: NewSyncAuthorityState,
    grant_provenance: NewAuthorityGrantProvenanceRecord,
    commit_bytes: Vec<u8>,
    welcome_bytes: Vec<u8>,
    admitted_participant_id: &'a str,
    admitted_device_id: &'a str,
    admitted_key_package_bytes: Vec<u8>,
    sibling_key_packages: Vec<(String, Vec<u8>)>,
    lease: facets_sync::ScopeEpochReservationResponse,
}

pub struct StagedAtomicAdmission {
    finalized_authority: NewSyncAuthorityState,
    reconciliation_job: NewSpaceMembershipReconciliationJob,
}
impl<'a> AtomicAdmissionAuthoring<'a> {
    pub fn from_invite_admission_authoring_inputs(
        binding: &'a RuntimeAccountBinding,
        space_id: &'a facets_sync::SpaceId,
        epoch_transition: facets_crypto::OpenMlsVerifiedEpochAdvance,
        next_authority: NewSyncAuthorityState,
        grant_provenance: NewAuthorityGrantProvenanceRecord,
        commit_bytes: Vec<u8>,
        welcome_bytes: Vec<u8>,
        admitted_participant_id: &'a str,
        admitted_device_id: &'a str,
        admitted_key_package_bytes: Vec<u8>,
        sibling_key_packages: Vec<(String, Vec<u8>)>,
        lease: facets_sync::ScopeEpochReservationResponse,
    ) -> Self {
        Self {
            binding,
            space_id,
            epoch_transition,
            next_authority,
            grant_provenance,
            commit_bytes,
            welcome_bytes,
            admitted_participant_id,
            admitted_device_id,
            admitted_key_package_bytes,
            sibling_key_packages,
            lease,
        }
    }
    pub fn into_invite_admission_authoring_inputs(
        self,
    ) -> (
        &'a RuntimeAccountBinding,
        &'a facets_sync::SpaceId,
        facets_crypto::OpenMlsVerifiedEpochAdvance,
        NewSyncAuthorityState,
        NewAuthorityGrantProvenanceRecord,
        Vec<u8>,
        Vec<u8>,
        &'a str,
        &'a str,
        Vec<u8>,
        Vec<(String, Vec<u8>)>,
        facets_sync::ScopeEpochReservationResponse,
    ) {
        (
            self.binding,
            self.space_id,
            self.epoch_transition,
            self.next_authority,
            self.grant_provenance,
            self.commit_bytes,
            self.welcome_bytes,
            self.admitted_participant_id,
            self.admitted_device_id,
            self.admitted_key_package_bytes,
            self.sibling_key_packages,
            self.lease,
        )
    }
}

impl StagedAtomicAdmission {
    pub fn from_staged_admission_projection(
        finalized_authority: NewSyncAuthorityState,
        reconciliation_job: NewSpaceMembershipReconciliationJob,
    ) -> Self {
        Self {
            finalized_authority,
            reconciliation_job,
        }
    }
    pub fn into_staged_admission_projection(
        self,
    ) -> (NewSyncAuthorityState, NewSpaceMembershipReconciliationJob) {
        (self.finalized_authority, self.reconciliation_job)
    }
}
