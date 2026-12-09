use super::{
    bind_invite_canonical_payload, map_delivered_invite_materialization_failure,
    map_invite_admission_failure, parse_delivered_invite_envelope_package,
    space_role_from_wire_value, stored_invite_from_new_within_security_engine,
    unverified_routing_fields_from_signed_invite_envelope, InviteAdmissionCeremony, InviteState,
    NewDeliveredInviteRelayMaterial, NewInviteAuthorityRecord,
    PreparedDeliveredInviteMaterialization, SecurityFailure, SpaceDeviceState,
    SpaceMembershipState, StoredDeliveredInviteRelayMaterial, StoredInviteAuthorityRecord,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;

impl InviteAdmissionCeremony<'_> {
    pub(crate) fn prepare_delivered_invite_materialization(
        &self,
        binding: &RuntimeAccountBinding,
        invite_id: &str,
        delivered_envelope_package_bytes: &[u8],
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<Option<PreparedDeliveredInviteMaterialization>, SecurityFailure> {
        let delivered_package = parse_delivered_invite_envelope_package(
            delivered_envelope_package_bytes,
        )
        .map_err(|error| {
            self.security.record_runtime_local_failure(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
                crate::diagnostics::runtime_delivered_invite_material_error_class(&error),
                false,
            );
            SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
        })?;
        if delivered_package.envelope_id != invite_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        if uploaded_at_unix_ms == 0 || consumed_at_unix_ms == Some(0) {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            let existing_invite =
                store
                    .load_invite_authority_record(invite_id)
                    .map_err(|error| {
                        let error = crate::RuntimeStoreAccessError::Store(error);
                        self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_MATERIALIZATION_INVITE_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY, &error); } error.diagnostic_class() }, error.diagnostic_retryable());

                        SecurityFailure::new(
                            crate::SecurityFailureCode::StoreUnavailable,
                        )
                    })?;
            let existing_material = store
                .load_delivered_invite_relay_material(invite_id)
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_MATERIALIZATION_RELAY_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY, &error); } error.diagnostic_class() }, error.diagnostic_retryable());

                    SecurityFailure::new(
                        crate::SecurityFailureCode::StoreUnavailable,
                    )
                })?;
            if delivered_invite_already_materialized_or_conflicts(
                existing_invite,
                existing_material,
                delivered_envelope_package_bytes,
                &delivered_package.recipient_claim_handle,
            )? {
                return Ok(None);
            }
        }
        let routing = unverified_routing_fields_from_signed_invite_envelope(
            &delivered_package.signed_invite_envelope_bytes,
        )
        .map_err(|error| {
            self.security.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_MATERIALIZATION_ROUTING_DECODE,
                crate::diagnostics::runtime_signed_invite_envelope_error_class(&error),
                false,
            );

            SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
        })?;
        if routing.envelope_id != delivered_package.envelope_id
            || routing.recipient_claim_handle != delivered_package.recipient_claim_handle
            || routing.expires_at_unix_ms != delivered_package.expires_at_unix_ms
        {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        let role = space_role_from_wire_value(&routing.role)?;
        let inviter_participant_id = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            let snapshot = store
                .load_space_capability_snapshot(&facets_sync::SpaceId::from(
                    routing.space_id.as_str(),
                ))
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_MATERIALIZATION_CAPABILITY_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY, &error); } error.diagnostic_class() }, error.diagnostic_retryable());

                    SecurityFailure::new(
                        crate::SecurityFailureCode::StoreUnavailable,
                    )
                })?;
            if let Some(snapshot) = snapshot.filter(|snapshot| {
                MembershipLifecycle::recipient_has_active_admission_in_snapshot(
                    snapshot,
                    &binding.account_id,
                )
            }) {
                if snapshot.authority.accepted_epoch != routing.accepted_epoch {
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::SyncEpochMismatch,
                    ));
                }
                let member = snapshot
                    .members
                    .iter()
                    .find(|member| {
                        member.account_subject == routing.inviter_account_id
                            && member.participant_id == routing.inviter_participant_id
                            && member.membership_state == SpaceMembershipState::Active
                            && facets_runtime_foundation::membership_policy::MembershipLifecycle::resolve_member_access(
                                member,
                                member,
                                routing.accepted_epoch,
                            )
                            .can_read
                    })
                    .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
                let device = snapshot
                    .devices
                    .iter()
                    .find(|device| {
                        device.account_subject == routing.inviter_account_id
                            && device.participant_id == member.participant_id
                            && device.device_id == routing.inviter_device_id
                            && device.device_binding_id == routing.inviter_device_binding_id
                            && device.device_state == SpaceDeviceState::Active
                            && MembershipLifecycle::epoch_is_active(
                                device.admitted_at_epoch,
                                device.revoked_at_epoch,
                                routing.accepted_epoch,
                            )
                    })
                    .ok_or_else(|| {
                        SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
                    })?;
                if device.participant_id != member.participant_id {
                    return Err(SecurityFailure::new(
                        crate::SecurityFailureCode::InviteInvalid,
                    ));
                }
            }
            routing.inviter_participant_id.clone()
        };
        let canonical_payload_hash = bind_invite_canonical_payload(
            &routing.envelope_id,
            &facets_sync::SpaceId::from(routing.space_id.as_str()),
            role,
            routing.accepted_epoch,
            &inviter_participant_id,
            &routing.inviter_device_id,
            &routing.inviter_device_binding_id,
            &routing.inviter_account_id,
            None,
            Some(&routing.recipient_claim_handle),
            &routing.authority_event_id,
            &inviter_participant_id,
            &routing.inviter_device_id,
            &routing.inviter_device_binding_id,
            &routing.inviter_account_id,
            None,
            None,
            None,
            None,
            None,
            None,
        )
        .map_err(map_invite_admission_failure)?;
        let invite = NewInviteAuthorityRecord {
            invite_id: routing.envelope_id.clone(),
            space_id: routing.space_id.clone().into(),
            role,
            accepted_epoch: routing.accepted_epoch,
            authority_event_id: routing.authority_event_id.clone(),
            canonical_payload_hash,
            invite_state: InviteState::Pending,
            inviter_binding: facets_store::InviterAuthorityBinding {
                space_id: routing.space_id.clone().into(),
                participant_id: inviter_participant_id.clone(),
                device_id: routing.inviter_device_id.clone(),
                device_binding_id: routing.inviter_device_binding_id.clone(),
                account_subject: routing.inviter_account_id.clone(),
                accepted_epoch: routing.accepted_epoch,
            },
            actor_binding: facets_store::AuthorityActorBinding {
                participant_id: inviter_participant_id,
                device_id: routing.inviter_device_id.clone(),
                device_binding_id: routing.inviter_device_binding_id.clone(),
                account_subject: routing.inviter_account_id.clone(),
            },
            delegation_authority_event_id: None,
            expected_joiner_bootstrap_control_event_id: None,
            intended_recipient_binding: facets_store::IntendedRecipientBinding {
                account_subject: None,
                claim_handle: Some(routing.recipient_claim_handle.clone()),
            },
            expires_at_unix_ms: routing.expires_at_unix_ms,
            claimed_at_unix_ms: None,
            claimed_by_participant_id: None,
            claimed_by_device_id: None,
            claimed_by_device_binding_id: None,
            claimed_by_device_signing_public_key: None,
            key_package_bytes: None,
            claimant_identity_assertion_bytes: None,
        };
        let provisional = stored_invite_from_new_within_security_engine(&invite);
        let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or_else(|| {
            SecurityFailure::new(crate::SecurityFailureCode::SystemTimeUnavailable)
        })?;
        Ok(Some(
            PreparedDeliveredInviteMaterialization::from_preparation(
                binding.account_id.clone(),
                delivered_package,
                invite,
                provisional,
                delivered_envelope_package_bytes.to_vec(),
                uploaded_at_unix_ms,
                consumed_at_unix_ms,
                now_unix_ms,
            ),
        ))
    }

    pub(crate) fn complete_delivered_invite_materialization(
        &self,
        prepared: PreparedDeliveredInviteMaterialization,
        inviter_assertion_bytes: &[u8],
    ) -> Result<bool, SecurityFailure> {
        let (
            invitee_account_subject,
            delivered_package,
            invite,
            provisional,
            delivered_envelope_package_bytes,
            sealed_admission_welcome,
            pre_admitted,
            uploaded_at_unix_ms,
            consumed_at_unix_ms,
            now_unix_ms,
        ) = prepared.into_materialization_parts();
        let verified_envelope = self
            .security
            .verify_delivered_invite_envelope_package_for_acceptance_with_pin_entry_id(
                self.store,
                &invitee_account_subject,
                &provisional,
                &delivered_package,
                inviter_assertion_bytes,
                now_unix_ms,
                format!(
                    "delivered-envelope-materialize-pin-{}-{}",
                    provisional.invite_id, provisional.authority_event_id
                ),
                "invite-discovery",
                crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
            )?;
        let verified_inviter_assertion = self
            .security
            .verify_countersigned_identity_assertion_for_runtime(
                self.store,
                inviter_assertion_bytes,
                "invite-discovery",
                crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
            )?;
        if verified_inviter_assertion.facets_account_id != verified_envelope.inviter_account_id {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::IdentityAssertionInvalid,
            ));
        }
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.security
                .record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        let existing_invite = store
            .load_invite_authority_record(&invite.invite_id)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_INVITE_RECHECK_LOAD,
                    {
                        if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                            diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
                                &error,
                            );
                        }
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?;
        let existing_material = store
            .load_delivered_invite_relay_material(&invite.invite_id)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_DELIVERED_RELAY_RECHECK_LOAD,
                    {
                        if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                            diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
                                &error,
                            );
                        }
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?;
        if delivered_invite_already_materialized_or_conflicts(
            existing_invite,
            existing_material,
            &delivered_envelope_package_bytes,
            &delivered_package.recipient_claim_handle,
        )? {
            return Ok(false);
        }
        let inviter_seeded = store
            .load_member_profile(&verified_inviter_assertion.facets_account_id)
            .and_then(|known| match known {
                Some(_) => Ok(false),
                None => store
                    .save_member_profile(
                        facets_store::MemberProfile {
                            account_subject: verified_inviter_assertion.facets_account_id.clone(),
                            revision: 0,
                            authority_generation: verified_inviter_assertion.authority_generation,
                            account_binding_public_key: verified_inviter_assertion
                                .account_binding_public_key
                                .clone(),
                            display_name: verified_envelope.inviter_display_name.clone(),
                            picture_jpeg: None,
                            verified_email: verified_inviter_assertion.verified_email.clone(),
                            wake_address: None,
                        },
                        0,
                    )
                    .map(|_| true),
            });
        if let Err(error) = inviter_seeded {
            drop(store);
            return Err(self.inviter_display_profile_failure({
                if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                    diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
                        &error,
                    );
                }
                crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error)
            }));
        }
        let diagnostics_invite_id = invite.invite_id.clone();
        let diagnostics_space_id = invite.space_id.clone();
        let materialization_result = store
            .save_verified_delivered_invite_authority_record_with_relay_material(
                invite,
                NewDeliveredInviteRelayMaterial {
                    invite_id: provisional.invite_id,
                    recipient_claim_handle: delivered_package.recipient_claim_handle,
                    space_display_name: verified_envelope.space_display_name,
                    inviter_display_name: verified_envelope.inviter_display_name,
                    package_bytes: delivered_envelope_package_bytes,
                    sealed_admission_welcome,
                    pre_admitted,
                    uploaded_at_unix_ms,
                    consumed_at_unix_ms,
                },
            );
        drop(store);
        if let Err(error) = &materialization_result {
            self.security.record_runtime_store_error(
                crate::RuntimeStoreErrorDiagnostic::from_invite_admission_error(
                    "delivered-invite-materialization-save",
                    diagnostics_invite_id,
                    diagnostics_space_id,
                    error,
                ),
            );
        }
        materialization_result
            .map(|_| true)
            .map_err(map_delivered_invite_materialization_failure)
    }

    fn inviter_display_profile_failure(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) -> SecurityFailure {
        self.security.record_runtime_local_failure(
            "invite-discovery",
            crate::RuntimeDiagnosticStage::INVITER_DISPLAY_PROFILE,
            error_class,
            false,
        );
        SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
    }
}

pub(super) fn delivered_invite_already_materialized_or_conflicts(
    existing_invite: Option<StoredInviteAuthorityRecord>,
    existing_material: Option<StoredDeliveredInviteRelayMaterial>,
    delivered_envelope_package_bytes: &[u8],
    recipient_claim_handle: &str,
) -> Result<bool, SecurityFailure> {
    match (existing_invite, existing_material) {
        (Some(_), Some(material))
            if material.package_bytes == delivered_envelope_package_bytes
                && material.recipient_claim_handle == recipient_claim_handle =>
        {
            Ok(true)
        }
        (Some(_), _) | (None, Some(_)) => Err(SecurityFailure::new(
            crate::SecurityFailureCode::InviteOriginConflict,
        )),
        (None, None) => Ok(false),
    }
}
