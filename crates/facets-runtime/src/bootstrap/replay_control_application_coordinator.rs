use crate::runtime_control::control_authority_persistence_policy::authorize_sync_authority_persistence;
use crate::runtime_control::{
    RuntimeControlAdmissionSourceKind, RuntimeControlEnvelopePayload,
    SyncAuthorityPersistenceAuthorization,
};
use crate::spaces::space_capability_projection::space_capability_projection_from_sync_authority;
use crate::FacetsRuntime;
use facets_runtime_foundation::membership_policy::MembershipLifecycle;
use facets_store::{
    NewSpaceGrantDeviceAdmissionActivation, ReceivedMlsAuthorityTransition, SpaceGrantState,
    StoreError, SyncDeviceState,
};
use facets_sync::{ReplayAppendOutcome, ReplayControlEnvelope};

impl FacetsRuntime {
    pub(crate) fn apply_replay_control_envelope_after_mls_keying(
        &self,
        mut store: crate::bootstrap::main_store_access::MainStoreGuard<'_>,
        control: ReplayControlEnvelope,
        payload: RuntimeControlEnvelopePayload,
        current_authority: facets_store::StoredSyncAuthorityState,
        received_application: facets_store::ReceivedMlsApplicationState,
        received_commit_keying: Option<facets_store::NewSyncMlsKeyingTransition>,
    ) -> Result<ReplayAppendOutcome, StoreError> {
        let previous_epoch = current_authority.authority.accepted_epoch;
        let admission_source = payload
            .admission_source
            .as_ref()
            .map(|source| source.source_kind);
        let published_pre_admission = payload
            .admission_source
            .as_ref()
            .filter(|source| {
                matches!(
                    source.source_kind,
                    RuntimeControlAdmissionSourceKind::InviteClaim
                )
            })
            .and_then(|source| {
                source
                    .pre_admitted_until_unix_ms
                    .map(|pre_admitted_until_unix_ms| {
                        (
                            pre_admitted_until_unix_ms,
                            source.pre_admitted_invited_email.clone(),
                        )
                    })
            });
        let records_normal_membership_removal = admission_source.is_none();
        let next_authority =
            match payload.into_next_authority(&control.scope_id, &control.stream_id, control.epoch)
            {
                Ok(next) => next,
                Err(error) => {
                    drop(store);
                    self.record_authority_control_replay_rejection(
                        crate::RuntimeDiagnosticErrorClass::CONTROL_PAYLOAD_BINDING_INVALID,
                    );
                    return Err(error);
                }
            };
        let pre_admitted_member_deadline =
            published_pre_admission.and_then(|(pre_admitted_until_unix_ms, invited_email)| {
                facets_runtime_foundation::membership_policy::MembershipLifecycle::sole_participant_admitted_at_epoch(
                    &next_authority.authority,
                    control.epoch,
                ).map(
                    |participant_id| facets_store::PreAdmittedSpaceMemberDeadline {
                        space_id: next_authority.authority.space_id.clone(),
                        participant_id,
                        pre_admitted_until_unix_ms,
                        invited_email,
                    },
                )
            });
        if facets_runtime_foundation::membership_policy::MembershipLifecycle::admits_participant_without_account_key(
            Some(&current_authority.authority),
            &next_authority.authority,
        ) {
            drop(store);
            self.record_authority_control_replay_rejection(
                crate::RuntimeDiagnosticErrorClass::PARTICIPANT_ACCOUNT_KEY_MISSING,
            );
            return Ok(ReplayAppendOutcome::Rejected);
        }
        let transition_authorized = authorize_sync_authority_persistence(
            store.as_mut(),
            &current_authority.authority,
            &next_authority,
            SyncAuthorityPersistenceAuthorization::RemoteControlReplay {
                control: &control,
                admission_source,
            },
        )?;
        if !transition_authorized {
            drop(store);
            self.record_authority_control_replay_rejection(
                crate::RuntimeDiagnosticErrorClass::CONTROL_TRANSITION_DENIED,
            );
            return Ok(ReplayAppendOutcome::Rejected);
        }
        let Ok(binding) = self.authority.required_account_binding() else {
            drop(store);
            self.record_authority_control_replay_rejection(
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_UNAVAILABLE,
            );
            return Ok(ReplayAppendOutcome::Rejected);
        };
        let current_device_binding_id = match self.security.current_context() {
            Ok(context) => Some(context.device_binding_id),
            Err(failure) => {
                self.record_authority_control_replay_rejection(
                    failure.security_failure_diagnostic_class(),
                );
                None
            }
        };
        let result = (|| -> Result<_, StoreError> {
            let capability_projection =
                space_capability_projection_from_sync_authority(store.as_mut(), &next_authority)?;
            let paused_grant = store
                .load_space_grant_record(&binding.vault_id, &control.scope_id, &control.stream_id)?
                .filter(|grant| {
                    grant.grant_state == SpaceGrantState::Paused
                        && grant.account_subject == binding.account_id
                        && grant.accepted_epoch == previous_epoch
                });
            let device_admission_grant_activation = paused_grant
                .as_ref()
                .filter(|_| {
                    admission_source
                        == Some(RuntimeControlAdmissionSourceKind::DeviceAdmissionApproval)
                })
                .and_then(|grant| {
                    let current_device_binding_id = current_device_binding_id.as_deref()?;
                    next_authority
                        .authority
                        .devices
                        .iter()
                        .find(|device| {
                            device.device_binding_id == current_device_binding_id
                                && device.device_id != grant.space_device_label
                                && device.participant_id == grant.participant_id
                                && device.device_state == SyncDeviceState::Active
                                && MembershipLifecycle::epochs_match(
                                    device.granted_at_epoch,
                                    control.epoch,
                                )
                                && MembershipLifecycle::epoch_is_unset(device.revoked_at_epoch)
                        })
                        .map(|device| NewSpaceGrantDeviceAdmissionActivation {
                            vault_id: binding.vault_id.clone(),
                            space_id: next_authority.authority.space_id.clone(),
                            scope_id: control.scope_id.clone(),
                            account_subject: binding.account_id.clone(),
                            participant_id: grant.participant_id.clone(),
                            prior_device_id: grant.space_device_label.clone(),
                            replacement_device_id: device.device_id.clone(),
                            replacement_local_device_id: binding.device_id.clone(),
                            accepted_epoch: control.epoch,
                        })
                });
            let backup_recovery_grant_catchup = paused_grant
                .filter(|grant| {
                    device_admission_grant_activation.is_none()
                        && next_authority.authority.devices.iter().any(|device| {
                            device.device_id == grant.space_device_label
                                && device.participant_id == grant.participant_id
                                && device.device_state == SyncDeviceState::Active
                                && MembershipLifecycle::epoch_is_active(
                                    device.granted_at_epoch,
                                    device.revoked_at_epoch,
                                    control.epoch,
                                )
                        })
                })
                .map(|grant| facets_store::NewSpaceGrantBackupRecoveryCatchup {
                    vault_id: binding.vault_id.clone(),
                    space_id: next_authority.authority.space_id.clone(),
                    scope_id: control.scope_id.clone(),
                    account_subject: binding.account_id.clone(),
                    participant_id: grant.participant_id,
                    device_id: grant.space_device_label,
                    accepted_epoch: control.epoch,
                });

            let outcome = store
                .commit_received_mls_authority_transition_with_derived_fanout(
                    ReceivedMlsAuthorityTransition {
                        previous_epoch,
                        received_commit_keying,
                        received_application,
                        authority: next_authority.clone(),
                        capability_projection,
                        device_admission_grant_activation,
                        backup_recovery_grant_catchup,
                        pre_admitted_member_deadline,
                        records_normal_membership_removal,
                        control_author_participant_id: control
                            .authority
                            .author_participant_id
                            .clone(),
                        control_author_device_id: control.authority.author_device_id.clone(),
                    },
                ).inspect_err(|error| { if let facets_store::TrustPinStoreError::Store(error @ facets_store::StoreError::InvalidAuthorityState { cause }) = error { if *cause != facets_store::StoreSyncAuthorityCause::Direct { self.diagnostics.record_runtime_local_failure("sync-authority", facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, { self.diagnostics.record_store_error_causes(facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY, error); facets_runtime_foundation::runtime_sync_store_error_class(error) }, false); } } })
                .map_err(crate::identity::member_profile::trust_pin_store_error)?;
            if outcome.authority_persisted {
                if let Some(observed_at_unix_ms) = facets_clock_entropy::positive_unix_time_ms() {
                    crate::spaces::space_capability_projection::record_recipient_membership_active_observation(
                        store.as_mut(),
                        &next_authority,
                        &binding.account_id,
                        &binding.device_id,
                        observed_at_unix_ms,
                    )?;
                }
            }
            Ok(outcome)
        })();
        drop(store);
        let outcome = result?;
        if outcome.local_publish_lost {
            self.background()
                .background_note_space_local_work_retracted(
                    next_authority.authority.space_id.clone(),
                );
        }
        if outcome.authority_persisted {
            self.authority
                .refresh_runtime_selection_for_authority(&next_authority)?;
        }
        if outcome.local_publish_lost {
            self.files()
                .repair_file_tree_projection_or_report_failure(&next_authority.authority.space_id);
        }

        crate::mls::sync_application_messages::received_mls_application_outcome_to_replay(
            outcome.application,
        )
    }

    fn record_authority_control_replay_rejection(
        &self,
        error_class: crate::RuntimeDiagnosticErrorClass,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "product-sync",
            crate::RuntimeDiagnosticStage::AUTHORITY_CONTROL_REPLAY,
            error_class,
            false,
        );
    }
}
