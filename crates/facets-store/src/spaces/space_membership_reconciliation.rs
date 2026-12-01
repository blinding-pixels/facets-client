use crate::validation::required_text_is_invalid;
use std::collections::BTreeSet;

use crate::{
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceMemberAuthorityRecord,
    NewSyncEpochTransition, SpaceMembershipState, SpaceRole, StoreError,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceMembershipReconciliationOperation {
    AdvanceEpoch,
    RemoveMember,
    CloseSpace,
    UpdateMemberRole,
}

impl SpaceMembershipReconciliationOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AdvanceEpoch => "advance-epoch",
            Self::RemoveMember => "remove-member",
            Self::CloseSpace => "close-space",
            Self::UpdateMemberRole => "update-member-role",
        }
    }

    pub fn from_label(value: &str) -> Result<Self, StoreError> {
        value.parse()
    }
}

impl std::str::FromStr for SpaceMembershipReconciliationOperation {
    type Err = StoreError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "advance-epoch" => Ok(Self::AdvanceEpoch),
            "remove-member" => Ok(Self::RemoveMember),
            "close-space" => Ok(Self::CloseSpace),
            "update-member-role" => Ok(Self::UpdateMemberRole),
            _ => Err(StoreError::InvalidSpaceMembershipState),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpaceMembershipReconciliationStatus {
    Pending,
    Publishing,
    Accepted,
    FailedRetryable,
    FailedTerminal,
}

impl SpaceMembershipReconciliationStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Publishing => "publishing",
            Self::Accepted => "accepted",
            Self::FailedRetryable => "failed-retryable",
            Self::FailedTerminal => "failed-terminal",
        }
    }

    pub fn from_label(value: &str) -> Result<Self, StoreError> {
        value.parse()
    }
}

impl std::str::FromStr for SpaceMembershipReconciliationStatus {
    type Err = StoreError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "pending" => Ok(Self::Pending),
            "publishing" => Ok(Self::Publishing),
            "accepted" => Ok(Self::Accepted),
            "failed-retryable" => Ok(Self::FailedRetryable),
            "failed-terminal" => Ok(Self::FailedTerminal),
            _ => Err(StoreError::InvalidSpaceMembershipState),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceMembershipReconciliationJob {
    pub job_id: String,
    pub space_id: facets_sync::SpaceId,
    pub authority_event_id: String,
    pub client_mutation_id: String,
    pub operation: SpaceMembershipReconciliationOperation,
    pub actor_account_id: String,
    pub actor_device_id: String,
    pub actor_member_id: String,
    pub target_member_id: String,
    pub target_account_id: String,
    pub target_account_subject: String,
    pub target_member_registration_commitment:
        Option<facets_sync::SpaceMemberRegistrationCommitment>,
    pub invite_envelope_id: Option<String>,
    pub invite_admission_delivery: Option<SpaceMembershipInviteAdmissionDelivery>,
    pub retired_device_label: Option<String>,
    pub from_role: SpaceRole,
    pub to_role: SpaceRole,
    pub target_state: SpaceMembershipState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
    pub base_epoch: u64,
    pub resulting_epoch: u64,
    pub created_at_unix_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceMembershipReconciliationJob {
    pub job_id: String,
    pub space_id: facets_sync::SpaceId,
    pub authority_event_id: String,
    pub client_mutation_id: String,
    pub operation: SpaceMembershipReconciliationOperation,
    pub actor_account_id: String,
    pub actor_device_id: String,
    pub actor_member_id: String,
    pub target_member_id: String,
    pub target_account_id: String,
    pub target_account_subject: String,
    pub target_member_registration_commitment:
        Option<facets_sync::SpaceMemberRegistrationCommitment>,
    pub invite_envelope_id: Option<String>,
    pub invite_admission_delivery: Option<SpaceMembershipInviteAdmissionDelivery>,
    pub retired_device_label: Option<String>,
    pub from_role: SpaceRole,
    pub to_role: SpaceRole,
    pub target_state: SpaceMembershipState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
    pub base_epoch: u64,
    pub resulting_epoch: u64,
    pub status: SpaceMembershipReconciliationStatus,
    pub attempt_count: u64,
    pub next_retry_unix_ms: Option<u64>,
    pub wait_kind: Option<String>,
    pub last_error_class: Option<String>,
    pub created_at_unix_ms: u64,
    pub updated_at_unix_ms: u64,
    pub accepted_at_unix_ms: Option<u64>,
}

impl StoredSpaceMembershipReconciliationJob {
    pub fn matches_closure_attempt(&self, attempt: &NewSpaceMembershipReconciliationJob) -> bool {
        if self.operation != SpaceMembershipReconciliationOperation::CloseSpace
            || attempt.operation != self.operation
            || attempt.base_epoch < self.base_epoch
            || attempt.base_epoch.checked_add(1) != Some(attempt.resulting_epoch)
            || attempt.revoked_at_epoch != Some(attempt.resulting_epoch)
        {
            return false;
        }
        let mut original = attempt.clone();
        original.base_epoch = self.base_epoch;
        original.resulting_epoch = self.resulting_epoch;
        original.revoked_at_epoch = self.revoked_at_epoch;
        original.authority_event_id = self.authority_event_id.clone();
        original.created_at_unix_ms = self.created_at_unix_ms;
        original == self.intent()
    }

    pub fn intent(&self) -> NewSpaceMembershipReconciliationJob {
        NewSpaceMembershipReconciliationJob {
            job_id: self.job_id.clone(),
            space_id: self.space_id.clone(),
            authority_event_id: self.authority_event_id.clone(),
            client_mutation_id: self.client_mutation_id.clone(),
            operation: self.operation,
            actor_account_id: self.actor_account_id.clone(),
            actor_device_id: self.actor_device_id.clone(),
            actor_member_id: self.actor_member_id.clone(),
            target_member_id: self.target_member_id.clone(),
            target_account_id: self.target_account_id.clone(),
            target_account_subject: self.target_account_subject.clone(),
            target_member_registration_commitment: self.target_member_registration_commitment,
            invite_envelope_id: self.invite_envelope_id.clone(),
            invite_admission_delivery: self.invite_admission_delivery.clone(),
            retired_device_label: self.retired_device_label.clone(),
            from_role: self.from_role,
            to_role: self.to_role,
            target_state: self.target_state,
            granted_at_epoch: self.granted_at_epoch,
            publish_denied_at_epoch: self.publish_denied_at_epoch,
            revoked_at_epoch: self.revoked_at_epoch,
            base_epoch: self.base_epoch,
            resulting_epoch: self.resulting_epoch,
            created_at_unix_ms: self.created_at_unix_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceMembershipReconciliationFailure {
    pub error_class: String,
    pub next_retry_unix_ms: Option<u64>,
}

#[derive(PartialEq, Eq)]
pub struct SpaceMembershipEpochTransition {
    pub expected_base_authority_event_id: Option<String>,
    pub sync_transition: NewSyncEpochTransition,
    pub authority: NewSpaceAuthorityRecord,
    pub members: Vec<NewSpaceMemberAuthorityRecord>,
    pub devices: Vec<NewSpaceDeviceAuthorityRecord>,
    pub reconciliation_job: NewSpaceMembershipReconciliationJob,
    pub admission_candidate: Option<SpaceAdmissionEpochCandidate>,
}

pub const REMOVAL_FROZEN_HEAD_CATCH_UP_PENDING: &str = "removal-frozen-head-catch-up-pending";

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SpaceAdmissionEpochCandidate {
    pub client_mutation_id: String,
    pub frozen_heads: Vec<facets_sync::ScopeFrozenRelayHead>,
    pub lease_expires_at_unix_ms: u64,
    pub grant_provenance: crate::NewAuthorityGrantProvenanceRecord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceMembershipRelayRosterProjection {
    pub space_id: facets_sync::SpaceId,
    pub accepted_epoch: u64,
    pub current_epoch: u64,
    pub members: Vec<NewSpaceMembershipRelayRosterMember>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewSpaceMembershipRelayRosterMember {
    pub member_id: String,
    pub member_key_id: String,
    pub role: SpaceRole,
    pub member_state: SpaceMembershipState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceMembershipRelayRosterProjection {
    pub space_id: facets_sync::SpaceId,
    pub accepted_epoch: u64,
    pub current_epoch: u64,
    pub refreshed_at_unix_ms: u64,
    pub members: Vec<StoredSpaceMembershipRelayRosterMember>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredSpaceMembershipRelayRosterMember {
    pub member_id: String,
    pub member_key_id: String,
    pub role: SpaceRole,
    pub member_state: SpaceMembershipState,
    pub granted_at_epoch: u64,
    pub publish_denied_at_epoch: Option<u64>,
    pub revoked_at_epoch: Option<u64>,
}

pub(crate) fn validate_new_space_membership_reconciliation_job(
    job: &NewSpaceMembershipReconciliationJob,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::JobId, &job.job_id)?;
    validate_required(crate::StoreValidationField::SpaceId, &job.space_id)?;
    validate_required(
        crate::StoreValidationField::AuthorityEventId,
        &job.authority_event_id,
    )?;
    crate::validation::validate_required_client_mutation_id(&job.client_mutation_id)?;
    crate::validate_account_subject(&job.actor_account_id)?;
    validate_required(
        crate::StoreValidationField::ActorDeviceId,
        &job.actor_device_id,
    )?;
    validate_required(
        crate::StoreValidationField::ActorMemberId,
        &job.actor_member_id,
    )?;
    validate_required(
        crate::StoreValidationField::TargetMemberId,
        &job.target_member_id,
    )?;
    crate::validate_account_subject(&job.target_account_id)?;
    crate::validate_account_subject(&job.target_account_subject)?;
    if job.target_account_id != job.target_account_subject {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    if job.created_at_unix_ms == 0
        || job.granted_at_epoch == 0
        || job.base_epoch == 0
        || job.resulting_epoch == 0
        || job.base_epoch > job.resulting_epoch
        || job.publish_denied_at_epoch == Some(0)
        || job.revoked_at_epoch == Some(0)
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    if job.operation == SpaceMembershipReconciliationOperation::CloseSpace
        && (job.actor_member_id != job.target_member_id
            || job.actor_account_id != job.target_account_id
            || job.from_role != SpaceRole::Owner
            || job.to_role != SpaceRole::Owner
            || job.target_state != SpaceMembershipState::Revoked
            || job.revoked_at_epoch != Some(job.resulting_epoch)
            || job.base_epoch.checked_add(1) != Some(job.resulting_epoch))
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    match job.target_state {
        SpaceMembershipState::Active if job.revoked_at_epoch.is_some() => {
            return Err(StoreError::InvalidSpaceMembershipState)
        }
        SpaceMembershipState::Revoked if job.revoked_at_epoch.is_none() => {
            return Err(StoreError::InvalidSpaceMembershipState)
        }
        _ => {}
    }
    if matches!(
        job.operation,
        SpaceMembershipReconciliationOperation::RemoveMember
    ) && !matches!(job.target_state, SpaceMembershipState::Revoked)
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    if matches!(
        job.operation,
        SpaceMembershipReconciliationOperation::UpdateMemberRole
    ) && !matches!(job.target_state, SpaceMembershipState::Active)
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    if matches!(
        job.operation,
        SpaceMembershipReconciliationOperation::AdvanceEpoch
    ) && (job.actor_member_id != job.target_member_id
        || job.actor_account_id != job.target_account_id
        || job.from_role != job.to_role
        || !matches!(job.target_state, SpaceMembershipState::Active))
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    Ok(())
}

pub(crate) fn validate_new_space_membership_relay_roster_projection(
    projection: &NewSpaceMembershipRelayRosterProjection,
) -> Result<(), StoreError> {
    validate_required(crate::StoreValidationField::SpaceId, &projection.space_id)?;
    if projection.accepted_epoch == 0
        || projection.current_epoch == 0
        || projection.accepted_epoch > projection.current_epoch
    {
        return Err(StoreError::InvalidSpaceMembershipState);
    }
    let mut member_ids = BTreeSet::new();
    for member in &projection.members {
        validate_required(crate::StoreValidationField::MemberId, &member.member_id)?;
        validate_required(
            crate::StoreValidationField::MemberKeyId,
            &member.member_key_id,
        )?;
        if !member_ids.insert(member.member_id.as_str()) {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
        if member.granted_at_epoch == 0 {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
        if member.publish_denied_at_epoch == Some(0) || member.revoked_at_epoch == Some(0) {
            return Err(StoreError::InvalidSpaceMembershipState);
        }
        match member.member_state {
            SpaceMembershipState::Active if member.revoked_at_epoch.is_some() => {
                return Err(StoreError::InvalidSpaceMembershipState)
            }
            SpaceMembershipState::Revoked if member.revoked_at_epoch.is_none() => {
                return Err(StoreError::InvalidSpaceMembershipState)
            }
            _ => {}
        }
    }
    Ok(())
}

pub(crate) fn validate_space_membership_reconciliation_failure(
    failure: &SpaceMembershipReconciliationFailure,
) -> Result<(), StoreError> {
    validate_required(
        crate::StoreValidationField::ErrorClass,
        &failure.error_class,
    )
}

pub(crate) fn validate_space_membership_reconciliation_failure_for_status(
    failure: &SpaceMembershipReconciliationFailure,
    status: SpaceMembershipReconciliationStatus,
    wait_kind: Option<&str>,
) -> Result<(), StoreError> {
    validate_space_membership_reconciliation_failure(failure)?;
    match (status, failure.next_retry_unix_ms, wait_kind) {
        (SpaceMembershipReconciliationStatus::Pending, None, Some("data" | "process" | "gate"))
        | (SpaceMembershipReconciliationStatus::FailedTerminal, None, None) => Ok(()),
        (SpaceMembershipReconciliationStatus::FailedRetryable, Some(retry), None) if retry > 0 => {
            Ok(())
        }
        _ => Err(StoreError::InvalidSpaceMembershipState),
    }
}

fn validate_required(field: crate::StoreValidationField, value: &str) -> Result<(), StoreError> {
    if required_text_is_invalid(value) || value.trim() != value {
        return Err(StoreError::Validation(
            crate::StoreValidationFailure::Malformed(field),
        ));
    }
    Ok(())
}

#[derive(Clone, PartialEq, Eq)]
pub struct SpaceMembershipInviteAdmissionDelivery {
    pub mailbox_capability: String,
    pub sealed_welcome: Vec<u8>,
}

impl std::fmt::Debug for SpaceMembershipInviteAdmissionDelivery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SpaceMembershipInviteAdmissionDelivery")
            .field("mailbox_capability", &"<redacted>")
            .field(
                "sealed_welcome",
                &format_args!("<redacted:{}>", self.sealed_welcome.len()),
            )
            .finish()
    }
}
