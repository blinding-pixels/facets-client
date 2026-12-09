use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::{
    AcceptDeliveredSpaceInvitePackageReport, AcceptDeliveredSpaceInvitePackageRequest,
    AcceptSpaceInviteRequest,
};
use facets_runtime_foundation::runtime_foundation::recipient_admission_contracts::{
    RecipientInviteAcceptanceFailure, RecipientInviteAcceptanceStage,
};
use facets_store::{
    InviteAdmissionError, InviteClaimRequest, InviteRelayPackageUploadKind, InviteState,
    NewInviteRelayPackageUpload, NewOpenMlsKeyPackageState, StoreError,
    VerifiedDeliveredInviteAcceptanceIntent,
};

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    fn reject_recipient_invite_acceptance(
        &self,
        state: LocalRuntimeState,
        failure: RecipientInviteAcceptanceFailure,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        if !failure.diagnostic_already_recorded() {
            self.diagnostics.record_runtime_operation_error(
                crate::RuntimeOperationErrorDiagnostic::local_for_operation(
                    "invite-recipient-acceptance",
                    failure.stage().diagnostic_stage(),
                    failure.error_class(),
                    failure.retryable(),
                ),
            );
        }
        AcceptDeliveredSpaceInvitePackageReport::unavailable(state, failure.public_reason())
    }

    fn settle_recipient_invite_sent_to_old_device(
        &self,
        state: LocalRuntimeState,
        invite_id: &str,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return AcceptDeliveredSpaceInvitePackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::INVITE_ADMISSION_PENDING,
            );
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return AcceptDeliveredSpaceInvitePackageReport::unavailable(
                state,
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            );
        };
        let settled = store.settle_recipient_invite_ended(
            invite_id,
            facets_store::InviteState::SentToOldDevice,
            now_unix_ms,
        );
        drop(store);
        match settled {
            Ok(_) => AcceptDeliveredSpaceInvitePackageReport::sent_to_old_device(state),
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    "invite-recipient-acceptance",
                    crate::RuntimeDiagnosticStage::INVITE_SENT_TO_OLD_DEVICE_SETTLEMENT,
                    {
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_SENT_TO_OLD_DEVICE_SETTLEMENT,
                            &error,
                        );
                        crate::runtime_sync_store_error_class(&error)
                    },
                    false,
                );
                AcceptDeliveredSpaceInvitePackageReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                )
            }
        }
    }

    pub fn accept_delivered_space_invite_package(
        &self,
        request: AcceptDeliveredSpaceInvitePackageRequest,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        self.accept_delivered_space_invite_package_with_authority_fingerprint(request, None, None)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn accept_delivered_space_invite_package_with_mls_artifact_transport(
        &self,
        request: AcceptDeliveredSpaceInvitePackageRequest,
        transport: &mut dyn crate::MlsArtifactReadTransport,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        self.accept_delivered_space_invite_package_with_authority_fingerprint(
            request,
            None,
            Some(transport),
        )
    }

    fn accept_delivered_space_invite_package_with_authority_fingerprint(
        &self,
        request: AcceptDeliveredSpaceInvitePackageRequest,
        expected_authority_fingerprint: Option<&str>,
        mut pre_admission_transport: Option<&mut dyn crate::MlsArtifactReadTransport>,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        if request.invite_id.trim().is_empty()
            || request.delivered_envelope_package_bytes.is_empty()
            || request.claim_secret_preimage.is_empty()
        {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::RequestValidation,
                    crate::RuntimeDiagnosticErrorClass::REQUIRED_REQUEST_FIELD_MISSING,
                    crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                    false,
                ),
            );
        }
        if expected_authority_fingerprint
            .is_some_and(|expected| self.authority.local_bridge_authority_fingerprint() != expected)
        {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::propagated(
                    RecipientInviteAcceptanceStage::AccountAuthority,
                    crate::RuntimeDiagnosticErrorClass::CLI_GRANT_STALE,
                ),
            );
        }
        if let Err(error) = self.host.ensure_local_store_open() {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::propagated(
                    RecipientInviteAcceptanceStage::LocalStore,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                ),
            );
        }
        let state = self.authority.state();
        if self
            .host
            .invite_relay_reachable(pre_admission_transport.as_deref_mut())
            .is_err_and(|error| error.relay_unreachable())
        {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::propagated(
                    RecipientInviteAcceptanceStage::RelayHealth,
                    crate::RuntimeDiagnosticErrorClass::CONNECTION_REQUIRED,
                ),
            );
        }
        let binding = match self.authority.required_account_binding() {
            Ok(binding) => binding,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::new(
                        RecipientInviteAcceptanceStage::AccountAuthority,
                        crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_MISSING,
                        error.diagnostic_class(),
                        false,
                    ),
                );
            }
        };
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::propagated(
                    RecipientInviteAcceptanceStage::AccountAuthority,
                    error.diagnostic_class(),
                ),
            );
        }
        let context = match self.host.current_context() {
            Ok(context) => context,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::propagated(
                        RecipientInviteAcceptanceStage::DeviceAuthority,
                        error.security_failure_diagnostic_class(),
                    ),
                );
            }
        };
        let current_device_id = match self
            .host
            .current_local_device_id_for_state(&binding.account_id, state)
        {
            Ok(device_id) => device_id,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::propagated(
                        RecipientInviteAcceptanceStage::DeviceAuthority,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                                &error,
                            );
                            error.diagnostic_class()
                        },
                    ),
                );
            }
        };
        let delivered_package = match self
            .host
            .parse_delivered_invite_package_for_recipient(&request.delivered_envelope_package_bytes)
        {
            Ok(package) => package,
            Err(error) => {
                let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_DELIVERED_PARSE,
                    error.security_failure_diagnostic_class(),
                    false,
                );
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::new(
                        RecipientInviteAcceptanceStage::DeliveredPackage,
                        crate::RuntimeDiagnosticErrorClass::PACKAGE_DECODE_FAILED,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        false,
                    ),
                );
            }
        };
        let Some(claimant_space_participant_id) = facets_crypto::invited_space_participant_id(
            &delivered_package.member_registration_token,
        ) else {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::DeliveredPackage,
                    crate::RuntimeDiagnosticErrorClass::PACKAGE_DECODE_FAILED,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    false,
                ),
            );
        };
        if !self
            .host
            .delivered_package_matches_invite_id(&delivered_package, &request.invite_id)
        {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::DeliveredPackage,
                    crate::RuntimeDiagnosticErrorClass::ENVELOPE_ID_MISMATCH,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    false,
                ),
            );
        }
        if !self.host.delivered_package_matches_claim_secret(
            &delivered_package,
            &request.claim_secret_preimage,
        ) {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::DeliveredPackage,
                    crate::RuntimeDiagnosticErrorClass::CLAIM_SECRET_MISMATCH,
                    crate::RuntimeDiagnosticErrorClass::AUTHORITY_EVENT_CONFLICT,
                    false,
                ),
            );
        }
        let now_unix_ms = match facets_clock_entropy::positive_unix_time_ms() {
            Some(now) => now,
            None => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::new(
                        RecipientInviteAcceptanceStage::ClaimLifecycle,
                        crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                        crate::RuntimeDiagnosticErrorClass::SYSTEM_TIME_UNAVAILABLE,
                        true,
                    ),
                );
            }
        };
        let (invite, participant_id, authority_event_id, invite_space_id) = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::STORE_LOCK_UNAVAILABLE,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                            true,
                        ),
                    );
                }
            };
            let loaded_invite = store.load_invite_authority_record(&request.invite_id);
            if let Ok(Some(invite)) = &loaded_invite {
                if let Err(error) = store.ensure_space_not_closed(&invite.space_id) {
                    drop(store);
                    let class = {
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        crate::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error)
                    };
                    let reason = if let StoreError::SyncGateFailed { reason, .. } = error {
                        crate::diagnostics::runtime_store_gate_diagnostic_class(reason)
                    } else {
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                    };
                    let propagated = RecipientInviteAcceptanceFailure::propagated(
                        RecipientInviteAcceptanceStage::InviteAuthority,
                        reason,
                    );
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            class,
                            reason,
                            propagated.retryable(),
                        ),
                    );
                }
            }
            match loaded_invite {
                Ok(Some(invite)) if invite.invite_state == InviteState::Claimed => {
                    if !self.host.claimed_invite_matches_recipient_binding(
                        &invite,
                        &binding.account_id,
                        &current_device_id,
                        &context.device_binding_id,
                    ) {
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::ExistingIntent,
                                crate::RuntimeDiagnosticErrorClass::CLAIMANT_BINDING_MISMATCH,
                                crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                                false,
                            ),
                        );
                    }
                    let material = match store
                        .load_delivered_invite_relay_material(&request.invite_id)
                    {
                        Ok(Some(material)) => material,
                        Ok(None) => {
                            return self.reject_recipient_invite_acceptance(
                                state,
                                RecipientInviteAcceptanceFailure::new(
                                    RecipientInviteAcceptanceStage::ExistingIntent,
                                    crate::RuntimeDiagnosticErrorClass::DELIVERED_MATERIAL_MISSING,
                                    crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                                    false,
                                ),
                            );
                        }
                        Err(error) => {
                            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_EXISTING_MATERIAL_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                            return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::ExistingIntent,
                                crate::RuntimeDiagnosticErrorClass::DELIVERED_MATERIAL_LOAD_FAILED,
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                true,
                            ),
                        );
                        }
                    };
                    if !self.host.delivered_material_matches_request(
                        &material.package_bytes,
                        &request.delivered_envelope_package_bytes,
                    ) {
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::ExistingIntent,
                                crate::RuntimeDiagnosticErrorClass::DELIVERED_MATERIAL_CONFLICT,
                                crate::RuntimeDiagnosticErrorClass::AUTHORITY_EVENT_CONFLICT,
                                false,
                            ),
                        );
                    }
                    let key_package_sha256 = match invite.key_package_bytes.as_deref().map(
                        |key_package_bytes| {
                            self.host
                                .openmls_key_package_content_identity_for_acceptance(
                                    key_package_bytes,
                                )
                        },
                    ).map(|result| result.map_err(|error| {self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_EXISTING_KEY_IDENTITY,error.security_failure_diagnostic_class(),false);})) {
                        Some(Ok(identity)) => identity,
                        None | Some(Err(())) => return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::ExistingIntent,
                                crate::RuntimeDiagnosticErrorClass::KEY_PACKAGE_IDENTITY_INVALID,
                                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                false,
                            ),
                        ),
                    };
                    let key_package_state = match store
                        .load_openmls_key_package_state(&key_package_sha256)
                    {
                        Ok(Some(key_package_state)) => key_package_state,
                        Ok(None) => {
                            return self.reject_recipient_invite_acceptance(
                                state,
                                RecipientInviteAcceptanceFailure::new(
                                    RecipientInviteAcceptanceStage::ExistingIntent,
                                    crate::RuntimeDiagnosticErrorClass::KEY_PACKAGE_STATE_MISSING,
                                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                    false,
                                ),
                            );
                        }
                        Err(error) => {
                            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_KEY_PACKAGE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                            return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::ExistingIntent,
                                crate::RuntimeDiagnosticErrorClass::KEY_PACKAGE_STATE_LOAD_FAILED,
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                true,
                            ),
                        );
                        }
                    };
                    if key_package_state.published_at_unix_ms.is_some() {
                        return AcceptDeliveredSpaceInvitePackageReport::pre_admitted(state);
                    }
                    let upload_id =
                        crate::invites::invite_relay_claim_upload_id(&request.invite_id);
                    let upload = match store
                        .list_invite_relay_package_uploads_for_invite(&request.invite_id)
                    {
                        Ok(uploads) => uploads.into_iter().find(|upload| {
                            upload.upload_id == upload_id
                                && upload.package_kind == InviteRelayPackageUploadKind::Claim
                        }),
                        Err(error) => {
                            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_CLAIM_UPLOAD_LIST,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                            return self.reject_recipient_invite_acceptance(
                                state,
                                RecipientInviteAcceptanceFailure::new(
                                    RecipientInviteAcceptanceStage::ExistingIntent,
                                    crate::RuntimeDiagnosticErrorClass::CLAIM_UPLOAD_LIST_FAILED,
                                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                    true,
                                ),
                            );
                        }
                    };
                    let Some(upload) = upload else {
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::ExistingIntent,
                                crate::RuntimeDiagnosticErrorClass::CLAIM_UPLOAD_MISSING,
                                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                false,
                            ),
                        );
                    };
                    let durable_intent_matches = match self.host.durable_acceptance_intent_matches(
                        &upload.package_bytes,
                        &invite,
                        &key_package_state,
                        &binding.account_id,
                        &current_device_id,
                        &context.device_binding_id,
                    ) {
                        Ok(matches) => matches,
                        Err(error) => {
                            let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                            self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_EXISTING_INTENT,error.security_failure_diagnostic_class(),false);
                            return self.reject_recipient_invite_acceptance(
                                state,
                                RecipientInviteAcceptanceFailure::new(
                                    RecipientInviteAcceptanceStage::ExistingIntent,
                                    crate::RuntimeDiagnosticErrorClass::CLAIM_PACKAGE_DECODE_FAILED,
                                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                    false,
                                ),
                            );
                        }
                    };
                    if !durable_intent_matches {
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::ExistingIntent,
                                crate::RuntimeDiagnosticErrorClass::DURABLE_INTENT_MISMATCH,
                                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                false,
                            ),
                        );
                    }
                    return AcceptDeliveredSpaceInvitePackageReport::claimed(
                        state,
                        upload.package_bytes,
                    );
                }
                Ok(Some(invite)) if invite.invite_state == InviteState::Pending => {
                    if !self
                        .host
                        .pending_invite_matches_recipient_account(&invite, &binding.account_id)
                    {
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::RecipientBinding,
                                crate::RuntimeDiagnosticErrorClass::RECIPIENT_ACCOUNT_MISMATCH,
                                crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                                false,
                            ),
                        );
                    }
                    match store.ensure_trust_dependent_operations_allowed(
                        &binding.account_id,
                        &invite.inviter_binding.account_subject,
                    ) {
                        Ok(()) => {}
                        Err(
                            facets_store::TrustDependentOperationsRefusal::PinHistoryUnreadable(_),
                        ) => {
                            return self.reject_recipient_invite_acceptance(
                                state,
                                RecipientInviteAcceptanceFailure::new(
                                    RecipientInviteAcceptanceStage::LocalStore,
                                    crate::RuntimeDiagnosticErrorClass::INVITER_PIN_READ_FAILED,
                                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                    true,
                                ),
                            );
                        }
                        Err(facets_store::TrustDependentOperationsRefusal::PinQuarantined) => {
                            return self.reject_recipient_invite_acceptance(
                                state,
                                RecipientInviteAcceptanceFailure::new(
                                    RecipientInviteAcceptanceStage::InviteAuthority,
                                    crate::RuntimeDiagnosticErrorClass::TRUST_DEPENDENT_OPERATION_BLOCKED,
                                    crate::RuntimeDiagnosticErrorClass::INVITE_UNVERIFIED,
                                    false,
                                ),
                            );
                        }
                    }
                    (
                        invite.clone(),
                        claimant_space_participant_id.clone(),
                        facets_crypto::generate_prefixed_id("invite-claim"),
                        invite.space_id,
                    )
                }
                Ok(Some(invite)) if invite.invite_state == InviteState::Expired => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::INVITE_EXPIRED,
                            crate::RuntimeDiagnosticErrorClass::INVITE_EXPIRED,
                            false,
                        ),
                    );
                }
                Ok(Some(invite)) if invite.invite_state == InviteState::Revoked => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::INVITE_REVOKED,
                            crate::RuntimeDiagnosticErrorClass::INVITE_REVOKED,
                            false,
                        ),
                    );
                }
                Ok(Some(invite)) if invite.invite_state == InviteState::Denied => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::INVITE_DENIED,
                            crate::RuntimeDiagnosticErrorClass::INVITE_DENIED,
                            false,
                        ),
                    );
                }
                Ok(Some(invite)) if invite.invite_state == InviteState::Superseded => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::INVITE_SUPERSEDED,
                            crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                            false,
                        ),
                    );
                }
                Ok(Some(_)) => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::INVITE_STATE_UNAVAILABLE,
                            crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                            false,
                        ),
                    );
                }
                Ok(None) => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::INVITE_RECORD_MISSING,
                            crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                            false,
                        ),
                    );
                }
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_INVITE_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::InviteAuthority,
                            crate::RuntimeDiagnosticErrorClass::INVITE_RECORD_LOAD_FAILED,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                            true,
                        ),
                    );
                }
            }
        };
        let inviter_assertion_bytes = match self
            .host
            .countersigned_identity_assertion_bytes_for_runtime(
                &invite.inviter_binding.account_subject,
            ) {
            Ok(bytes) => bytes,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    recipient_assertion_fetch_failure(
                        RecipientInviteAcceptanceStage::InviterAssertion,
                        &error,
                    ),
                );
            }
        };
        let verified_envelope = match self
            .host
            .verify_delivered_invite_envelope_package_for_acceptance(
                self.store,
                &binding.account_id,
                &invite,
                &delivered_package,
                &inviter_assertion_bytes,
                now_unix_ms,
                "invite-recipient-acceptance",
                crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
            ) {
            Ok(verified) => verified,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::propagated_security(
                        RecipientInviteAcceptanceStage::EnvelopeVerification,
                        &error,
                    ),
                );
            }
        };
        let envelope_lifecycle_state = match self
            .host
            .delivered_invite_claim_lifecycle_state(delivered_package.lifecycle_state)
        {
            Ok(state) => state,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::propagated(
                        RecipientInviteAcceptanceStage::ClaimLifecycle,
                        error.security_failure_diagnostic_class(),
                    ),
                );
            }
        };
        if self
            .host
            .validate_recipient_claim_lifecycle(
                &verified_envelope,
                envelope_lifecycle_state,
                &request.claim_secret_preimage,
                now_unix_ms,
            )
            .is_err()
        {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::ClaimLifecycle,
                    crate::RuntimeDiagnosticErrorClass::CLAIM_LIFECYCLE_VALIDATION_FAILED,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    false,
                ),
            );
        }
        let claimant_identity_assertion_bytes = match self
            .host
            .countersigned_identity_assertion_bytes_for_runtime(&binding.account_id)
        {
            Ok(bytes) => bytes,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    recipient_assertion_fetch_failure(
                        RecipientInviteAcceptanceStage::ClaimantAssertion,
                        &error,
                    ),
                );
            }
        };
        let verified_claimant_assertion = match self
            .host
            .verify_countersigned_identity_assertion_for_runtime(
                self.store,
                &claimant_identity_assertion_bytes,
                "invite-recipient-acceptance",
                crate::RuntimeDiagnosticStage::CLAIMANT_ASSERTION,
            ) {
            Ok(verified) => verified,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::propagated_security(
                        RecipientInviteAcceptanceStage::ClaimantAssertion,
                        &error,
                    ),
                );
            }
        };
        if !self
            .host
            .verified_claimant_matches_account(&verified_claimant_assertion, &binding.account_id)
        {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::RecipientBinding,
                    crate::RuntimeDiagnosticErrorClass::CLAIMANT_ACCOUNT_MISMATCH,
                    crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID,
                    false,
                ),
            );
        }
        if !self
            .host
            .verified_claimant_matches_invite_claim(&verified_claimant_assertion, &invite)
        {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::RecipientBinding,
                    crate::RuntimeDiagnosticErrorClass::VERIFIED_EMAIL_CLAIM_HANDLE_MISMATCH,
                    crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID,
                    false,
                ),
            );
        }
        let pre_admission_query = super::pre_admitted_acceptance::PreAdmittedWelcomeQuery {
            space_id: &invite_space_id,
            invite_id: &request.invite_id,
            account_subject: &binding.account_id,
            device_id: &current_device_id,
        };
        let pre_admitted = self.pre_admitted_welcome(pre_admission_transport, pre_admission_query);
        if let super::pre_admitted_acceptance::PreAdmittedWelcomeOutcome::SentToOldDevice =
            &pre_admitted
        {
            return self.settle_recipient_invite_sent_to_old_device(state, &request.invite_id);
        }
        if let super::pre_admitted_acceptance::PreAdmittedWelcomeOutcome::AdmittedOnAnotherDevice {
            device_id,
        } = &pre_admitted
        {
            return AcceptDeliveredSpaceInvitePackageReport::accept_on_admitted_device(
                state,
                device_id.clone(),
            );
        }
        if let super::pre_admitted_acceptance::PreAdmittedWelcomeOutcome::Pending(reason) =
            pre_admitted
        {
            return AcceptDeliveredSpaceInvitePackageReport::unavailable(state, reason);
        }
        let pre_admitted_pool = match pre_admitted {
            super::pre_admitted_acceptance::PreAdmittedWelcomeOutcome::Welcome(welcome) => {
                Some(welcome.pool_key_package_state)
            }
            _ => None,
        };
        let key_package_participant_id = match &pre_admitted_pool {
            Some(pool) => match facets_crypto::unverified_identity_from_openmls_key_package(
                &pool.key_package_bytes,
            ) {
                Ok(identity) => identity.participant_id,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_POOL_KEY_IDENTITY,facets_runtime_foundation::EnvelopeFailureSite::InvitesEnvelopeCrypto.class(facets_runtime_foundation::EnvelopeShapeFailureSite::InvitesEnvelopeCryptoInvalidEnvelopeShape, None, &error),false);
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::KeyPackageGeneration,
                            crate::RuntimeDiagnosticErrorClass::POOL_KEY_PACKAGE_IDENTITY_INVALID,
                            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                            false,
                        ),
                    );
                }
            },
            None => facets_crypto::generate_prefixed_id("participant"),
        };
        let certified_authority = match self
            .host
            .load_local_certified_device_authority_for_participant(
                &binding.account_id,
                &current_device_id,
                &context.device_binding_id,
                &key_package_participant_id,
                state,
            ) {
            Ok(authority) => authority,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::propagated(
                        RecipientInviteAcceptanceStage::DeviceAuthority,
                        {
                            self.diagnostics.record_store_access_error_causes(
                                crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                                &error,
                            );
                            error.diagnostic_class()
                        },
                    ),
                );
            }
        };
        let (
            certified_authority_mls_leaf_signing_public_key,
            certified_authority_mls_leaf_signer,
            certified_authority_device_identity_signer,
            certified_authority_authority_generation,
            certified_authority_device_identity_certificate_bytes,
            certified_authority_mls_leaf_certificate_bytes,
        ) = certified_authority.into_certified_device_authority_parts();

        if !self.host.verified_claimant_matches_authority_generation(
            &verified_claimant_assertion,
            certified_authority_authority_generation,
        ) {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::DeviceAuthority,
                    crate::RuntimeDiagnosticErrorClass::AUTHORITY_GENERATION_MISMATCH,
                    crate::RuntimeDiagnosticErrorClass::IDENTITY_ASSERTION_INVALID,
                    false,
                ),
            );
        }
        let pre_admitted = pre_admitted_pool.is_some();
        let key_package_state = match pre_admitted_pool {
            Some(pool) => NewOpenMlsKeyPackageState {
                account_subject: pool.account_subject,
                device_id: pool.device_id,
                device_binding_id: pool.device_binding_id,
                mls_leaf_signing_public_key: pool.mls_leaf_signing_public_key,
                key_package_bytes: pool.key_package_bytes,
                provider_state_bytes: pool.provider_state_bytes,
            },
            None => {
                let mut key_package_material = match self.host.generate_invite_key_package_material(
                    &key_package_participant_id,
                    &certified_authority_mls_leaf_signer,
                    certified_authority_device_identity_certificate_bytes,
                    certified_authority_mls_leaf_certificate_bytes,
                    facets_crypto::KeyPackageReuse::SingleUse,
                ) {
                    Ok(material) => material,
                    Err(error) => {
                        let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                        self.diagnostics.record_runtime_local_cause(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_KEY_GENERATE,
                            error.security_failure_diagnostic_class(),
                            false,
                        );
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::KeyPackageGeneration,
                                crate::RuntimeDiagnosticErrorClass::OPENMLS_KEY_PACKAGE_GENERATION_FAILED,
                                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                false,
                            ),
                        );
                    }
                };
                NewOpenMlsKeyPackageState {
                    account_subject: binding.account_id.clone(),
                    device_id: current_device_id.clone(),
                    device_binding_id: context.device_binding_id.clone(),
                    mls_leaf_signing_public_key: certified_authority_mls_leaf_signing_public_key,
                    key_package_bytes: std::mem::take(&mut key_package_material.key_package_bytes),
                    provider_state_bytes: facets_crypto::Zeroizing::new(std::mem::take(
                        &mut key_package_material.provider_state_bytes,
                    )),
                }
            }
        };
        let claimant_profile_key = match self.host.with_host_local_root(|local_root| {
            facets_crypto::ProfileKey::of_account(local_root)
                .bytes()
                .to_vec()
        }) {
            Ok(key) => key,
            Err(error) => {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::new(
                        RecipientInviteAcceptanceStage::ClaimPackageIssuance,
                        error.reason.diagnostic_class(),
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        true,
                    ),
                );
            }
        };
        let claimant_profile_key_capsule = {
            let inviter_pin = {
                let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                    self.diagnostics
                        .record_runtime_operation_error(error.diagnostic());
                }) {
                    Ok(store) => store,
                    Err(()) => {
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::LocalStore,
                                crate::RuntimeDiagnosticErrorClass::STORE_LOCK_UNAVAILABLE,
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                true,
                            ),
                        );
                    }
                };
                match store.load_active_trust_pin(
                    &binding.account_id,
                    &invite.inviter_binding.account_subject,
                ) {
                    Ok(Some(pin)) => pin,
                    Ok(None) => {
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::RecipientBinding,
                                crate::RuntimeDiagnosticErrorClass::INVITER_PIN_MISSING,
                                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                                false,
                            ),
                        );
                    }
                    Err(error) => {
                        self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_INVITER_PIN_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                        return self.reject_recipient_invite_acceptance(
                            state,
                            RecipientInviteAcceptanceFailure::new(
                                RecipientInviteAcceptanceStage::LocalStore,
                                crate::RuntimeDiagnosticErrorClass::INVITER_PIN_READ_FAILED,
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                                true,
                            ),
                        );
                    }
                }
            };
            let verified_inviter = match self
                .host
                .verify_countersigned_identity_assertion_for_runtime(
                    self.store,
                    &inviter_pin.provenance.evidence_artifact,
                    "invite-recipient-acceptance",
                    crate::RuntimeDiagnosticStage::INVITER_ASSERTION,
                ) {
                Ok(verified) => verified,
                Err(error) => {
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::propagated_security(
                            RecipientInviteAcceptanceStage::InviterAssertion,
                            &error,
                        ),
                    );
                }
            };
            if verified_inviter.facets_account_id != invite.inviter_binding.account_subject
                || verified_inviter.account_binding_public_key
                    != inviter_pin.account_binding_public_key
                || verified_inviter.authority_generation
                    != inviter_pin.last_accepted_authority_generation
            {
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::new(
                        RecipientInviteAcceptanceStage::RecipientBinding,
                        crate::RuntimeDiagnosticErrorClass::INVITER_PIN_MISMATCH,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        false,
                    ),
                );
            }
            match facets_crypto::seal_invite_capsule(facets_crypto::SealInviteCapsuleRequest {
                routing: facets_crypto::InviteCapsuleRouting {
                    envelope_id: delivered_package.envelope_id.clone(),
                    recipient_account_id: verified_inviter.facets_account_id,
                    recipient_claim_handle: super::PROFILE_KEY_CAPSULE_CLAIM_HANDLE.to_string(),
                    recipient_authority_generation: verified_inviter.authority_generation,
                },
                recipient_invite_inbox_public_key: verified_inviter.invite_inbox_public_key,
                plaintext_package_bytes: claimant_profile_key,
            }) {
                Ok(capsule) => capsule,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_DISPLAY_SEAL,crate::RuntimeDiagnosticErrorClass::invites_recipient_display_seal_crypto_diagnostic_class(&error),false);
                    return self.reject_recipient_invite_acceptance(
                        state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::ClaimPackageIssuance,
                            crate::RuntimeDiagnosticErrorClass::PROFILE_KEY_SEAL_FAILED,
                            crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                            false,
                        ),
                    );
                }
            }
        };
        let claim_package_bytes = match self.host.issue_recipient_claim_package(
            &certified_authority_device_identity_signer,
            delivered_package.envelope_id,
            request.claim_secret_preimage,
            claimant_identity_assertion_bytes.clone(),
            key_package_state.key_package_bytes.clone(),
            certified_authority_authority_generation,
            claimant_profile_key_capsule,
        ) {
            Ok(bytes) => bytes,
            Err(error) => {
                let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_RECIPIENT_CLAIM_ISSUE,
                    error.security_failure_diagnostic_class(),
                    false,
                );
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::new(
                        RecipientInviteAcceptanceStage::ClaimPackageIssuance,
                        crate::RuntimeDiagnosticErrorClass::CLAIM_PACKAGE_ISSUANCE_FAILED,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        false,
                    ),
                );
            }
        };
        let claim_request = InviteClaimRequest {
            sibling_devices: Vec::new(),
            invite_id: request.invite_id.clone(),
            claimant_account_subject: binding.account_id.clone(),
            claimant_participant_id: participant_id,
            claimant_device_id: current_device_id.clone(),
            claimant_device_binding_id: context.device_binding_id.clone(),
            claimant_device_signing_public_key: key_package_state
                .mls_leaf_signing_public_key
                .clone(),
            key_package_bytes: key_package_state.key_package_bytes.clone(),
            claimant_identity_assertion_bytes: claimant_identity_assertion_bytes.clone(),
            claimant_profile_key: Vec::new(),
            claimant_verified_email_claim_handles: vec![self
                .host
                .verified_claimant_email_handle(&verified_claimant_assertion)],
            authority_event_id,
        };
        if let Err(error) = self.host.validate_invite_claim_runtime_binding(
            &context.account_subject,
            &context.device_binding_id,
            &binding,
            &claim_request,
        ) {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::propagated(
                    RecipientInviteAcceptanceStage::RecipientBinding,
                    error.security_failure_diagnostic_class(),
                ),
            );
        }
        let claim_package_upload = Some(NewInviteRelayPackageUpload {
            upload_id: crate::invites::invite_relay_claim_upload_id(&request.invite_id),
            package_kind: InviteRelayPackageUploadKind::Claim,
            invite_id: request.invite_id.clone(),
            recipient_claim_handle: None,
            inviter_display_name: None,
            package_bytes: claim_package_bytes,
        });
        let intent = VerifiedDeliveredInviteAcceptanceIntent {
            claim: claim_request,
            delivered_envelope_package_bytes: request.delivered_envelope_package_bytes,
            claimant_authority_generation: certified_authority_authority_generation,
            openmls_key_package_state: key_package_state,
            claim_package_upload,
        };
        let stored = match self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .map_err(InviteAdmissionError::from)
            .and_then(|mut store| {
                store.record_verified_delivered_invite_acceptance_intent(intent, now_unix_ms)
            }) {
            Ok(stored) => stored,
            Err(error) => {
                let failure = self.host.map_recipient_acceptance_commit_failure(error);
                return self.reject_recipient_invite_acceptance(
                    state,
                    RecipientInviteAcceptanceFailure::propagated(
                        RecipientInviteAcceptanceStage::AtomicIntentCommit,
                        failure.security_failure_diagnostic_class(),
                    ),
                );
            }
        };
        if pre_admitted {
            self.host.background_enqueue_invite_accepted_notification(
                &request.invite_id,
                &invite_space_id,
            );
            return AcceptDeliveredSpaceInvitePackageReport::pre_admitted(state);
        }
        let Some(claim_package_upload) = stored.claim_package_upload else {
            return self.reject_recipient_invite_acceptance(
                state,
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::AtomicIntentCommit,
                    crate::RuntimeDiagnosticErrorClass::CLAIM_UPLOAD_MISSING,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    false,
                ),
            );
        };
        self.host
            .background_enqueue_invite_accepted_notification(&request.invite_id, &invite_space_id);
        AcceptDeliveredSpaceInvitePackageReport::claimed(state, claim_package_upload.package_bytes)
    }
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub fn accept_pending_space_invite_resolving_origin(
        &self,
        request: AcceptSpaceInviteRequest,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        self.accept_pending_space_invite_with_authority_fingerprint(request, None)
    }

    pub fn accept_pending_space_invite_for_local_bridge(
        &self,
        request: AcceptSpaceInviteRequest,
        expected_authority_fingerprint: &str,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        self.accept_pending_space_invite_with_authority_fingerprint(
            request,
            Some(expected_authority_fingerprint),
        )
    }

    fn accept_pending_space_invite_with_authority_fingerprint(
        &self,
        request: AcceptSpaceInviteRequest,
        expected_authority_fingerprint: Option<&str>,
    ) -> AcceptDeliveredSpaceInvitePackageReport {
        if request.invite_id.trim().is_empty() {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::RequestValidation,
                    crate::RuntimeDiagnosticErrorClass::INVITE_ID_MISSING,
                    crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                    false,
                ),
            );
        }
        if let Err(error) = self.host.ensure_local_store_open() {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::propagated(
                    RecipientInviteAcceptanceStage::LocalStore,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                            &error,
                        );
                        error.diagnostic_class()
                    },
                ),
            );
        }
        let lock_error_state = self.authority.state();
        let material = {
            let mut store = match self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
            }) {
                Ok(store) => store,
                Err(()) => {
                    return self.reject_recipient_invite_acceptance(
                        lock_error_state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::DeliveredMaterial,
                            crate::RuntimeDiagnosticErrorClass::STORE_LOCK_UNAVAILABLE,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                            true,
                        ),
                    );
                }
            };
            match store.load_delivered_invite_relay_material(&request.invite_id) {
                Ok(material) => material,
                Err(error) => {
                    self.diagnostics.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,crate::RuntimeDiagnosticErrorClass::INVITES_PENDING_RECIPIENT_MATERIAL_LOAD,{ self.diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION, &error); facets_runtime_foundation::runtime_foundation::runtime_store_failure_vocabulary::store_error_diagnostic_class(&error) },false);
                    return self.reject_recipient_invite_acceptance(
                        lock_error_state,
                        RecipientInviteAcceptanceFailure::new(
                            RecipientInviteAcceptanceStage::DeliveredMaterial,
                            crate::RuntimeDiagnosticErrorClass::MATERIAL_LOAD_FAILED,
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                            true,
                        ),
                    );
                }
            }
        };
        let Some(material) = material else {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::DeliveredMaterial,
                    crate::RuntimeDiagnosticErrorClass::MATERIAL_MISSING,
                    crate::RuntimeDiagnosticErrorClass::INVITE_MATERIAL_REQUIRED,
                    true,
                ),
            );
        };
        let delivered_package = match self
            .host
            .parse_delivered_invite_package_for_recipient(&material.package_bytes)
        {
            Ok(package) => package,
            Err(error) => {
                let error = error.record_deferred_diagnostic(Some(self.diagnostics));
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_PENDING_RECIPIENT_PARSE,
                    error.security_failure_diagnostic_class(),
                    false,
                );
                return self.reject_recipient_invite_acceptance(
                    self.authority.state(),
                    RecipientInviteAcceptanceFailure::new(
                        RecipientInviteAcceptanceStage::DeliveredPackage,
                        crate::RuntimeDiagnosticErrorClass::PACKAGE_DECODE_FAILED,
                        crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                        false,
                    ),
                );
            }
        };
        if delivered_package.envelope_id != request.invite_id {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::DeliveredPackage,
                    crate::RuntimeDiagnosticErrorClass::ENVELOPE_ID_MISMATCH,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    false,
                ),
            );
        }
        if delivered_package.recipient_claim_handle != material.recipient_claim_handle {
            return self.reject_recipient_invite_acceptance(
                self.authority.state(),
                RecipientInviteAcceptanceFailure::new(
                    RecipientInviteAcceptanceStage::DeliveredPackage,
                    crate::RuntimeDiagnosticErrorClass::RECIPIENT_CLAIM_HANDLE_MISMATCH,
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                    false,
                ),
            );
        }
        self.accept_delivered_space_invite_package_with_authority_fingerprint(
            crate::AcceptDeliveredSpaceInvitePackageRequest {
                invite_id: request.invite_id.clone(),
                claim_secret_preimage: delivered_package.claim_secret_preimage,
                delivered_envelope_package_bytes: material.package_bytes,
            },
            expected_authority_fingerprint,
            None,
        )
    }
}

fn recipient_assertion_fetch_failure(
    stage: RecipientInviteAcceptanceStage,
    error: &crate::RuntimeIdentityAssertionPublicationError<facets_sync::RelayClientError>,
) -> RecipientInviteAcceptanceFailure {
    let public_reason = if error.relay_unreachable() {
        crate::RuntimeDiagnosticErrorClass::CONNECTION_REQUIRED
    } else {
        error.public_class()
    };
    let policy = RecipientInviteAcceptanceFailure::propagated(stage, public_reason);
    RecipientInviteAcceptanceFailure::new(
        stage,
        error.diagnostic_class(),
        public_reason,
        policy.retryable(),
    )
}
