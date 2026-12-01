use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use facets_crypto::{
    email_claim_handle_for_address, unverified_identity_from_openmls_key_package,
    validate_openmls_key_package_facets_credential_chain,
    validate_openmls_key_package_signing_public_key, FacetsMlsCredentialChainValidationContext,
    VerifiedIdentityAssertion,
};
use facets_store::{
    InviteClaimRequest, InviteClaimTarget, NewInviteAuthorityRecord, StoredInviteAuthorityRecord,
};

use super::relay_uploads::{
    refuse_sealing_the_invite_capsule_to_a_distrusted_identity, InviteSealRefusal,
};
use super::InviteAdmissionRefusal;
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{
    IdentityAssertionPublicationTransport, InvitePackageRelayTransport,
    RecipientKeyPackagePoolTransport, RuntimeConsumedRecipientKeyPackage,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum InviteIssuanceAdmissionOutcome {
    Admitted,
    Pending(InviteAdmissionRefusal),
    Failed {
        reason: InviteAdmissionRefusal,
        invite_state: InviteIssuanceAdmissionFailureState,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum InviteIssuanceAdmissionFailureState {
    Pending,
    DeniedOrNotIssued,
    Unavailable,
}

pub(crate) struct IssuedInvitePreAdmission {
    issued_record: NewInviteAuthorityRecord,
    recipient_account_subject: String,
}

impl IssuedInvitePreAdmission {
    fn invite_id(&self) -> &str {
        &self.issued_record.invite_id
    }

    fn recipient_claim_handle(&self) -> Option<&str> {
        self.issued_record
            .intended_recipient_binding
            .claim_handle
            .as_deref()
    }

    pub(crate) fn for_resolved_recipient(
        issued_record: NewInviteAuthorityRecord,
        recipient_account_subject: Option<String>,
    ) -> Option<Self> {
        if !issued_record.role.may_publish() {
            return None;
        }
        let recipient_account_subject = recipient_account_subject
            .filter(|account_subject| !account_subject.trim().is_empty())?;
        Some(Self {
            issued_record,
            recipient_account_subject,
        })
    }
}

pub(crate) struct RecordedInvitePreAdmission {
    issued_record: NewInviteAuthorityRecord,
    recorded: StoredInviteAuthorityRecord,
    process_authority_event_id: String,
    authority: PreAdmissionAuthority,
}

pub(crate) struct PreAdmissionAuthority {
    binding: RuntimeAccountBinding,
    device_binding_id: String,
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(crate) fn invite_envelope_owner(
        &self,
        invite_id: &str,
    ) -> Result<crate::InviteEnvelopeOwnerSecret, InviteAdmissionRefusal> {
        match self.host.with_host_local_root(|root| {
            crate::InviteEnvelopeOwnerKeyring::from_local_root(root).owner_secret(invite_id)
        }) {
            Ok(owner) => Ok(owner),
            Err(unavailable) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        unavailable.reason.diagnostic_class(),
                    ),
                );
                Err(InviteAdmissionRefusal::LocalUnlockRequired)
            }
        }
    }

    pub(crate) fn settle_provisional_envelope_after_pre_admission<T>(
        &self,
        transport: &mut T,
        envelope: &facets_store::StoredInviteRelayPackageUpload,
        outcome: &InviteIssuanceAdmissionOutcome,
    ) where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        match outcome {
            InviteIssuanceAdmissionOutcome::Failed {
                invite_state: InviteIssuanceAdmissionFailureState::Unavailable,
                ..
            } => {}
            InviteIssuanceAdmissionOutcome::Admitted
            | InviteIssuanceAdmissionOutcome::Pending(_)
            | InviteIssuanceAdmissionOutcome::Failed {
                invite_state: InviteIssuanceAdmissionFailureState::Pending,
                ..
            } => self.settle_claimed_invite_envelope(Some(transport), envelope),
            InviteIssuanceAdmissionOutcome::Failed {
                invite_state: InviteIssuanceAdmissionFailureState::DeniedOrNotIssued,
                ..
            } => {
                let invite_id = envelope.invite_id.as_str();
                let deleted = self.invite_envelope_owner(invite_id).is_ok_and(|owner| {
                    transport
                        .delete_invite_envelope_package(&owner, invite_id)
                        .is_ok()
                });
                if !deleted {
                    self.record_invite_issuance_admission_failure();
                }
            }
        }
    }

    pub(crate) fn configured_pre_admission_transport(
        &self,
    ) -> Result<
        crate::CloudSessionFencedSyncTransport<H::PreAdmissionTransport>,
        InviteAdmissionRefusal,
    > {
        let configured = self
            .host
            .configured_cloud_relay_config_for_sync_context()
            .map_err(super::claim_processing::invite_relay_reason_from_cloud_config_error)?;
        self.host.prepare_pre_admission_transport(configured)
    }

    pub fn resolve_invite_recipient_account_with_transport<T>(
        &self,
        transport: &mut T,
        recipient_claim_handle: &str,
    ) -> Option<String>
    where
        T: IdentityAssertionPublicationTransport + ?Sized,
    {
        let headers = match self.host.current_relay_control_plane_headers::<T::Error>() {
            Ok(headers) => headers,
            Err(error) => {
                self.record_invite_issuance_admission_pending(error.refusal().into());
                return None;
            }
        };
        let account_subject = match transport
            .resolve_claim_handle_account(&headers, recipient_claim_handle)
        {
            Ok(resolved) => {
                resolved.filter(|account_subject| !account_subject.trim().is_empty())?
            }
            Err(error) => {
                self.diagnostics
                        .record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RECIPIENT_ACCOUNT_RESOLVE,
                            facets_runtime_foundation::runtime_foundation::identity_publication_contracts::IdentityAssertionPublicationTransportError::identity_assertion_publication_diagnostic_class(&error),
                            false,
                        );
                self.record_invite_issuance_admission_pending(
                    InviteAdmissionRefusal::RelayUnavailable,
                );
                return None;
            }
        };
        let assertion_bytes = match self
            .host
            .fetch_published_countersigned_identity_assertion_with_transport(
                transport,
                &account_subject,
            ) {
            Ok(assertion_bytes) => assertion_bytes,
            Err(error) => {
                self.record_invite_issuance_admission_pending(error.refusal().into());
                return None;
            }
        };
        let verified = match self
            .host
            .verify_countersigned_identity_assertion_for_runtime(
                self.store,
                &assertion_bytes,
                "invite-recipient-resolution",
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
            ) {
            Ok(verified) => verified,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RECIPIENT_ASSERTION_VERIFY,
                    error.security_failure_diagnostic_class(),
                    false,
                );
                return None;
            }
        };
        if !super::relay_uploads::verified_identity_binds_envelope_recipient(
            &verified,
            &account_subject,
            recipient_claim_handle,
            self.diagnostics.as_ref(),
            crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_ISSUANCE_RECIPIENT_BINDING,
        ) {
            self.record_invite_issuance_admission_pending(
                InviteAdmissionRefusal::RecipientIdentityInvalid,
            );
            return None;
        }
        Some(account_subject)
    }

    pub(crate) fn reserve_recipient_key_package_and_record_pre_admitted_claim<T>(
        &self,
        transport: &mut crate::CloudSessionFencedSyncTransport<T>,
        pre_admission: IssuedInvitePreAdmission,
        envelope: &facets_store::StoredInviteRelayPackageUpload,
    ) -> Result<RecordedInvitePreAdmission, InviteIssuanceAdmissionOutcome>
    where
        T: IdentityAssertionPublicationTransport<Error = facets_sync::RelayClientError>
            + RecipientKeyPackagePoolTransport<Error = facets_sync::RelayClientError>
            + InvitePackageRelayTransport<Error = facets_sync::RelayClientError>,
    {
        let authority = match self.pre_admission_authority() {
            Ok(authority) => authority,
            Err(reason) => {
                return Err(self.record_invite_issuance_admission_pending(reason));
            }
        };
        let assertion_bytes = match self
            .host
            .fetch_published_countersigned_identity_assertion_with_transport(
                transport,
                &pre_admission.recipient_account_subject,
            ) {
            Ok(assertion_bytes) => assertion_bytes,
            Err(error) => {
                return Err(self.record_invite_issuance_admission_pending(error.refusal().into()));
            }
        };
        let verified_assertion = match self
            .host
            .verify_countersigned_identity_assertion_for_runtime(
                self.store,
                &assertion_bytes,
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
            ) {
            Ok(verified_assertion) => verified_assertion,
            Err(error) => {
                if error.diagnostic_already_recorded() {
                    return Err(InviteIssuanceAdmissionOutcome::Pending(error.into()));
                }
                return Err(self.record_invite_issuance_admission_pending(error.into()));
            }
        };
        let Some(recipient_claim_handle) = pre_admission.recipient_claim_handle() else {
            return Err(self.record_invite_issuance_admission_failed(
                InviteAdmissionRefusal::InviteInvalid,
                InviteIssuanceAdmissionFailureState::Pending,
            ));
        };
        if !super::relay_uploads::verified_identity_binds_envelope_recipient(
            &verified_assertion,
            &pre_admission.recipient_account_subject,
            recipient_claim_handle,
            self.diagnostics.as_ref(),
            crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RENEWED_RECIPIENT_BINDING,
        ) {
            return Err(self.record_invite_issuance_admission_failed(
                InviteAdmissionRefusal::RecipientIdentityInvalid,
                InviteIssuanceAdmissionFailureState::Pending,
            ));
        }
        if let Err(refusal) = self.refuse_sealing_the_invite_capsule_for_pre_admission(
            &authority.binding.account_id,
            &pre_admission.recipient_account_subject,
            recipient_claim_handle,
            &verified_assertion,
        ) {
            return Err(match refusal {
                InviteSealRefusal::LocalStoreAccess(error) if error.diagnostic_retryable() => {
                    self.record_invite_issuance_admission_pending(error.into())
                }
                InviteSealRefusal::PinEvidenceUnverifiable(reason) => {
                    self.record_invite_issuance_admission_pending(reason)
                }
                InviteSealRefusal::LocalStoreAccess(error) => self
                    .record_invite_issuance_admission_failed(
                        error.into(),
                        InviteIssuanceAdmissionFailureState::Pending,
                    ),
                InviteSealRefusal::ServedIdentityRejected(reason) => self
                    .record_invite_issuance_admission_failed(
                        reason,
                        InviteIssuanceAdmissionFailureState::Pending,
                    ),
            });
        }
        let headers = match self.host.current_relay_control_plane_headers::<
                <T as IdentityAssertionPublicationTransport>::Error,
            >()
        {
            Ok(headers) => headers,
            Err(error) => {
                return Err(self.record_invite_issuance_admission_pending(error.refusal().into()));
            }
        };
        let held = self
            .invite_relay_package_upload_worker()
            .is_ok_and(|worker| {
                worker.hold_pre_admitted_invite_envelope(
                    transport,
                    envelope,
                    super::relay_uploads::PreAdmittedRecipient {
                        verified: &verified_assertion,
                        assertion_bytes: &assertion_bytes,
                    },
                )
            });
        if !held {
            return Err(self.record_invite_issuance_admission_pending(
                InviteAdmissionRefusal::RelayUnavailable,
            ));
        }
        let owner = match self.invite_envelope_owner(pre_admission.invite_id()) {
            Ok(owner) => owner,
            Err(reason) => return Err(self.record_invite_issuance_admission_pending(reason)),
        };
        let consumed = match transport.consume_key_packages(
            &headers,
            &owner,
            &pre_admission.recipient_account_subject,
            pre_admission.invite_id(),
            None,
        ) {
            Ok(consumed) if !consumed.is_empty() => consumed,
            Ok(_) => {
                return Err(self.record_invite_issuance_admission_pending(
                    InviteAdmissionRefusal::RecipientKeyPackagePoolEmpty,
                ));
            }
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RECIPIENT_KEY_CONSUME,
                    facets_runtime_foundation::runtime_relay_diagnostic_class(
                        crate::InvitePackageRelayFailure::source_error_class(&error),
                    ),
                    false,
                );
                return Err(self.record_invite_issuance_admission_pending(
                    InviteAdmissionRefusal::RelayUnavailable,
                ));
            }
        };
        if let Err(reason) = self.align_recipient_account_authority(&verified_assertion) {
            return Err(self.record_invite_issuance_admission_failed(
                reason,
                InviteIssuanceAdmissionFailureState::Pending,
            ));
        }
        let claimant_space_identity = match self.host.with_host_local_root(|root| {
            let token = facets_crypto::space_member_registration_token(
                root,
                &pre_admission.issued_record.invite_id,
            );
            Some(InvitedSpaceIdentity {
                participant_id: facets_crypto::invited_space_participant_id(token.as_ref())?,
                registration_token: facets_crypto::Zeroizing::new(token.as_ref().to_vec()),
            })
        }) {
            Ok(identity) => identity,
            Err(error) => {
                self.diagnostics.record_runtime_operation_error(
                    crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                        crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                        error.reason.diagnostic_class(),
                    ),
                );
                None
            }
        };
        let claimant_space_identity = match claimant_space_identity {
            Some(identity) => identity,
            None => {
                return Err(self.record_invite_issuance_admission_pending(
                    InviteAdmissionRefusal::AccountBindingRequired,
                ));
            }
        };
        let claim = match pre_admission_claim_request(
            self.diagnostics,
            &pre_admission,
            &verified_assertion,
            assertion_bytes,
            consumed,
            claimant_space_identity,
        ) {
            Ok(claim) => claim,
            Err(reason) => {
                return Err(self.record_invite_issuance_admission_failed(
                    reason,
                    InviteIssuanceAdmissionFailureState::Pending,
                ));
            }
        };
        let recorded = {
            match self.issued_invite_still_awaits_pre_admission(pre_admission.invite_id()) {
                Ok(true) => {}
                Ok(false) => {
                    return Err(self.record_invite_issuance_admission_failed(
                        InviteAdmissionRefusal::IssuanceAdmissionSuperseded,
                        InviteIssuanceAdmissionFailureState::DeniedOrNotIssued,
                    ));
                }
                Err(reason) => return Err(self.record_invite_issuance_admission_pending(reason)),
            }
            match self.record_pre_admitted_invite_claim(claim) {
                Ok(recorded) => recorded,
                Err(reason) => {
                    return Err(
                        self.record_invite_issuance_admission_failed_for_current_state(
                            pre_admission.invite_id(),
                            reason,
                        ),
                    );
                }
            }
        };
        let process_authority_event_id = match self
            .host
            .invite_processing_authority_event_id(&recorded.invite_id)
        {
            Ok(process_authority_event_id) => process_authority_event_id,
            Err(error) => {
                return Err(self.fail_and_restore_issued_invite(
                    pre_admission.issued_record,
                    &recorded,
                    error.into(),
                ));
            }
        };
        Ok(RecordedInvitePreAdmission {
            issued_record: pre_admission.issued_record,
            recorded,
            process_authority_event_id,
            authority,
        })
    }

    pub(crate) fn settle_recorded_pre_admitted_invite_admission(
        &self,
        recorded: RecordedInvitePreAdmission,
    ) -> InviteIssuanceAdmissionOutcome {
        let RecordedInvitePreAdmission {
            issued_record,
            recorded,
            process_authority_event_id,
            authority,
        } = recorded;
        match self.settle_invite_admission_at_the_relay(
            &authority.binding,
            &authority.device_binding_id,
            recorded.clone(),
            &process_authority_event_id,
            None,
        ) {
            Ok(()) => InviteIssuanceAdmissionOutcome::Admitted,
            Err(reason) if reason.is_retryable() => {
                self.record_invite_issuance_admission_pending(reason)
            }
            Err(reason) => match self.host.staged_atomic_admission_for_source(
                &recorded.space_id,
                facets_store::AuthorityGrantSourceKind::InviteClaim,
                &recorded.invite_id,
            ) {
                Ok(Some(_)) => self.record_invite_issuance_admission_pending(reason),
                _ => self.fail_and_restore_issued_invite(issued_record, &recorded, reason),
            },
        }
    }

    pub(crate) fn invite_admission_delivery(
        &self,
        invite: &facets_store::StoredInviteAuthorityRecord,
        epoch: u64,
        welcome_bytes: &[u8],
    ) -> Result<facets_store::SpaceMembershipInviteAdmissionDelivery, InviteAdmissionRefusal> {
        let invite_id = invite.invite_id.as_str();
        let claimant_identity_assertion_bytes = invite
            .claimant_identity_assertion_bytes
            .as_deref()
            .ok_or(InviteAdmissionRefusal::InviteInvalid)?;
        let claimant = self
            .host
            .verify_countersigned_identity_assertion_for_runtime(
                self.store,
                claimant_identity_assertion_bytes,
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::CLAIMANT_ASSERTION,
            )
            .map_err(InviteAdmissionRefusal::from)?;
        let mailbox_capability = self
            .host
            .issued_invite_admission_mailbox_capability(invite_id)
            .map_err(InviteAdmissionRefusal::from)?;
        let sealed_welcome = self
            .host
            .seal_issued_invite_admission_mailbox_welcome(
                invite_id,
                &claimant.invite_inbox_public_key,
                &facets_crypto::InviteAdmissionWelcome {
                    epoch,
                    welcome_bytes: welcome_bytes.to_vec(),
                },
            )
            .map_err(InviteAdmissionRefusal::from)?;
        Ok(facets_store::SpaceMembershipInviteAdmissionDelivery {
            mailbox_capability,
            sealed_welcome,
        })
    }

    fn fail_and_restore_issued_invite(
        &self,
        issued_record: NewInviteAuthorityRecord,
        recorded: &StoredInviteAuthorityRecord,
        reason: InviteAdmissionRefusal,
    ) -> InviteIssuanceAdmissionOutcome {
        let outcome = self.restore_issued_invite_unless_admitted(issued_record, recorded, reason);
        if outcome != InviteIssuanceAdmissionOutcome::Admitted {
            self.record_invite_issuance_admission_failure();
        }
        outcome
    }

    fn restore_issued_invite_unless_admitted(
        &self,
        issued_record: NewInviteAuthorityRecord,
        recorded: &StoredInviteAuthorityRecord,
        reason: InviteAdmissionRefusal,
    ) -> InviteIssuanceAdmissionOutcome {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            self.diagnostics.record_runtime_operation_error(
                crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    InviteAdmissionRefusal::StoreUnavailable.diagnostic_class(),
                ),
            );
            return failed_issuance_outcome(
                reason,
                InviteIssuanceAdmissionFailureState::Unavailable,
            );
        };
        match crate::invites::claimed_invite_already_applied(store.as_mut(), recorded) {
            Ok(false) => {}
            Ok(true) => return InviteIssuanceAdmissionOutcome::Admitted,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RESTORE_ADMISSION_JOB_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                return failed_issuance_outcome(
                    reason,
                    InviteIssuanceAdmissionFailureState::DeniedOrNotIssued,
                );
            }
        }
        let invite_id = issued_record.invite_id.clone();
        match store.revert_pre_admitted_invite_to_issued(issued_record) {
            Ok(Some(_)) => {
                failed_issuance_outcome(reason, InviteIssuanceAdmissionFailureState::Pending)
            }
            Ok(None) => {
                let invite_pending = store
                    .load_invite_authority_record(&invite_id)
                    .map_or_else(|error| {self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RESTORE_INVITE_PENDING_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);None},Some)
                    .flatten()
                    .is_some_and(|invite| {
                        invite.invite_state == facets_store::InviteState::Pending
                    });
                failed_issuance_outcome(
                    reason,
                    if invite_pending {
                        InviteIssuanceAdmissionFailureState::Pending
                    } else {
                        InviteIssuanceAdmissionFailureState::DeniedOrNotIssued
                    },
                )
            }
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_RESTORE_INVITE_REVERT,
                    crate::RuntimeDiagnosticErrorClass::invites_admission_diagnostic_class(&error),
                    false,
                );
                failed_issuance_outcome(
                    reason,
                    InviteIssuanceAdmissionFailureState::DeniedOrNotIssued,
                )
            }
        }
    }

    fn pre_admission_authority(&self) -> Result<PreAdmissionAuthority, InviteAdmissionRefusal> {
        match self.authority.state() {
            LocalRuntimeState::Locked => return Err(InviteAdmissionRefusal::LocalUnlockRequired),
            LocalRuntimeState::Error => return Err(InviteAdmissionRefusal::RuntimeError),
            _ => {}
        }
        let binding = self.authority.required_account_binding()?;
        let context = self.host.current_context()?;
        Ok(PreAdmissionAuthority {
            binding,
            device_binding_id: context.device_binding_id,
        })
    }

    fn refuse_sealing_the_invite_capsule_for_pre_admission(
        &self,
        inviter_account_subject: &str,
        intended_recipient_account_subject: &str,
        recipient_claim_handle: &str,
        verified_assertion: &VerifiedIdentityAssertion,
    ) -> Result<(), InviteSealRefusal> {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(InviteSealRefusal::LocalStoreAccess(
                crate::RuntimeStoreAccessError::Store(facets_store::StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                }),
            ));
        };
        refuse_sealing_the_invite_capsule_to_a_distrusted_identity(
            self.host.invite_recipient_identity_verifier().as_ref(),
            store.as_mut(),
            inviter_account_subject,
            Some(intended_recipient_account_subject),
            recipient_claim_handle,
            verified_assertion,
            self.diagnostics.as_ref(),
        )
    }

    fn align_recipient_account_authority(
        &self,
        verified_assertion: &VerifiedIdentityAssertion,
    ) -> Result<(), InviteAdmissionRefusal> {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(InviteAdmissionRefusal::StoreUnavailable);
        };
        let aligned = self
            .host
            .align_local_account_authority_to_pinned_generation(
                store.as_mut(),
                &verified_assertion.facets_account_id,
                verified_assertion.account_binding_public_key.clone(),
                verified_assertion.authority_generation,
            );
        drop(store);
        aligned.map_err(|failure| {
            failure
                .record_deferred_diagnostic(Some(self.diagnostics))
                .into()
        })
    }

    fn issued_invite_still_awaits_pre_admission(
        &self,
        invite_id: &str,
    ) -> Result<bool, InviteAdmissionRefusal> {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(InviteAdmissionRefusal::StoreUnavailable);
        };
        let Ok(record) = store.load_invite_authority_record(invite_id) else {
            return Err(InviteAdmissionRefusal::StoreUnavailable);
        };
        Ok(record.is_some_and(|record| record.invite_state == facets_store::InviteState::Pending))
    }

    fn record_pre_admitted_invite_claim(
        &self,
        claim: InviteClaimRequest,
    ) -> Result<StoredInviteAuthorityRecord, InviteAdmissionRefusal> {
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(InviteAdmissionRefusal::StoreUnavailable);
        };
        match store.claim_invite_authority(claim, InviteClaimTarget::PreAdmitted) {
            Ok(result) => Ok(result.invite),
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITE_UPLOAD_PRE_ADMITTED_CLAIM_SAVE,
                    crate::RuntimeDiagnosticErrorClass::invites_admission_diagnostic_class(&error),
                    false,
                );
                Err(InviteAdmissionRefusal::InviteInvalid)
            }
        }
    }

    pub(crate) fn record_invite_issuance_admission_pending(
        &self,
        reason: InviteAdmissionRefusal,
    ) -> InviteIssuanceAdmissionOutcome {
        let pending = InviteAdmissionRefusal::IssuanceAdmissionPending;
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                pending.diagnostic_class(),
                pending.is_retryable(),
            ),
        );
        InviteIssuanceAdmissionOutcome::Pending(reason)
    }

    fn record_invite_issuance_admission_failed(
        &self,
        reason: InviteAdmissionRefusal,
        invite_state: InviteIssuanceAdmissionFailureState,
    ) -> InviteIssuanceAdmissionOutcome {
        self.record_invite_issuance_admission_failure();
        failed_issuance_outcome(reason, invite_state)
    }

    fn record_invite_issuance_admission_failed_for_current_state(
        &self,
        invite_id: &str,
        reason: InviteAdmissionRefusal,
    ) -> InviteIssuanceAdmissionOutcome {
        let invite = match self.store.main_store_handle_lock().map_err(|error| {
            self.diagnostics
                .record_runtime_operation_error(error.diagnostic());
        }) {
            Ok(mut store) => store.load_invite_authority_record(invite_id),
            Err(()) => Err(facets_store::StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }),
        };
        let invite_state = match invite {
            Ok(Some(invite)) if invite.invite_state == facets_store::InviteState::Pending => {
                InviteIssuanceAdmissionFailureState::Pending
            }
            Ok(_) => InviteIssuanceAdmissionFailureState::DeniedOrNotIssued,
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
                InviteIssuanceAdmissionFailureState::Unavailable
            }
        };
        self.record_invite_issuance_admission_failed(reason, invite_state)
    }

    fn record_invite_issuance_admission_failure(&self) {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local(
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                crate::RuntimeDiagnosticErrorClass::INVITE_ISSUANCE_ADMISSION_FAILED,
            ),
        );
    }
}

fn failed_issuance_outcome(
    reason: InviteAdmissionRefusal,
    invite_state: InviteIssuanceAdmissionFailureState,
) -> InviteIssuanceAdmissionOutcome {
    InviteIssuanceAdmissionOutcome::Failed {
        reason,
        invite_state,
    }
}

struct InvitedSpaceIdentity {
    participant_id: String,
    registration_token: facets_crypto::Zeroizing<Vec<u8>>,
}

fn pre_admission_claim_request(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    pre_admission: &IssuedInvitePreAdmission,
    verified_assertion: &VerifiedIdentityAssertion,
    assertion_bytes: Vec<u8>,
    consumed: Vec<RuntimeConsumedRecipientKeyPackage>,
    claimant_space_identity: InvitedSpaceIdentity,
) -> Result<InviteClaimRequest, InviteAdmissionRefusal> {
    if verified_assertion.facets_account_id != pre_admission.recipient_account_subject {
        return Err(InviteAdmissionRefusal::RecipientMismatch);
    }
    let mut consumed = consumed.into_iter();
    let (identity, consumed_claimant) = validated_invitee_key_package(
        diagnostics,
        &pre_admission.recipient_account_subject,
        verified_assertion,
        consumed
            .next()
            .ok_or(InviteAdmissionRefusal::RecipientKeyPackagePoolEmpty)?,
    )?;
    let sibling_devices = invited_sibling_devices(
        diagnostics,
        &pre_admission.recipient_account_subject,
        verified_assertion,
        claimant_space_identity.registration_token.as_ref(),
        consumed,
    )?;
    let consumed = consumed_claimant;
    let claimant_device_label = facets_crypto::invited_space_device_label(
        claimant_space_identity.registration_token.as_ref(),
        &identity.device_binding_id,
    )
    .ok_or(InviteAdmissionRefusal::InviteInvalid)?;
    Ok(InviteClaimRequest {
        sibling_devices,
        invite_id: pre_admission.issued_record.invite_id.clone(),
        claimant_account_subject: verified_assertion.facets_account_id.clone(),
        claimant_participant_id: claimant_space_identity.participant_id,
        claimant_device_id: claimant_device_label,
        claimant_device_binding_id: identity.device_binding_id,
        claimant_device_signing_public_key: identity.mls_leaf_signing_public_key,
        key_package_bytes: consumed.key_package_bytes,
        claimant_identity_assertion_bytes: assertion_bytes,
        claimant_profile_key: Vec::new(),
        claimant_verified_email_claim_handles: vec![email_claim_handle_for_address(
            &verified_assertion.verified_email,
        )],
        authority_event_id: format!(
            "invite-issuance-admission-{}",
            pre_admission.issued_record.invite_id
        ),
    })
}

pub(crate) fn invited_sibling_devices(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    recipient_account_subject: &str,
    verified_assertion: &VerifiedIdentityAssertion,
    registration_token: &[u8],
    consumed: impl IntoIterator<Item = RuntimeConsumedRecipientKeyPackage>,
) -> Result<Vec<facets_store::InvitedSiblingDevice>, InviteAdmissionRefusal> {
    consumed
        .into_iter()
        .map(|consumed| {
            let (sibling, consumed) = validated_invitee_key_package(
                diagnostics,
                recipient_account_subject,
                verified_assertion,
                consumed,
            )?;
            Ok(facets_store::InvitedSiblingDevice {
                device_id: facets_crypto::invited_space_device_label(
                    registration_token,
                    &sibling.device_binding_id,
                )
                .ok_or(InviteAdmissionRefusal::InviteInvalid)?,
                device_binding_id: sibling.device_binding_id,
                signing_public_key: sibling.mls_leaf_signing_public_key,
                key_package_bytes: consumed.key_package_bytes,
            })
        })
        .collect()
}

pub(crate) fn validated_invitee_key_package(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    recipient_account_subject: &str,
    verified_assertion: &VerifiedIdentityAssertion,
    consumed: RuntimeConsumedRecipientKeyPackage,
) -> Result<
    (
        facets_crypto::UnverifiedFacetsMlsCredentialIdentity,
        RuntimeConsumedRecipientKeyPackage,
    ),
    InviteAdmissionRefusal,
> {
    if consumed.facets_account_id != recipient_account_subject {
        return Err(InviteAdmissionRefusal::RecipientMismatch);
    }
    let identity = unverified_identity_from_openmls_key_package(&consumed.key_package_bytes)
        .map_err(|error| {
            diagnostics.record_runtime_local_failure(
                "invite-claim-processing",
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );
            InviteAdmissionRefusal::KeyPackageIdentityInvalid
        })?;
    if identity.account_id != verified_assertion.facets_account_id
        || identity.authority_generation != verified_assertion.authority_generation
        || identity.account_binding_public_key != verified_assertion.account_binding_public_key
        || identity.device_id != consumed.device_id
    {
        return Err(InviteAdmissionRefusal::KeyPackageIdentityInvalid);
    }
    if let Err(error) = validate_openmls_key_package_facets_credential_chain(
        &consumed.key_package_bytes,
        &FacetsMlsCredentialChainValidationContext {
            expected_account_binding_public_key: verified_assertion
                .account_binding_public_key
                .clone(),
            expected_account_id: verified_assertion.facets_account_id.clone(),
            expected_device_id: Some(identity.device_id.clone()),
            expected_device_binding_id: identity.device_binding_id.clone(),
            expected_participant_id: Some(identity.participant_id.clone()),
            expected_mls_leaf_signing_public_key: identity.mls_leaf_signing_public_key.clone(),
            current_authority_generation: verified_assertion.authority_generation,
        },
    ) {
        diagnostics.record_runtime_local_failure(
            "invite-claim-processing",
            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
            crate::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
        return Err(InviteAdmissionRefusal::KeyPackageCredentialChainInvalid);
    }
    if let Err(error) = validate_openmls_key_package_signing_public_key(
        &consumed.key_package_bytes,
        &identity.mls_leaf_signing_public_key,
    ) {
        diagnostics.record_runtime_local_failure(
            "invite-claim-processing",
            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
            crate::diagnostics::runtime_envelope_crypto_error_class(&error),
            false,
        );
        return Err(InviteAdmissionRefusal::KeyPackageSigningKeyInvalid);
    }
    Ok((identity, consumed))
}

#[cfg(test)]
#[path = "issuance_admission_tests.rs"]
mod tests;
