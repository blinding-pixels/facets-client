use facets_crypto::{OpenMlsCanonicalGroupState, OpenMlsPersistedEpoch};

use crate::{
    NewAuthorityGrantProvenanceRecord, NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord,
    NewSpaceGrantRecord, NewSpaceMemberAuthorityRecord, NewSpaceMembershipReconciliationJob,
    NewSyncAuthorityState, NewSyncMlsArtifactUpload, NewSyncOutboxItem,
    ReceivedMlsApplicationOutcome, ReceivedMlsApplicationState,
    StoredAuthorityGrantProvenanceRecord, StoredSpaceGrantRecord, StoredSyncAuthorityState,
    StoredSyncOutboxItem,
};

#[derive(PartialEq, Eq)]
pub struct NewSyncKeyingEpoch {
    pub epoch: OpenMlsPersistedEpoch,
    pub created_at_unix_ms: u64,
}

#[derive(PartialEq, Eq)]
pub struct NewSyncMlsGroupEpoch {
    pub group: OpenMlsCanonicalGroupState,
    pub created_at_unix_ms: u64,
}

impl std::fmt::Debug for NewSyncMlsGroupEpoch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewSyncMlsGroupEpoch")
            .field("scope_id", &self.group.scope_id)
            .field("epoch", &self.group.epoch)
            .field("serialized_group_state", &"redacted")
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

impl std::fmt::Debug for NewSyncKeyingEpoch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NewSyncKeyingEpoch")
            .field("scope_id", &self.epoch.scope_id)
            .field("epoch", &self.epoch.epoch)
            .field("persisted_epoch", &"redacted")
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

#[derive(PartialEq, Eq)]
pub struct StoredSyncMlsGroupEpoch {
    pub group: OpenMlsCanonicalGroupState,
    pub created_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredSyncMlsGroupEpoch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredSyncMlsGroupEpoch")
            .field("scope_id", &self.group.scope_id)
            .field("epoch", &self.group.epoch)
            .field("serialized_group_state", &"redacted")
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

#[derive(PartialEq, Eq)]
pub struct StoredSyncKeyingEpoch {
    pub epoch: OpenMlsPersistedEpoch,
    pub created_at_unix_ms: u64,
}

impl std::fmt::Debug for StoredSyncKeyingEpoch {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredSyncKeyingEpoch")
            .field("scope_id", &self.epoch.scope_id)
            .field("epoch", &self.epoch.epoch)
            .field("persisted_epoch", &"redacted")
            .field("created_at_unix_ms", &self.created_at_unix_ms)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewDerivedSyncStreamEnrollment {
    pub vault_id: String,
    pub account_subject: String,
    pub space_id: facets_sync::SpaceId,
    pub structure_scope_id: facets_sync::ScopeId,
    pub structure_stream_id: String,
    pub derived_stream_id: String,
}

#[derive(PartialEq, Eq)]
pub struct StoredDerivedSyncStreamEnrollment {
    pub space_grant: StoredSpaceGrantRecord,
    pub authority: StoredSyncAuthorityState,
    pub keying_epoch: StoredSyncKeyingEpoch,
}

#[derive(PartialEq, Eq)]
pub struct NewSyncEpochTransition {
    pub previous_epoch: u64,
    pub epoch: NewSyncKeyingEpoch,
    pub authority: NewSyncAuthorityState,
    pub outbox_item: Option<NewSyncOutboxItem>,
    pub grant_provenance: Option<NewAuthorityGrantProvenanceRecord>,
    pub artifact_uploads: Vec<NewSyncMlsArtifactUpload>,
    pub capability_projection: Option<NewSyncAuthorityCapabilityProjection>,
    pub pre_admitted_member_deadline: Option<PreAdmittedSpaceMemberDeadline>,
    pub membership_reconciliation_job: Option<NewSpaceMembershipReconciliationJob>,
}

#[derive(PartialEq, Eq)]
pub struct StoredSyncEpochTransition {
    pub epoch: StoredSyncKeyingEpoch,
    pub authority: StoredSyncAuthorityState,
    pub outbox_item: Option<StoredSyncOutboxItem>,
    pub grant_provenance: Option<StoredAuthorityGrantProvenanceRecord>,
}

#[derive(PartialEq, Eq)]
pub struct NewSyncMlsKeyingTransition {
    pub previous_epoch: u64,
    pub epoch: NewSyncKeyingEpoch,
    pub received_commit_update_path_present: bool,
    pub received_commit_identity: String,
    pub authenticated_closure: Option<facets_crypto::OpenMlsSpaceClosureMarker>,
    pub removal_frozen_heads: Vec<facets_sync::ScopeFrozenRelayHead>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSyncMlsProcessedCommitEvidence {
    pub epoch: u64,
    pub commit_identity: Option<String>,
    pub authenticated_closure: Option<facets_crypto::OpenMlsSpaceClosureMarker>,
    pub applied: bool,
    pub update_path_present: bool,
    pub created_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreAdmittedSpaceMemberDeadline {
    pub space_id: facets_sync::SpaceId,
    pub participant_id: String,
    pub pre_admitted_until_unix_ms: u64,
    pub invited_email: Option<String>,
}

#[derive(PartialEq, Eq)]
pub struct ReceivedMlsAuthorityTransition {
    pub previous_epoch: u64,
    pub received_commit_keying: Option<NewSyncMlsKeyingTransition>,
    pub received_application: ReceivedMlsApplicationState,
    pub authority: NewSyncAuthorityState,
    pub capability_projection: NewSyncAuthorityCapabilityProjection,
    pub device_admission_grant_activation: Option<NewSpaceGrantDeviceAdmissionActivation>,
    pub backup_recovery_grant_catchup: Option<NewSpaceGrantBackupRecoveryCatchup>,
    pub pre_admitted_member_deadline: Option<PreAdmittedSpaceMemberDeadline>,
    pub records_normal_membership_removal: bool,
    pub control_author_participant_id: String,
    pub control_author_device_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceGrantDeviceAdmissionActivation {
    pub vault_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub account_subject: String,
    pub participant_id: String,
    pub prior_device_id: String,
    pub replacement_device_id: String,
    pub replacement_local_device_id: String,
    pub accepted_epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceGrantBackupRecoveryCatchup {
    pub vault_id: String,
    pub space_id: facets_sync::SpaceId,
    pub scope_id: facets_sync::ScopeId,
    pub account_subject: String,
    pub participant_id: String,
    pub device_id: String,
    pub accepted_epoch: u64,
}

#[derive(PartialEq, Eq)]
pub(crate) struct StoredSyncAuthorityTransitionAfterMlsKeying {
    pub keying: StoredSyncKeyingEpoch,
    pub authority: StoredSyncAuthorityState,
    pub local_publish_lost: bool,
}

#[derive(PartialEq, Eq)]
pub struct ReceivedMlsJoinerAuthorityBootstrap {
    pub received_application: ReceivedMlsApplicationState,
    pub control_author_participant_id: String,
    pub control_author_device_id: String,
    pub joiner_lane_baselines: Vec<crate::NativeReceiveLaneBaseline>,
    pub authority: NewSyncAuthorityState,
    pub space_grant: NewSpaceGrantRecord,
    pub grant_provenance: NewAuthorityGrantProvenanceRecord,
    pub capability_projection: NewSyncAuthorityCapabilityProjection,
}

#[derive(PartialEq, Eq)]
pub(crate) struct StoredJoinerAuthorityBootstrap {
    pub keying: StoredSyncKeyingEpoch,
    pub authority: StoredSyncAuthorityState,
    pub space_grant: StoredSpaceGrantRecord,
    pub grant_provenance: StoredAuthorityGrantProvenanceRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSyncAuthorityCapabilityProjection {
    pub authority: NewSpaceAuthorityRecord,
    pub members: Vec<NewSpaceMemberAuthorityRecord>,
    pub devices: Vec<NewSpaceDeviceAuthorityRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedMlsAuthorityTransitionOutcome {
    pub application: ReceivedMlsApplicationOutcome,
    pub authority_persisted: bool,
    pub local_publish_lost: bool,
}
