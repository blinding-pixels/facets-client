use facets_crypto::{DeliveredInviteEnvelopePackage, OpenMlsVerifiedEpochAdvance};
use facets_store::{
    InviteClaimResult, NewInviteAuthorityRecord, NewSyncAuthorityState,
    StoredDeviceAdmissionRequestRecord, StoredInviteAuthorityRecord,
};
pub struct PreparedDeliveredInviteMaterialization {
    invitee_account_subject: String,
    delivered_package: DeliveredInviteEnvelopePackage,
    invite: NewInviteAuthorityRecord,
    provisional: StoredInviteAuthorityRecord,
    delivered_envelope_package_bytes: Vec<u8>,
    sealed_admission_welcome: Option<Vec<u8>>,
    pre_admitted: bool,
    uploaded_at_unix_ms: u64,
    consumed_at_unix_ms: Option<u64>,
    now_unix_ms: u64,
}

impl PreparedDeliveredInviteMaterialization {
    pub fn inviter_account_subject(&self) -> &str {
        &self.invite.inviter_binding.account_subject
    }

    pub fn with_admission_delivery(mut self, sealed: Option<Vec<u8>>, pre_admitted: bool) -> Self {
        self.sealed_admission_welcome = sealed;
        self.pre_admitted = pre_admitted;
        self
    }
}

pub struct PreparedClaimedInviteAdmission {
    result: InviteClaimResult,
    epoch_transition: OpenMlsVerifiedEpochAdvance,
    next_authority: NewSyncAuthorityState,
    approval_metadata: ClaimedInviteApprovalMetadata,
}

pub struct PreparedMemberReturnAdmission {
    pub request: StoredDeviceAdmissionRequestRecord,
    pub returning_participant_id: String,
    pub approver_participant_id: String,
    pub approver_device_id: String,
    pub epoch_transition: OpenMlsVerifiedEpochAdvance,
    pub next_authority: NewSyncAuthorityState,
    pub commit_bytes: Vec<u8>,
    pub welcome_bytes: Vec<u8>,
}

pub struct ClaimedInvitePostCommitEvidence {
    invite: StoredInviteAuthorityRecord,
    authority_frontier_id: String,
}

pub struct ClaimedInviteGrantEvidence {
    trust_pin_entry_id: String,
    trust_grade_at_approval: String,
    authority_generation_at_approval: u64,
}

pub struct JoinBootstrapMarkerInput {
    invite_id: String,
    authority_frontier_id: String,
}

impl PreparedClaimedInviteAdmission {
    pub fn new(
        result: InviteClaimResult,
        epoch_transition: OpenMlsVerifiedEpochAdvance,
        next_authority: NewSyncAuthorityState,
        approval_metadata: ClaimedInviteApprovalMetadata,
    ) -> Self {
        Self {
            result,
            epoch_transition,
            next_authority,
            approval_metadata,
        }
    }

    pub fn into_claimed_commit_parts(
        self,
    ) -> (
        InviteClaimResult,
        OpenMlsVerifiedEpochAdvance,
        NewSyncAuthorityState,
        ClaimedInviteGrantEvidence,
        ClaimedInvitePostCommitEvidence,
    ) {
        let grant = ClaimedInviteGrantEvidence {
            trust_pin_entry_id: self.approval_metadata.trust_pin_entry_id,
            trust_grade_at_approval: self.approval_metadata.trust_grade_at_approval,
            authority_generation_at_approval: self
                .approval_metadata
                .authority_generation_at_approval,
        };
        let post_commit = ClaimedInvitePostCommitEvidence {
            invite: self.result.invite.clone(),
            authority_frontier_id: self.next_authority.authority.authority_frontier_id.clone(),
        };
        (
            self.result,
            self.epoch_transition,
            self.next_authority,
            grant,
            post_commit,
        )
    }
}

impl ClaimedInviteGrantEvidence {
    pub fn trust_pin_entry_id(&self) -> &str {
        &self.trust_pin_entry_id
    }

    pub fn trust_grade_at_approval(&self) -> &str {
        &self.trust_grade_at_approval
    }

    pub fn authority_generation_at_approval(&self) -> u64 {
        self.authority_generation_at_approval
    }
}

impl ClaimedInvitePostCommitEvidence {
    pub fn for_staged_candidate(
        invite: StoredInviteAuthorityRecord,
        authority_frontier_id: String,
    ) -> Self {
        Self {
            invite,
            authority_frontier_id,
        }
    }

    pub fn invite(&self) -> &StoredInviteAuthorityRecord {
        &self.invite
    }

    pub fn into_join_bootstrap_marker(self) -> JoinBootstrapMarkerInput {
        JoinBootstrapMarkerInput {
            invite_id: self.invite.invite_id,
            authority_frontier_id: self.authority_frontier_id,
        }
    }
}

impl JoinBootstrapMarkerInput {
    pub fn for_repair(invite_id: String, authority_frontier_id: String) -> Self {
        Self {
            invite_id,
            authority_frontier_id,
        }
    }

    pub fn invite_id(&self) -> &str {
        &self.invite_id
    }

    pub fn authority_frontier_id(&self) -> &str {
        &self.authority_frontier_id
    }
}
pub struct ClaimedInviteApprovalMetadata {
    trust_pin_entry_id: String,
    trust_grade_at_approval: String,
    authority_generation_at_approval: u64,
}

impl ClaimedInviteApprovalMetadata {
    pub fn from_approval(
        trust_pin_entry_id: String,
        trust_grade_at_approval: String,
        authority_generation_at_approval: u64,
    ) -> Self {
        Self {
            trust_pin_entry_id,
            trust_grade_at_approval,
            authority_generation_at_approval,
        }
    }
}

impl PreparedDeliveredInviteMaterialization {
    pub fn from_preparation(
        invitee_account_subject: String,
        delivered_package: DeliveredInviteEnvelopePackage,
        invite: NewInviteAuthorityRecord,
        provisional: StoredInviteAuthorityRecord,
        delivered_envelope_package_bytes: Vec<u8>,
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
        now_unix_ms: u64,
    ) -> Self {
        Self {
            invitee_account_subject,
            delivered_package,
            invite,
            provisional,
            delivered_envelope_package_bytes,
            sealed_admission_welcome: None,
            pre_admitted: false,
            uploaded_at_unix_ms,
            consumed_at_unix_ms,
            now_unix_ms,
        }
    }
    pub fn into_materialization_parts(
        self,
    ) -> (
        String,
        DeliveredInviteEnvelopePackage,
        NewInviteAuthorityRecord,
        StoredInviteAuthorityRecord,
        Vec<u8>,
        Option<Vec<u8>>,
        bool,
        u64,
        Option<u64>,
        u64,
    ) {
        (
            self.invitee_account_subject,
            self.delivered_package,
            self.invite,
            self.provisional,
            self.delivered_envelope_package_bytes,
            self.sealed_admission_welcome,
            self.pre_admitted,
            self.uploaded_at_unix_ms,
            self.consumed_at_unix_ms,
            self.now_unix_ms,
        )
    }
}
