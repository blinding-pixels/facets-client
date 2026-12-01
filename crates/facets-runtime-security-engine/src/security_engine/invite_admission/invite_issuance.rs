use super::{
    claim_secret_commitment_sha256, encode_delivered_invite_envelope_package,
    issue_signed_invite_envelope, openmls_device_signing_key_pair_from_bytes,
    ClaimedInvitePostCommitEvidence, DeliveredInviteEnvelopePackage, InviteAdmissionCeremony,
    InviteEnvelopeLifecycleState, JoinBootstrapMarkerInput, SecurityFailure,
    SignedInviteEnvelopeIssueRequest, StoredInviteAuthorityRecord, StoredSyncKeyingEpoch,
};

impl InviteAdmissionCeremony<'_> {
    pub(crate) fn build_delivered_invite_envelope_package_bytes(
        &self,
        invite: &StoredInviteAuthorityRecord,
        claim_secret_preimage: &[u8],
        member_registration_token: &[u8],
        space_display_name: &str,
        inviter_display_name: Option<&str>,
        inviter_wake_address: String,
    ) -> Result<Vec<u8>, SecurityFailure> {
        if claim_secret_preimage.is_empty() {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        let device_identity_record = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            let local_device_id = store
                .load_local_account_bootstrap_record(&invite.inviter_binding.account_subject)
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_ISSUANCE_BOOTSTRAP_LOAD,
                        {
                            if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                                diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                    &error,
                                );
                            }
                            error.diagnostic_class()
                        },
                        error.diagnostic_retryable(),
                    );

                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                })?
                .map(|bootstrap| bootstrap.device_id)
                .ok_or_else(|| {
                    SecurityFailure::new(crate::SecurityFailureCode::DeviceAuthorityRequired)
                })?;
            store
                .load_local_device_identity_certificate_record(
                    &invite.inviter_binding.account_subject,
                    &local_device_id,
                    &invite.inviter_binding.device_binding_id,
                )
                .map_err(|error| {
                    self.security.record_runtime_local_failure(
                        "invite-relay-upload",
                        crate::RuntimeDiagnosticStage::INVITER_ENVELOPE_SOURCE_LOAD,
                        {
                            if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                                diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                    &error,
                                );
                            }
                            crate::runtime_sync_store_error_class(&error)
                        },
                        matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
                    );
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                })?
                .ok_or_else(|| {
                    SecurityFailure::new(crate::SecurityFailureCode::DeviceAuthorityRequired)
                })?
        };
        let device_identity_signer = openmls_device_signing_key_pair_from_bytes(
            device_identity_record.device_identity_private_key,
            device_identity_record.device_identity_public_key,
        )
        .map_err(|error| {
            self.security.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_ISSUANCE_DEVICE_SIGNER,
                crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                false,
            );

            SecurityFailure::new(crate::SecurityFailureCode::DeviceAuthorityRequired)
        })?;
        let claim_handle = invite
            .intended_recipient_binding
            .claim_handle
            .clone()
            .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
        let envelope_bytes = issue_signed_invite_envelope(
            &device_identity_signer,
            SignedInviteEnvelopeIssueRequest {
                envelope_id: invite.invite_id.clone(),
                space_id: invite.space_id.clone().into_string(),
                space_display_name: space_display_name.to_string(),
                inviter_display_name: inviter_display_name.map(str::to_string),
                role: super::space_role_wire_value(invite.role).to_string(),
                accepted_epoch: invite.accepted_epoch,
                authority_event_id: invite.authority_event_id.clone(),
                recipient_claim_handle: claim_handle.clone(),
                issued_at_unix_ms: invite
                    .expires_at_unix_ms
                    .checked_sub(facets_crypto::FACETS_PENDING_INVITE_EXPIRY_MS)
                    .ok_or_else(|| {
                        SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
                    })?,
                expires_at_unix_ms: invite.expires_at_unix_ms,
                inviter_account_id: invite.inviter_binding.account_subject.clone(),
                inviter_participant_id: invite.inviter_binding.participant_id.clone(),
                inviter_device_id: invite.inviter_binding.device_id.clone(),
                inviter_device_binding_id: invite.inviter_binding.device_binding_id.clone(),
                nonce: uuid::Uuid::new_v4().as_bytes().to_vec(),
                claim_secret_commitment_sha256: claim_secret_commitment_sha256(
                    claim_secret_preimage,
                ),
                device_identity_certificate_bytes: device_identity_record
                    .device_identity_certificate_bytes,
            },
        )
        .map_err(|error| {
            self.security.record_runtime_local_failure(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                crate::diagnostics::runtime_signed_invite_envelope_error_class(&error),
                false,
            );
            SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
        })?;
        encode_delivered_invite_envelope_package(&DeliveredInviteEnvelopePackage {
            signed_invite_envelope_bytes: envelope_bytes,
            envelope_id: invite.invite_id.clone(),
            recipient_claim_handle: claim_handle,
            claim_secret_preimage: claim_secret_preimage.to_vec(),
            member_registration_token: member_registration_token.to_vec(),
            expires_at_unix_ms: invite.expires_at_unix_ms,
            lifecycle_state: InviteEnvelopeLifecycleState::Pending,
            consumed_at_unix_ms: None,
            revoked_at_unix_ms: None,
            inviter_wake_address: Some(inviter_wake_address),
        })
        .map_err(|error| {
            self.security.record_runtime_local_failure(
                "invite-membership-admission",
                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                crate::diagnostics::runtime_delivered_invite_material_error_class(&error),
                false,
            );
            SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
        })
    }

    pub(crate) fn complete_claimed_invite_post_reconciliation(
        &self,
        evidence: ClaimedInvitePostCommitEvidence,
        persisted_epoch: &StoredSyncKeyingEpoch,
    ) -> Result<JoinBootstrapMarkerInput, SecurityFailure> {
        let invite = evidence.invite();
        let (Some(claimed_signing_public_key), Some(key_package_bytes)) = (
            invite.claimed_by_device_signing_public_key.as_deref(),
            invite.key_package_bytes.as_deref(),
        ) else {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        };
        let observation = facets_store::verify_invite_membership_active_observation(
            &invite.invite_id,
            persisted_epoch.created_at_unix_ms.max(1),
            &persisted_epoch.epoch,
            claimed_signing_public_key,
        )
        .map_err(|error| {
            let diagnostic_error = crate::RuntimeStoreAccessError::Store(error);
            self.security.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_ISSUANCE_MEMBERSHIP_OBSERVATION,
                {
                    if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                        diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                            &diagnostic_error,
                        );
                    }
                    diagnostic_error.diagnostic_class()
                },
                diagnostic_error.diagnostic_retryable(),
            );

            SecurityFailure::new(crate::SecurityFailureCode::OpenmlsMembershipObservationFailed)
        })?;
        let mut store = self.store.main_store_handle_lock().map_err(|error| {
            self.security
                .record_runtime_operation_error(error.diagnostic());
            {
                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            }
        })?;
        let pruned = store
            .prune_invite_after_membership_active(&observation)
            .map_err(|error| {
                let error = crate::RuntimeStoreAccessError::Store(error);
                self.security.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                    crate::RuntimeDiagnosticErrorClass::SECURITY_INVITE_ISSUANCE_PRUNE,
                    {
                        if let Some(diagnostics) = self.security.diagnostics_recorder_handle() {
                            diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                &error,
                            );
                        }
                        error.diagnostic_class()
                    },
                    error.diagnostic_retryable(),
                );

                SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
            })?;
        let expected_key_package_hash =
            facets_crypto::mls_key_package_sha256_hex(key_package_bytes);
        if pruned.key_package_bytes.is_some()
            || pruned.pruned_key_package_bytes_sha256.as_deref()
                != Some(expected_key_package_hash.as_str())
            || pruned.retained_material_prune_outcome.as_deref()
                != Some(facets_store::INVITE_MATERIAL_PRUNE_OUTCOME_MEMBERSHIP_ACTIVE)
        {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::InviteInvalid,
            ));
        }
        drop(store);
        Ok(evidence.into_join_bootstrap_marker())
    }
}
