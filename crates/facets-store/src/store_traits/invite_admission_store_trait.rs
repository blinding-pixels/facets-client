use crate::{
    InviteAdmissionError, InviteAdmissionRejectionError, InviteClaimRequest, InviteClaimResult,
    InviteClaimTarget, InviteRelayPackageUploadFailure, InviteRelayPackageUploadStatus,
    NewAuthorityGrantProvenanceRecord, NewDeliveredInviteRelayMaterial,
    NewDeviceAdmissionApprovalRecord, NewDeviceAdmissionRequestRecord, NewInviteAuthorityRecord,
    NewInviteRelayPackageUpload, StoredAuthorityGrantProvenanceRecord,
    StoredClaimedInviteAuthoritySummary, StoredDeliveredInviteAcceptanceIntent,
    StoredDeliveredInviteRelayMaterial, StoredDeviceAdmissionApprovalRecord,
    StoredDeviceAdmissionRequestRecord, StoredInviteAuthorityRecord,
    StoredInviteRelayPackageUpload, VerifiedDeliveredInviteAcceptanceIntent,
    VerifiedInviteMembershipActiveObservation,
};
use crate::{
    NewSpaceAuthorityRecord, NewSpaceDeviceAuthorityRecord, NewSpaceMemberAuthorityRecord,
    SpaceCapabilityStore, StoreError, StoredSpaceAuthorityRecord, StoredSpaceDeviceAuthorityRecord,
    StoredSpaceMemberAuthorityRecord,
};

crate::store_traits::unavailable_store::fail_closed_store_trait! {
pub trait InviteAdmissionStore: SpaceCapabilityStore + Send {
    fn save_invite_authority_record(
        &mut self,
        record: NewInviteAuthorityRecord,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError>;

    fn save_verified_delivered_invite_authority_record(
        &mut self,
        record: NewInviteAuthorityRecord,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError>;

    fn revert_pre_admitted_invite_to_issued(
        &mut self,
        record: NewInviteAuthorityRecord,
    ) -> Result<Option<StoredInviteAuthorityRecord>, InviteAdmissionError>;

    fn save_verified_delivered_invite_authority_record_with_relay_material(
        &mut self,
        record: NewInviteAuthorityRecord,
        material: NewDeliveredInviteRelayMaterial,
    ) -> Result<
        (
            StoredInviteAuthorityRecord,
            StoredDeliveredInviteRelayMaterial,
        ),
        InviteAdmissionError,
    >;

    fn save_invite_authority_record_with_relay_package_upload(
        &mut self,
        record: NewInviteAuthorityRecord,
        upload: NewInviteRelayPackageUpload,
        upload_status: InviteRelayPackageUploadStatus,
        now_unix_ms: u64,
    ) -> Result<(StoredInviteAuthorityRecord, StoredInviteRelayPackageUpload), InviteAdmissionError>;

    fn adopt_sibling_issued_invite(
        &mut self,
        record: NewInviteAuthorityRecord,
        envelope: NewInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError>;

    fn record_verified_delivered_invite_acceptance_intent(
        &mut self,
        intent: VerifiedDeliveredInviteAcceptanceIntent,
        now_unix_ms: u64,
    ) -> Result<StoredDeliveredInviteAcceptanceIntent, InviteAdmissionError>;

    fn record_invite_withdrawal(
        &mut self,
        local_account_subject: &str,
        invite_id: &str,
        signed_envelope_bytes: &[u8],
        withdrawal_bytes: &[u8],
        upload: Option<NewInviteRelayPackageUpload>,
        now_unix_ms: u64,
    ) -> Result<bool, InviteAdmissionRejectionError>;

    fn load_delivered_invite_authority_records_in_state(
        &mut self,
        invite_state: crate::InviteState,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError>;

    fn load_revoked_invite_ids_awaiting_withdrawal(
        &mut self,
        inviter_account_subject: &str,
    ) -> Result<Vec<String>, StoreError>;

    fn load_invite_admission_rejection(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<Vec<u8>>, StoreError>;

    fn load_invite_authority_record(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<StoredInviteAuthorityRecord>, StoreError>;

    fn set_invite_expected_joiner_bootstrap_control_event_id(
        &mut self,
        invite_id: &str,
        expected_event_id: &str,
    ) -> Result<StoredInviteAuthorityRecord, StoreError>;

    fn append_invite_relay_package_upload(
        &mut self,
        upload: NewInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<StoredInviteRelayPackageUpload, StoreError>;

    fn claim_next_invite_relay_package_upload(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError>;

    fn claim_next_invite_relay_package_upload_for_space(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError>;

    fn claim_next_invite_relay_package_upload_without_active_space_grant(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError>;

    fn claim_unsent_invite_envelope_upload_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Option<StoredInviteRelayPackageUpload>, StoreError>;

    fn load_invite_ids_awaiting_first_contact_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError>;

    fn start_invite_delivery(
        &mut self,
        upload: NewInviteRelayPackageUpload,
        expires_at_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn defer_invite_first_contact(
        &mut self,
        invite_id: &str,
        attention_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn invite_first_contact_wait(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<crate::InviteFirstContactWait>, StoreError>;

    fn space_has_unsent_open_invite_seat_release(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<bool, StoreError>;

    fn load_superseded_invite_id_last_sent_to_claim_handle(
        &mut self,
        space_id: &facets_sync::SpaceId,
        inviter_account_subject: &str,
        claim_handle: &str,
    ) -> Result<Option<String>, StoreError>;

    fn mark_invite_relay_package_upload_accepted(
        &mut self,
        upload_id: &str,
        relay_claim_package_id: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn mark_invite_relay_package_upload_retryable_failure(
        &mut self,
        upload_id: &str,
        failure: InviteRelayPackageUploadFailure,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn mark_invite_relay_package_upload_awaiting_recipient(
        &mut self,
        upload_id: &str,
        next_retry_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn mark_invite_relay_package_upload_terminal_failure(
        &mut self,
        upload_id: &str,
        failure: InviteRelayPackageUploadFailure,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn list_invite_relay_package_uploads_for_invite(
        &mut self,
        invite_id: &str,
    ) -> Result<Vec<StoredInviteRelayPackageUpload>, StoreError>;

    fn load_delivered_invite_relay_material(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<StoredDeliveredInviteRelayMaterial>, StoreError>;

    fn mark_delivered_invite_relay_material_consumed(
        &mut self,
        invite_id: &str,
        consumed_at_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn mark_delivered_invite_relay_material_admission_completed(
        &mut self,
        invite_id: &str,
        completed_at_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn attach_sealed_admission_welcome_to_delivered_material(
        &mut self,
        invite_id: &str,
        sealed_admission_welcome: &[u8],
    ) -> Result<bool, StoreError>;

    fn release_delivered_invite_pre_admission(&mut self, invite_id: &str)
        -> Result<bool, StoreError>;

    fn load_pending_invite_authority_records_for_claim_handles(
        &mut self,
        claim_handles: &[String],
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError>;

    fn load_pending_delivered_invite_authority_records(
        &mut self,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError>;

    fn load_open_invite_authority_records_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError>;

    fn defer_invite_admission(
        &mut self,
        invite_id: &str,
        attention_unix_ms: Option<u64>,
        wait_kind: Option<&str>,
        wait_reason: Option<&str>,
    ) -> Result<(), StoreError>;

    fn mark_space_invite_admissions_due(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<(), StoreError>;

    fn settle_invite_admission(&mut self, invite_id: &str) -> Result<(), StoreError>;

    fn load_invite_admission_seat_waits(
        &mut self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<(String, u64)>, StoreError>;

    fn load_invite_admission_attempt_count(
        &mut self,
        invite_id: &str,
    ) -> Result<Option<u64>, StoreError>;

    fn load_invite_ids_due_for_admission(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<String>, StoreError>;

    fn cancel_invite_authority_record(
        &mut self,
        invite_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn settle_recipient_invite_ended(
        &mut self,
        invite_id: &str,
        ended: crate::InviteState,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn load_invite_id_claimed_by_participant(
        &mut self,
        space_id: &facets_sync::SpaceId,
        participant_id: &str,
    ) -> Result<Option<String>, StoreError>;

    fn load_invite_authority_records_awaiting_claim_for_inviter_account(
        &mut self,
        inviter_account_subject: &str,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError>;

    fn load_issued_invite_authority_records(
        &mut self,
        inviter_account_subject: &str,
        expires_after_unix_ms: u64,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError>;

    fn load_claimed_invite_authority_summaries_for_recipient_account(
        &mut self,
        recipient_account_subject: &str,
    ) -> Result<Vec<StoredClaimedInviteAuthoritySummary>, StoreError>;

    fn load_claimed_invite_authority_summaries_for_inviter_account(
        &mut self,
        inviter_account_subject: &str,
    ) -> Result<Vec<StoredClaimedInviteAuthoritySummary>, StoreError>;

    fn load_expired_invite_authority_records_for_space(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredInviteAuthorityRecord>, StoreError>;

    fn settle_pre_admitted_invite_as_claimed_for_participant(
        &mut self,
        space_id: & facets_sync :: SpaceId,
        participant_id: &str,
        now_unix_ms: u64,
    ) -> Result<Option<String>, StoreError>;

    fn expire_invite_authority_record(
        &mut self,
        invite_id: &str,
        now_unix_ms: u64,
    ) -> Result<StoredInviteAuthorityRecord, StoreError>;

    fn prune_invite_after_membership_active(
        &mut self,
        observation: &VerifiedInviteMembershipActiveObservation,
    ) -> Result<StoredInviteAuthorityRecord, StoreError>;

    fn record_recipient_invite_membership_active(
        &mut self,
        recipient_account_subject: &str,
        space_id: & facets_sync :: SpaceId,
        claimed_by_participant_id: &str,
        observed_at_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn save_device_admission_request_record(
        &mut self,
        record: NewDeviceAdmissionRequestRecord,
    ) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError>;

    fn save_peer_member_return_request_record(
        &mut self,
        owner_account_subject: &str,
        record: NewDeviceAdmissionRequestRecord,
    ) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError>;

    fn save_member_return_device_admission_request_with_relay_package_upload(
        &mut self,
        expected_participant_id: &str,
        record: NewDeviceAdmissionRequestRecord,
        upload: NewInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<
        (
            StoredDeviceAdmissionRequestRecord,
            StoredInviteRelayPackageUpload,
        ),
        InviteAdmissionError,
    >;

    fn load_device_admission_request_record(
        &mut self,
        request_id: &str,
    ) -> Result<Option<StoredDeviceAdmissionRequestRecord>, StoreError>;

    fn load_own_member_return_requests_for_device(
        &mut self,
        account_subject: &str,
        device_binding_id: &str,
    ) -> Result<Vec<crate::StoredDeviceAdmissionRequestRecord>, StoreError>;

    fn expire_member_return_request(
        &mut self,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<bool, StoreError>;

    fn load_pending_member_return_requests_for_device(
        &mut self,
        account_subject: &str,
        device_binding_id: &str,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError>;

    fn load_pending_member_return_requests_for_space(
        &mut self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError>;

    fn mark_member_return_request_approved(
        &mut self,
        request_id: &str,
        now_unix_ms: u64,
    ) -> Result<StoredDeviceAdmissionRequestRecord, InviteAdmissionError>;

    fn withdraw_member_return_request_approval(
        &mut self,
        request_id: &str,
    ) -> Result<bool, StoreError>;

    fn load_approved_member_return_requests(
        &mut self,
        now_unix_ms: u64,
    ) -> Result<Vec<StoredDeviceAdmissionRequestRecord>, StoreError>;

    fn save_device_admission_approval_record(
        &mut self,
        record: NewDeviceAdmissionApprovalRecord,
    ) -> Result<StoredDeviceAdmissionApprovalRecord, InviteAdmissionError>;

    fn load_device_admission_approval_record(
        &mut self,
        approval_id: &str,
    ) -> Result<Option<StoredDeviceAdmissionApprovalRecord>, StoreError>;

    fn save_authority_grant_provenance_record(
        &mut self,
        record: NewAuthorityGrantProvenanceRecord,
    ) -> Result<StoredAuthorityGrantProvenanceRecord, InviteAdmissionError>;

    fn load_authority_grant_provenance_records(
        &mut self,
        space_id: & facets_sync :: SpaceId,
    ) -> Result<Vec<StoredAuthorityGrantProvenanceRecord>, StoreError>;

    fn authorize_invite_authority_record(
        &mut self,
        record: NewInviteAuthorityRecord,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionError> {
        self.save_invite_authority_record(record)
    }

    fn claim_invite_authority(
        &mut self,
        request: InviteClaimRequest,
        claim_target: InviteClaimTarget,
    ) -> Result<InviteClaimResult, InviteAdmissionError>;

    fn load_invite_claimant_profile_key(&mut self, invite_id: &str) -> Result<Vec<u8>, StoreError>;

    fn load_invite_claim_sibling_devices(
        &mut self,
        invite_id: &str,
    ) -> Result<Vec<crate::InvitedSiblingDevice>, StoreError>;

    fn save_space_authority_update(
        &mut self,
        record: NewSpaceAuthorityRecord,
    ) -> Result<StoredSpaceAuthorityRecord, InviteAdmissionError> {
        self.save_space_authority_record(record)
            .map_err(InviteAdmissionError::from)
    }

    fn save_space_member_authority_update(
        &mut self,
        record: NewSpaceMemberAuthorityRecord,
    ) -> Result<StoredSpaceMemberAuthorityRecord, InviteAdmissionError> {
        self.save_space_member_authority_record(record)
            .map_err(InviteAdmissionError::from)
    }

    fn save_space_device_authority_update(
        &mut self,
        record: NewSpaceDeviceAuthorityRecord,
    ) -> Result<StoredSpaceDeviceAuthorityRecord, InviteAdmissionError> {
        self.save_space_device_authority_record(record)
            .map_err(InviteAdmissionError::from)
    }
}
}
