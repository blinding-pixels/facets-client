use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use facets_store::StoredOpenMlsKeyPackageState;

use crate::{CloudSessionFencedSyncTransport, MlsArtifactReadTransport};

const RECIPIENT_INVITE_JOIN_OPERATION: &str = "recipient-invite-join";

pub(crate) struct PreAdmittedInviteWelcome {
    pub(crate) pool_key_package_state: StoredOpenMlsKeyPackageState,
}

pub(crate) enum PreAdmittedWelcomeOutcome {
    Welcome(PreAdmittedInviteWelcome),
    AdmittedOnAnotherDevice { device_id: String },
    SentToOldDevice,
    NotPreAdmitted,
    Pending(crate::RuntimeDiagnosticErrorClass),
}

pub(crate) struct PreAdmittedWelcomeQuery<'a> {
    pub(crate) space_id: &'a facets_sync::SpaceId,
    pub(crate) invite_id: &'a str,
    pub(crate) account_subject: &'a str,
    pub(crate) device_id: &'a str,
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(crate) fn pre_admitted_welcome(
        &self,
        transport: Option<&mut dyn MlsArtifactReadTransport>,
        query: PreAdmittedWelcomeQuery<'_>,
    ) -> PreAdmittedWelcomeOutcome {
        let material = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::from)
            .and_then(|mut store| {
                store
                    .load_delivered_invite_relay_material(query.invite_id)
                    .map_err(crate::RuntimeStoreAccessError::from)
            }) {
            Ok(material) => material,
            Err(error) => {
                return self.record_pre_admitted_acceptance_failed(error.diagnostic_class())
            }
        };
        if !material.is_some_and(|material| {
            material.pre_admitted || material.sealed_admission_welcome.is_some()
        }) {
            return PreAdmittedWelcomeOutcome::NotPreAdmitted;
        }
        let pool = match self.published_pool_key_package_states(&query) {
            Ok(pool) => pool,
            Err(reason) => return self.record_pre_admitted_acceptance_failed(reason),
        };
        if pool.is_empty() {
            return self.admission_held_by_lost_or_another_device(transport, &query);
        }
        let Ok(binding) = self.authority.required_account_binding() else {
            return self.record_pre_admitted_acceptance_failed(
                crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_UNAVAILABLE,
            );
        };
        let member_registration = match self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| {
                super::join_bootstrap::invite_member_key_registration(
                    self.diagnostics.as_ref(),
                    store.as_mut(),
                    &binding.vault_id,
                    query.space_id,
                    query.invite_id,
                )
            }) {
            Ok(registration) => registration,
            Err(error) => {
                return self.record_pre_admitted_acceptance_failed({
                    self.diagnostics.record_store_error_causes(
                        facets_runtime_foundation::RuntimeDiagnosticStage::RUNTIME_AUTHORITY,
                        &error,
                    );
                    crate::runtime_sync_store_error_class(&error)
                })
            }
        };
        if member_registration
            .as_ref()
            .and_then(|registration| {
                facets_crypto::invited_space_participant_id(&registration.registration_token)
            })
            .is_none()
        {
            return self.record_pre_admitted_acceptance_failed(
                crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
            );
        }
        let welcome = match self.open_sealed_admission_welcome(query.invite_id) {
            Ok(Some(welcome)) => welcome,
            Ok(None) => {
                return self.record_pre_admitted_acceptance_failed(
                    crate::RuntimeDiagnosticErrorClass::INVITE_INVALID,
                )
            }
            Err(reason) => return self.record_pre_admitted_acceptance_failed(reason),
        };
        match pool_key_package_opening_a_welcome(self.diagnostics, query.space_id, &welcome, pool) {
            Some(pool_key_package_state) => {
                PreAdmittedWelcomeOutcome::Welcome(PreAdmittedInviteWelcome {
                    pool_key_package_state,
                })
            }
            None => self.admission_held_by_lost_or_another_device(transport, &query),
        }
    }

    fn admission_held_by_lost_or_another_device(
        &self,
        transport: Option<&mut dyn MlsArtifactReadTransport>,
        query: &PreAdmittedWelcomeQuery<'_>,
    ) -> PreAdmittedWelcomeOutcome {
        if self.invite_issued_before_this_device_recovered(query.invite_id) {
            return PreAdmittedWelcomeOutcome::SentToOldDevice;
        }
        self.admission_held_by_another_device(transport, query)
    }

    fn invite_issued_before_this_device_recovered(&self, invite_id: &str) -> bool {
        let Ok(Some(recovered_at_unix_ms)) = self
            .host
            .query_account_bootstrap_record()
            .map(|record| record.and_then(|record| record.account_recovery_completed_at_unix_ms))
        else {
            return false;
        };
        let Ok(mut store) = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
        else {
            return false;
        };
        let invite = match store.load_invite_authority_record(invite_id) {
            Ok(invite) => invite,
            Err(error) => {
                self.diagnostics.record_runtime_local_failure(
                    RECIPIENT_INVITE_JOIN_OPERATION,
                    crate::RuntimeDiagnosticStage::PRE_ADMITTED_ACCEPTANCE,
                    {
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::PRE_ADMITTED_ACCEPTANCE,
                            &error,
                        );
                        crate::runtime_sync_store_error_class(&error)
                    },
                    false,
                );
                return false;
            }
        };
        invite
            .and_then(|invite| {
                invite
                    .expires_at_unix_ms
                    .checked_sub(facets_store::PENDING_EMAIL_INVITE_EXPIRY_MS)
            })
            .is_some_and(|issued_at_unix_ms| issued_at_unix_ms < recovered_at_unix_ms)
    }

    fn admission_held_by_another_device(
        &self,
        transport: Option<&mut dyn MlsArtifactReadTransport>,
        query: &PreAdmittedWelcomeQuery<'_>,
    ) -> PreAdmittedWelcomeOutcome {
        match transport {
            Some(transport) => {
                self.admission_held_by_another_device_with_transport(transport, query)
            }
            None => self.admission_held_by_another_device_against_configured_relay(query),
        }
    }

    fn admission_held_by_another_device_against_configured_relay(
        &self,
        query: &PreAdmittedWelcomeQuery<'_>,
    ) -> PreAdmittedWelcomeOutcome {
        let configured = match self.host.configured_cloud_relay_config_for_sync_context() {
            Ok(configured) => configured,
            Err(error) => {
                return self.record_pre_admitted_acceptance_pending(
                    super::claim_processing::invite_relay_reason_from_cloud_config_error(error)
                        .diagnostic_class(),
                )
            }
        };
        let headers = match self
            .host
            .current_relay_control_plane_headers::<facets_sync::RelayClientError>()
        {
            Ok(headers) => headers,
            Err(error) => {
                return self.record_pre_admitted_acceptance_pending(error.diagnostic_class())
            }
        };
        let client = match self
            .host
            .relay_mls_artifact_reader(configured.relay_config, headers)
        {
            Ok(client) => client,
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_PRE_ADMITTED_READER_CREATE,
                    facets_runtime_foundation::runtime_relay_diagnostic_class(
                        error.source_diagnostic_class(),
                    ),
                    false,
                );
                return self.record_pre_admitted_acceptance_pending(
                    crate::RuntimeDiagnosticErrorClass::RELAY_CONFIG_INVALID,
                );
            }
        };
        let mut transport = CloudSessionFencedSyncTransport::new(
            std::sync::Arc::clone(self.cloud_session_authority),
            configured.cloud_session_fence,
            client,
        );
        self.admission_held_by_another_device_with_transport(&mut transport, query)
    }

    fn admission_held_by_another_device_with_transport<T>(
        &self,
        transport: &mut T,
        query: &PreAdmittedWelcomeQuery<'_>,
    ) -> PreAdmittedWelcomeOutcome
    where
        T: MlsArtifactReadTransport + ?Sized,
    {
        match transport.devices_admitted_for_invite_envelope(query.invite_id) {
            Ok(device_ids)
                if !device_ids
                    .iter()
                    .any(|device_id| device_id == query.device_id) =>
            {
                match device_ids.into_iter().next() {
                    Some(device_id) => {
                        PreAdmittedWelcomeOutcome::AdmittedOnAnotherDevice { device_id }
                    }
                    None => self.record_pre_admitted_acceptance_failed(
                        crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
                    ),
                }
            }
            Ok(_) => self.record_pre_admitted_acceptance_failed(
                crate::RuntimeDiagnosticErrorClass::INVITE_UNAVAILABLE,
            ),
            Err(error) if error.relay_unreachable() => self.record_pre_admitted_acceptance_pending(
                crate::RuntimeDiagnosticErrorClass::CONNECTION_REQUIRED,
            ),
            Err(error) => {
                self.diagnostics.record_runtime_local_cause(
                    crate::RuntimeDiagnosticStage::INVITE_ISSUANCE_ADMISSION,
                    crate::RuntimeDiagnosticErrorClass::INVITES_PRE_ADMITTED_DEVICE_LOOKUP,
                    facets_runtime_foundation::runtime_relay_diagnostic_class(
                        error.source_diagnostic_class(),
                    ),
                    false,
                );
                self.record_pre_admitted_acceptance_pending(
                    crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
                )
            }
        }
    }

    fn published_pool_key_package_states(
        &self,
        query: &PreAdmittedWelcomeQuery<'_>,
    ) -> Result<Vec<StoredOpenMlsKeyPackageState>, crate::RuntimeDiagnosticErrorClass> {
        self.store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })?
            .list_published_unconsumed_key_package_states(query.account_subject, query.device_id)
            .map_err(|_| crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE)
    }

    fn record_pre_admitted_acceptance_pending(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> PreAdmittedWelcomeOutcome {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                RECIPIENT_INVITE_JOIN_OPERATION,
                crate::RuntimeDiagnosticStage::PRE_ADMITTED_ACCEPTANCE,
                reason,
                true,
            ),
        );
        PreAdmittedWelcomeOutcome::Pending(reason)
    }

    fn record_pre_admitted_acceptance_failed(
        &self,
        reason: crate::RuntimeDiagnosticErrorClass,
    ) -> PreAdmittedWelcomeOutcome {
        self.diagnostics.record_runtime_operation_error(
            crate::diagnostics::RuntimeOperationErrorDiagnostic::local_for_operation(
                RECIPIENT_INVITE_JOIN_OPERATION,
                crate::RuntimeDiagnosticStage::PRE_ADMITTED_ACCEPTANCE,
                reason,
                false,
            ),
        );
        PreAdmittedWelcomeOutcome::Pending(reason)
    }
}

fn pool_key_package_opening_a_welcome(
    diagnostics: &crate::RuntimeDiagnosticsRecorder,
    space_id: &facets_sync::SpaceId,
    welcome: &facets_crypto::InviteAdmissionWelcome,
    mut pool: Vec<StoredOpenMlsKeyPackageState>,
) -> Option<StoredOpenMlsKeyPackageState> {
    let opening_candidate = pool.iter().position(|candidate| {
        match facets_crypto::join_openmls_group_from_welcome(
            space_id,
            &welcome.welcome_bytes,
            &candidate.provider_state_bytes,
            welcome.epoch,
            &candidate.mls_leaf_signing_public_key,
        ) {
            Ok(_) => true,
            Err(error) => {
                diagnostics.record_runtime_local_failure(
                    RECIPIENT_INVITE_JOIN_OPERATION,
                    crate::RuntimeDiagnosticStage::PRE_ADMITTED_ACCEPTANCE,
                    crate::diagnostics::runtime_envelope_crypto_error_class(&error),
                    false,
                );
                false
            }
        }
    })?;
    Some(pool.swap_remove(opening_candidate))
}
