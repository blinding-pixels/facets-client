use super::claim_processing::invite_relay_reason_from_cloud_config_error;
use super::InviteAdmissionRefusal;
use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::RuntimeDiagnosticErrorClass as Class;
use crate::{
    InvitePackageRelayTransport, RuntimePublishedIdentityAssertion, SecurityFailure,
    SecurityFailureCode, SpaceInviteMutationError, SyncGateRefusal,
};
use facets_runtime_foundation::diagnostics::runtime_diagnostics_recorder::RuntimeDiagnosticsRecorder;
use facets_runtime_foundation::runtime_foundation::space_mutation_contracts::SpaceInviteIssuance;
use facets_store::{
    InviteRelayPackageUploadFailure, InviteRelayPackageUploadKind, InviteState,
    NewInviteAuthorityRecord, NewInviteRelayPackageUpload, StoreError,
    StoredInviteRelayPackageUpload, SyncOutboxStatus,
};
use facets_sync::relay::transport::invite_packages::InviteEnvelopeDeliveryState;
use facets_sync::{
    AttemptReport, DataWait, GoneReason, ProcessWait, RetryReason, RowVerdict, Wait,
};
use std::sync::Arc;

fn unissued(state: LocalRuntimeState, refusal: SyncGateRefusal) -> SpaceInviteIssuanceReport {
    SpaceInviteIssuanceReport {
        state,
        outcome: Err(SpaceInviteMutationError::Gate(refusal)),
    }
}

pub use facets_runtime_foundation::runtime_foundation::space_mutation_contracts::SpaceInviteIssuanceReport;

pub enum InviteRelayPackageUploadDrainError {
    Local(InviteRelayPackageUploadLocalFailure),
    Relay(facets_sync::RelayClientError),
}

#[derive(Clone, Copy)]
pub enum InviteRelayPackageUploadLocalFailure {
    StoreUnavailable,
    LocalStoreNotOpen,
    InviteInvalid,
    SpaceAuthorityRequired,
}

impl InviteRelayPackageUploadLocalFailure {
    fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::StoreUnavailable => crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            Self::LocalStoreNotOpen => crate::RuntimeDiagnosticErrorClass::LOCAL_STORE_NOT_OPEN,
            Self::InviteInvalid => crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
            Self::SpaceAuthorityRequired => {
                crate::RuntimeDiagnosticErrorClass::SPACE_AUTHORITY_REQUIRED
            }
        }
    }

    fn is_retryable(self) -> bool {
        matches!(self, Self::StoreUnavailable | Self::LocalStoreNotOpen)
    }
}

pub(crate) use facets_runtime_foundation::InviteRelayPackageUploadSyncProgressOutcome;

impl InviteRelayPackageUploadDrainError {
    pub(super) fn diagnostic_class(&self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Local(failure) => failure.diagnostic_class(),
            Self::Relay(_) => crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
        }
    }

    fn into_invite_relay_package_upload_sync_progress_outcome(
        self,
        refusal_stage: crate::RuntimeDiagnosticStage,
        refusal_error_class: crate::RuntimeDiagnosticErrorClass,
        attempted: bool,
    ) -> InviteRelayPackageUploadSyncProgressOutcome {
        use facets_runtime_foundation::SyncProgressExecutorHandoff;

        match self {
            Self::Local(failure) => {
                let (handoff, cause) = if failure.is_retryable() {
                    (SyncProgressExecutorHandoff::GlobalRetry, None)
                } else {
                    (
                        SyncProgressExecutorHandoff::ScopeRetry,
                        Some(
                            crate::diagnostics::RuntimeOperationErrorDiagnostic::sync_progress(
                                refusal_stage,
                                refusal_error_class,
                                false,
                            ),
                        ),
                    )
                };
                InviteRelayPackageUploadSyncProgressOutcome {
                    attempted,
                    handoff,
                    cause,
                    cloud_session_expired: false,
                }
            }
            Self::Relay(error) => {
                let cloud_session_expired = error.is_session_expired();
                let (handoff, cause) = if cloud_session_expired {
                    (SyncProgressExecutorHandoff::ReclassifyDurableState, None)
                } else if error.is_scope_denied() {
                    (SyncProgressExecutorHandoff::ScopeDenied, None)
                } else if let Some(handoff) =
                    facets_runtime_foundation::relay_waiting_executor_handoff(&error)
                {
                    (handoff, None)
                } else {
                    (
                        SyncProgressExecutorHandoff::ScopeRetry,
                        Some(
                            crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                                "sync-cycle",
                                crate::RuntimeDiagnosticStage::PUBLISH,
                                &error,
                            ),
                        ),
                    )
                };
                InviteRelayPackageUploadSyncProgressOutcome {
                    attempted,
                    handoff,
                    cause,
                    cloud_session_expired,
                }
            }
        }
    }
}

impl From<InviteRelayPackageUploadLocalFailure> for InviteRelayPackageUploadDrainError {
    fn from(failure: InviteRelayPackageUploadLocalFailure) -> Self {
        Self::Local(failure)
    }
}

pub struct InviteRelayPackageUploadWorker {
    store: crate::LocalStoreHandle,
    envelope_owners: crate::InviteEnvelopeOwnerKeyring,
    verifier: Arc<dyn super::InviteRecipientIdentityVerifier>,
    open_seat_label: fn(&[u8], &RuntimeDiagnosticsRecorder) -> Result<String, String>,
    inviter_push_wake: Arc<dyn Fn(String) + Send + Sync>,
    diagnostics: Arc<RuntimeDiagnosticsRecorder>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InviteRelayUploadDrainStep {
    Next,
    Stop,
}

#[derive(Clone, Copy)]
pub(super) struct PreAdmittedRecipient<'a> {
    pub(super) verified: &'a facets_crypto::VerifiedIdentityAssertion,
    pub(super) assertion_bytes: &'a [u8],
}

enum InviteRelaySubmitOutcome {
    Accepted(Option<u64>),
    Held,
    Unsent {
        report: AttemptReport,
        error_class: crate::RuntimeDiagnosticErrorClass,
        diagnostic_class: crate::RuntimeDiagnosticErrorClass,
    },
}

impl InviteRelaySubmitOutcome {
    fn unsent(report: AttemptReport, error_class: crate::RuntimeDiagnosticErrorClass) -> Self {
        Self::Unsent {
            report,
            error_class,
            diagnostic_class: error_class,
        }
    }

    fn local_retry(error_class: crate::RuntimeDiagnosticErrorClass) -> Self {
        Self::unsent(
            AttemptReport::NotPrepared(RetryReason::LocalPreparation),
            error_class,
        )
    }

    fn local_store_retry(error: &StoreError) -> Self {
        Self::Unsent {
            report: AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
            error_class:
                facets_runtime_foundation::diagnostics::runtime_sync_store_error_public_class(error),
            diagnostic_class: crate::runtime_sync_store_error_class(error),
        }
    }

    fn gone(reason: GoneReason, error_class: crate::RuntimeDiagnosticErrorClass) -> Self {
        Self::unsent(AttemptReport::ReasonGone(reason), error_class)
    }
}

#[derive(Default)]
struct SavedInviteFirstContacts {
    changed: bool,
    waiting: bool,
    store_failed: bool,
}

enum SavedInviteFirstContact {
    Started,
    Ended,
    Waiting,
    WaitingForSeat(&'static str),
}

fn new_invite_authority_record_from_stored(
    stored: facets_store::StoredInviteAuthorityRecord,
) -> NewInviteAuthorityRecord {
    NewInviteAuthorityRecord {
        invite_id: stored.invite_id,
        space_id: stored.space_id,
        role: stored.role,
        accepted_epoch: stored.accepted_epoch,
        authority_event_id: stored.authority_event_id,
        canonical_payload_hash: stored.canonical_payload_hash,
        invite_state: stored.invite_state,
        inviter_binding: stored.inviter_binding,
        actor_binding: stored.actor_binding,
        delegation_authority_event_id: stored.delegation_authority_event_id,
        expected_joiner_bootstrap_control_event_id: stored
            .expected_joiner_bootstrap_control_event_id,
        intended_recipient_binding: stored.intended_recipient_binding,
        expires_at_unix_ms: stored.expires_at_unix_ms,
        claimed_at_unix_ms: stored.claimed_at_unix_ms,
        claimed_by_participant_id: stored.claimed_by_participant_id,
        claimed_by_device_id: stored.claimed_by_device_id,
        claimed_by_device_binding_id: stored.claimed_by_device_binding_id,
        claimed_by_device_signing_public_key: stored.claimed_by_device_signing_public_key,
        key_package_bytes: stored.key_package_bytes,
        claimant_identity_assertion_bytes: stored.claimant_identity_assertion_bytes,
    }
}

#[derive(Clone, Copy)]
enum InviteRelayPackageUploadDrainTarget<'a> {
    All,
    Space(&'a facets_sync::SpaceId),
    WithoutActiveSpaceGrant,
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(super) fn prepare_invite_envelope_relay_upload_if_needed(
        &self,
        record: &NewInviteAuthorityRecord,
        inviter_account_id: &str,
    ) -> Result<Option<NewInviteRelayPackageUpload>, SecurityFailure> {
        if record.invite_state != InviteState::Pending
            || record.intended_recipient_binding.claim_handle.is_none()
        {
            return Ok(None);
        }
        let (space_display_name, inviter_display_name) = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            let existing_upload = store
                .list_invite_relay_package_uploads_for_invite(&record.invite_id)
                .map_err(|_| SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable))?
                .into_iter()
                .any(|upload| {
                    upload.package_kind == InviteRelayPackageUploadKind::Envelope
                        && upload.invite_id == record.invite_id
                });
            if existing_upload {
                return Ok(None);
            }
            let space_display_name = store
                .load_host_space_structure_record(&record.space_id)
                .map_err(|_| SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable))?
                .map(|space| space.display_name)
                .ok_or_else(|| {
                    SecurityFailure::new(crate::SecurityFailureCode::SpaceDisplayNameRequired)
                })?;
            let held = <facets_runtime_foundation::ProfileContents as facets_runtime_foundation::AccountRecordContents>::load_held(&mut **store)
                .map_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        &error,
                    );
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                })?;
            let inviter_display_name = store
                .load_local_account_bootstrap_record(inviter_account_id)
                .map_err(|_| SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable))?
                .and_then(|record| {
                    let (first_name, last_name) =
                        held.shown_name((record.profile_first_name, record.profile_last_name));
                    self.host.member_display_name_from_profile(
                        first_name.as_deref(),
                        last_name.as_deref(),
                    )
                });
            (space_display_name, inviter_display_name)
        };
        let claim_secret_preimage = facets_crypto::generate_invite_claim_secret_preimage();
        let package_bytes = self.host.build_delivered_invite_envelope_package_bytes(
            self.store,
            record,
            &claim_secret_preimage,
            &space_display_name,
            inviter_display_name
                .as_ref()
                .map(facets_crypto::MemberDisplayName::as_str),
        )?;
        Ok(Some(NewInviteRelayPackageUpload {
            upload_id: invite_relay_envelope_upload_id(&record.invite_id),
            package_kind: InviteRelayPackageUploadKind::Envelope,
            invite_id: record.invite_id.clone(),
            recipient_claim_handle: record.intended_recipient_binding.claim_handle.clone(),
            inviter_display_name: inviter_display_name.map(String::from),
            package_bytes,
        }))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn prepare_invite_envelope_relay_upload_for_test_fixture(
        &self,
        record: &NewInviteAuthorityRecord,
        inviter_account_id: &str,
    ) -> Result<Option<NewInviteRelayPackageUpload>, SecurityFailure> {
        self.prepare_invite_envelope_relay_upload_if_needed(record, inviter_account_id)
    }

    pub fn save_space_invite_for_delivery(
        &self,
        record: NewInviteAuthorityRecord,
        expected_authority_fingerprint: Option<&str>,
    ) -> SpaceInviteIssuanceReport {
        let invite_id = record.invite_id.clone();
        if expected_authority_fingerprint
            .is_some_and(|expected| self.authority.local_bridge_authority_fingerprint() != expected)
        {
            return unissued(self.authority.state(), SyncGateRefusal::CliGrantStale);
        }
        let Ok(state) = self.authority.lock_state() else {
            return unissued(
                LocalRuntimeState::Error,
                SyncGateRefusal::RuntimeStateUnavailable,
            );
        };
        let state = match state.provider_available_or_lock_state(self.host) {
            Ok(state) => state,
            Err((state, reason)) => return unissued(state, reason),
        };
        if *state == LocalRuntimeState::Locked {
            return unissued(
                *state,
                SyncGateRefusal::Security(SecurityFailureCode::HostLocalRoot(
                    crate::runtime_foundation::local_authority_contracts::HostLocalRootReason::LocalUnlockRequired,
                )),
            );
        }
        if *state == LocalRuntimeState::Error {
            return unissued(*state, SyncGateRefusal::RuntimeError);
        }
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => return unissued(*state, error.into()),
        };
        let state_snapshot = *state;
        drop(state);
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return unissued(state_snapshot, error.into());
        }
        let store_unavailable = SyncGateRefusal::Security(SecurityFailureCode::StoreUnavailable);
        let invite_was_already_recorded = match self.store.main_store_handle_lock().map_err(
            |error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            },
        ) {
            Ok(mut store) => match store.load_invite_authority_record(&record.invite_id) {
                Ok(existing) => existing.is_some(),
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_ISSUANCE_EXISTING_INVITE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                    return unissued(state_snapshot, store_unavailable);
                }
            },
            Err(()) => return unissued(state_snapshot, store_unavailable),
        };
        if !invite_was_already_recorded {
            if let Err(
                error @ (crate::RuntimeCloudRelayConfigError::MissingRelayConfig
                | crate::RuntimeCloudRelayConfigError::RelayConfig(_)),
            ) = self.host.configured_cloud_relay_config_for_sync_context()
            {
                return SpaceInviteIssuanceReport {
                    state: state_snapshot,
                    outcome: Err(InviteAdmissionRefusal::from(error).into()),
                };
            }
        }
        let Some(now_unix_ms) = self.host.now_unix_ms() else {
            return unissued(
                state_snapshot,
                SyncGateRefusal::Security(SecurityFailureCode::SystemTimeUnavailable),
            );
        };
        match self.host.issue_space_invite(
            self.store,
            &binding,
            record,
            None,
            facets_store::InviteRelayPackageUploadStatus::Pending,
            now_unix_ms,
        ) {
            Ok(issued) => SpaceInviteIssuanceReport {
                state: state_snapshot,
                outcome: Ok(
                    if invite_was_already_recorded || issued.invite_id != invite_id {
                        SpaceInviteIssuance::Issued
                    } else {
                        SpaceInviteIssuance::AdmissionPending
                    },
                ),
            },
            Err(error) => unissued(state_snapshot, error.into()),
        }
    }

    pub fn deliver_unsent_space_invites_for_sync_progress(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> facets_runtime_foundation::SpaceSyncStep {
        const MAX_INVITES_PER_STEP: usize = 4;
        let first_contact =
            self.make_first_contact_for_saved_invites(space_id, now_unix_ms, MAX_INVITES_PER_STEP);
        let mut delivered = false;
        for _ in 0..MAX_INVITES_PER_STEP {
            let claimed = match self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(mut store) => {
                    store.claim_unsent_invite_envelope_upload_for_space(space_id, now_unix_ms)
                }
                Err(()) => Err(facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }),
            };
            let upload = match claimed {
                Ok(Some(upload)) => upload,
                Ok(None) => break,
                Err(error) => {
                    self.diagnostics.record_runtime_operation_error(
                        crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                                    &error,
                                );
                                crate::runtime_sync_store_error_class(&error)
                            },
                        ),
                    );
                    return facets_runtime_foundation::SpaceSyncStep::Waiting(
                        facets_sync::Wake::Retry,
                    );
                }
            };
            delivered = true;
            self.deliver_unsent_invite_envelope(space_id, &upload);
        }
        if delivered || first_contact.changed {
            self.host.note_remote_change_pending_presentation();
        }
        if first_contact.store_failed && !delivered {
            return facets_runtime_foundation::SpaceSyncStep::Waiting(facets_sync::Wake::Retry);
        }
        if !delivered && (first_contact.waiting || !first_contact.changed) {
            return facets_runtime_foundation::SpaceSyncStep::Settled;
        }
        facets_runtime_foundation::SpaceSyncStep::Progressed {
            follow_up: delivered,
        }
    }

    fn make_first_contact_for_saved_invites(
        &self,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
        max_invites: usize,
    ) -> SavedInviteFirstContacts {
        let mut contacts = SavedInviteFirstContacts::default();
        let invite_ids = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => {
                store.load_invite_ids_awaiting_first_contact_for_space(space_id, now_unix_ms)
            }
            Err(()) => {
                contacts.store_failed = true;
                return contacts;
            }
        };
        let invite_ids = match invite_ids {
            Ok(invite_ids) => invite_ids,
            Err(error) => {
                self.record_first_contact_store_error(&error);
                contacts.store_failed = true;
                return contacts;
            }
        };
        for invite_id in invite_ids.into_iter().take(max_invites) {
            match self.make_first_contact_for_saved_invite(space_id, &invite_id, now_unix_ms) {
                SavedInviteFirstContact::Started | SavedInviteFirstContact::Ended => {
                    contacts.changed = true
                }
                SavedInviteFirstContact::Waiting => {
                    contacts.waiting = true;
                    contacts.changed |=
                        self.defer_saved_invite_first_contact(&invite_id, now_unix_ms);
                }
                SavedInviteFirstContact::WaitingForSeat(seat_wait) => {
                    if self.park_saved_invite_for_seat(&invite_id, seat_wait) {
                        contacts.changed = true;
                    } else {
                        contacts.waiting = true;
                        contacts.changed |=
                            self.defer_saved_invite_first_contact(&invite_id, now_unix_ms);
                    }
                }
            }
        }
        contacts
    }

    fn make_first_contact_for_saved_invite(
        &self,
        space_id: &facets_sync::SpaceId,
        invite_id: &str,
        now_unix_ms: u64,
    ) -> SavedInviteFirstContact {
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => return self.saved_invite_first_contact_waits(error.into()),
        };
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return self.saved_invite_first_contact_waits(error.into());
        }
        let stored = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.load_invite_authority_record(invite_id),
            Err(()) => {
                return SavedInviteFirstContact::Waiting;
            }
        };
        let stored = match stored {
            Ok(Some(stored)) if stored.space_id == *space_id => stored,
            Ok(_) => return SavedInviteFirstContact::Waiting,
            Err(error) => {
                self.record_first_contact_store_error(&error);
                return SavedInviteFirstContact::Waiting;
            }
        };
        match self.local_device_manages_space_roster(space_id) {
            Ok(true) => {}
            Ok(false) => return self.end_saved_invite_that_cannot_be_sent(&stored, now_unix_ms),
            Err(error) => return self.saved_invite_first_contact_waits(error.into()),
        }
        let expires_at_unix_ms =
            now_unix_ms.saturating_add(facets_store::PENDING_EMAIL_INVITE_EXPIRY_MS);
        let mut record = new_invite_authority_record_from_stored(stored.clone());
        record.expires_at_unix_ms = expires_at_unix_ms;
        let upload = match self
            .prepare_invite_envelope_relay_upload_if_needed(&record, &binding.account_id)
        {
            Ok(Some(upload)) => upload,
            Ok(None) => {
                return self
                    .saved_invite_first_contact_waits(InviteAdmissionRefusal::InviteInvalid);
            }
            Err(error) => return self.saved_invite_first_contact_waits(error.into()),
        };
        match self.hold_open_invite_seat(&binding, &record) {
            Ok(()) => {}
            Err(reason) if reason.is_space_plan_admission_block() => {
                let release_unsent = match self.store.main_store_handle_lock().map_err(|error| {
                    self.diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                }) {
                    Ok(mut store) => store.space_has_unsent_open_invite_seat_release(space_id),
                    Err(()) => {
                        return SavedInviteFirstContact::Waiting;
                    }
                };
                return match release_unsent {
                    Ok(false) => SavedInviteFirstContact::WaitingForSeat(reason.as_str()),
                    Ok(true) => SavedInviteFirstContact::Waiting,
                    Err(error) => {
                        self.record_first_contact_store_error(&error);
                        SavedInviteFirstContact::Waiting
                    }
                };
            }
            Err(reason) => return self.saved_invite_first_contact_waits(reason),
        }
        let started = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.start_invite_delivery(upload, expires_at_unix_ms, now_unix_ms),
            Err(()) => {
                return SavedInviteFirstContact::Waiting;
            }
        };
        match started {
            Ok(_) => SavedInviteFirstContact::Started,
            Err(error) => {
                self.record_first_contact_store_error(&error);
                SavedInviteFirstContact::Waiting
            }
        }
    }

    fn end_saved_invite_that_cannot_be_sent(
        &self,
        invite: &facets_store::StoredInviteAuthorityRecord,
        now_unix_ms: u64,
    ) -> SavedInviteFirstContact {
        let ended = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.cancel_invite_authority_record(&invite.invite_id, now_unix_ms),
            Err(()) => return SavedInviteFirstContact::Waiting,
        };
        if let Err(error) = ended {
            self.record_first_contact_store_error(&error);
            return SavedInviteFirstContact::Waiting;
        }
        let recipient_email = invite
            .intended_recipient_binding
            .claim_handle
            .as_deref()
            .and_then(|claim_handle| claim_handle.strip_prefix("email:"));
        if let Err(denial) = self.host.tell_inviter_invite_was_not_sent(
            &invite.space_id,
            &invite.invite_id,
            recipient_email,
        ) {
            self.diagnostics.record_runtime_local_failure(
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::INVITE_NOTIFICATION_ENQUEUE,
                denial.diagnostic_class(),
                true,
            );
        }
        SavedInviteFirstContact::Ended
    }

    fn park_saved_invite_for_seat(&self, invite_id: &str, seat_wait: &str) -> bool {
        let parked = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.defer_invite_admission(
                invite_id,
                None,
                Some(facets_sync::Wait::Data(facets_sync::DataWait::PersonMustAct).kind_label()),
                Some(seat_wait),
            ),
            Err(()) => return false,
        };
        match parked {
            Ok(()) => true,
            Err(error) => {
                self.record_first_contact_store_error(&error);
                false
            }
        }
    }

    fn defer_saved_invite_first_contact(&self, invite_id: &str, now_unix_ms: u64) -> bool {
        let deferred = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.defer_invite_first_contact(
                invite_id,
                now_unix_ms
                    .saturating_add(facets_runtime_foundation::SYNC_PROGRESS_RETRY_ATTENTION_MS),
            ),
            Err(()) => {
                return false;
            }
        };
        match deferred {
            Ok(first_deferral) => first_deferral,
            Err(error) => {
                self.record_first_contact_store_error(&error);
                false
            }
        }
    }

    fn saved_invite_first_contact_waits(
        &self,
        reason: InviteAdmissionRefusal,
    ) -> SavedInviteFirstContact {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                reason.diagnostic_class(),
                true,
            ),
        );
        SavedInviteFirstContact::Waiting
    }

    fn record_first_contact_store_error(&self, error: &facets_store::StoreError) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        error,
                    );
                    crate::runtime_sync_store_error_class(error)
                },
            ),
        );
    }

    fn deliver_unsent_invite_envelope(
        &self,
        space_id: &facets_sync::SpaceId,
        envelope: &StoredInviteRelayPackageUpload,
    ) {
        let mut transport = match self.configured_pre_admission_transport() {
            Ok(transport) => transport,
            Err(reason) => {
                self.record_invite_issuance_admission_pending(reason);
                self.settle_claimed_invite_envelope::<H::PreAdmissionTransport>(None, envelope);
                return;
            }
        };
        let outcome = self.admit_unsent_invite_recipient(&mut transport, space_id, envelope);
        self.settle_provisional_envelope_after_pre_admission(&mut transport, envelope, &outcome);
    }

    fn admit_unsent_invite_recipient(
        &self,
        transport: &mut crate::CloudSessionFencedSyncTransport<H::PreAdmissionTransport>,
        space_id: &facets_sync::SpaceId,
        envelope: &StoredInviteRelayPackageUpload,
    ) -> super::issuance_admission::InviteIssuanceAdmissionOutcome {
        let invite_id = envelope.invite_id.as_str();
        let stored = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.load_invite_authority_record(invite_id),
            Err(()) => {
                return self.record_invite_issuance_admission_pending(
                    InviteAdmissionRefusal::StoreUnavailable,
                );
            }
        };
        let stored = match stored {
            Ok(Some(stored)) if stored.space_id == *space_id => stored,
            Ok(_) => {
                return self.record_invite_issuance_admission_pending(
                    InviteAdmissionRefusal::InviteInvalid,
                );
            }
            Err(error) => {
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    &error,
                );
                return self.record_invite_issuance_admission_pending(
                    InviteAdmissionRefusal::StoreUnavailable,
                );
            }
        };
        let recipient_account_subject = stored
            .intended_recipient_binding
            .account_subject
            .clone()
            .or_else(|| {
                let claim_handle = stored.intended_recipient_binding.claim_handle.as_deref()?;
                self.resolve_invite_recipient_account_with_transport(&mut *transport, claim_handle)
            });
        let mut issued_record = new_invite_authority_record_from_stored(stored);
        if issued_record
            .intended_recipient_binding
            .account_subject
            .is_none()
        {
            if let Some(account_subject) = recipient_account_subject.as_deref() {
                match facets_store::bind_invite_canonical_payload(
                    &issued_record.invite_id,
                    &issued_record.space_id,
                    issued_record.role,
                    issued_record.accepted_epoch,
                    &issued_record.inviter_binding.participant_id,
                    &issued_record.inviter_binding.device_id,
                    &issued_record.inviter_binding.device_binding_id,
                    &issued_record.inviter_binding.account_subject,
                    Some(account_subject),
                    issued_record
                        .intended_recipient_binding
                        .claim_handle
                        .as_deref(),
                    &issued_record.authority_event_id,
                    &issued_record.actor_binding.participant_id,
                    &issued_record.actor_binding.device_id,
                    &issued_record.actor_binding.device_binding_id,
                    &issued_record.actor_binding.account_subject,
                    issued_record.delegation_authority_event_id.as_deref(),
                    None,
                    None,
                    None,
                    None,
                    None,
                ) {
                    Ok(canonical_payload_hash) => {
                        issued_record.canonical_payload_hash = canonical_payload_hash;
                        issued_record.intended_recipient_binding.account_subject =
                            Some(account_subject.to_string());
                    }
                    Err(error) => {
                        self.diagnostics.record_invite_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        return self.record_invite_issuance_admission_pending(
                            InviteAdmissionRefusal::InviteInvalid,
                        );
                    }
                }
            }
        }
        let Some(pre_admission) =
            super::issuance_admission::IssuedInvitePreAdmission::for_resolved_recipient(
                issued_record,
                recipient_account_subject,
            )
        else {
            return super::issuance_admission::InviteIssuanceAdmissionOutcome::Pending(
                InviteAdmissionRefusal::IssuanceAdmissionPending,
            );
        };
        match self.reserve_recipient_key_package_and_record_pre_admitted_claim(
            transport,
            pre_admission,
            envelope,
        ) {
            Ok(recorded) => self.settle_recorded_pre_admitted_invite_admission(recorded),
            Err(outcome) => outcome,
        }
    }

    pub fn drain_pending_invite_relay_package_uploads_from_configured_relay(
        &self,
    ) -> RuntimeCommandReport {
        if let Err(error) = self.host.ensure_local_store_open() {
            return RuntimeCommandReport::unavailable(self.authority.state(), {
                self.diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                    &error,
                );
                error.diagnostic_class()
            });
        }
        let state = self.authority.state();
        if let Err(error) = self.authority.required_account_binding() {
            return RuntimeCommandReport::unavailable(state, error.diagnostic_class());
        }
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return RuntimeCommandReport::unavailable(state, error.diagnostic_class());
        }
        let configured = match self.host.configured_cloud_relay_config_for_sync_context() {
            Ok(config) => config,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    state,
                    invite_relay_reason_from_cloud_config_error(error).diagnostic_class(),
                );
            }
        };
        let relay = match self.host.invite_relay_client(configured.relay_config) {
            Ok(client) => client,
            Err(error) => {
                self.host.record_runtime_relay_failure(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                    &error,
                );
                return RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                );
            }
        };
        let mut relay = crate::CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(self.cloud_session_authority),
            configured.cloud_session_fence,
            relay,
        );
        let now_unix_ms = match self.host.now_unix_ms() {
            Some(now) => now,
            None => {
                return RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                );
            }
        };
        match self
            .drain_pending_invite_relay_package_uploads_with_transport(&mut relay, now_unix_ms)
        {
            Ok(()) => RuntimeCommandReport::applied(state),
            Err(reason) => RuntimeCommandReport::unavailable(state, reason),
        }
    }

    pub fn drain_pending_invite_relay_package_uploads_with_transport<T>(
        &self,
        relay: &mut T,
        now_unix_ms: u64,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        self.invite_relay_package_upload_worker()
            .and_then(|worker| worker.drain(relay, None, now_unix_ms))
            .map_err(|error| error.diagnostic_class())
    }

    pub(crate) fn settle_claimed_invite_envelope<T>(
        &self,
        relay: Option<&mut T>,
        envelope: &StoredInviteRelayPackageUpload,
    ) where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let Some(now_unix_ms) = self.host.now_unix_ms() else {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                ),
            );
            return;
        };
        let settled = self
            .invite_relay_package_upload_worker()
            .and_then(|worker| match relay {
                Some(relay) => worker
                    .settle_invite_relay_package_upload(relay, envelope, now_unix_ms)
                    .map(drop),
                None => worker
                    .settle_unsent_invite_relay_package_upload(
                        envelope,
                        AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                        Class::RELAY_UNAVAILABLE.as_str(),
                        None,
                        now_unix_ms,
                    )
                    .map_err(InviteRelayPackageUploadDrainError::from),
            });
        if let Err(error) = settled {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    error.diagnostic_class(),
                ),
            );
        }
    }

    pub(crate) fn invite_relay_package_upload_worker(
        &self,
    ) -> Result<InviteRelayPackageUploadWorker, InviteRelayPackageUploadDrainError> {
        self.host.ensure_local_store_open().map_err(|error| {
            InviteRelayPackageUploadDrainError::Local({
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                    Class::INVITE_UPLOAD_WORKER_BUILD_LOCAL_STORE_NOT_OPEN_1,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                    true,
                );
                InviteRelayPackageUploadLocalFailure::LocalStoreNotOpen
            })
        })?;
        let envelope_owners = match self
            .host
            .with_host_local_root(crate::InviteEnvelopeOwnerKeyring::from_local_root)
        {
            Ok(key) => key,
            Err(unavailable) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                        crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                        unavailable.reason.diagnostic_class(),
                    ),
                );
                return Err(InviteRelayPackageUploadDrainError::Local({
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                        Class::INVITE_UPLOAD_WORKER_BUILD_LOCAL_STORE_NOT_OPEN_2,
                        unavailable.reason.diagnostic_class(),
                        true,
                    );
                    InviteRelayPackageUploadLocalFailure::LocalStoreNotOpen
                }));
            }
        };
        Ok(InviteRelayPackageUploadWorker {
            store: Arc::clone(self.store),
            envelope_owners,
            verifier: self.host.invite_recipient_identity_verifier(),
            open_seat_label: self.host.delivered_invite_open_seat_label(),
            inviter_push_wake: self.host.inviter_push_wake(),
            diagnostics: Arc::clone(self.diagnostics),
        })
    }

    pub fn invite_relay_package_upload_worker_for_sync_progress(
        &self,
    ) -> Result<
        InviteRelayPackageUploadWorker,
        facets_runtime_foundation::SyncProgressExecutorHandoff,
    > {
        self.invite_relay_package_upload_worker().map_err(|error| {
            let outcome = error.into_invite_relay_package_upload_sync_progress_outcome(
                crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                crate::RuntimeDiagnosticErrorClass::INVITE_RELAY_PACKAGE_UPLOAD_FAILED_CLOSED,
                false,
            );
            if let Some(cause) = outcome.cause {
                self.diagnostics.record_runtime_operation_error(cause);
            }
            outcome.handoff
        })
    }
}

impl InviteRelayPackageUploadWorker {
    fn wake_inviter(&self, invite_id: &str) {
        let material = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
            .and_then(|mut store| store.load_delivered_invite_relay_material(invite_id));
        let address = material.map(|material| {
            material.and_then(|material| {
                facets_crypto::parse_delivered_invite_envelope_package(&material.package_bytes)
                    .map_or_else(
                        |refused| {
                            self.diagnostics.record_runtime_local_failure(
                                "invite-claim-upload",
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                facets_runtime_foundation::runtime_delivered_invite_material_error_class(
                                    &refused,
                                ),
                                false,
                            );
                            None
                        },
                        |package| package.inviter_wake_address,
                    )
            })
        });
        match address {
            Ok(Some(address)) => (self.inviter_push_wake)(address),
            Ok(None) => {}
            Err(error) => self.diagnostics.record_store_error_causes(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                &error,
            ),
        }
    }

    pub fn drain<T>(
        &self,
        relay: &mut T,
        space_id: Option<&facets_sync::SpaceId>,
        now_unix_ms: u64,
    ) -> Result<(), InviteRelayPackageUploadDrainError>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let target = space_id.map_or(
            InviteRelayPackageUploadDrainTarget::All,
            InviteRelayPackageUploadDrainTarget::Space,
        );
        self.drain_limit(relay, target, now_unix_ms, 8).map(|_| ())
    }

    pub(crate) fn drain_one_invite_relay_package_upload_without_active_space_grant_for_sync_progress<
        T,
    >(
        &self,
        relay: &mut T,
        now_unix_ms: u64,
    ) -> InviteRelayPackageUploadSyncProgressOutcome
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        self.drain_one_for_sync_progress(
            relay,
            InviteRelayPackageUploadDrainTarget::WithoutActiveSpaceGrant,
            now_unix_ms,
            crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
            crate::RuntimeDiagnosticErrorClass::INVITE_RELAY_PACKAGE_UPLOAD_WITHOUT_ACTIVE_WORKSPACE_GRANT_FAILED_CLOSED,
        )
    }

    fn drain_one_for_sync_progress<T>(
        &self,
        relay: &mut T,
        target: InviteRelayPackageUploadDrainTarget<'_>,
        now_unix_ms: u64,
        refusal_stage: crate::RuntimeDiagnosticStage,
        refusal_error_class: crate::RuntimeDiagnosticErrorClass,
    ) -> InviteRelayPackageUploadSyncProgressOutcome
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        match self.drain_limit(relay, target, now_unix_ms, 1) {
            Ok(attempted) => InviteRelayPackageUploadSyncProgressOutcome {
                attempted: attempted > 0,
                handoff:
                    facets_runtime_foundation::SyncProgressExecutorHandoff::ReclassifyDurableState,
                cause: None,
                cloud_session_expired: false,
            },
            Err(error) => error.into_invite_relay_package_upload_sync_progress_outcome(
                refusal_stage,
                refusal_error_class,
                true,
            ),
        }
    }

    pub fn drain_one_scoped_invite_relay_package_upload_for_sync_progress<T>(
        &self,
        relay: &mut T,
        space_id: &facets_sync::SpaceId,
        now_unix_ms: u64,
    ) -> InviteRelayPackageUploadSyncProgressOutcome
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        self.drain_one_for_sync_progress(
            relay,
            InviteRelayPackageUploadDrainTarget::Space(space_id),
            now_unix_ms,
            crate::RuntimeDiagnosticStage::MEMBERSHIP_DECISION,
            crate::RuntimeDiagnosticErrorClass::INVITE_RELAY_PACKAGE_UPLOAD_FAILED_CLOSED,
        )
    }

    fn drain_limit<T>(
        &self,
        relay: &mut T,
        target: InviteRelayPackageUploadDrainTarget<'_>,
        now_unix_ms: u64,
        max_uploads: usize,
    ) -> Result<usize, InviteRelayPackageUploadDrainError>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let mut attempted = 0usize;
        for _ in 0..max_uploads {
            let upload = {
                let mut store = self.store.main_store_handle_lock().map_err(|error| {
                    self.diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                    {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                            Class::INVITE_UPLOAD_DRAIN_CLAIM_STORE_UNAVAILABLE_1,
                            error.diagnostic_class(),
                            true,
                        );
                        InviteRelayPackageUploadLocalFailure::StoreUnavailable
                    }
                })?;
                match target {
                    InviteRelayPackageUploadDrainTarget::All => store
                        .claim_next_invite_relay_package_upload(now_unix_ms)
                        .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_3,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })?,
                    InviteRelayPackageUploadDrainTarget::Space(space_id) => store
                        .claim_next_invite_relay_package_upload_for_space(
                            &(space_id).clone(),
                            now_unix_ms,
                        )
                        .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_2,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })?,
                    InviteRelayPackageUploadDrainTarget::WithoutActiveSpaceGrant => store
                        .claim_next_invite_relay_package_upload_without_active_space_grant(
                            now_unix_ms,
                        )
                        .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_DRAIN_CLAIM_STORE_WRITE_1,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })?,
                }
            };
            let Some(upload) = upload else {
                break;
            };
            attempted = attempted.saturating_add(1);
            if self.invite_envelope_waits_for_initial_scope_control(&upload)? {
                self.record_runtime_local_failure(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::PACKAGE_SUBMIT,
                    crate::RuntimeDiagnosticErrorClass::RELAY_SCOPE_BOOTSTRAP_PENDING,
                    true,
                );
                self.settle_unsent_invite_relay_package_upload(
                    &upload,
                    AttemptReport::Waiting(Wait::Process(
                        ProcessWait::OwnMembershipChangeUnfinished,
                    )),
                    "relay-scope-bootstrap-pending",
                    None,
                    now_unix_ms,
                )?;
                continue;
            }
            if self.settle_invite_relay_package_upload(relay, &upload, now_unix_ms)?
                == InviteRelayUploadDrainStep::Stop
            {
                break;
            }
        }
        Ok(attempted)
    }

    pub(super) fn hold_pre_admitted_invite_envelope<T>(
        &self,
        relay: &mut T,
        envelope: &StoredInviteRelayPackageUpload,
        recipient: PreAdmittedRecipient<'_>,
    ) -> bool
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        match self.submit_invite_relay_package_upload(relay, envelope, Some(recipient)) {
            Ok(outcome) => matches!(outcome, InviteRelaySubmitOutcome::Held),
            Err(error) => {
                self.record_runtime_relay_failure(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::PACKAGE_SUBMIT,
                    &error,
                );
                false
            }
        }
    }

    fn settle_invite_relay_package_upload<T>(
        &self,
        relay: &mut T,
        upload: &StoredInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<InviteRelayUploadDrainStep, InviteRelayPackageUploadDrainError>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let upload_result = self.submit_invite_relay_package_upload(relay, upload, None);
        match upload_result {
            Ok(InviteRelaySubmitOutcome::Held) => Ok(InviteRelayUploadDrainStep::Next),
            Ok(InviteRelaySubmitOutcome::Accepted(relay_claim_package_id)) => {
                self.record_runtime_stage(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::PACKAGE_SUBMIT,
                    "applied",
                );
                self.mark_invite_relay_package_upload_accepted(
                    upload,
                    relay_claim_package_id,
                    now_unix_ms,
                )?;
                if upload.package_kind == InviteRelayPackageUploadKind::Claim {
                    self.consume_relay_invite_envelope_after_claim_upload(
                        relay,
                        &upload.invite_id,
                    )?;
                }
                Ok(InviteRelayUploadDrainStep::Next)
            }
            Ok(InviteRelaySubmitOutcome::Unsent {
                report,
                error_class,
                diagnostic_class,
            }) => {
                self.record_runtime_local_failure(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::PACKAGE_SUBMIT,
                    diagnostic_class,
                    !matches!(report, AttemptReport::ReasonGone(_)),
                );
                self.settle_unsent_invite_relay_package_upload(
                    upload,
                    report,
                    error_class.as_str(),
                    None,
                    now_unix_ms,
                )?;
                Ok(InviteRelayUploadDrainStep::Next)
            }
            Err(error) => {
                self.record_runtime_relay_failure(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::PACKAGE_SUBMIT,
                    &error,
                );
                let failure = facets_sync::classify_relay_client_error(&error);
                let (facets_sync::RelayFailureClass::Retryable(error_class)
                | facets_sync::RelayFailureClass::Refused(error_class)
                | facets_sync::RelayFailureClass::RequestInvalid(error_class)) = &failure;
                let report = facets_sync::attempt_report_for_relay_failure(&failure);
                let refused = matches!(
                    report,
                    AttemptReport::RelayRefused | AttemptReport::RelayRefusedScope
                );
                let ended =
                    refused && self.invite_relay_package_upload_has_expired(upload, now_unix_ms)?;
                let (report, error_class) = if ended {
                    (
                        AttemptReport::ReasonGone(GoneReason::InviteNoLongerOwed),
                        Class::INVITE_EXPIRED.as_str(),
                    )
                } else {
                    (report, error_class.as_str())
                };
                self.settle_unsent_invite_relay_package_upload(
                    upload,
                    report,
                    error_class,
                    error
                        .relay_error()
                        .and_then(|response| response.retry_after_ms),
                    now_unix_ms,
                )?;
                if error.is_session_expired()
                    || error
                        .relay_error()
                        .is_some_and(|response| response.awaits_account())
                {
                    return Err(InviteRelayPackageUploadDrainError::Relay(error));
                }
                Ok(if report == AttemptReport::RelayUnreachable {
                    InviteRelayUploadDrainStep::Stop
                } else {
                    InviteRelayUploadDrainStep::Next
                })
            }
        }
    }

    fn settle_unsent_invite_relay_package_upload(
        &self,
        upload: &StoredInviteRelayPackageUpload,
        report: AttemptReport,
        error_class: &str,
        relay_retry_after_ms: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<(), InviteRelayPackageUploadLocalFailure> {
        let Some(settlement) = facets_sync::settle_attempt_after_relay_delay(
            report,
            upload.attempt_count,
            now_unix_ms,
            relay_retry_after_ms,
        ) else {
            return self.mark_invite_relay_package_upload_accepted(upload, None, now_unix_ms);
        };
        let next_retry_unix_ms = settlement.next_attempt_unix_ms;
        match settlement.verdict {
            RowVerdict::ReasonGone(_) | RowVerdict::Refuse(_) => self
                .mark_invite_relay_package_upload_terminal(
                    &upload.upload_id,
                    error_class,
                    now_unix_ms,
                ),
            RowVerdict::Wait(Wait::Data(DataWait::InviteeAnswer)) => self
                .mark_invite_relay_package_upload_awaiting_recipient(
                    upload,
                    next_retry_unix_ms.unwrap_or(now_unix_ms),
                    now_unix_ms,
                ),
            RowVerdict::Retry(_) | RowVerdict::Wait(_) => self
                .mark_invite_relay_package_upload_retryable(
                    upload,
                    error_class,
                    next_retry_unix_ms,
                    now_unix_ms,
                ),
        }
    }

    fn pre_admitted_invite_admission_settled(
        &self,
        invite_id: &str,
    ) -> Result<Option<bool>, StoreError> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(&self.diagnostics)?;
        let Some(invite) = store
            .load_invite_authority_record(invite_id)?
            .filter(|invite| invite.invite_state == InviteState::PreAdmitted)
        else {
            return Ok(None);
        };
        crate::invites::claimed_invite_already_applied(store.as_mut(), &invite).map(Some)
    }

    fn invite_envelope_waits_for_initial_scope_control(
        &self,
        upload: &StoredInviteRelayPackageUpload,
    ) -> Result<bool, InviteRelayPackageUploadLocalFailure> {
        if upload.package_kind != InviteRelayPackageUploadKind::Envelope {
            return Ok(false);
        }
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                    Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_UNAVAILABLE_1,
                    error.diagnostic_class(),
                    true,
                );
                InviteRelayPackageUploadLocalFailure::StoreUnavailable
            }
        })?;
        let invite = store
            .load_invite_authority_record(&upload.invite_id)
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_3,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })?
            .ok_or_else(|| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_INVITE_INVALID_1,Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_INVITE_INVALID_1,false); InviteRelayPackageUploadLocalFailure::InviteInvalid })?;
        let authority = store
            .load_space_authority_record(&invite.space_id)
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_2,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })?
            .ok_or_else(|| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_SPACE_AUTHORITY_REQUIRED_1,Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_MISSING_SPACE_AUTHORITY_REQUIRED_1,false); InviteRelayPackageUploadLocalFailure::SpaceAuthorityRequired })?;
        let stream = store
            .load_sync_outbox_stream_state(&authority.sync_scope_id, &authority.sync_stream_id)
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_WAIT_INITIAL_CONTROL_STORE_WRITE_1,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })?;
        Ok(stream
            .first_control_status
            .is_some_and(|status| status != SyncOutboxStatus::Acknowledged))
    }

    fn refuse_sealing_the_invite_capsule_for_upload(
        &self,
        invite_id: &str,
        recipient_claim_handle: &str,
        verified: &facets_crypto::VerifiedIdentityAssertion,
    ) -> Result<(), InviteSealRefusal> {
        let Ok(mut store) = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                Class::INVITE_UPLOAD_SEAL_AUTHORITY_MAIN_STORE_READ_1,
                error.diagnostic_class(),
                true,
            );
            error
        }) else {
            return Err(InviteSealRefusal::LocalStoreAccess(
                crate::RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }),
            ));
        };
        let invite = store
            .load_invite_authority_record(invite_id)
            .map_err(|error| {
                InviteSealRefusal::LocalStoreAccess(crate::RuntimeStoreAccessError::Store(error))
            })?
            .ok_or(InviteSealRefusal::ServedIdentityRejected(
                InviteAdmissionRefusal::InviteInvalid,
            ))?;
        let inviter_account_subject = invite.inviter_binding.account_subject.clone();
        let intended_recipient_account_subject =
            invite.intended_recipient_binding.account_subject.clone();
        refuse_sealing_the_invite_capsule_to_a_distrusted_identity(
            self.verifier.as_ref(),
            store.as_mut(),
            &inviter_account_subject,
            intended_recipient_account_subject.as_deref(),
            recipient_claim_handle,
            verified,
            self.diagnostics.as_ref(),
        )
    }

    fn seal_and_upload_invite_envelope<T>(
        &self,
        relay: &mut T,
        upload: &StoredInviteRelayPackageUpload,
        recipient_claim_handle: &str,
        verified: &facets_crypto::VerifiedIdentityAssertion,
        recipient_assertion_sha256: String,
        delivery_state: InviteEnvelopeDeliveryState,
    ) -> Result<(), facets_sync::RelayClientError>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        let capsule = facets_crypto::seal_invite_capsule(facets_crypto::SealInviteCapsuleRequest {
            routing: facets_crypto::InviteCapsuleRouting {
                envelope_id: upload.invite_id.clone(),
                recipient_account_id: verified.facets_account_id.clone(),
                recipient_claim_handle: recipient_claim_handle.to_string(),
                recipient_authority_generation: verified.authority_generation,
            },
            recipient_invite_inbox_public_key: verified.invite_inbox_public_key.clone(),
            plaintext_package_bytes: upload.package_bytes.clone(),
        })
        .map_err(|error| {
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_8,
                Class::invite_upload_capsule_crypto_diagnostic_class(&error),
                false,
            );
            facets_sync::RelayClientError::Protocol("invite-capsule-seal-failed")
        })?;
        relay
            .upload_invite_envelope_package(crate::InviteRelayEnvelopePackageUpload {
                envelope_id: upload.invite_id.clone(),
                owner: self.envelope_owners.owner_secret(&upload.invite_id),
                recipient_claim_handle: recipient_claim_handle.to_string(),
                package_bytes: capsule,
                delivery_state,
                recipient_facets_account_id: Some(verified.facets_account_id.clone()),
                recipient_authority_generation: Some(verified.authority_generation),
                recipient_assertion_sha256: Some(recipient_assertion_sha256),
            })
            .map(|_| ())
    }

    fn submit_invite_relay_package_upload<T>(
        &self,
        relay: &mut T,
        upload: &StoredInviteRelayPackageUpload,
        recipient: Option<PreAdmittedRecipient<'_>>,
    ) -> Result<InviteRelaySubmitOutcome, facets_sync::RelayClientError>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        match upload.package_kind {
            InviteRelayPackageUploadKind::Envelope
            | InviteRelayPackageUploadKind::AdmissionRejection => {
                let Some(recipient_claim_handle) = upload.recipient_claim_handle.clone() else {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                        Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_1,
                        Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_1,
                        false,
                    );
                    return Ok(InviteRelaySubmitOutcome::gone(
                        GoneReason::CannotBeAuthored,
                        Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_1,
                    ));
                };
                let withdrawal =
                    upload.package_kind == InviteRelayPackageUploadKind::AdmissionRejection;
                let owner = self.envelope_owners.owner_secret(&upload.invite_id);
                if !withdrawal {
                    match self.pre_admitted_invite_admission_settled(&upload.invite_id) {
                        Ok(Some(true)) => {
                            relay.wake_invite_envelope_recipient(&owner, &upload.invite_id)?;
                            return Ok(InviteRelaySubmitOutcome::Accepted(None));
                        }
                        Ok(Some(false)) => {
                            return Ok(InviteRelaySubmitOutcome::unsent(
                                AttemptReport::Waiting(Wait::Process(
                                    ProcessWait::OwnMembershipChangeUnfinished,
                                )),
                                super::InviteAdmissionRefusal::IssuanceAdmissionPending
                                    .diagnostic_class(),
                            ));
                        }
                        Ok(None) => {}
                        Err(error) => {
                            return Ok(InviteRelaySubmitOutcome::local_store_retry(&error));
                        }
                    }
                    if let Some(recipient) = recipient {
                        self.seal_and_upload_invite_envelope(
                            relay,
                            upload,
                            &recipient_claim_handle,
                            recipient.verified,
                            facets_crypto::identity_assertion_sha256_hex(recipient.assertion_bytes),
                            InviteEnvelopeDeliveryState::PreAdmitted,
                        )?;
                        return Ok(InviteRelaySubmitOutcome::Held);
                    }
                    relay.upload_invite_envelope_package(
                        crate::InviteRelayEnvelopePackageUpload {
                            envelope_id: upload.invite_id.clone(),
                            owner: owner.clone(),
                            recipient_claim_handle: recipient_claim_handle.clone(),
                            package_bytes: Vec::new(),
                            delivery_state: InviteEnvelopeDeliveryState::AwaitingRecipientKey,
                            recipient_facets_account_id: None,
                            recipient_authority_generation: None,
                            recipient_assertion_sha256: None,
                        },
                    )?;
                }
                let Some(identity) = relay.invite_recipient_identity_for_envelope(
                    &owner,
                    &upload.invite_id,
                    &recipient_claim_handle,
                )?
                else {
                    if !withdrawal {
                        return Ok(InviteRelaySubmitOutcome::unsent(
                            AttemptReport::Waiting(Wait::Data(DataWait::InviteeAnswer)),
                            Class::INVITE_RECIPIENT_KEY_PENDING,
                        ));
                    }
                    relay.upload_invite_envelope_package(
                        crate::InviteRelayEnvelopePackageUpload {
                            envelope_id: upload.invite_id.clone(),
                            owner,
                            recipient_claim_handle,
                            package_bytes: Vec::new(),
                            delivery_state: InviteEnvelopeDeliveryState::AdmissionRejected,
                            recipient_facets_account_id: None,
                            recipient_authority_generation: None,
                            recipient_assertion_sha256: None,
                        },
                    )?;
                    return Ok(InviteRelaySubmitOutcome::Accepted(None));
                };
                let publication = RuntimePublishedIdentityAssertion {
                    facets_account_id: identity.facets_account_id.clone(),
                    assertion_bytes: identity.assertion_bytes,
                    assertion_sha256: identity.assertion_sha256.clone(),
                    clerk_key_history_entry_id: identity.clerk_key_history_entry_id,
                    clerk_issuer_url: identity.clerk_issuer_url,
                    clerk_jwks_snapshot_bytes: identity.clerk_jwks_snapshot_bytes,
                    published_at_unix_ms: identity.published_at_unix_ms,
                };
                let assertion_sha256 =
                    facets_crypto::identity_assertion_sha256_hex(&publication.assertion_bytes);
                if assertion_sha256 != publication.assertion_sha256 {
                    return Err({
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_2,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_2,
                            false,
                        );
                        facets_sync::RelayClientError::Protocol("invite-recipient-identity-invalid")
                    });
                }
                let local_verification = self
                    .verifier
                    .verify_countersigned_identity_assertion_for_runtime_without_diagnostic(
                        &publication.assertion_bytes,
                    )
                    .map_err(|error| {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::INVITE_UPLOAD_LOCAL_IDENTITY_VERIFY_FAILED,
                            Class::invite_upload_archived_identity_diagnostic_class(&error),
                            false,
                        );
                        error
                    });
                let verified = match local_verification {
                    Ok(verified) => verified,
                    Err(facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Verification(reason))
                        if matches!(reason.public_error(), facets_crypto::IdentityAssertionVerificationError::VerifiedEmailUnavailable) => {
                        let (error_class, retryable) =
                            facets_runtime_foundation::runtime_foundation::identity_verification_contracts::identity_assertion_verification_diagnostic(
                                &facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Verification(
                                    reason,
                                ),
                            );
                        self.record_runtime_local_failure(
                            "invite-relay-upload",
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            error_class,
                            retryable,
                        );
                        let (public_error_class, _) =
                            facets_runtime_foundation::runtime_foundation::identity_verification_contracts::identity_assertion_verification_diagnostic(
                                &facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Verification(reason.public_error()),
                            );
                        return Ok({
                            self.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                Class::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_1,
                                error_class,
                                true,
                            );
                            InviteRelaySubmitOutcome::Unsent {
                                report: AttemptReport::NotPrepared(RetryReason::LocalPreparation),
                                error_class: public_error_class,
                                diagnostic_class: error_class,
                            }
                        });
                    }
                    Err(local_error) => {
                        let trusted_jwks =
                            relay.fetch_trusted_clerk_jwks(&publication.clerk_issuer_url, self.diagnostics.as_ref())?;
                        let captured_at_unix_ms = u64::try_from(publication.published_at_unix_ms)
                            .map_err(|error| {
                            { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_3,Class::invite_upload_numeric_range_diagnostic_class(error,Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_3),false); facets_sync::RelayClientError::Protocol("invite-recipient-identity-timestamp-invalid") }
                        })?;
                        match self.verifier.verify_and_archive_identity_assertion_from_clerk(
                            &publication.assertion_bytes,
                            &publication.clerk_issuer_url,
                            &publication.clerk_key_history_entry_id,
                            &publication.clerk_jwks_snapshot_bytes,
                            &trusted_jwks,
                            captured_at_unix_ms,
                        ) {
                            Ok(verified) => verified,
                            Err(error) => {
                                let (error_class, retryable) = facets_runtime_foundation::runtime_foundation::identity_verification_contracts::identity_assertion_verification_diagnostic(&local_error);
                                self.record_runtime_local_failure(
                                    "invite-relay-upload",
                                    crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                    error_class,
                                    retryable,
                                );
                                let (error_class, retryable) = facets_runtime_foundation::runtime_foundation::identity_verification_contracts::clerk_jwks_trust_diagnostic(&error);
                                self.record_runtime_local_failure(
                                    "invite-relay-upload",
                                    crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                    error_class,
                                    retryable,
                                );
                                if retryable {
                                    return Ok({ self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_2,error_class,true); InviteRelaySubmitOutcome::local_retry(error_class) });
                                }
                                return Err({ self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_4,error_class,false); facets_sync::RelayClientError::Protocol("invite-recipient-identity-invalid") });
                            }
                        }
                    }
                };
                if !verified_identity_binds_envelope_recipient(
                    &verified,
                    &publication.facets_account_id,
                    &recipient_claim_handle,
                    self.diagnostics.as_ref(),
                    Class::INVITE_UPLOAD_SUBMIT_RECIPIENT_BINDING,
                ) {
                    return Err({
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_5,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_5,
                            false,
                        );
                        facets_sync::RelayClientError::Protocol("invite-recipient-identity-invalid")
                    });
                }
                match self.refuse_sealing_the_invite_capsule_for_upload(
                    &upload.invite_id,
                    &recipient_claim_handle,
                    &verified,
                ) {
                    Ok(()) => {}
                    Err(InviteSealRefusal::LocalStoreAccess(error))
                        if error.diagnostic_retryable() =>
                    {
                        return Ok({
                            self.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                Class::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_3,
                                {
                                    self.diagnostics.record_store_access_error_causes(
                                        crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                        &error,
                                    );
                                    error.diagnostic_class()
                                },
                                true,
                            );
                            InviteRelaySubmitOutcome::local_retry({
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                    &error,
                                );
                                error.diagnostic_class()
                            })
                        });
                    }
                    Err(InviteSealRefusal::PinEvidenceUnverifiable(reason)) => {
                        return Ok({
                            self.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                Class::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_4,
                                reason.diagnostic_class(),
                                true,
                            );
                            InviteRelaySubmitOutcome::local_retry(reason.diagnostic_class())
                        });
                    }
                    Err(InviteSealRefusal::LocalStoreAccess(error)) => {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_6,
                            {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                    &error,
                                );
                                error.diagnostic_class()
                            },
                            false,
                        );
                        return Ok(InviteRelaySubmitOutcome::unsent(
                            AttemptReport::NotPrepared(RetryReason::LocalStoreFailure),
                            error.diagnostic_class(),
                        ));
                    }
                    Err(InviteSealRefusal::ServedIdentityRejected(
                        InviteAdmissionRefusal::InviteInvalid,
                    )) => {
                        return Ok(InviteRelaySubmitOutcome::gone(
                            GoneReason::InviteNoLongerOwed,
                            InviteAdmissionRefusal::InviteInvalid.diagnostic_class(),
                        ));
                    }
                    Err(InviteSealRefusal::ServedIdentityRejected(reason)) => {
                        return Err({
                            self.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_7,
                                reason.diagnostic_class(),
                                false,
                            );
                            facets_sync::RelayClientError::Protocol(reason.as_str())
                        });
                    }
                }
                match self.seal_and_upload_invite_envelope(
                    relay,
                    upload,
                    &recipient_claim_handle,
                    &verified,
                    publication.assertion_sha256.clone(),
                    if withdrawal {
                        InviteEnvelopeDeliveryState::AdmissionRejected
                    } else {
                        InviteEnvelopeDeliveryState::SealedReady
                    },
                ) {
                    Ok(()) => Ok(InviteRelaySubmitOutcome::Accepted(None)),
                    Err(error) if error.is_scope_denied() => {
                        let recipient_assertion_renewed = relay
                            .invite_recipient_identity_for_envelope(
                                &owner,
                                &upload.invite_id,
                                &recipient_claim_handle,
                            )?
                            .is_some_and(|current| {
                                current.facets_account_id == verified.facets_account_id
                                    && current.assertion_sha256 != publication.assertion_sha256
                            });
                        if recipient_assertion_renewed {
                            Ok({
                                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_5,crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_ASSERTION_RENEWED,true);
                                InviteRelaySubmitOutcome::local_retry(
                                crate::RuntimeDiagnosticErrorClass::INVITE_RECIPIENT_ASSERTION_RENEWED,
                            )
                            })
                        } else {
                            Err(error)
                        }
                    }
                    Err(error) => Err(error),
                }
            }
            InviteRelayPackageUploadKind::Claim => {
                let accepted =
                    match relay.upload_invite_claim_package(crate::InviteRelayClaimPackageUpload {
                        envelope_id: upload.invite_id.clone(),
                        package_bytes: upload.package_bytes.clone(),
                    }) {
                        Ok(accepted) => accepted,
                        Err(error)
                            if error.relay_error().map(|response| response.code)
                                == Some(facets_sync::RelayErrorCode::Conflict) =>
                        {
                            self.record_runtime_relay_failure(
                                "invite-claim-upload",
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                &error,
                            );
                            return Ok(InviteRelaySubmitOutcome::gone(
                                GoneReason::InviteNoLongerOwed,
                                Class::INVITE_CLAIM_ANSWERED_ON_ANOTHER_DEVICE,
                            ));
                        }
                        Err(error) => return Err(error),
                    };
                self.wake_inviter(&upload.invite_id);
                u64::try_from(accepted.relay_claim_package_id)
                    .map(|id| InviteRelaySubmitOutcome::Accepted(Some(id)))
                    .map_err(|error| {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_9,
                            Class::invite_upload_numeric_range_diagnostic_class(
                                error,
                                Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_9,
                            ),
                            false,
                        );
                        facets_sync::RelayClientError::Protocol(
                            "invite-relay-claim-package-id-invalid",
                        )
                    })
            }
            InviteRelayPackageUploadKind::OpenInviteSeatRelease => {
                let invite = match self.store.main_store_handle_lock().map_err(|error| {
                    self.diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                        Class::INVITE_UPLOAD_SUBMIT_MAIN_STORE_READ_1,
                        error.diagnostic_class(),
                        true,
                    );
                }) {
                    Ok(mut store) => store.load_invite_authority_record(&upload.invite_id),
                    Err(()) => Err(StoreError::StoreUnavailable {
                        cause: facets_store::StoreUnavailableCause::Direct,
                        prior_cause: None,
                    }),
                };
                let space_id = match invite {
                    Ok(Some(invite)) => invite.space_id,
                    Ok(None) => {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_10,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_10,
                            false,
                        );
                        return Ok(InviteRelaySubmitOutcome::gone(
                            GoneReason::InviteNoLongerOwed,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_10,
                        ));
                    }
                    Err(error) => {
                        return Ok({
                            self.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                Class::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_6,
                                {
                                    self.diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                        &error,
                                    );
                                    crate::runtime_sync_store_error_class(&error)
                                },
                                true,
                            );
                            InviteRelaySubmitOutcome::local_store_retry(&error)
                        });
                    }
                };
                let Ok(invite_label) =
                    (self.open_seat_label)(&upload.package_bytes, self.diagnostics.as_ref())
                else {
                    self.diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                        Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_11,
                        Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_11,
                        false,
                    );
                    return Ok(InviteRelaySubmitOutcome::gone(
                        GoneReason::CannotBeAuthored,
                        Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_11,
                    ));
                };
                relay.release_open_invite_seat(&space_id, &invite_label)?;
                Ok(InviteRelaySubmitOutcome::Accepted(None))
            }
            InviteRelayPackageUploadKind::DeviceAdmissionRequest => {
                let request = match self
                    .store
                    .main_store_handle_lock_or_record_unavailable(&self.diagnostics)
                    .and_then(|mut store| {
                        store.load_device_admission_request_record(&upload.invite_id)
                    }) {
                    Ok(Some(request)) => request,
                    Ok(None) => {
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_12,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_12,
                            false,
                        );
                        return Ok(InviteRelaySubmitOutcome::gone(
                            GoneReason::CannotBeAuthored,
                            Class::INVITE_UPLOAD_SUBMIT_PROTOCOL_12,
                        ));
                    }
                    Err(error) => {
                        return Ok({
                            self.diagnostics.record_runtime_local_cause(
                                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                Class::INVITE_UPLOAD_SUBMIT_LOCAL_RETRY_7,
                                {
                                    self.diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                                        &error,
                                    );
                                    crate::runtime_sync_store_error_class(&error)
                                },
                                true,
                            );
                            InviteRelaySubmitOutcome::local_store_retry(&error)
                        });
                    }
                };
                relay.upload_device_admission_request_package(
                    &request.space_id,
                    &request.new_device_id,
                    crate::DeviceAdmissionRequestRelayPackageUpload {
                        request_id: upload.invite_id.clone(),
                        package_bytes: upload.package_bytes.clone(),
                    },
                )?;
                Ok(InviteRelaySubmitOutcome::Accepted(None))
            }
        }
    }

    fn mark_invite_relay_package_upload_accepted(
        &self,
        upload: &StoredInviteRelayPackageUpload,
        relay_claim_package_id: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<(), InviteRelayPackageUploadLocalFailure> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_ACCEPTED_STORE_UNAVAILABLE_1,error.diagnostic_class(),true); InviteRelayPackageUploadLocalFailure::StoreUnavailable }
            })?
            .mark_invite_relay_package_upload_accepted(
                &upload.upload_id,
                relay_claim_package_id,
                now_unix_ms,
            )
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_ACCEPTED_STORE_WRITE_1,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })
    }

    fn mark_invite_relay_package_upload_retryable(
        &self,
        upload: &StoredInviteRelayPackageUpload,
        error_class: &str,
        next_retry_unix_ms: Option<u64>,
        now_unix_ms: u64,
    ) -> Result<(), InviteRelayPackageUploadLocalFailure> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_RETRYABLE_STORE_UNAVAILABLE_1,error.diagnostic_class(),true); InviteRelayPackageUploadLocalFailure::StoreUnavailable }
            })?
            .mark_invite_relay_package_upload_retryable_failure(
                &upload.upload_id,
                InviteRelayPackageUploadFailure {
                    error_class: error_class.to_string(),
                    next_retry_unix_ms,
                },
                now_unix_ms,
            )
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_RETRYABLE_STORE_WRITE_1,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })
    }

    fn mark_invite_relay_package_upload_awaiting_recipient(
        &self,
        upload: &StoredInviteRelayPackageUpload,
        next_retry_unix_ms: u64,
        now_unix_ms: u64,
    ) -> Result<(), InviteRelayPackageUploadLocalFailure> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_AWAITING_RECIPIENT_STORE_UNAVAILABLE_1,error.diagnostic_class(),true); InviteRelayPackageUploadLocalFailure::StoreUnavailable }
            })?
            .mark_invite_relay_package_upload_awaiting_recipient(
                &upload.upload_id,
                next_retry_unix_ms,
                now_unix_ms,
            )
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_AWAITING_RECIPIENT_STORE_WRITE_1,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })
    }

    fn invite_relay_package_upload_has_expired(
        &self,
        upload: &StoredInviteRelayPackageUpload,
        now_unix_ms: u64,
    ) -> Result<bool, InviteRelayPackageUploadLocalFailure> {
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
            self.diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                Class::INVITE_UPLOAD_EXPIRY_STORE_UNAVAILABLE_1,
                error.diagnostic_class(),
                true,
            );
            InviteRelayPackageUploadLocalFailure::StoreUnavailable
        })?;
        let expires_at_unix_ms = match upload.package_kind {
            InviteRelayPackageUploadKind::DeviceAdmissionRequest => store
                .load_device_admission_request_record(&upload.invite_id)
                .map(|request| request.map(|request| request.expires_at_unix_ms)),
            InviteRelayPackageUploadKind::Envelope
            | InviteRelayPackageUploadKind::Claim
            | InviteRelayPackageUploadKind::AdmissionRejection
            | InviteRelayPackageUploadKind::OpenInviteSeatRelease => store
                .load_invite_authority_record(&upload.invite_id)
                .map(|invite| invite.map(|invite| invite.expires_at_unix_ms)),
        }
        .map_err(|error| {
            self.diagnostics
                .record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                    Class::INVITE_UPLOAD_EXPIRY_STORE_READ_1,
                    {
                        self.diagnostics
                            .record_store_error_causes(
                                crate::RuntimeDiagnosticStage::UPLOAD_INTENT,
                                &error,
                            );
                        facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error)
                    },
                    true,
                );
            InviteRelayPackageUploadLocalFailure::StoreUnavailable
        })?;
        Ok(expires_at_unix_ms.is_none_or(|expires_at_unix_ms| expires_at_unix_ms <= now_unix_ms))
    }

    fn mark_invite_relay_package_upload_terminal(
        &self,
        upload_id: &str,
        error_class: &str,
        now_unix_ms: u64,
    ) -> Result<(), InviteRelayPackageUploadLocalFailure> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_TERMINAL_STORE_UNAVAILABLE_1,error.diagnostic_class(),true); InviteRelayPackageUploadLocalFailure::StoreUnavailable }
            })?
            .mark_invite_relay_package_upload_terminal_failure(
                upload_id,
                InviteRelayPackageUploadFailure {
                    error_class: error_class.to_string(),
                    next_retry_unix_ms: None,
                },
                now_unix_ms,
            )
            .map_err(|error| { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::UPLOAD_INTENT,Class::INVITE_UPLOAD_MARK_TERMINAL_STORE_WRITE_1,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::UPLOAD_INTENT, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable })
    }

    fn consume_relay_invite_envelope_after_claim_upload<T>(
        &self,
        relay: &mut T,
        invite_id: &str,
    ) -> Result<(), InviteRelayPackageUploadLocalFailure>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        match relay.mark_invite_envelope_consumed(invite_id) {
            Ok(Some(package)) => {
                if let Some(consumed_at_unix_ms) =
                    package
                        .consumed_at_unix_ms
                        .and_then(|value| match u64::try_from(value) {
                            Ok(converted) => Some(converted),
                            Err(error) => {
                                self.diagnostics.record_runtime_local_cause(
                                    crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME,
                                    Class::INVITE_UPLOAD_CONSUMED_TIME_OUT_OF_RANGE,
                                    Class::invite_upload_numeric_range_diagnostic_class(
                                        error,
                                        Class::INVITE_UPLOAD_CONSUMED_TIME_OUT_OF_RANGE,
                                    ),
                                    false,
                                );
                                None
                            }
                        })
                {
                    let mut store = match self
                        .store
                        .main_store_handle_lock_or_record_failure(&self.diagnostics)
                    {
                        Ok(store) => store,
                        Err(error) => {
                            return Err({
                                self.diagnostics.record_runtime_local_cause(
                                    crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME,
                                    Class::INVITE_UPLOAD_CONSUME_AFTER_CLAIM_STORE_UNAVAILABLE_1,
                                    error.diagnostic_class(),
                                    true,
                                );
                                InviteRelayPackageUploadLocalFailure::StoreUnavailable
                            });
                        }
                    };
                    store
                        .mark_delivered_invite_relay_material_consumed(
                            invite_id,
                            consumed_at_unix_ms,
                        )
                        .map_err(|error| match error {
                            StoreError::StoreUnavailable { .. }
                            | StoreError::Sqlite(..)
                            | StoreError::Validation(_)
                            | StoreError::Serialization(_)
                            | StoreError::Filesystem { .. }
                            | StoreError::TimeFormat
                            | StoreError::InvariantViolation(_) => {
                                { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME,Class::INVITE_UPLOAD_CONSUME_AFTER_CLAIM_STORE_UNAVAILABLE_2,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },true); InviteRelayPackageUploadLocalFailure::StoreUnavailable }
                            }
                            _ => { self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME,Class::INVITE_UPLOAD_CONSUME_AFTER_CLAIM_INVITE_INVALID_1,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false); InviteRelayPackageUploadLocalFailure::InviteInvalid },
                        })?;
                }
            }
            Ok(None) => {}
            Err(error) => {
                self.record_runtime_relay_failure(
                    "invite-relay-upload",
                    crate::RuntimeDiagnosticStage::ENVELOPE_CONSUME,
                    &error,
                );
            }
        }
        Ok(())
    }

    fn record_runtime_local_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                operation,
                stage,
                error_class,
                retryable,
            ),
        );
    }

    fn record_runtime_stage(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        status: &'static str,
    ) {
        self.diagnostics.record_runtime_operation_transition(
            crate::diagnostics::RuntimeOperationTransitionDiagnostic::stage(
                operation, stage, status, "space",
            ),
        );
    }

    fn record_runtime_relay_failure(
        &self,
        operation: &'static str,
        stage: crate::RuntimeDiagnosticStage,
        error: &impl crate::InvitePackageRelayFailure,
    ) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::from_relay_failure_for_operation(
                operation, stage, error,
            ),
        );
    }
}

pub(super) fn verified_identity_binds_envelope_recipient(
    verified: &facets_crypto::VerifiedIdentityAssertion,
    resolved_facets_account_id: &str,
    recipient_claim_handle: &str,
    diagnostics: &RuntimeDiagnosticsRecorder,
    context: Class,
) -> bool {
    let account_matches = verified.facets_account_id == resolved_facets_account_id;
    if !account_matches {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            context,
            Class::INVITE_UPLOAD_RECIPIENT_ACCOUNT_MISMATCH,
            false,
        );
        return false;
    }
    let claim_matches = facets_crypto::email_claim_handle_for_address(&verified.verified_email)
        == recipient_claim_handle;
    if !claim_matches {
        diagnostics.record_runtime_local_cause(
            crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
            context,
            Class::INVITE_UPLOAD_RECIPIENT_CLAIM_MISMATCH,
            false,
        );
    }
    claim_matches
}

fn pinned_account_for_invited_claim_handle(
    verifier: &dyn super::InviteRecipientIdentityVerifier,
    store: &mut dyn crate::LocalRuntimeStore,
    inviter_account_subject: &str,
    recipient_claim_handle: &str,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> Result<Option<String>, InviteSealRefusal> {
    let pins = store
        .load_active_trust_pins_for_owner(inviter_account_subject)
        .map_err(|error| {
            {diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_PIN_CLAIM_LOAD_PINS,{ diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);InviteSealRefusal::LocalStoreAccess(crate::RuntimeStoreAccessError::Store(error))}
        })?;
    let mut decided_subjects = std::collections::BTreeSet::new();
    let mut pinned_accounts = std::collections::BTreeSet::new();
    for pin in pins {
        if decided_subjects.contains(&pin.subject_account_id) {
            continue;
        }
        let verified_pin_evidence =
            match verifier.verify_archived_identity_assertion_in_store(
                store,
                &pin.provenance.evidence_artifact,
                None,
            ) {
                Ok(verified) => verified,
                Err(error) if pin_evidence_is_not_an_identity_assertion(&error) => {diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_NOT_IDENTITY,Class::invite_upload_archived_identity_diagnostic_class(&error),false);continue},
                Err(
                    facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Store(
                        error,
                    ),
                ) => {
                    return Err({diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_STORE_FAILED,{ diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);InviteSealRefusal::LocalStoreAccess(
                        crate::RuntimeStoreAccessError::Store(error),
                    )})
                }
                Err(error) => {
                    return Err({diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_PIN_CLAIM_EVIDENCE_UNVERIFIABLE,Class::invite_upload_archived_identity_diagnostic_class(&error),false);InviteSealRefusal::PinEvidenceUnverifiable(
                        InviteAdmissionRefusal::RecipientPinnedAccountEvidenceUnverifiable,
                    )})
                }
            };
        decided_subjects.insert(pin.subject_account_id.clone());
        if verified_pin_evidence.facets_account_id != pin.subject_account_id
            || facets_crypto::email_claim_handle_for_address(&verified_pin_evidence.verified_email)
                != recipient_claim_handle
        {
            continue;
        }
        match store.ensure_trust_dependent_operations_allowed(
            inviter_account_subject,
            &pin.subject_account_id,
        ) {
            Ok(()) => {}
            Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => {
                return Err({
                    diagnostics.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                        Class::INVITE_UPLOAD_PIN_CLAIM_TRUST_QUARANTINED,
                        Class::INVITE_UPLOAD_PIN_CLAIM_TRUST_QUARANTINED,
                        false,
                    );
                    InviteSealRefusal::ServedIdentityRejected(
                        SecurityFailureCode::TrustPinQuarantined.into(),
                    )
                });
            }
            Err(facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(error)) => {
                return Err({
                    diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_PIN_CLAIM_TRUST_HISTORY_UNREADABLE,{ diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                    InviteSealRefusal::LocalStoreAccess(crate::RuntimeStoreAccessError::Store(
                        error,
                    ))
                });
            }
        }
        pinned_accounts.insert(pin.subject_account_id);
    }
    match pinned_accounts.len() {
        0 => Ok(None),
        1 => Ok(pinned_accounts.into_iter().next()),
        _ => Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::INVITE_UPLOAD_PIN_CLAIM_ACCOUNT_AMBIGUOUS,
                Class::INVITE_UPLOAD_PIN_CLAIM_ACCOUNT_AMBIGUOUS,
                false,
            );
            InviteSealRefusal::ServedIdentityRejected(
                InviteAdmissionRefusal::RecipientPinnedAccountAmbiguous,
            )
        }),
    }
}

fn pin_evidence_is_not_an_identity_assertion(
    error: &facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError,
) -> bool {
    match error {
        facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Verification(error) => matches!(
            error.public_error(),
            facets_crypto::IdentityAssertionVerificationError::MalformedEncoding
                | facets_crypto::IdentityAssertionVerificationError::UnsupportedSchemaVersion
                | facets_crypto::IdentityAssertionVerificationError::UnsupportedCanonicalization
        ),
        facets_runtime_foundation::runtime_foundation::identity_verification_contracts::ArchivedIdentityAssertionVerificationError::Store(..) => false,
    }
}

pub(super) enum InviteSealRefusal {
    LocalStoreAccess(crate::RuntimeStoreAccessError),
    PinEvidenceUnverifiable(InviteAdmissionRefusal),
    ServedIdentityRejected(InviteAdmissionRefusal),
}

pub(super) fn refuse_sealing_the_invite_capsule_to_a_distrusted_identity(
    verifier: &dyn super::InviteRecipientIdentityVerifier,
    store: &mut dyn crate::LocalRuntimeStore,
    inviter_account_subject: &str,
    intended_recipient_account_subject: Option<&str>,
    recipient_claim_handle: &str,
    verified: &facets_crypto::VerifiedIdentityAssertion,
    diagnostics: &RuntimeDiagnosticsRecorder,
) -> Result<(), InviteSealRefusal> {
    if intended_recipient_account_subject
        .is_some_and(|intended| intended != verified.facets_account_id)
    {
        return Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::INVITE_UPLOAD_PIN_SEAL_INTENDED_ACCOUNT_MISMATCH,
                Class::INVITE_UPLOAD_PIN_SEAL_INTENDED_ACCOUNT_MISMATCH,
                false,
            );
            InviteSealRefusal::ServedIdentityRejected(InviteAdmissionRefusal::RecipientMismatch)
        });
    }
    if let Some(pinned_account_subject) = pinned_account_for_invited_claim_handle(
        verifier,
        store,
        inviter_account_subject,
        recipient_claim_handle,
        diagnostics,
    )? {
        if pinned_account_subject != verified.facets_account_id {
            return Err({
                diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                    Class::INVITE_UPLOAD_PIN_SEAL_ACCOUNT_MISMATCH,
                    Class::INVITE_UPLOAD_PIN_SEAL_ACCOUNT_MISMATCH,
                    false,
                );
                InviteSealRefusal::ServedIdentityRejected(
                    InviteAdmissionRefusal::RecipientPinnedAccountMismatch,
                )
            });
        }
    }
    match store.ensure_trust_dependent_operations_allowed(
        inviter_account_subject,
        &verified.facets_account_id,
    ) {
        Ok(()) => {}
        Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => {
            return Err({
                diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                    Class::INVITE_UPLOAD_PIN_SEAL_TRUST_QUARANTINED,
                    Class::INVITE_UPLOAD_PIN_SEAL_TRUST_QUARANTINED,
                    false,
                );
                InviteSealRefusal::ServedIdentityRejected(
                    SecurityFailureCode::TrustPinQuarantined.into(),
                )
            });
        }
        Err(facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(error)) => {
            return Err({
                diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_PIN_SEAL_TRUST_HISTORY_UNREADABLE,{ diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                InviteSealRefusal::LocalStoreAccess(crate::RuntimeStoreAccessError::Store(error))
            });
        }
    }
    let pinned = store
        .load_active_trust_pin(inviter_account_subject, &verified.facets_account_id)
        .map_err(|error| {
            {diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,Class::INVITE_UPLOAD_PIN_SEAL_LOAD_PIN_FAILED,{ diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::RECIPIENT_BINDING, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);InviteSealRefusal::LocalStoreAccess(crate::RuntimeStoreAccessError::Store(error))}
        })?;
    if pinned
        .is_some_and(|pin| pin.account_binding_public_key != verified.account_binding_public_key)
    {
        return Err({
            diagnostics.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::RECIPIENT_BINDING,
                Class::INVITE_UPLOAD_PIN_SEAL_BINDING_KEY_MISMATCH,
                Class::INVITE_UPLOAD_PIN_SEAL_BINDING_KEY_MISMATCH,
                false,
            );
            InviteSealRefusal::ServedIdentityRejected(
                InviteAdmissionRefusal::RecipientIdentityPinMismatch,
            )
        });
    }
    Ok(())
}

pub(crate) use facets_runtime_foundation::invite_relay_envelope_upload_id;

pub(crate) fn invite_relay_claim_upload_id(invite_id: &str) -> String {
    format!("invite-relay-package:claim:{invite_id}")
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn invite_relay_package_upload_worker_for_test(
        &self,
    ) -> Result<InviteRelayPackageUploadWorker, InviteRelayPackageUploadDrainError> {
        self.invite_relay_package_upload_worker()
    }
}
