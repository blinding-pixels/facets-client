use super::{
    admit_member_through_verified_membership_chokepoint, load_processed_invite_claim_result,
    validate_current_inviter_processing_binding, validate_inviter_binding_is_active,
    verify_claimed_invite_gauntlet_for_membership_admission, InviteAdmissionCeremony,
    InviteClaimResult, InviteState, MembershipAdmissionProof, PreparedClaimedInviteAdmission,
    SecurityEngine, SecurityFailure, StoredInviteAuthorityRecord,
};
use crate::runtime_foundation::account_contracts::RuntimeAccountBinding;
use crate::LocalStoreHandle;

pub(super) fn validate_delivered_claim_device_live_state_within_security_engine(
    security: &SecurityEngine,
    store: &LocalStoreHandle,
    binding: &RuntimeAccountBinding,
    key_package_identity: &facets_crypto::UnverifiedFacetsMlsCredentialIdentity,
    claimant_space_participant_id: &str,
    invite: &StoredInviteAuthorityRecord,
) -> Result<(), SecurityFailure> {
    let context = security.current_context()?;
    let mut store = store.main_store_handle_lock().map_err(|error| {
        security.record_runtime_operation_error(error.diagnostic());
        {
            SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
        }
    })?;
    let snapshot_authority = store
        .load_space_authority_record(&invite.space_id)
        .map_err(|error| {
            let error = crate::RuntimeStoreAccessError::Store(error);
            security.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_LIVE_AUTHORITY_LOAD,
                {
                    if let Some(diagnostics) = security.diagnostics_recorder_handle() {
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
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::SyncAuthorityRequired))?;
    let sync_authority = store
        .load_sync_authority_state(
            &snapshot_authority.sync_scope_id,
            &snapshot_authority.sync_stream_id,
        )
        .inspect_err(|error| {
            if let facets_store::StoreError::InvalidAuthorityState { cause } = error {
                if *cause != facets_store::StoreSyncAuthorityCause::Direct {
                    security.record_runtime_local_failure(
                        "sync-authority",
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        {
                            if let Some(diagnostics) = security.diagnostics_recorder_handle() {
                                diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                                    error,
                                );
                            }
                            facets_runtime_foundation::runtime_sync_store_error_class(error)
                        },
                        false,
                    );
                }
            }
        })
        .map_err(|error| {
            let error = crate::RuntimeStoreAccessError::Store(error);
            security.record_runtime_local_cause(
                crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_LIVE_SYNC_AUTHORITY_LOAD,
                {
                    if let Some(diagnostics) = security.diagnostics_recorder_handle() {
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
        .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::SyncAuthorityRequired))?;
    if invite.accepted_epoch > sync_authority.authority.accepted_epoch {
        return Err(SecurityFailure::new(
            crate::SecurityFailureCode::SyncEpochMismatch,
        ));
    }
    validate_current_inviter_processing_binding(
        &sync_authority.authority,
        binding,
        &context.device_binding_id,
    )?;
    validate_inviter_binding_is_active(&sync_authority.authority, invite)?;
    if sync_authority
        .authority
        .participants
        .iter()
        .any(|participant| {
            participant.participant_id == claimant_space_participant_id
                || (participant.account_subject == key_package_identity.account_id
                    && facets_runtime_foundation::membership_policy::MembershipLifecycle::stored_sync_participant_is_active_at(
                        participant,
                        sync_authority.authority.accepted_epoch,
                    ))
        })
        || sync_authority.authority.devices.iter().any(|device| {
            (device.device_id == key_package_identity.device_id
                || device.device_binding_id == key_package_identity.device_binding_id)
                && facets_runtime_foundation::membership_policy::MembershipLifecycle::stored_sync_device_is_active_at(device, sync_authority.authority.accepted_epoch)
        })
    {
        return Err(SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid));
    }
    Ok(())
}

impl InviteAdmissionCeremony<'_> {
    pub(crate) fn prepare_claimed_invite_admission(
        &self,
        binding: &RuntimeAccountBinding,
        current_device_binding_id: &str,
        invite_id: &str,
    ) -> Result<Option<PreparedClaimedInviteAdmission>, SecurityFailure> {
        let (invite, processed_result) = {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            let invite = store
                .load_invite_authority_record(invite_id)
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_INVITE_LOAD,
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
                .ok_or_else(|| SecurityFailure::new(crate::SecurityFailureCode::InviteRequired))?;
            if invite.inviter_binding.account_subject != binding.account_id {
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::OwnerAuthorityRequired,
                ));
            }
            if !matches!(
                invite.invite_state,
                InviteState::Claimed | InviteState::PreAdmitted
            ) {
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::InviteRequired,
                ));
            }
            let processed_result = load_processed_invite_claim_result(store.as_mut(), &invite)
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_RESULT_LOAD,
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
            (invite, processed_result)
        };
        if processed_result.is_some() {
            return Ok(None);
        }

        {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.security
                    .record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            let snapshot = store
                .load_space_capability_snapshot(&invite.space_id)
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_CAPABILITY_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, &error); } error.diagnostic_class() }, error.diagnostic_retryable());

                    SecurityFailure::new(
                        crate::SecurityFailureCode::StoreUnavailable,
                    )
                })?
                .ok_or_else(|| {
                    SecurityFailure::new(
                        crate::SecurityFailureCode::SyncAuthorityRequired,
                    )
                })?;
            let snapshot_authority = &snapshot.authority;
            let sync_authority = store
                .load_sync_authority_state(
                    &snapshot_authority.sync_scope_id,
                    &snapshot_authority.sync_stream_id,
                ).inspect_err(|error| { if let facets_store::StoreError::InvalidAuthorityState { cause } = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.security.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_error_causes(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, error); } facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_SYNC_AUTHORITY_LOAD, { if let Some(diagnostics) = self.security.diagnostics_recorder_handle() { diagnostics.record_store_access_error_causes(crate::RuntimeDiagnosticStage::INVITE_AUTHORITY, &error); } error.diagnostic_class() }, error.diagnostic_retryable());

                    SecurityFailure::new(
                        crate::SecurityFailureCode::StoreUnavailable,
                    )
                })?
                .ok_or_else(|| {
                    SecurityFailure::new(
                        crate::SecurityFailureCode::SyncAuthorityRequired,
                    )
                })?;
            let current_keying = store
                .load_latest_sync_keying_epoch(
                    &snapshot_authority.sync_scope_id,
                    &snapshot_authority.sync_stream_id,
                )
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_KEYING_LOAD,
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
                .ok_or_else(|| {
                    SecurityFailure::new(crate::SecurityFailureCode::SyncKeyingRequired)
                })?;
            if invite.accepted_epoch > sync_authority.authority.accepted_epoch
                || current_keying.epoch.epoch != sync_authority.authority.accepted_epoch
            {
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::SyncEpochMismatch,
                ));
            }
            validate_current_inviter_processing_binding(
                &sync_authority.authority,
                binding,
                current_device_binding_id,
            )?;
            let gauntlet = match verify_claimed_invite_gauntlet_for_membership_admission(
                self.security,
                store.as_mut(),
                &sync_authority.authority,
                &invite,
            ) {
                Ok(gauntlet) => gauntlet,
                Err(error) => {
                    drop(store);
                    return Err(self.security.record_deferred_security_failure(error));
                }
            };
            let siblings = match store
                .load_invite_claim_sibling_devices(&invite.invite_id)
                .map_err(|error| {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_SIBLINGS_LOAD,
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
                })
                .and_then(|siblings| {
                    super::key_package_validation::validate_invite_sibling_key_packages_against_pin(
                        &invite, &siblings, &gauntlet,
                    )
                    .map(|()| siblings)
                }) {
                Ok(siblings) => siblings,
                Err(error) => {
                    drop(store);
                    return Err(self.security.record_deferred_security_failure(error));
                }
            };
            let profile_key = match store.load_invite_claimant_profile_key(&invite.invite_id) {
                Ok(profile_key) => profile_key,
                Err(error) => {
                    let error = crate::RuntimeStoreAccessError::Store(error);
                    self.security.record_runtime_local_cause(
                        crate::RuntimeDiagnosticStage::INVITE_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::SECURITY_CLAIM_PREPARATION_PROFILE_KEY_LOAD,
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
                    drop(store);
                    return Err(self.security.record_deferred_security_failure(
                        SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable),
                    ));
                }
            };
            let admission = match admit_member_through_verified_membership_chokepoint(
                MembershipAdmissionProof::ClaimedInvite {
                    current_keying: &current_keying.epoch,
                    current_snapshot: &snapshot,
                    current_authority: &sync_authority.authority,
                    invite: &invite,
                    siblings: &siblings,
                    profile_key: &profile_key,
                    gauntlet,
                },
            ) {
                Ok(admission) => admission,
                Err(error) => {
                    drop(store);
                    return Err(self.security.record_deferred_security_failure(error));
                }
            };
            let Some(approval_metadata) = admission.claimed_invite_approval else {
                return Err(SecurityFailure::new(
                    crate::SecurityFailureCode::InviteInvalid,
                ));
            };
            Ok(Some(PreparedClaimedInviteAdmission::new(
                InviteClaimResult {
                    invite,
                    authority: None,
                    member: None,
                    device: None,
                    provenance: None,
                    welcome_bytes: admission.welcome_bytes,
                    commit_bytes: admission.commit_bytes,
                },
                admission.epoch_transition,
                admission.next_authority,
                approval_metadata,
            )))
        }
    }
}
