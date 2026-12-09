use super::projection::{
    invite_mutation_denial_reason, member_is_visible, recipient_has_verified_inviter_pin,
    space_role_label,
};
use super::SpacesReadModelRuntimeHost;
use super::{
    CancelSpaceInviteRequest, InviteSpaceMemberRequest, PendingSpaceInvite, ProcessingSpaceInvite,
    QueryPendingSpaceInvitesResponse, SpaceMembershipMutationOutcome,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{LocalRuntimeStore, RuntimeSpacesReadModel, RuntimeStoreAccessError};
use facets_crypto::email_claim_handle_for_address;
use facets_runtime_foundation::runtime_foundation::space_mutation_contracts::SpaceInviteIssuance;
use facets_store::{
    bind_invite_canonical_payload, AuthorityActorBinding, IdentityAssertionPublicationStatus,
    IntendedRecipientBinding, InviteState, InviterAuthorityBinding, NewInviteAuthorityRecord,
    SpaceRole, StoreError, StoredClaimedInviteAuthoritySummary,
};
use std::collections::BTreeSet;

enum InvitePreflight {
    Settled(SpaceMembershipMutationOutcome),
    Proceed(Box<InviteWork>),
}

struct InviteWork {
    role: SpaceRole,
    invite_id: String,
    authority_event_id: String,
    claim_handle: String,
    binding: RuntimeAccountBinding,
    existing: Option<facets_store::StoredInviteAuthorityRecord>,
    grant: crate::runtime_foundation::space_grant_contracts::SpaceSyncGrant,
}

impl<H: SpacesReadModelRuntimeHost + ?Sized> RuntimeSpacesReadModel<'_, H> {
    pub fn load_pending_space_invites(
        &self,
    ) -> Result<QueryPendingSpaceInvitesResponse, RuntimeStoreAccessError> {
        self.load_pending_space_invites_at_unix_ms(
            facets_clock_entropy::positive_unix_time_ms().ok_or(RuntimeStoreAccessError::Store(
                StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                },
            ))?,
        )
    }

    #[cfg(feature = "test-support")]
    pub fn test_support_load_pending_space_invites_at_unix_ms(
        &self,
        now_unix_ms: u64,
    ) -> Result<QueryPendingSpaceInvitesResponse, RuntimeStoreAccessError> {
        self.load_pending_space_invites_at_unix_ms(now_unix_ms)
    }

    pub(crate) fn load_pending_space_invites_at_unix_ms(
        &self,
        now_unix_ms: u64,
    ) -> Result<QueryPendingSpaceInvitesResponse, RuntimeStoreAccessError> {
        let state = self
            .authority
            .lock_state()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeStoreAccessError::SyncGateFailed {
                    state: crate::runtime_foundation::command_status::LocalRuntimeState::Error,
                    reason: crate::SyncGateRefusal::RuntimeStateUnavailable,
                },
            )?;
        let state = state
            .provider_available_or_lock_state(self.host)
            .map_err(|(state, reason)| RuntimeStoreAccessError::SyncGateFailed { state, reason })?;
        if *state == crate::runtime_foundation::command_status::LocalRuntimeState::Locked {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: *state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::HostLocalRoot(
                        crate::runtime_foundation::local_authority_contracts::HostLocalRootReason::LocalUnlockRequired,
                    ),
                ),
            });
        }
        if *state == crate::runtime_foundation::command_status::LocalRuntimeState::Error {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: *state,
                reason: crate::SyncGateRefusal::RuntimeError,
            });
        }
        drop(state);
        self.host.ensure_local_store_open()?;
        let lock_error_state = self.authority.state();
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                },
            )?
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            })?;
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            })?;
        let mut store = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(RuntimeStoreAccessError::Store)?;
        let mut invites = store
            .load_pending_invite_authority_records_for_claim_handles(
                &binding.verified_email_claim_handles,
            )
            .map_err(RuntimeStoreAccessError::from)?;
        let delivered_invites = store
            .load_pending_delivered_invite_authority_records()
            .map_err(RuntimeStoreAccessError::from)?;
        let mut seen_invite_ids = invites
            .iter()
            .map(|invite| invite.invite_id.clone())
            .collect::<BTreeSet<_>>();
        for invite in delivered_invites {
            if seen_invite_ids.insert(invite.invite_id.clone()) {
                invites.push(invite);
            }
        }
        let claimed_invites = store
            .load_claimed_invite_authority_summaries_for_recipient_account(&binding.account_id)
            .map_err(RuntimeStoreAccessError::from)?;
        let identity_assertion_publication =
            identity_assertion_publication_unavailable_reason(store.as_mut(), &binding)
                .map_err(RuntimeStoreAccessError::from)?;
        let mut processing = Vec::new();
        for invite in claimed_invites {
            let relay_material = store
                .load_delivered_invite_relay_material(&invite.invite_id)
                .map_err(RuntimeStoreAccessError::from)?;
            let inviter_display_name = relay_material
                .as_ref()
                .and_then(|material| material.inviter_display_name.clone());
            let display_space_name = relay_material
                .map(|material| material.space_display_name)
                .unwrap_or_else(|| "Shared Space".to_string());
            let processed = self
                .host
                .read_model_claimed_invite_already_applied(store.as_mut(), &invite)
                .map_err(RuntimeStoreAccessError::from)?;
            if processed
                && claimed_invite_has_readable_space(store.as_mut(), &invite)
                    .map_err(RuntimeStoreAccessError::from)?
            {
                continue;
            }
            let processing_state = if processed {
                "processed"
            } else if invite.expires_at_unix_ms <= now_unix_ms {
                "expired"
            } else {
                "waiting-for-authority"
            };
            processing.push(ProcessingSpaceInvite {
                invite_id: invite.invite_id,
                display_space_name,
                inviter_display_name,
                space_id: invite.space_id,
                role: space_role_label(invite.role).to_string(),
                accepted_at_unix_ms: invite
                    .claimed_at_unix_ms
                    .unwrap_or(invite.updated_at_unix_ms),
                expires_at_unix_ms: invite.expires_at_unix_ms,
                processing_state: processing_state.to_string(),
                invite_state: invite.invite_state,
            });
        }
        for invite in store.load_delivered_invite_authority_records_in_state(InviteState::Denied)? {
            let material = store.load_delivered_invite_relay_material(&invite.invite_id)?;
            let processing_state = "denied";
            processing.push(ProcessingSpaceInvite {
                invite_id: invite.invite_id,
                display_space_name: material
                    .as_ref()
                    .map(|material| material.space_display_name.clone())
                    .unwrap_or_else(|| "Shared Space".to_string()),
                inviter_display_name: material.and_then(|material| material.inviter_display_name),
                space_id: invite.space_id,
                role: space_role_label(invite.role).to_string(),
                accepted_at_unix_ms: invite
                    .claimed_at_unix_ms
                    .unwrap_or(invite.updated_at_unix_ms),
                expires_at_unix_ms: invite.expires_at_unix_ms,
                processing_state: processing_state.to_string(),
                invite_state: invite.invite_state,
            });
        }
        for invite in
            store.load_delivered_invite_authority_records_in_state(InviteState::Revoked)?
        {
            let material = store.load_delivered_invite_relay_material(&invite.invite_id)?;
            processing.push(ProcessingSpaceInvite {
                invite_id: invite.invite_id,
                display_space_name: material
                    .as_ref()
                    .map(|material| material.space_display_name.clone())
                    .unwrap_or_else(|| "Shared Space".to_string()),
                inviter_display_name: material.and_then(|material| material.inviter_display_name),
                space_id: invite.space_id,
                role: space_role_label(invite.role).to_string(),
                accepted_at_unix_ms: invite
                    .claimed_at_unix_ms
                    .unwrap_or(invite.updated_at_unix_ms),
                expires_at_unix_ms: invite.expires_at_unix_ms,
                processing_state: "cancelled".to_string(),
                invite_state: invite.invite_state,
            });
        }
        for invite in
            store.load_delivered_invite_authority_records_in_state(InviteState::Superseded)?
        {
            let material = store.load_delivered_invite_relay_material(&invite.invite_id)?;
            processing.push(ProcessingSpaceInvite {
                invite_id: invite.invite_id,
                display_space_name: material
                    .as_ref()
                    .map(|material| material.space_display_name.clone())
                    .unwrap_or_else(|| "Shared Space".to_string()),
                inviter_display_name: material.and_then(|material| material.inviter_display_name),
                space_id: invite.space_id,
                role: space_role_label(invite.role).to_string(),
                accepted_at_unix_ms: invite
                    .claimed_at_unix_ms
                    .unwrap_or(invite.updated_at_unix_ms),
                expires_at_unix_ms: invite.expires_at_unix_ms,
                processing_state: "superseded".to_string(),
                invite_state: invite.invite_state,
            });
        }
        for (ended_state, processing_state) in [
            (InviteState::SpaceClosed, "space-closed"),
            (InviteState::SentToOldDevice, "sent-to-old-device"),
        ] {
            for invite in store.load_delivered_invite_authority_records_in_state(ended_state)? {
                let material = store.load_delivered_invite_relay_material(&invite.invite_id)?;
                processing.push(ProcessingSpaceInvite {
                    invite_id: invite.invite_id,
                    display_space_name: material
                        .as_ref()
                        .map(|material| material.space_display_name.clone())
                        .unwrap_or_else(|| "Shared Space".to_string()),
                    inviter_display_name: material
                        .and_then(|material| material.inviter_display_name),
                    space_id: invite.space_id,
                    role: space_role_label(invite.role).to_string(),
                    accepted_at_unix_ms: invite
                        .claimed_at_unix_ms
                        .unwrap_or(invite.updated_at_unix_ms),
                    expires_at_unix_ms: invite.expires_at_unix_ms,
                    processing_state: processing_state.to_string(),
                    invite_state: invite.invite_state,
                });
            }
        }
        let mut pending_invites = Vec::new();
        for invite in invites {
            if invite
                .intended_recipient_binding
                .account_subject
                .as_deref()
                .is_some_and(|account_subject| account_subject != binding.account_id.as_str())
            {
                continue;
            }
            if !recipient_has_verified_inviter_pin(
                store.as_mut(),
                &binding.account_id,
                &invite.inviter_binding.account_subject,
            )
            .map_err(RuntimeStoreAccessError::from)?
            {
                continue;
            }
            let Some(claim_handle) = invite.intended_recipient_binding.claim_handle.clone() else {
                continue;
            };
            let Some(material) = store
                .load_delivered_invite_relay_material(&invite.invite_id)
                .map_err(RuntimeStoreAccessError::from)?
            else {
                continue;
            };
            if material.recipient_claim_handle != claim_handle {
                return Err(RuntimeStoreAccessError::Store(
                    StoreError::InvalidInviteAdmissionState {
                        cause: facets_store::StoreInviteAdmissionCause::Direct,
                    },
                ));
            }
            let rejoining = store
                .load_host_space_structure_record(&invite.space_id)
                .map_err(RuntimeStoreAccessError::from)?
                .is_some();
            pending_invites.push(PendingSpaceInvite {
                invite_id: invite.invite_id,
                display_space_name: material.space_display_name,
                space_id: invite.space_id,
                rejoining,
                role: space_role_label(invite.role).to_string(),
                inviter_display_name: material.inviter_display_name,
                expires_at_unix_ms: invite.expires_at_unix_ms,
                invite_state: invite.invite_state,
            });
        }

        drop(store);
        let delivered_invite_discovery =
            self.host
                .delivered_invite_discovery_snapshot()
                .map_err(|reason| RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason,
                })?;
        Ok(QueryPendingSpaceInvitesResponse {
            invites: pending_invites,
            processing,
            identity_assertion_publication,
            delivered_invite_discovery,
        })
    }

    pub fn invite_space_member(
        &self,
        request: InviteSpaceMemberRequest,
        expected_authority_fingerprint: Option<&str>,
    ) -> Result<SpaceMembershipMutationOutcome, SpaceInviteMutationError> {
        const SAVE_ATTEMPTS: usize = 3;
        let mut attempt = 1;
        let result = loop {
            match self.save_invite_for_delivery(request.clone(), expected_authority_fingerprint) {
                Ok(InviteSave::Saved(outcome)) => break Ok(outcome),
                Ok(InviteSave::BasisMoved(_)) if attempt < SAVE_ATTEMPTS => attempt += 1,
                Ok(InviteSave::BasisMoved(error)) | Err(error) => break Err(error),
            }
        };
        if let Err(error) = &result {
            self.diagnostics.record_runtime_local_failure(
                "membership-transition",
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            );
        }
        result
    }

    pub fn cancel_space_invite(
        &self,
        request: CancelSpaceInviteRequest,
    ) -> Result<SpaceMembershipMutationOutcome, SpaceInviteMutationError> {
        let account_binding_required = RuntimeStoreAccessError::SyncGateFailed {
            state: self.authority.state(),
            reason: crate::SyncGateRefusal::Security(
                crate::SecurityFailureCode::AccountBindingRequired,
            ),
        };
        let Some(binding) = (match self.authority.lock_account_binding() {
            Ok(binding) => binding.clone(),
            Err(std::sync::PoisonError { .. }) => None,
        }) else {
            return Err(account_binding_required.into());
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return Err(
                RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                    cause: facets_store::StoreUnavailableCause::Direct,
                    prior_cause: None,
                })
                .into(),
            );
        };
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
            RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }),
        )?;
        let Some(invite) = store
            .load_invite_authority_record(&request.invite_id)
            .map_err(RuntimeStoreAccessError::from)?
            .filter(|invite| {
                invite.space_id == request.space_id
                    && invite.inviter_binding.account_subject == binding.account_id
            })
        else {
            return cancel_held_invite(
                &mut **store,
                self.host,
                self.diagnostics,
                &request,
                &binding.account_id,
                now_unix_ms,
            );
        };
        if !store
            .cancel_invite_authority_record(&invite.invite_id, now_unix_ms)
            .map_err(RuntimeStoreAccessError::from)?
        {
            return Err(SpaceInviteMutationError::Admission(
                crate::InviteAdmissionRefusal::InviteInvalid,
            ));
        }
        Ok(SpaceMembershipMutationOutcome::Applied)
    }

    pub fn existing_invite_outcome(
        &self,
        request: &InviteSpaceMemberRequest,
    ) -> Result<Option<SpaceMembershipMutationOutcome>, SpaceInviteMutationError> {
        let result = self
            .invite_preflight(request)
            .map(|preflight| match preflight {
                InvitePreflight::Settled(outcome) => Some(outcome),
                InvitePreflight::Proceed(_) => None,
            });
        if let Err(error) = &result {
            self.diagnostics.record_runtime_local_failure(
                "membership-transition",
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                error.diagnostic_class(),
                error.diagnostic_retryable(),
            );
        }
        result
    }

    fn invite_preflight(
        &self,
        request: &InviteSpaceMemberRequest,
    ) -> Result<InvitePreflight, SpaceInviteMutationError> {
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            })?;
        let role = parse_invite_role(&request.role)?;
        let email = normalize_email(&request.email)?;
        if email.is_empty() {
            return Err(RuntimeStoreAccessError::Store(StoreError::Validation(
                facets_store::StoreValidationFailure::SpaceInviteEmailIsInvalid,
            ))
            .into());
        }
        let (invite_id, authority_event_id) =
            invite_identity_for_client_mutation(Some(request.client_mutation_id.as_str()))?;
        let claim_handle = email_claim_handle_for_address(&email);
        let lock_error_state = self.authority.state();
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(
                |std::sync::PoisonError { .. }| RuntimeStoreAccessError::SyncGateFailed {
                    state: lock_error_state,
                    reason: crate::SyncGateRefusal::Security(
                        crate::SecurityFailureCode::AccountBindingRequired,
                    ),
                },
            )?
            .clone()
            .ok_or(RuntimeStoreAccessError::SyncGateFailed {
                state: lock_error_state,
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::AccountBindingRequired,
                ),
            })?;
        let (existing, admission_rejection) = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_unavailable(self.diagnostics)
                .map_err(RuntimeStoreAccessError::Store)?;
            let existing = store
                .load_invite_authority_record(&invite_id)
                .map_err(RuntimeStoreAccessError::from)?;
            let admission_rejection = if existing
                .as_ref()
                .is_some_and(|invite| invite.invite_state == InviteState::Denied)
            {
                store
                    .load_invite_admission_rejection(&invite_id)
                    .map_err(RuntimeStoreAccessError::from)?
            } else {
                None
            };
            (existing, admission_rejection)
        };
        if let Some(existing) = existing.as_ref() {
            if existing.invite_state == InviteState::Denied && admission_rejection.is_some() {
                if existing.space_id != request.space_id
                    || existing.role != role
                    || existing.inviter_binding.account_subject != binding.account_id
                    || existing.intended_recipient_binding.claim_handle.as_deref()
                        != Some(claim_handle.as_str())
                {
                    return Err(RuntimeStoreAccessError::Store(StoreError::Validation(
                        facets_store::StoreValidationFailure::DeniedSpaceInviteIntentConflict,
                    ))
                    .into());
                }
                return Err(RuntimeStoreAccessError::SyncGateFailed {
                    state: self.authority.state(),
                    reason: crate::SyncGateRefusal::MemberLimitExceeded,
                }
                .into());
            }
            if matches!(
                existing.invite_state,
                InviteState::PreAdmitted | InviteState::Claimed
            ) {
                if existing.space_id != request.space_id
                    || existing.role != role
                    || existing.inviter_binding.account_subject != binding.account_id
                    || existing.intended_recipient_binding.claim_handle.as_deref()
                        != Some(claim_handle.as_str())
                {
                    return Err(RuntimeStoreAccessError::Store(StoreError::Validation(
                        facets_store::StoreValidationFailure::PreAdmittedSpaceInviteIntentConflict,
                    ))
                    .into());
                }
                return Ok(InvitePreflight::Settled(
                    SpaceMembershipMutationOutcome::Replayed,
                ));
            }
        }
        let grant = self.host.current_local_surface_grant(&request.space_id)?;
        Ok(InvitePreflight::Proceed(Box::new(InviteWork {
            role,
            invite_id,
            authority_event_id,
            claim_handle,
            binding,
            existing,
            grant,
        })))
    }

    fn save_invite_for_delivery(
        &self,
        request: InviteSpaceMemberRequest,
        expected_authority_fingerprint: Option<&str>,
    ) -> Result<InviteSave, SpaceInviteMutationError> {
        let InviteWork {
            role,
            invite_id,
            authority_event_id,
            claim_handle,
            binding,
            existing,
            grant,
        } = match self.invite_preflight(&request)? {
            InvitePreflight::Settled(outcome) => return Ok(InviteSave::Saved(outcome)),
            InvitePreflight::Proceed(work) => *work,
        };
        let authority = self.project_current_space_authority(&request.space_id)?;
        let denial_reason = invite_mutation_denial_reason(&authority);
        if let Some(reason) = denial_reason {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason,
            }
            .into());
        }
        if !facets_runtime_foundation::membership_policy::MembershipLifecycle::can_assign_role(
            authority.current_role,
            role,
        ) {
            return Err(RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::OwnerAuthorityRequired,
                ),
            }
            .into());
        }
        let device_binding_id = self.host.read_model_device_binding_id().map_err(|error| {
            RuntimeStoreAccessError::SyncGateFailed {
                state: self.authority.state(),
                reason: error.into(),
            }
        })?;
        let accepted_epoch = authority.snapshot.authority.accepted_epoch;
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
            RuntimeStoreAccessError::Store(StoreError::StoreUnavailable {
                cause: facets_store::StoreUnavailableCause::Direct,
                prior_cause: None,
            }),
        )?;
        let mut expires_at_unix_ms =
            now_unix_ms.saturating_add(facets_store::PENDING_EMAIL_INVITE_EXPIRY_MS);
        let mut outcome = SpaceMembershipMutationOutcome::Applied;
        let recipient_account_subject = existing
            .as_ref()
            .and_then(|existing| existing.intended_recipient_binding.account_subject.clone());
        if let Some(existing) = existing {
            if existing.space_id != request.space_id
                || existing.role != role
                || existing.accepted_epoch != accepted_epoch
                || existing.authority_event_id != authority_event_id
                || existing.inviter_binding.participant_id != authority.current_participant_id
                || existing.inviter_binding.device_id != grant.device_id
                || existing.inviter_binding.device_binding_id != device_binding_id
                || existing.inviter_binding.account_subject != binding.account_id
                || existing.actor_binding.participant_id != authority.current_participant_id
                || existing.actor_binding.device_id != grant.device_id
                || existing.actor_binding.device_binding_id != device_binding_id
                || existing.actor_binding.account_subject != binding.account_id
                || existing.intended_recipient_binding.claim_handle.as_deref()
                    != Some(claim_handle.as_str())
            {
                return Err(RuntimeStoreAccessError::Store(StoreError::Validation(
                    facets_store::StoreValidationFailure::PendingSpaceInviteIntentConflict,
                ))
                .into());
            }
            if existing.invite_state != InviteState::Pending {
                return Err(RuntimeStoreAccessError::Store(StoreError::Validation(facets_store::StoreValidationFailure::SpaceInviteClientMutationIdIsNoLongerPending))
                .into());
            }
            if existing.expires_at_unix_ms <= now_unix_ms {
                return Err(RuntimeStoreAccessError::Store(StoreError::Validation(
                    facets_store::StoreValidationFailure::SpaceInviteClientMutationIdIsExpired,
                ))
                .into());
            }
            expires_at_unix_ms = existing.expires_at_unix_ms;
            outcome = SpaceMembershipMutationOutcome::Replayed;
        }
        let record = NewInviteAuthorityRecord {
            invite_id: invite_id.clone(),
            space_id: request.space_id.clone(),
            role,
            accepted_epoch,
            authority_event_id: authority_event_id.clone(),
            canonical_payload_hash: bind_invite_canonical_payload(
                &invite_id,
                &request.space_id,
                role,
                accepted_epoch,
                &authority.current_participant_id,
                &grant.device_id,
                &device_binding_id,
                &binding.account_id,
                recipient_account_subject.as_deref(),
                Some(claim_handle.as_str()),
                &authority_event_id,
                &authority.current_participant_id,
                &grant.device_id,
                &device_binding_id,
                &binding.account_id,
                None,
                None,
                None,
                None,
                None,
                None,
            )
            .map_err(|error| {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SYNC_SOURCE_SPACES_INVITE_CANONICAL_BINDING,
                    {
                        self.diagnostics.record_invite_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                            &error,
                        );
                        facets_runtime_foundation::diagnostics::invite_admission_error_class(&error)
                    },
                    false,
                );
                RuntimeStoreAccessError::Store(StoreError::InvalidInviteAdmissionState {
                    cause: facets_store::StoreInviteAdmissionCause::Direct,
                })
            })?,
            invite_state: InviteState::Pending,
            inviter_binding: InviterAuthorityBinding {
                space_id: request.space_id.clone(),
                participant_id: authority.current_participant_id.clone(),
                device_id: grant.device_id.clone(),
                device_binding_id: device_binding_id.clone(),
                account_subject: binding.account_id.clone(),
                accepted_epoch,
            },
            actor_binding: AuthorityActorBinding {
                participant_id: authority.current_participant_id,
                device_id: grant.device_id,
                device_binding_id,
                account_subject: binding.account_id,
            },
            delegation_authority_event_id: None,
            expected_joiner_bootstrap_control_event_id: None,
            intended_recipient_binding: IntendedRecipientBinding {
                account_subject: recipient_account_subject,
                claim_handle: Some(claim_handle),
            },
            expires_at_unix_ms,
            claimed_at_unix_ms: None,
            claimed_by_participant_id: None,
            claimed_by_device_id: None,
            claimed_by_device_binding_id: None,
            claimed_by_device_signing_public_key: None,
            key_package_bytes: None,
            claimant_identity_assertion_bytes: None,
        };

        let report = self
            .host
            .save_space_invite(record, expected_authority_fingerprint);
        match report.outcome {
            Ok(SpaceInviteIssuance::Issued) => Ok(InviteSave::Saved(outcome)),
            Ok(SpaceInviteIssuance::AdmissionPending) => {
                Ok(InviteSave::Saved(SpaceMembershipMutationOutcome::Pending))
            }
            Err(
                error @ SpaceInviteMutationError::Gate(crate::SyncGateRefusal::Security(
                    crate::SecurityFailureCode::OwnerAuthorityRequired,
                )),
            ) => Ok(InviteSave::BasisMoved(error)),
            Err(error) => Err(error),
        }
    }
}

pub use facets_runtime_foundation::runtime_foundation::space_mutation_contracts::SpaceInviteMutationError;

enum InviteSave {
    Saved(SpaceMembershipMutationOutcome),
    BasisMoved(SpaceInviteMutationError),
}

fn cancel_held_invite<H>(
    store: &mut dyn crate::LocalRuntimeStore,
    host: &H,
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    request: &CancelSpaceInviteRequest,
    account_subject: &str,
    now_unix_ms: u64,
) -> Result<SpaceMembershipMutationOutcome, SpaceInviteMutationError>
where
    H: crate::runtime_capabilities::RuntimeInvitedParticipantDerivation + ?Sized,
{
    use facets_runtime_foundation::{AccountInvitesContents, AccountRecordContents};
    let invite_required =
        SpaceInviteMutationError::Admission(crate::InviteAdmissionRefusal::InviteRequired);
    let mut held =
        AccountInvitesContents::load_held(store).map_err(RuntimeStoreAccessError::from)?;
    let Some(entry) = held
        .open_in_space(store, &request.space_id, now_unix_ms, host)
        .map_err(RuntimeStoreAccessError::from)?
        .into_iter()
        .find(|entry| entry.invite_id == request.invite_id)
    else {
        return Err(invite_required);
    };
    let adopted = entry
        .sibling_invite(account_subject)
        .and_then(|(record, envelope)| {
            store.adopt_sibling_issued_invite(record, envelope, now_unix_ms)
        });
    match adopted {
        Ok(_) => {}
        Err(facets_store::InviteAdmissionError::Store(error)) => {
            return Err(RuntimeStoreAccessError::from(error).into())
        }
        Err(error) => {
            diagnostics.record_invite_error_causes(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                &error,
            );
            return Err(invite_required);
        }
    }
    if !store
        .cancel_invite_authority_record(&request.invite_id, now_unix_ms)
        .map_err(RuntimeStoreAccessError::from)?
    {
        return Err(SpaceInviteMutationError::Admission(
            crate::InviteAdmissionRefusal::InviteInvalid,
        ));
    }
    for entry in held
        .invites
        .iter_mut()
        .filter(|entry| entry.invite_id == request.invite_id)
    {
        entry.state = facets_runtime_foundation::AccountInviteState::Ended;
    }
    held.save_held(store, true)
        .map_err(RuntimeStoreAccessError::from)?;
    Ok(SpaceMembershipMutationOutcome::Applied)
}

fn identity_assertion_publication_unavailable_reason(
    store: &mut dyn LocalRuntimeStore,
    binding: &RuntimeAccountBinding,
) -> Result<Option<IdentityAssertionPublicationStatus>, StoreError> {
    Ok(Some(
        store
            .load_identity_assertion_publication_state(&binding.account_id)?
            .map_or(IdentityAssertionPublicationStatus::Pending, |state| {
                state.status
            }),
    )
    .filter(|status| *status != IdentityAssertionPublicationStatus::Published))
}

fn normalize_email(email: &str) -> Result<String, RuntimeStoreAccessError> {
    let normalized = email.trim().to_lowercase();
    if normalized.contains('@') {
        return Ok(normalized);
    }

    Err(RuntimeStoreAccessError::Store(StoreError::Validation(
        facets_store::StoreValidationFailure::SpaceInviteEmailIsInvalid,
    )))
}

fn parse_invite_role(role: &str) -> Result<SpaceRole, RuntimeStoreAccessError> {
    match role {
        "admin" => Ok(SpaceRole::Admin),
        "member" => Ok(SpaceRole::Member),
        "viewer" => Ok(SpaceRole::Viewer),
        _ => Err(RuntimeStoreAccessError::SyncGateFailed {
            state: LocalRuntimeState::LocalStoreOpen,
            reason: crate::SyncGateRefusal::InvalidRole,
        }),
    }
}

fn invite_identity_for_client_mutation(
    client_mutation_id: Option<&str>,
) -> Result<(String, String), RuntimeStoreAccessError> {
    let Some(client_mutation_id) = client_mutation_id else {
        return Ok((
            facets_crypto::generate_prefixed_id("invite"),
            facets_crypto::generate_prefixed_id("invite-event"),
        ));
    };
    let Ok(client_mutation_id) = facets_crypto::ClientMutationId::parse(client_mutation_id) else {
        return Err(RuntimeStoreAccessError::Store(StoreError::Validation(
            facets_store::StoreValidationFailure::SpaceInviteClientMutationIdIsInvalid,
        )));
    };
    let suffix =
        facets_crypto::space_invite_client_mutation_id_sha256_hex(client_mutation_id.as_str());
    Ok((
        format!("invite-client-{suffix}"),
        format!("invite-event-client-{suffix}"),
    ))
}

pub(super) fn claimed_invite_has_readable_space(
    store: &mut dyn crate::LocalRuntimeStore,
    invite: &StoredClaimedInviteAuthoritySummary,
) -> Result<bool, StoreError> {
    let Some(structure) = store.load_host_space_structure_record(&invite.space_id)? else {
        return Ok(false);
    };
    if !structure.is_visible {
        return Ok(false);
    }
    let Some(snapshot) = store.load_space_capability_snapshot(&invite.space_id)? else {
        return Ok(false);
    };
    let Some(account_subject) = invite.intended_recipient_binding.account_subject.as_deref() else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };
    let Some(participant_id) = invite.claimed_by_participant_id.as_deref() else {
        return Err(StoreError::InvalidInviteAdmissionState {
            cause: facets_store::StoreInviteAdmissionCause::Direct,
        });
    };
    Ok(snapshot.members.iter().any(|member| {
        member.participant_id == participant_id
            && member.account_subject == account_subject
            && member_is_visible(member, snapshot.authority.accepted_epoch)
    }))
}
