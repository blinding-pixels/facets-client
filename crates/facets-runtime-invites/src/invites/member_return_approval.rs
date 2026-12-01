use super::grant_provenance::{member_return_approval_id, member_return_request_already_applied};
use super::join_bootstrap::space_has_active_admission_for_current_device;
use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::{InviteAdmissionRefusal, SpaceMembershipMutationOutcome};
use facets_runtime_foundation::runtime_foundation::spaces_mls_transition_contracts::AtomicAdmissionAuthoring;
use facets_store::{
    AuthorityGrantSourceKind, NewAuthorityGrantProvenanceRecord,
    NewSpaceMembershipReconciliationJob, SpaceMembershipReconciliationOperation,
    SpaceMembershipReconciliationStatus, SpaceMembershipState, SpaceRole,
    StoredDeviceAdmissionRequestRecord, StoredSpaceCapabilitySnapshot,
    MEMBER_RETURN_REQUEST_ID_PREFIX,
};

const MEMBER_RETURN_ADMISSION_JOB_PREFIX: &str = "member-return-admission:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnMemberReturnRequest {
    pub space_id: facets_sync::SpaceId,
    pub request_id: String,
    pub verification_words: Vec<String>,
    pub unavailable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingMemberReturnRequest {
    pub request_id: String,
    pub member_id: String,
    pub role: SpaceRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApproveMemberReturnRequest {
    pub space_id: facets_sync::SpaceId,
    pub request_id: String,
    pub verification_words: String,
    pub client_mutation_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberReturnApprovalRefusal {
    WordsMismatch,
    RequestUnavailable,
    ClientMutationConflict,
    CliGrantStale,
    Admission(InviteAdmissionRefusal),
}

impl MemberReturnApprovalRefusal {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::WordsMismatch => "member-return-words-mismatch",
            Self::RequestUnavailable => "member-return-request-unavailable",
            Self::ClientMutationConflict => "client-mutation-conflict",
            Self::CliGrantStale => "cli-grant-stale",
            Self::Admission(reason) => reason.as_str(),
        }
    }

    pub fn is_denial(&self) -> bool {
        matches!(
            self,
            Self::WordsMismatch | Self::RequestUnavailable | Self::ClientMutationConflict
        )
    }
}

impl From<InviteAdmissionRefusal> for MemberReturnApprovalRefusal {
    fn from(reason: InviteAdmissionRefusal) -> Self {
        Self::Admission(reason)
    }
}

fn member_return_store_refusal(
    error: impl Into<crate::RuntimeStoreAccessError>,
) -> InviteAdmissionRefusal {
    InviteAdmissionRefusal::from(error.into())
}

fn member_return_admission_mutation_id(
    request: &StoredDeviceAdmissionRequestRecord,
    base_epoch: u64,
) -> String {
    facets_crypto::membership_client_mutation_id(
        "member-return-admission",
        request.space_id.as_str(),
        base_epoch,
        &[request.new_device_id.as_str()],
    )
}

fn member_return_admission_resumes_later(reason: &InviteAdmissionRefusal) -> bool {
    matches!(reason, InviteAdmissionRefusal::Gate(_)) || reason.is_retryable()
}

enum MemberReturnResume {
    NothingApproved,
    Resumed {
        admitted: usize,
        waiting: Option<facets_sync::Wake>,
    },
}

fn member_return_resume_wake(reason: &InviteAdmissionRefusal) -> facets_sync::Wake {
    match reason.diagnostic_class() {
        crate::RuntimeDiagnosticErrorClass::SYNC_EPOCH_MISMATCH => facets_sync::Wake::LaneRead,
        crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN
        | crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED
        | crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED
        | crate::RuntimeDiagnosticErrorClass::ACCOUNT_VERIFICATION_REQUIRED => {
            facets_sync::Wake::LocalChange
        }
        _ => facets_sync::Wake::Retry,
    }
}

fn request_signed_by_the_current_account_key(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    request: &StoredDeviceAdmissionRequestRecord,
    account_authority_generation: u64,
) -> bool {
    match facets_crypto::unverified_identity_from_openmls_key_package(&request.key_package_bytes) {
        Ok(identity) => identity.authority_generation == account_authority_generation,
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "device-admission",
                crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            false
        }
    }
}

fn seat_account_generation(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    store: &mut dyn crate::LocalRuntimeStore,
    authority: &facets_store::StoredSpaceAuthorityRecord,
    account_subject: &str,
) -> Result<Option<u64>, facets_store::StoreError> {
    let Some(keying) =
        store.load_latest_sync_keying_epoch(&authority.sync_scope_id, &authority.sync_stream_id)?
    else {
        return Ok(None);
    };
    let group = facets_crypto::OpenMlsCanonicalGroupState::from_persisted_epoch(&keying.epoch);
    let leaves = match facets_crypto::openmls_group_leaf_identities(&group) {
        Ok(leaves) => leaves,
        Err(error) => {
            diagnostics.record_runtime_local_failure(
                "device-admission",
                crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            return Ok(None);
        }
    };
    let mut seat_generation = None;
    for leaf in &leaves {
        match facets_crypto::unverified_identity_from_facets_mls_credential_chain(
            &leaf.credential_bytes,
        ) {
            Ok(identity) if identity.account_id == account_subject => {
                seat_generation = seat_generation.max(Some(identity.authority_generation));
            }
            Ok(_) => {}
            Err(error) => {
                diagnostics.record_runtime_local_failure(
                    "device-admission",
                    crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                    crate::diagnostics::runtime_mls_certificate_error_class(&error),
                    false,
                );
                return Ok(None);
            }
        }
    }
    Ok(seat_generation)
}

fn member_return_words_for_request(
    request: &StoredDeviceAdmissionRequestRecord,
    account_binding_public_key: &[u8],
) -> Option<Vec<String>> {
    match facets_crypto::derive_member_return_verification_words(
        facets_crypto::MemberReturnVerificationInput {
            account_id: &request.requesting_account_subject,
            account_binding_public_key,
            device_id: &request.new_device_id,
            device_binding_id: &request.new_device_binding_id,
            device_signing_public_key: &request.new_device_signing_public_key,
        },
    ) {
        Ok(words) => Some(words),
        Err(facets_crypto::ManualVerificationFingerprintError::InvalidParty) => None,
        Err(facets_crypto::ManualVerificationFingerprintError::DuplicateParty) => None,
    }
}

fn returning_member_in_snapshot<'a>(
    snapshot: &'a StoredSpaceCapabilitySnapshot,
    request: &StoredDeviceAdmissionRequestRecord,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
) -> Option<&'a facets_store::StoredSpaceMemberAuthorityRecord> {
    let identity =
        facets_crypto::unverified_identity_from_openmls_key_package(&request.key_package_bytes)
            .map_or_else(
                |error| {
                    diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                crate::RuntimeDiagnosticErrorClass::INVITES_RETURNING_MEMBER_KEY_PACKAGE,
                facets_runtime_foundation::EnvelopeFailureSite::InvitesEnvelopeCrypto.class(facets_runtime_foundation::EnvelopeShapeFailureSite::InvitesEnvelopeCryptoInvalidEnvelopeShape, None, &error),
                false,
            );
                    None
                },
                Some,
            )?;
    snapshot.members.iter().find(|member| {
        member.participant_id == identity.participant_id
            && member.account_subject == request.requesting_account_subject
            && member.membership_state == SpaceMembershipState::Active
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_unset(
                member.revoked_at_epoch,
            )
    })
}

fn member_return_reconciliation_job(
    binding: &RuntimeAccountBinding,
    request: &StoredDeviceAdmissionRequestRecord,
    approver_device_id: &str,
    approver_participant_id: &str,
    returning_participant_id: &str,
    client_mutation_id: &str,
    next_authority: &facets_store::NewSyncAuthorityState,
    now_unix_ms: u64,
) -> Result<NewSpaceMembershipReconciliationJob, InviteAdmissionRefusal> {
    let returning = next_authority
        .authority
        .participants
        .iter()
        .find(|participant| participant.participant_id == returning_participant_id)
        .ok_or(InviteAdmissionRefusal::InvalidSpaceMembershipState)?;
    let frontier = &next_authority.authority.authority_frontier_id;
    let base_epoch = next_authority
        .authority
        .accepted_epoch
        .checked_sub(1)
        .ok_or(InviteAdmissionRefusal::NumericRange)?;
    Ok(NewSpaceMembershipReconciliationJob {
        job_id: format!("{MEMBER_RETURN_ADMISSION_JOB_PREFIX}{frontier}"),
        space_id: request.space_id.clone(),
        authority_event_id: frontier.clone(),
        client_mutation_id: client_mutation_id.to_string(),
        operation: if request.requesting_account_subject == binding.account_id {
            SpaceMembershipReconciliationOperation::AdvanceEpoch
        } else {
            SpaceMembershipReconciliationOperation::UpdateMemberRole
        },
        actor_account_id: binding.account_id.clone(),
        actor_device_id: approver_device_id.to_string(),
        actor_member_id: approver_participant_id.to_string(),
        target_member_id: returning_participant_id.to_string(),
        target_account_id: request.requesting_account_subject.clone(),
        target_account_subject: request.requesting_account_subject.clone(),
        target_member_registration_commitment: None,
        invite_envelope_id: None,
        invite_admission_delivery: None,
        retired_device_label: None,
        from_role: returning.role,
        to_role: returning.role,
        target_state: SpaceMembershipState::Active,
        granted_at_epoch: returning.granted_at_epoch,
        publish_denied_at_epoch: returning.publish_denied_at_epoch,
        revoked_at_epoch: None,
        base_epoch,
        resulting_epoch: next_authority.authority.accepted_epoch,
        created_at_unix_ms: now_unix_ms,
    })
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn query_own_member_return_requests(
        &self,
    ) -> Result<Vec<OwnMemberReturnRequest>, InviteAdmissionRefusal> {
        self.host.ensure_local_store_open()?;
        let binding = self
            .authority
            .required_account_binding()
            .map_err(InviteAdmissionRefusal::from)?;
        let context = self.host.current_context()?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(member_return_store_refusal)?;
        let Some(account_binding_public_key) = store
            .load_account_authority_binding_public_key(&binding.account_id)
            .map_err(member_return_store_refusal)?
        else {
            return Ok(Vec::new());
        };
        let mut latest =
            std::collections::BTreeMap::<String, StoredDeviceAdmissionRequestRecord>::new();
        for request in store
            .load_own_member_return_requests_for_device(
                &binding.account_id,
                &context.device_binding_id,
            )
            .map_err(member_return_store_refusal)?
        {
            if !matches!(
                request.admission_state,
                facets_store::AdmissionState::Pending | facets_store::AdmissionState::Expired
            ) || space_has_active_admission_for_current_device(
                store.as_mut(),
                &request.space_id,
                &binding.account_id,
                &context.device_binding_id,
            )
            .map_err(member_return_store_refusal)?
                || member_return_request_already_applied(store.as_mut(), &request)
                    .map_err(member_return_store_refusal)?
            {
                continue;
            }
            let space = request.space_id.as_str().to_string();
            if latest
                .get(&space)
                .is_none_or(|current| current.accepted_epoch < request.accepted_epoch)
            {
                latest.insert(space, request);
            }
        }
        drop(store);
        latest
            .into_values()
            .map(|request| {
                let verification_words =
                    member_return_words_for_request(&request, &account_binding_public_key)
                        .ok_or(InviteAdmissionRefusal::DeviceAdmissionDenied)?;
                Ok(OwnMemberReturnRequest {
                    unavailable: request.admission_state == facets_store::AdmissionState::Expired,
                    space_id: request.space_id,
                    request_id: request.request_id,
                    verification_words,
                })
            })
            .collect()
    }

    pub fn query_space_member_return_requests(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<Vec<PendingMemberReturnRequest>, InviteAdmissionRefusal> {
        self.host.ensure_local_store_open()?;
        let context = self
            .host
            .current_context()
            .map_err(InviteAdmissionRefusal::from)?;
        let now_unix_ms = facets_sync::positive_unix_time_ms()
            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(member_return_store_refusal)?;
        let Some(snapshot) = store
            .load_space_capability_snapshot(space_id)
            .map_err(member_return_store_refusal)?
        else {
            return Err(InviteAdmissionRefusal::SpaceAuthorityRequired);
        };
        let mut pending = Vec::new();
        for request in store
            .load_pending_member_return_requests_for_space(space_id, now_unix_ms)
            .map_err(member_return_store_refusal)?
        {
            if request.accepted_epoch != snapshot.authority.accepted_epoch
                || request.new_device_binding_id == context.device_binding_id
                || snapshot
                    .devices
                    .iter()
                    .any(|device| device.device_id == request.new_device_id)
                || member_return_request_already_applied(store.as_mut(), &request)
                    .map_err(member_return_store_refusal)?
            {
                continue;
            }
            let Some(member) =
                returning_member_in_snapshot(&snapshot, &request, self.diagnostics.as_ref())
            else {
                continue;
            };
            pending.push(PendingMemberReturnRequest {
                request_id: request.request_id.clone(),
                member_id: member.participant_id.clone(),
                role: member.role,
            });
        }
        Ok(pending)
    }

    pub fn approve_member_return_for_local_bridge(
        &self,
        request: ApproveMemberReturnRequest,
        expected_authority_fingerprint: &str,
    ) -> Result<SpaceMembershipMutationOutcome, MemberReturnApprovalRefusal> {
        if self.authority.local_bridge_authority_fingerprint() != expected_authority_fingerprint {
            return Err(MemberReturnApprovalRefusal::CliGrantStale);
        }
        self.approve_member_return_under_unchanged_record(request)
    }

    pub fn existing_member_return_approval_outcome(
        &self,
        approval: &ApproveMemberReturnRequest,
        expected_authority_fingerprint: Option<&str>,
    ) -> Result<Option<SpaceMembershipMutationOutcome>, MemberReturnApprovalRefusal> {
        if expected_authority_fingerprint
            .is_some_and(|expected| self.authority.local_bridge_authority_fingerprint() != expected)
        {
            return Err(MemberReturnApprovalRefusal::CliGrantStale);
        }
        let (_, _, request) = self.verified_member_return_request(approval)?;
        let recorded = self.existing_member_return_outcome(&request)?;
        Ok(recorded)
    }

    fn verified_member_return_request(
        &self,
        approval: &ApproveMemberReturnRequest,
    ) -> Result<
        (
            RuntimeAccountBinding,
            String,
            StoredDeviceAdmissionRequestRecord,
        ),
        MemberReturnApprovalRefusal,
    > {
        if !approval
            .request_id
            .starts_with(MEMBER_RETURN_REQUEST_ID_PREFIX)
            || facets_crypto::ClientMutationId::parse(&approval.client_mutation_id).is_err()
        {
            return Err(MemberReturnApprovalRefusal::RequestUnavailable);
        }
        self.host
            .ensure_local_store_open()
            .map_err(InviteAdmissionRefusal::from)?;
        let binding = self
            .authority
            .required_account_binding()
            .map_err(InviteAdmissionRefusal::from)?;
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(InviteAdmissionRefusal::from)?;
        let context = self
            .host
            .current_context()
            .map_err(InviteAdmissionRefusal::from)?;
        let (request, account_binding_public_key) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(member_return_store_refusal)?;
            let request = store
                .load_device_admission_request_record(&approval.request_id)
                .map_err(member_return_store_refusal)?
                .filter(|request| request.space_id == approval.space_id)
                .ok_or(MemberReturnApprovalRefusal::RequestUnavailable)?;
            let account_binding_public_key = if request.requesting_account_subject
                == binding.account_id
            {
                store
                    .load_account_authority_binding_public_key(&binding.account_id)
                    .map_err(member_return_store_refusal)?
            } else {
                store
                    .load_active_trust_pin(&binding.account_id, &request.requesting_account_subject)
                    .map_err(member_return_store_refusal)?
                    .map(|pin| pin.account_binding_public_key)
            }
            .ok_or(MemberReturnApprovalRefusal::RequestUnavailable)?;
            (request, account_binding_public_key)
        };
        let expected_words = member_return_words_for_request(&request, &account_binding_public_key)
            .ok_or(MemberReturnApprovalRefusal::RequestUnavailable)?;
        if !facets_crypto::member_return_verification_words_match(
            &expected_words,
            &approval.verification_words,
        ) {
            return Err(MemberReturnApprovalRefusal::WordsMismatch);
        }
        Ok((binding, context.device_binding_id, request))
    }

    pub fn approve_member_return_under_unchanged_record(
        &self,
        approval: ApproveMemberReturnRequest,
    ) -> Result<SpaceMembershipMutationOutcome, MemberReturnApprovalRefusal> {
        let (binding, device_binding_id, request) =
            self.verified_member_return_request(&approval)?;
        if let Some(outcome) = self.existing_member_return_outcome(&request)? {
            return Ok(outcome);
        }
        let now_unix_ms = facets_sync::positive_unix_time_ms()
            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        let request = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(member_return_store_refusal)?
            .mark_member_return_request_approved(&request.request_id, now_unix_ms)
            .map_err(|error| match error {
                facets_store::InviteAdmissionError::Store(error) => {
                    MemberReturnApprovalRefusal::Admission(member_return_store_refusal(error))
                }
                _ => MemberReturnApprovalRefusal::RequestUnavailable,
            })?;
        match self.admit_approved_member_return(&binding, &device_binding_id, &request) {
            Err(MemberReturnApprovalRefusal::Admission(reason))
                if member_return_admission_resumes_later(&reason) =>
            {
                Ok(SpaceMembershipMutationOutcome::Pending)
            }
            Err(refusal) => {
                if self.withdraw_refused_member_return_approval(&request.request_id) {
                    Err(refusal)
                } else {
                    Ok(SpaceMembershipMutationOutcome::Pending)
                }
            }
            outcome => outcome,
        }
    }

    fn withdraw_refused_member_return_approval(&self, request_id: &str) -> bool {
        let withdrawn = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.withdraw_member_return_request_approval(request_id),
            Err(()) => return false,
        };
        withdrawn
            .inspect_err(|error| {
                self.diagnostics.record_store_error_causes(
                    facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                    error,
                );
            })
            .is_ok()
    }

    pub fn approve_own_account_member_returns(&self) -> Result<usize, InviteAdmissionRefusal> {
        self.host.ensure_local_store_open()?;
        let binding = self
            .authority
            .required_account_binding()
            .map_err(InviteAdmissionRefusal::from)?;
        let context = self
            .host
            .current_context()
            .map_err(InviteAdmissionRefusal::from)?;
        let now_unix_ms = facets_sync::positive_unix_time_ms()
            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        let approvals = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(member_return_store_refusal)?;
            let Some(account_binding_public_key) = store
                .load_account_authority_binding_public_key(&binding.account_id)
                .map_err(member_return_store_refusal)?
            else {
                return Ok(0);
            };
            let account_authority_generation = store
                .load_account_authority_generation(&binding.account_id)
                .map_err(member_return_store_refusal)?;
            let devices = <facets_runtime_foundation::DeviceListContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)
                .map_err(member_return_store_refusal)?;
            let being_removed = self
                .host
                .devices_this_device_is_removing(&mut **store)
                .map_err(member_return_store_refusal)?;
            let handed_over = store
                .load_approved_member_return_requests(now_unix_ms)
                .map_err(member_return_store_refusal)?
                .into_iter()
                .filter(|request| {
                    request.requesting_account_subject == binding.account_id
                        && request.new_device_binding_id != context.device_binding_id
                })
                .map(|request| (request.space_id, request.accepted_epoch))
                .collect::<std::collections::BTreeSet<_>>();
            let mut approvals = Vec::new();
            for authority in store
                .list_space_authority_records()
                .map_err(member_return_store_refusal)?
            {
                if handed_over.contains(&(authority.space_id.clone(), authority.accepted_epoch)) {
                    continue;
                }
                let Some(snapshot) = store
                    .load_space_capability_snapshot(&authority.space_id)
                    .map_err(member_return_store_refusal)?
                else {
                    continue;
                };
                if !snapshot.device_holds_a_seat(&binding.account_id, &context.device_binding_id) {
                    continue;
                }
                let active_member_role = |account: &str| {
                    snapshot
                        .members
                        .iter()
                        .find(|member| {
                            member.account_subject == account
                                && member.membership_state == SpaceMembershipState::Active
                                && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_unset(
                                    member.revoked_at_epoch,
                                )
                        })
                        .map(|member| member.role)
                };
                if !active_member_role(&binding.account_id).is_some_and(SpaceRole::may_publish) {
                    continue;
                }
                for request in store
                    .load_pending_member_return_requests_for_space(&authority.space_id, now_unix_ms)
                    .map_err(member_return_store_refusal)?
                {
                    let device_already_admitted = snapshot.devices.iter().any(|device| {
                        device.device_id == request.new_device_id
                            && device.device_state == facets_store::SpaceDeviceState::Active
                    });
                    if request.new_device_binding_id == context.device_binding_id
                        || request.accepted_epoch != snapshot.authority.accepted_epoch
                        || device_already_admitted
                        || member_return_request_already_applied(store.as_mut(), &request)
                            .map_err(member_return_store_refusal)?
                    {
                        continue;
                    }
                    let own = request.requesting_account_subject == binding.account_id;
                    let requester_key = if own {
                        if !devices.device_is_active(&request.new_device_binding_id)
                            || being_removed.contains(&request.new_device_binding_id)
                            || !request_signed_by_the_current_account_key(
                                self.diagnostics,
                                &request,
                                account_authority_generation,
                            )
                        {
                            continue;
                        }
                        account_binding_public_key.clone()
                    } else {
                        if active_member_role(&request.requesting_account_subject)
                            .is_none_or(SpaceRole::may_publish)
                        {
                            continue;
                        }
                        let Some(pin) = store
                            .load_active_trust_pin(
                                &binding.account_id,
                                &request.requesting_account_subject,
                            )
                            .map_err(member_return_store_refusal)?
                        else {
                            continue;
                        };
                        let Some(seat_generation) = seat_account_generation(
                            self.diagnostics,
                            store.as_mut(),
                            &authority,
                            &request.requesting_account_subject,
                        )
                        .map_err(member_return_store_refusal)?
                        else {
                            continue;
                        };
                        if !request_signed_by_the_current_account_key(
                            self.diagnostics,
                            &request,
                            seat_generation,
                        ) {
                            continue;
                        }
                        pin.account_binding_public_key
                    };
                    let Some(words) = member_return_words_for_request(&request, &requester_key)
                    else {
                        continue;
                    };
                    approvals.push(ApproveMemberReturnRequest {
                        space_id: request.space_id.clone(),
                        client_mutation_id: format!(
                            "{}-member-return:{}",
                            if own { "own-account" } else { "viewer-device" },
                            request.request_id
                        ),
                        request_id: request.request_id,
                        verification_words: words.join(" "),
                    });
                    break;
                }
            }
            approvals
        };
        let mut admitted = 0usize;
        for approval in approvals {
            match self.approve_member_return_under_unchanged_record(approval) {
                Ok(SpaceMembershipMutationOutcome::Applied) => admitted += 1,
                Ok(_) => {}
                Err(MemberReturnApprovalRefusal::Admission(reason))
                    if member_return_admission_resumes_later(&reason) => {}
                Err(MemberReturnApprovalRefusal::Admission(reason)) => return Err(reason),
                Err(error) => {
                    let cause=match error {MemberReturnApprovalRefusal::WordsMismatch=>crate::RuntimeDiagnosticErrorClass::INVITES_RETURN_APPROVAL_WORDS_MISMATCH,MemberReturnApprovalRefusal::RequestUnavailable=>crate::RuntimeDiagnosticErrorClass::INVITES_RETURN_APPROVAL_REQUEST_UNAVAILABLE,MemberReturnApprovalRefusal::ClientMutationConflict=>crate::RuntimeDiagnosticErrorClass::INVITES_RETURN_APPROVAL_CLIENT_MUTATION_CONFLICT,MemberReturnApprovalRefusal::CliGrantStale=>crate::RuntimeDiagnosticErrorClass::INVITES_RETURN_APPROVAL_CLI_GRANT_STALE,MemberReturnApprovalRefusal::Admission(reason)=>reason.diagnostic_class()};
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        crate::RuntimeDiagnosticErrorClass::INVITES_RETURN_APPROVAL,
                        cause,
                        false,
                    );
                }
            }
        }
        Ok(admitted)
    }

    pub fn resume_approved_member_returns_for_sync_progress(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Option<facets_runtime_foundation::SpaceSyncStep> {
        match self.resume_approved_member_returns(space_id) {
            Ok(MemberReturnResume::NothingApproved) => None,
            Ok(MemberReturnResume::Resumed { admitted, waiting }) => Some(match waiting {
                Some(wake) if admitted == 0 => {
                    facets_runtime_foundation::SpaceSyncStep::Waiting(wake)
                }
                _ => facets_runtime_foundation::SpaceSyncStep::Progressed {
                    follow_up: admitted > 0 || waiting.is_some(),
                },
            }),
            Err(reason) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                        "device-admission",
                        crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                        reason.diagnostic_class(),
                        true,
                    ),
                );
                Some(facets_runtime_foundation::SpaceSyncStep::Waiting(
                    member_return_resume_wake(&reason),
                ))
            }
        }
    }

    fn resume_approved_member_returns(
        &self,
        space_id: &facets_sync::SpaceId,
    ) -> Result<MemberReturnResume, InviteAdmissionRefusal> {
        self.host.ensure_local_store_open()?;
        let binding = self
            .authority
            .required_account_binding()
            .map_err(InviteAdmissionRefusal::from)?;
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(InviteAdmissionRefusal::from)?;
        let context = self.host.current_context()?;
        let now_unix_ms = facets_sync::positive_unix_time_ms()
            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        let resumable = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(member_return_store_refusal)?;
            let mut resumable = Vec::new();
            for request in store
                .load_approved_member_return_requests(now_unix_ms)
                .map_err(member_return_store_refusal)?
                .into_iter()
                .filter(|request| &request.space_id == space_id)
            {
                let current = store
                    .load_space_capability_snapshot(&request.space_id)
                    .map_err(member_return_store_refusal)?
                    .is_some();
                if current
                    && !member_return_request_already_applied(store.as_mut(), &request)
                        .map_err(member_return_store_refusal)?
                {
                    resumable.push(request);
                }
            }
            resumable
        };
        if resumable.is_empty() {
            return Ok(MemberReturnResume::NothingApproved);
        }
        let mut admitted = 0usize;
        let mut waiting = None;
        for request in resumable {
            match self.admit_approved_member_return(&binding, &context.device_binding_id, &request)
            {
                Ok(SpaceMembershipMutationOutcome::Applied) => admitted += 1,
                Ok(_) => {}
                Err(refusal) => {
                    match &refusal {
                        MemberReturnApprovalRefusal::Admission(reason)
                            if member_return_admission_resumes_later(reason) =>
                        {
                            waiting = Some(member_return_resume_wake(reason));
                        }
                        _ => {
                            self.withdraw_refused_member_return_approval(&request.request_id);
                        }
                    }
                    self.diagnostics.record_runtime_operation_error(
                        crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                            "device-admission",
                            crate::RuntimeDiagnosticStage::DEVICE_ADMISSION,
                            match &refusal {
                                MemberReturnApprovalRefusal::Admission(reason) => {
                                    reason.diagnostic_class()
                                }
                                _ => crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                            },
                            matches!(
                                &refusal,
                                MemberReturnApprovalRefusal::Admission(reason)
                                    if member_return_admission_resumes_later(reason)
                            ),
                        ),
                    );
                }
            }
        }
        Ok(MemberReturnResume::Resumed { admitted, waiting })
    }

    fn admit_approved_member_return(
        &self,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        request: &StoredDeviceAdmissionRequestRecord,
    ) -> Result<SpaceMembershipMutationOutcome, MemberReturnApprovalRefusal> {
        let approval_id = member_return_approval_id(&request.request_id);
        let _admission_timing = self
            .diagnostics
            .begin_runtime_admission_timing(&request.request_id);
        if self.host.sync_egress_stopped() {
            return Err(InviteAdmissionRefusal::Gate(
                crate::SyncGateRefusal::SyncServiceUnavailable,
            )
            .into());
        }
        if let Some(candidate) = self.host.staged_atomic_admission_for_source(
            &request.space_id,
            AuthorityGrantSourceKind::DeviceAdmissionApproval,
            &approval_id,
        )? {
            return self.settle_member_return_admission(
                binding,
                request,
                &candidate.reconciliation_job,
                candidate.sync_transition.authority.authority.accepted_epoch,
            );
        }
        let now_unix_ms = facets_sync::positive_unix_time_ms()
            .ok_or(InviteAdmissionRefusal::SystemTimeUnavailable)?;
        let preparation_timing = self.diagnostics.admission_stage(
            &request.request_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Preparation,
        );
        let prepared = self
            .host
            .prepare_member_return_admission(
                self.store,
                binding,
                current_device_binding_id,
                &request.request_id,
                now_unix_ms,
            )
            .map_err(InviteAdmissionRefusal::from)?;
        drop(preparation_timing);
        let base_epoch = prepared
            .next_authority
            .authority
            .accepted_epoch
            .checked_sub(1)
            .ok_or(InviteAdmissionRefusal::NumericRange)?;
        let client_mutation_id = &member_return_admission_mutation_id(&request, base_epoch);
        let reserve_timing = self.diagnostics.admission_stage(
            &request.request_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Reserve,
        );
        let lease = self.host.reserve_atomic_admission_epoch(
            binding,
            &request.space_id,
            base_epoch,
            client_mutation_id,
            None,
        )?;
        drop(reserve_timing);
        let grant_provenance = NewAuthorityGrantProvenanceRecord {
            source_kind: AuthorityGrantSourceKind::DeviceAdmissionApproval,
            source_record_id: approval_id,
            source_authority_event_id: request.authority_event_id.clone(),
            claim_authority_event_id: None,
            space_id: request.space_id.clone(),
            minted_account_subject: request.requesting_account_subject.clone(),
            minted_participant_id: Some(prepared.returning_participant_id.clone()),
            minted_device_id: Some(request.new_device_id.clone()),
            authorized_by_participant_id: prepared.approver_participant_id.clone(),
            authorized_by_device_id: prepared.approver_device_id.clone(),
            accepted_epoch: prepared.next_authority.authority.accepted_epoch,
            trust_pin_entry_id: None,
            trust_grade_at_approval: None,
            authority_generation_at_approval: None,
            authority_frontier_id: Some(
                prepared
                    .next_authority
                    .authority
                    .authority_frontier_id
                    .clone(),
            ),
            device_sequence_frontier: None,
        };
        let author_seal_timing = self.diagnostics.admission_stage(
            &request.request_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::AuthorSeal,
        );
        let approver_participant_id = prepared.approver_participant_id.clone();
        let approver_device_id = prepared.approver_device_id.clone();
        let returning_participant_id = prepared.returning_participant_id.clone();
        let staged = self.host.stage_atomic_admission_candidate(
            AtomicAdmissionAuthoring::from_invite_admission_authoring_inputs(
                binding,
                &request.space_id,
                prepared.epoch_transition,
                prepared.next_authority,
                grant_provenance,
                prepared.commit_bytes,
                prepared.welcome_bytes,
                &returning_participant_id,
                &request.new_device_id,
                request.key_package_bytes.clone(),
                Vec::new(),
                lease,
            ),
            |finalized_authority, now_unix_ms| {
                member_return_reconciliation_job(
                    binding,
                    request,
                    &approver_device_id,
                    &approver_participant_id,
                    &returning_participant_id,
                    client_mutation_id,
                    finalized_authority,
                    now_unix_ms,
                )
            },
        )?;
        let (finalized_authority, reconciliation_job) = staged.into_staged_admission_projection();
        drop(author_seal_timing);
        self.settle_member_return_admission(
            binding,
            request,
            &reconciliation_job,
            finalized_authority.authority.accepted_epoch,
        )
    }

    fn existing_member_return_outcome(
        &self,
        request: &StoredDeviceAdmissionRequestRecord,
    ) -> Result<Option<SpaceMembershipMutationOutcome>, MemberReturnApprovalRefusal> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(member_return_store_refusal)?;
        let job = store
            .list_space_membership_reconciliation_jobs(&request.space_id)
            .map_err(member_return_store_refusal)?
            .into_iter()
            .find(|job| {
                job.client_mutation_id
                    == member_return_admission_mutation_id(request, job.base_epoch)
            });
        let applied = member_return_request_already_applied(store.as_mut(), request)
            .map_err(member_return_store_refusal)?;
        let approval_id = member_return_approval_id(&request.request_id);
        let job_admits_this_request = match job.as_ref() {
            Some(job) => {
                store
                    .load_space_membership_epoch_transition_candidate(&job.job_id)
                    .inspect_err(|error| {
                        self.diagnostics.record_store_error_causes(
                            facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                            error,
                        );
                    })
                    .map_err(member_return_store_refusal)?
                    .and_then(|candidate| candidate.admission_candidate)
                    .is_some_and(|admission| {
                        admission.grant_provenance.source_record_id == approval_id
                    })
                    || store
                        .load_authority_grant_provenance_records(&request.space_id)
                        .map_err(member_return_store_refusal)?
                        .into_iter()
                        .any(|provenance| {
                            provenance.source_kind
                                == AuthorityGrantSourceKind::DeviceAdmissionApproval
                                && provenance.source_record_id == approval_id
                                && provenance.authority_frontier_id.as_deref()
                                    == Some(job.authority_event_id.as_str())
                        })
            }
            None => false,
        };
        drop(store);
        match job {
            Some(job)
                if !job.job_id.starts_with(MEMBER_RETURN_ADMISSION_JOB_PREFIX)
                    || !job_admits_this_request =>
            {
                Err(MemberReturnApprovalRefusal::ClientMutationConflict)
            }
            Some(job) if job.status == SpaceMembershipReconciliationStatus::Accepted => {
                Ok(Some(SpaceMembershipMutationOutcome::Replayed))
            }
            Some(job) if job.status == SpaceMembershipReconciliationStatus::FailedTerminal => {
                Err(InviteAdmissionRefusal::RelaySettlementDenied.into())
            }
            Some(_) => Ok(Some(SpaceMembershipMutationOutcome::Pending)),
            None if applied => Ok(Some(SpaceMembershipMutationOutcome::Replayed)),
            None => Ok(None),
        }
    }

    fn settle_member_return_admission(
        &self,
        binding: &RuntimeAccountBinding,
        request: &StoredDeviceAdmissionRequestRecord,
        job: &NewSpaceMembershipReconciliationJob,
        admission_epoch: u64,
    ) -> Result<SpaceMembershipMutationOutcome, MemberReturnApprovalRefusal> {
        let settlement_timing = self.diagnostics.admission_stage(
            &request.request_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Settlement,
        );
        let roster = match self.host.settle_staged_atomic_admission(binding, job, None) {
            Ok(roster) => roster,
            Err(reason) => {
                self.host
                    .settle_rejected_atomic_admission_candidate(&job.job_id, &reason)?;
                return match self.host.staged_atomic_admission_for_source(
                    &request.space_id,
                    AuthorityGrantSourceKind::DeviceAdmissionApproval,
                    &member_return_approval_id(&request.request_id),
                )? {
                    Some(_) => Ok(SpaceMembershipMutationOutcome::Pending),
                    None => Err(reason.into()),
                };
            }
        };
        drop(settlement_timing);
        let accepted_timing = self.diagnostics.admission_stage(
            &request.request_id,
            crate::diagnostics::RuntimeAdmissionTimingStage::Accepted,
        );
        self.host
            .persist_space_membership_relay_roster_projection(&roster)
            .map_err(|error| match error {
                crate::MembershipReconciliationDrainError::Store(error) => {
                    member_return_store_refusal(error)
                }
                crate::MembershipReconciliationDrainError::Start(error) => {
                    InviteAdmissionRefusal::from(error)
                }
                crate::MembershipReconciliationDrainError::NumericRange => {
                    InviteAdmissionRefusal::NumericRange
                }
                crate::MembershipReconciliationDrainError::MissingRelayConfig
                | crate::MembershipReconciliationDrainError::RelayConfig(_)
                | crate::MembershipReconciliationDrainError::Invariant(_) => {
                    InviteAdmissionRefusal::InvalidSpaceMembershipState
                }
            })?;
        let key = facets_runtime_foundation::JoinBundleSendKey {
            space_id: request.space_id.clone(),
            target_epoch: admission_epoch,
        };
        let outcome = self
            .host
            .request_join_bundle_send(key.clone(), None)
            .map_err(member_return_store_refusal)?;
        if outcome != facets_runtime_foundation::JoinBundleSendRequestOutcome::Pending {
            self.host.forget_join_bundle_send(&key);
        }
        drop(accepted_timing);
        self.diagnostics
            .finish_runtime_admission_timing(&request.request_id, admission_epoch);
        Ok(SpaceMembershipMutationOutcome::Applied)
    }
}
