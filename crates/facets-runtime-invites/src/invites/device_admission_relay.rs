use super::claim_processing::invite_relay_reason_from_cloud_config_error;
use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::runtime_foundation::command_status::LocalRuntimeState;
use crate::runtime_foundation::command_status::RuntimeCommandReport;
use crate::InvitePackageRelayTransport;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use facets_store::{
    InviteRelayPackageUploadKind, NewInviteRelayPackageUpload, MEMBER_RETURN_REQUEST_ID_PREFIX,
};
use facets_sync::relay::transport::invite_packages::{
    DeviceAdmissionRequestPackagePayload, DEVICE_ADMISSION_REQUEST_PACKAGE_VERSION,
};

const DEVICE_ADMISSION_REQUEST_EXPIRY_MS: u64 = 30 * 24 * 60 * 60 * 1000;
const MAX_DEVICE_ADMISSION_REQUEST_PACKAGES_PER_TICK: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MemberReturnRequestAuthoringFailure {
    Runtime(crate::RuntimeDiagnosticErrorClass),
    RelayUnavailable,
    StoreUnavailable,
    Denied,
    SpaceRefused(crate::RuntimeDiagnosticErrorClass),
}

impl MemberReturnRequestAuthoringFailure {
    pub(crate) fn diagnostic_class(self) -> crate::RuntimeDiagnosticErrorClass {
        match self {
            Self::Runtime(reason) | Self::SpaceRefused(reason) => reason,
            Self::RelayUnavailable => crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE,
            Self::StoreUnavailable => crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
            Self::Denied => crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
        }
    }
}

struct DeviceAdmissionRequestAuthority {
    participant_id: String,
    accepted_epoch: u64,
    authority_event_id_seed: String,
    return_recipient: facets_crypto::SpaceMemberReturnRecipient,
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    fn record_device_admission_local_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error_class: crate::RuntimeDiagnosticErrorClass,
        retryable: bool,
    ) {
        self.diagnostics.record_runtime_local_failure(
            "device-admission",
            stage,
            error_class,
            retryable,
        );
    }

    fn record_device_admission_main_store_failure(
        &self,
        stage: crate::RuntimeDiagnosticStage,
        error: crate::bootstrap::main_store_access::MainStoreAccessError,
    ) {
        let error = crate::RuntimeStoreAccessError::from(error);
        let retryable = matches!(
            error,
            crate::RuntimeStoreAccessError::LocalStoreNotOpen { .. }
                | crate::RuntimeStoreAccessError::Store(
                    facets_store::StoreError::StoreUnavailable { .. }
                )
        );
        self.record_device_admission_local_failure(
            stage,
            {
                self.diagnostics
                    .record_store_access_error_causes(stage, &error);
                crate::runtime_sync_access_error_class(&error)
            },
            retryable,
        );
    }

    fn returning_device_label(
        &self,
        space_id: &facets_sync::SpaceId,
        device_binding_id: &str,
    ) -> Result<String, crate::RuntimeDiagnosticErrorClass> {
        self.host
            .returning_space_device_label(space_id, device_binding_id)
            .map_err(|error| {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                    error.reason.diagnostic_class(),
                    false,
                );
                crate::RuntimeDiagnosticErrorClass::LOCAL_UNLOCK_REQUIRED
            })
    }

    fn persist_device_admission_request_for_authority(
        &self,
        space_id: &facets_sync::SpaceId,
        request_id: &str,
        state_snapshot: LocalRuntimeState,
        account_id: &str,
        current_device_id: &str,
        current_device_binding_id: &str,
        device_label: &str,
        authority: DeviceAdmissionRequestAuthority,
        now_unix_ms: u64,
    ) -> RuntimeCommandReport {
        match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_device_admission_main_store_failure(
                    crate::RuntimeDiagnosticStage::EXISTING_INTENT,
                    error,
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })
            .and_then(|mut store| {
                store
                    .load_device_admission_request_record(request_id)
                    .map_err(|error| {
                        self.record_device_admission_local_failure(
                            crate::RuntimeDiagnosticStage::EXISTING_INTENT,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::EXISTING_INTENT,
                                    &error,
                                );
                                crate::runtime_sync_store_error_class(&error)
                            },
                            matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
                        );
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                    })
            }) {
            Ok(Some(existing))
                if existing.space_id == *space_id
                    && existing.requesting_account_subject == account_id
                    && existing.new_device_id == device_label
                    && existing.new_device_binding_id == current_device_binding_id =>
            {
                let terminal_reason = match existing.admission_state {
                    facets_store::AdmissionState::Revoked => {
                        Some(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REVOKED)
                    }
                    facets_store::AdmissionState::Expired => {
                        Some(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_EXPIRED)
                    }
                    facets_store::AdmissionState::Denied => {
                        Some(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED)
                    }
                    facets_store::AdmissionState::Approved => {
                        Some(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED)
                    }
                    facets_store::AdmissionState::Pending => None,
                };
                return terminal_reason.map_or_else(
                    || RuntimeCommandReport::applied(state_snapshot),
                    |reason| RuntimeCommandReport::unavailable(state_snapshot, reason),
                );
            }
            Ok(Some(_)) => {
                return RuntimeCommandReport::unavailable(
                    state_snapshot,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                )
            }
            Ok(None) => {}
            Err(reason) => return RuntimeCommandReport::unavailable(state_snapshot, reason),
        }

        let binding = match self.authority.required_account_binding() {
            Ok(binding) if binding.account_id == account_id => binding,
            Ok(_) => {
                return RuntimeCommandReport::unavailable(
                    state_snapshot,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                )
            }
            Err(error) => {
                return RuntimeCommandReport::unavailable(state_snapshot, error.diagnostic_class())
            }
        };

        let certified_authority = match self
            .host
            .load_local_certified_device_authority_for_participant(
                account_id,
                current_device_id,
                current_device_binding_id,
                &authority.participant_id,
                state_snapshot,
            ) {
            Ok(authority) => authority,
            Err(error) => {
                return RuntimeCommandReport::unavailable(state_snapshot, {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::EXISTING_INTENT,
                        &error,
                    );
                    error.diagnostic_class()
                })
            }
        };
        let (
            certified_authority_mls_leaf_signing_public_key,
            certified_authority_mls_leaf_signer,
            _,
            _,
            certified_authority_device_identity_certificate_bytes,
            certified_authority_mls_leaf_certificate_bytes,
        ) = certified_authority.into_certified_device_authority_parts();

        let mut key_package_material = match self.host.generate_invite_key_package_material(
            &authority.participant_id,
            &certified_authority_mls_leaf_signer,
            certified_authority_device_identity_certificate_bytes,
            certified_authority_mls_leaf_certificate_bytes,
            facets_crypto::KeyPackageReuse::SingleUse,
        ) {
            Ok(material) => material,
            Err(error) => {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::KEY_PACKAGE_GENERATION,
                    error.security_failure_diagnostic_class(),
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    state_snapshot,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                );
            }
        };
        if let Err(error) = self
            .host
            .persist_openmls_key_package_state_for_current_device(
                self.store,
                &binding,
                current_device_id,
                current_device_binding_id,
                &certified_authority_mls_leaf_signing_public_key,
                &key_package_material.key_package_bytes,
                &key_package_material.provider_state_bytes,
            )
        {
            return RuntimeCommandReport::unavailable(
                state_snapshot,
                error.security_failure_diagnostic_class(),
            );
        }

        let authority_event_id = format!(
            "{}:{}",
            authority.authority_event_id_seed,
            facets_crypto::generate_prefixed_id("device-admission-request-event")
        );
        let expires_at_unix_ms = now_unix_ms.saturating_add(DEVICE_ADMISSION_REQUEST_EXPIRY_MS);
        let request = match new_device_admission_request_record(
            request_id,
            space_id,
            account_id,
            device_label,
            current_device_binding_id,
            certified_authority_mls_leaf_signing_public_key,
            std::mem::take(&mut key_package_material.key_package_bytes),
            authority.accepted_epoch,
            &authority_event_id,
            expires_at_unix_ms,
        ) {
            Ok(request) => request,
            Err(error) => {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                    {
                        self.diagnostics.record_invite_error_causes(
                            crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                            &error,
                        );
                        crate::diagnostics::invite_admission_error_class(&error)
                    },
                    device_admission_request_error_retryable(&error),
                );
                return RuntimeCommandReport::unavailable(
                    state_snapshot,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                );
            }
        };
        let sealed_package = encode_device_admission_request_relay_package(&request)
            .map_err(|error| device_admission_json_error_class(&error))
            .and_then(|plaintext| {
                super::member_return_request_sealing::seal_member_return_package(
                    &authority.return_recipient,
                    space_id,
                    request_id,
                    &plaintext,
                )
                .map_err(|error| {
                    super::claim_processing::envelope_crypto_error_diagnostic_class(&error)
                })
            });
        let package_bytes = match sealed_package {
            Ok(package_bytes) => package_bytes,
            Err(error_class) => {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                    error_class,
                    false,
                );
                return RuntimeCommandReport::unavailable(
                    state_snapshot,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                );
            }
        };
        let upload = NewInviteRelayPackageUpload {
            upload_id: device_admission_request_upload_id(request_id),
            package_kind: InviteRelayPackageUploadKind::DeviceAdmissionRequest,
            invite_id: request.request_id.clone(),
            recipient_claim_handle: None,
            inviter_display_name: None,
            package_bytes,
        };
        match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_device_admission_main_store_failure(
                    crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                    error,
                );
                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
            })
            .and_then(|mut store| {
                let saved = store
                    .save_member_return_device_admission_request_with_relay_package_upload(
                        &authority.participant_id,
                        request,
                        upload,
                        now_unix_ms,
                    );
                saved.map(|_| ()).map_err(|error| {
                    let reason = device_admission_request_store_reason(&error);
                    self.record_device_admission_local_failure(
                        crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                        {
                            self.diagnostics.record_invite_error_causes(
                                crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                                &error,
                            );
                            crate::diagnostics::invite_admission_error_class(&error)
                        },
                        device_admission_request_error_retryable(&error),
                    );
                    reason
                })
            }) {
            Ok(()) => RuntimeCommandReport::applied(state_snapshot),
            Err(reason) => RuntimeCommandReport::unavailable(state_snapshot, reason),
        }
    }

    pub fn prepare_member_return_requests_from_configured_relay(
        &self,
        now_unix_ms: u64,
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
        let joined_existing_account = match self.host.query_account_bootstrap_record() {
            Ok(Some(record)) => record.joined_existing_account(),
            Ok(None) => {
                return RuntimeCommandReport::unavailable(
                    state,
                    crate::RuntimeDiagnosticErrorClass::ACCOUNT_BINDING_REQUIRED,
                )
            }
            Err(error) => {
                return RuntimeCommandReport::unavailable(state, {
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::RELAY_CLIENT_CREATE,
                        &error,
                    );
                    error.diagnostic_class()
                })
            }
        };
        if !joined_existing_account {
            return RuntimeCommandReport::applied(state);
        }
        let configured = match self.host.configured_cloud_relay_config_for_sync_context() {
            Ok(config) => config,
            Err(error) => {
                return RuntimeCommandReport::unavailable(
                    state,
                    invite_relay_reason_from_cloud_config_error(error).diagnostic_class(),
                )
            }
        };
        let relay = match self.host.invite_relay_client(configured.relay_config) {
            Ok(client) => client,
            Err(error) => {
                self.host.record_runtime_relay_failure(
                    "device-admission",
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
        match self.discover_delivered_space_invites_with_transport_report(&mut relay) {
            Ok(discovery)
                if discovery.command.status
                    != crate::runtime_foundation::command_status::RuntimeCommandStatus::Unavailable => {}
            Ok(discovery) => return discovery.command,
            Err(unavailable) => return unavailable,
        }
        match self.author_member_return_requests_with_transport(&mut relay, now_unix_ms) {
            Ok(_) | Err(MemberReturnRequestAuthoringFailure::SpaceRefused(_)) => {
                RuntimeCommandReport::applied(state)
            }
            Err(error) => RuntimeCommandReport::unavailable(state, error.diagnostic_class()),
        }
    }

    fn joined_through_held_invite(&self, space_id: &facets_sync::SpaceId) -> bool {
        let pending = match self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(crate::RuntimeStoreAccessError::from)
            .and_then(|mut store| {
                store
                    .load_pending_delivered_invite_authority_records()
                    .map_err(crate::RuntimeStoreAccessError::from)
            }) {
            Ok(pending) => pending,
            Err(error) => {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                    {
                        self.diagnostics.record_store_access_error_causes(
                            crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                            &error,
                        );
                        crate::runtime_sync_access_error_class(&error)
                    },
                    error.diagnostic_retryable(),
                );
                return false;
            }
        };
        pending
            .into_iter()
            .filter(|invite| invite.space_id == *space_id)
            .any(|invite| {
                self.accept_pending_space_invite_resolving_origin(
                    facets_runtime_foundation::runtime_foundation::invite_admission_api_values::AcceptSpaceInviteRequest {
                        invite_id: invite.invite_id,
                    },
                )
                .admission
                    == Some(facets_runtime_foundation::runtime_foundation::invite_admission_api_values::RecipientInviteAdmission::PreAdmitted)
            })
    }

    pub(crate) fn author_member_return_requests_with_transport<T>(
        &self,
        relay: &mut T,
        now_unix_ms: u64,
    ) -> Result<usize, MemberReturnRequestAuthoringFailure>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        if let Err(error) = self.host.ensure_local_store_open() {
            return Err(MemberReturnRequestAuthoringFailure::Runtime({
                self.diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                    &error,
                );
                error.diagnostic_class()
            }));
        }
        let state = self.authority.state();
        let binding = self.authority.required_account_binding().map_err(|error| {
            MemberReturnRequestAuthoringFailure::Runtime(error.diagnostic_class())
        })?;
        self.host
            .ensure_verified_account_for_remote_authority()
            .map_err(|error| {
                MemberReturnRequestAuthoringFailure::Runtime(error.diagnostic_class())
            })?;
        let context = self.host.current_context().map_err(|error| {
            MemberReturnRequestAuthoringFailure::Runtime(error.security_failure_diagnostic_class())
        })?;
        let current_device_id = self
            .host
            .current_local_device_id_for_state(&binding.account_id, state)
            .map_err(|error| {
                MemberReturnRequestAuthoringFailure::Runtime({
                    self.diagnostics.record_store_access_error_causes(
                        crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                        &error,
                    );
                    error.diagnostic_class()
                })
            })?;
        let Some(record) = relay.space_directory().map_err(|error| {
            self.host.record_runtime_relay_failure(
                "device-admission",
                crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                &error,
            );
            MemberReturnRequestAuthoringFailure::RelayUnavailable
        })?
        else {
            return Ok(0);
        };
        let directory = STANDARD
            .decode(&record.sealed_record_base64)
            .map_err(|_| {
                crate::RuntimeDiagnosticErrorClass::MEMBER_RETURN_SEALED_DIRECTORY_TEXT_UNREADABLE
            })
            .and_then(|sealed| {
                self.host
                    .open_sealed_space_directory(record.revision, &sealed)
            })
            .and_then(|plaintext| {
                <facets_runtime_foundation::SpaceDirectoryContents as facets_runtime_foundation::AccountRecordContents>::decode(&plaintext)
                    .map_err(|error| device_admission_json_error_class(&error))
            })
            .map_err(|error_class| {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                    error_class,
                    false,
                );
                MemberReturnRequestAuthoringFailure::Denied
            })?;
        let ended = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_device_admission_main_store_failure(
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    error,
                );
                MemberReturnRequestAuthoringFailure::StoreUnavailable
            })?
            .load_ended_space_memberships(&binding.vault_id)
            .map_err(|error| {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                    {
                        self.diagnostics.record_store_error_causes(
                            crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                            &error,
                        );
                        crate::runtime_sync_store_error_class(&error)
                    },
                    matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
                );
                MemberReturnRequestAuthoringFailure::StoreUnavailable
            })?;
        let mut created = 0usize;
        let mut first_space_failure = None;
        for entry in directory.entries.into_iter().filter(|entry| {
            entry.state == facets_runtime_foundation::SpaceDirectoryEntryState::Active
                && !ended
                    .iter()
                    .any(|(space_id, _)| space_id.as_str() == entry.space_id)
        }) {
            if created >= MAX_DEVICE_ADMISSION_REQUEST_PACKAGES_PER_TICK {
                break;
            }
            let space_id = facets_sync::SpaceId::from(entry.space_id.as_str());
            let already_active = {
                let mut store = self
                    .store
                    .main_store_handle_lock_or_record_failure(self.diagnostics)
                    .map_err(|error| {
                        self.record_device_admission_main_store_failure(
                            crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                            error,
                        );
                        MemberReturnRequestAuthoringFailure::StoreUnavailable
                    })?;
                store
                    .load_space_capability_snapshot(&space_id)
                    .map_err(|error| {
                        self.record_device_admission_local_failure(
                            crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                                    &error,
                                );
                                crate::runtime_sync_store_error_class(&error)
                            },
                            matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
                        );
                        MemberReturnRequestAuthoringFailure::StoreUnavailable
                    })?
                    .is_some_and(|snapshot| {
                        device_already_active_in_snapshot(
                            &snapshot,
                            &binding.account_id,
                            &context.device_binding_id,
                        ) || device_retired_in_snapshot(
                            &snapshot,
                            &binding.account_id,
                            &context.device_binding_id,
                        )
                    })
            };
            if already_active {
                continue;
            }
            if self.joined_through_held_invite(&space_id) {
                continue;
            }
            let return_recipient = match STANDARD
                .decode(&entry.return_recipient_public_key_base64)
                .map_err(|_| {
                    crate::RuntimeDiagnosticErrorClass::MEMBER_RETURN_RECIPIENT_KEY_TEXT_UNREADABLE
                }) {
                Ok(public_key) => Some(public_key),
                Err(class) => {
                    self.record_device_admission_local_failure(
                        crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                        class,
                        false,
                    );
                    None
                }
            };
            let Some(return_recipient) = return_recipient
                .filter(|public_key| !public_key.is_empty() && entry.return_recipient_epoch > 0)
                .map(|public_key| facets_crypto::SpaceMemberReturnRecipient {
                    epoch: entry.return_recipient_epoch,
                    public_key,
                })
            else {
                first_space_failure.get_or_insert(
                    MemberReturnRequestAuthoringFailure::SpaceRefused(
                        crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                    ),
                );
                continue;
            };
            let device_label = self
                .returning_device_label(&space_id, &context.device_binding_id)
                .map_err(MemberReturnRequestAuthoringFailure::Runtime)?;
            self.store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(|error| {
                    self.record_device_admission_main_store_failure(
                        crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                        error,
                    );
                    MemberReturnRequestAuthoringFailure::StoreUnavailable
                })?
                .save_space_member_key_generation(
                    &binding.vault_id,
                    &space_id,
                    entry.member_key_generation,
                    now_unix_ms,
                )
                .map_err(|error| {
                    self.record_device_admission_local_failure(
                        crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                        {
                            self.diagnostics.record_store_error_causes(
                                crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                                &error,
                            );
                            crate::runtime_sync_store_error_class(&error)
                        },
                        matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
                    );
                    MemberReturnRequestAuthoringFailure::StoreUnavailable
                })?;
            let roster = match relay.member_return_space_roster(&space_id, &device_label) {
                Ok(roster) => roster,
                Err(error) => {
                    self.host.record_runtime_relay_failure(
                        "device-admission",
                        crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                        &error,
                    );
                    if let Some(ended) = ended_space_membership(&error) {
                        self.store
                            .main_store_handle_lock_or_record_failure(self.diagnostics)
                            .map_err(|error| {
                                self.record_device_admission_main_store_failure(
                                    crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                                    error,
                                );
                                MemberReturnRequestAuthoringFailure::StoreUnavailable
                            })?
                            .record_space_membership_ended(
                                &binding.vault_id,
                                &space_id,
                                entry.member_key_generation,
                                ended,
                                now_unix_ms,
                            )
                            .map_err(|error| {
                                self.record_device_admission_local_failure(
                                    crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                                    {
                                        self.diagnostics.record_store_error_causes(
                                            crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                                            &error,
                                        );
                                        crate::runtime_sync_store_error_class(&error)
                                    },
                                    matches!(
                                        error,
                                        facets_store::StoreError::StoreUnavailable { .. }
                                    ),
                                );
                                MemberReturnRequestAuthoringFailure::StoreUnavailable
                            })?;
                        continue;
                    }
                    if !relay_refused_space_request(&error) {
                        return Err(MemberReturnRequestAuthoringFailure::RelayUnavailable);
                    }
                    first_space_failure.get_or_insert(
                        MemberReturnRequestAuthoringFailure::SpaceRefused(
                            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                        ),
                    );
                    continue;
                }
            };
            let Some(space) = member_return_space_from_roster(&roster, &entry.participant_id)
            else {
                self.record_device_admission_local_failure(
                    crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                    crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                    false,
                );
                first_space_failure.get_or_insert(
                    MemberReturnRequestAuthoringFailure::SpaceRefused(
                        crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED,
                    ),
                );
                continue;
            };
            let (request_id, existed) = self.current_member_return_request_id(
                &space,
                &binding.account_id,
                &device_label,
                &context.device_binding_id,
                now_unix_ms,
            )?;
            let report = self.persist_device_admission_request_for_authority(
                &space.space_id,
                &request_id,
                state,
                &binding.account_id,
                &current_device_id,
                &context.device_binding_id,
                &device_label,
                DeviceAdmissionRequestAuthority {
                    participant_id: space.member_id,
                    accepted_epoch: space.accepted_epoch,
                    authority_event_id_seed: space.authority_event_id,
                    return_recipient,
                },
                now_unix_ms,
            );
            if report.status
                != crate::runtime_foundation::command_status::RuntimeCommandStatus::Applied
            {
                let reason = report
                    .reason
                    .unwrap_or(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED);
                if reason == crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE {
                    return Err(MemberReturnRequestAuthoringFailure::StoreUnavailable);
                }
                first_space_failure
                    .get_or_insert(MemberReturnRequestAuthoringFailure::SpaceRefused(reason));
                continue;
            }
            created += usize::from(!existed);
        }
        first_space_failure.map_or(Ok(created), Err)
    }

    pub(crate) fn current_member_return_request_id(
        &self,
        space: &MemberReturnSpace,
        account_id: &str,
        device_label: &str,
        device_binding_id: &str,
        now_unix_ms: u64,
    ) -> Result<(String, bool), MemberReturnRequestAuthoringFailure> {
        let mut store = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| {
                self.record_device_admission_main_store_failure(
                    crate::RuntimeDiagnosticStage::EXISTING_INTENT,
                    error,
                );
                MemberReturnRequestAuthoringFailure::StoreUnavailable
            })?;
        let store_failure = |error: facets_store::StoreError| {
            self.record_device_admission_local_failure(
                crate::RuntimeDiagnosticStage::EXISTING_INTENT,
                {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::EXISTING_INTENT,
                        &error,
                    );
                    crate::runtime_sync_store_error_class(&error)
                },
                matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
            );
            MemberReturnRequestAuthoringFailure::StoreUnavailable
        };
        let authority_event_prefix = format!("{}:", space.authority_event_id);
        let existing = store
            .load_own_member_return_requests_for_device(account_id, device_binding_id)
            .map_err(store_failure)?
            .into_iter()
            .rev()
            .find(|request| {
                request.space_id == space.space_id && request.new_device_id == device_label
            })
            .filter(|request| {
                request.admission_state != facets_store::AdmissionState::Pending
                    || member_return_request_expired(request, now_unix_ms)
                    || (request.accepted_epoch == space.accepted_epoch
                        && request
                            .authority_event_id
                            .starts_with(&authority_event_prefix))
            });
        match existing {
            None => Ok((
                format!(
                    "{MEMBER_RETURN_REQUEST_ID_PREFIX}{}",
                    facets_crypto::generate_prefixed_id("request")
                ),
                false,
            )),
            Some(existing) => {
                if member_return_request_expired(&existing, now_unix_ms) {
                    store
                        .expire_member_return_request(&existing.request_id, now_unix_ms)
                        .map_err(store_failure)?;
                }
                Ok((existing.request_id, true))
            }
        }
    }

    pub(crate) fn process_device_admission_request_packages_from_configured_relay(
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
                )
            }
        };
        let relay = match self.host.invite_relay_client(configured.relay_config) {
            Ok(client) => client,
            Err(error) => {
                self.host.record_runtime_relay_failure(
                    "device-admission",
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
        match self.process_device_admission_request_packages_with_transport(&mut relay) {
            Ok(()) => RuntimeCommandReport::applied(state),
            Err(reason) => RuntimeCommandReport::unavailable(state, reason),
        }
    }

    pub(crate) fn process_device_admission_request_packages_with_transport<T>(
        &self,
        relay: &mut T,
    ) -> Result<(), crate::RuntimeDiagnosticErrorClass>
    where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        if let Err(error) = self.host.ensure_local_store_open() {
            return Err({
                self.diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                    &error,
                );
                error.diagnostic_class()
            });
        }
        let state = self.authority.state();
        let binding = self
            .authority
            .required_account_binding()
            .map_err(|error| error.diagnostic_class())?;
        if let Err(error) = self.host.ensure_verified_account_for_remote_authority() {
            return Err(error.diagnostic_class());
        }
        let context = self
            .host
            .current_context()
            .map_err(|error| error.security_failure_diagnostic_class())?;
        let current_device_id = self
            .host
            .current_local_device_id_for_state(&binding.account_id, state)
            .map_err(|error| {
                self.diagnostics.record_store_access_error_causes(
                    crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                    &error,
                );
                error.diagnostic_class()
            })?;
        let space_ids = {
            let mut store = self
                .store
                .main_store_handle_lock_or_record_failure(self.diagnostics)
                .map_err(|error| {
                    self.record_device_admission_main_store_failure(
                        crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                        error,
                    );
                    crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                })?;
            store
                .load_space_grant_records(&binding.vault_id)
                .map_err(|error| {
                    self.diagnostics.record_store_error_causes(
                        crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                        &error,
                    );
                    crate::runtime_sync_store_error_class(&error)
                })?
                .into_iter()
                .filter(|grant| {
                    grant.grant_state == facets_store::SpaceGrantState::Active
                        && grant.local_device_id == current_device_id
                })
                .filter_map(|grant| grant.space_id)
                .collect::<std::collections::BTreeSet<_>>()
        };
        let mut packages = Vec::new();
        for space_id in space_ids {
            match relay.device_admission_request_packages_for_space(&space_id) {
                Ok(listed) => packages.extend(
                    listed
                        .into_iter()
                        .map(|package| (space_id.clone(), package)),
                ),
                Err(error) => {
                    self.host.record_runtime_relay_failure(
                        "device-admission",
                        crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_LIST,
                        &error,
                    );
                    if !relay_refused_space_request(&error) {
                        return Err(crate::RuntimeDiagnosticErrorClass::RELAY_UNAVAILABLE);
                    }
                }
            }
        }
        let mut processed = 0usize;
        for (space_id, package) in packages {
            if processed >= MAX_DEVICE_ADMISSION_REQUEST_PACKAGES_PER_TICK {
                break;
            }
            let opened = if facets_crypto::invite_package_sha256_hex(&package.package_bytes)
                != package.package_sha256
            {
                Err(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_PACKAGE_DIGEST_MISMATCH)
            } else {
                match self.open_member_return_package(
                    &space_id,
                    &package.request_id,
                    &package.package_bytes,
                ) {
                    Some(opened) => opened,
                    None => continue,
                }
            };
            let decoded = opened.and_then(|plaintext| {
                decode_device_admission_request_relay_package(&plaintext).and_then(
                        |request| {
                            if request.request_id != package.request_id || request.space_id != space_id {
                                Err(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_PACKAGE_REQUEST_ID_MISMATCH)
                            } else if request.requesting_account_subject != binding.account_id
                                && !request
                                    .request_id
                                    .starts_with(MEMBER_RETURN_REQUEST_ID_PREFIX)
                            {
                                Err(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_ACCOUNT_MISMATCH)
                            } else {
                                Ok(request)
                            }
                        },
                    )
            });
            let request = match decoded {
                Ok(request) => request,
                Err(reason) => {
                    self.record_device_admission_local_failure(
                        crate::RuntimeDiagnosticStage::REQUEST_VALIDATION,
                        reason,
                        false,
                    );
                    continue;
                }
            };
            if request.new_device_binding_id == context.device_binding_id {
                continue;
            }
            let removed_device = request.requesting_account_subject == binding.account_id && {
                let mut store = self
                    .store
                    .main_store_handle_lock_or_record_failure(self.diagnostics)
                    .map_err(|error| {
                        self.record_device_admission_main_store_failure(
                            crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                            error,
                        );
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                    })?;
                own_device_is_removed(store.as_mut(), &request.new_device_binding_id).map_err(
                    |error| {
                        self.record_device_admission_local_failure(
                            crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                            {
                                self.diagnostics.record_store_error_causes(
                                    crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                                    &error,
                                );
                                crate::runtime_sync_store_error_class(&error)
                            },
                            matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
                        );
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                    },
                )?
            };
            if removed_device {
                self.consume_device_admission_request_package(
                    relay,
                    &space_id,
                    &package.request_id,
                );
                continue;
            }
            let member_return = request
                .request_id
                .starts_with(MEMBER_RETURN_REQUEST_ID_PREFIX);
            {
                let mut store = self
                    .store
                    .main_store_handle_lock_or_record_failure(self.diagnostics)
                    .map_err(|error| {
                        self.record_device_admission_main_store_failure(
                            crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                            error,
                        );
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                    })?;
                if member_return {
                    let saved = store
                        .load_device_admission_request_record(&request.request_id)
                        .map_err(|error| {
                            self.record_device_admission_local_failure(
                                crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                                {
                                    self.diagnostics.record_store_error_causes(
                                        crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                                        &error,
                                    );
                                    crate::runtime_sync_store_error_class(&error)
                                },
                                matches!(error, facets_store::StoreError::StoreUnavailable { .. }),
                            );
                            crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                        })?;
                    if let Some(saved) = saved {
                        let admitted =
                            super::grant_provenance::member_return_request_already_applied(
                                store.as_mut(),
                                &saved,
                            )
                            .map_err(|error| {
                                self.record_device_admission_local_failure(
                                    crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                                    {
                                        self.diagnostics.record_store_error_causes(
                                            crate::RuntimeDiagnosticStage::ALREADY_APPLIED_CHECK,
                                            &error,
                                        );
                                        crate::runtime_sync_store_error_class(&error)
                                    },
                                    matches!(
                                        error,
                                        facets_store::StoreError::StoreUnavailable { .. }
                                    ),
                                );
                                crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE
                            })?;
                        drop(store);
                        if admitted {
                            self.consume_device_admission_request_package(
                                relay,
                                &space_id,
                                &package.request_id,
                            );
                        }
                        continue;
                    }
                }
                let saved =
                    if member_return && request.requesting_account_subject != binding.account_id {
                        store.save_peer_member_return_request_record(&binding.account_id, request)
                    } else {
                        store.save_device_admission_request_record(request)
                    };
                if let Err(error) = saved {
                    let reason = device_admission_request_store_reason(&error);
                    self.record_device_admission_local_failure(
                        crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                        {
                            self.diagnostics.record_invite_error_causes(
                                crate::RuntimeDiagnosticStage::LOCAL_SAVE,
                                &error,
                            );
                            crate::diagnostics::invite_admission_error_class(&error)
                        },
                        device_admission_request_error_retryable(&error),
                    );
                    if !device_admission_request_package_refused(&error) {
                        return Err(reason);
                    }
                    drop(store);
                    continue;
                }
            }
            processed += 1;
            if !member_return {
                self.consume_device_admission_request_package(
                    relay,
                    &space_id,
                    &package.request_id,
                );
            }
        }
        Ok(())
    }

    fn consume_device_admission_request_package<T>(
        &self,
        relay: &mut T,
        space_id: &facets_sync::SpaceId,
        request_id: &str,
    ) where
        T: InvitePackageRelayTransport<Error = facets_sync::RelayClientError> + ?Sized,
    {
        if let Err(error) =
            relay.mark_device_admission_request_package_consumed(space_id, request_id)
        {
            self.host.record_runtime_relay_failure(
                "device-admission",
                crate::RuntimeDiagnosticStage::REQUEST_PACKAGE_CONSUME,
                &error,
            );
        }
    }
}

fn own_device_is_removed(
    store: &mut dyn crate::LocalRuntimeStore,
    device_binding_id: &str,
) -> Result<bool, facets_store::StoreError> {
    let devices = <facets_runtime_foundation::DeviceListContents as facets_runtime_foundation::AccountRecordContents>::load_held(store)?;
    Ok(devices.device_is_removed(device_binding_id)
        || store.own_device_sign_out_owed(device_binding_id)?)
}

fn new_device_admission_request_record(
    request_id: &str,
    space_id: &facets_sync::SpaceId,
    requesting_account_subject: &str,
    new_device_id: &str,
    new_device_binding_id: &str,
    new_device_signing_public_key: Vec<u8>,
    key_package_bytes: Vec<u8>,
    accepted_epoch: u64,
    authority_event_id: &str,
    expires_at_unix_ms: u64,
) -> Result<facets_store::NewDeviceAdmissionRequestRecord, facets_store::InviteAdmissionError> {
    let canonical_payload_hash = facets_store::bind_device_admission_request_canonical_payload(
        request_id,
        space_id,
        requesting_account_subject,
        new_device_id,
        new_device_binding_id,
        &new_device_signing_public_key,
        &key_package_bytes,
        None,
        accepted_epoch,
        authority_event_id,
    )?;
    Ok(facets_store::NewDeviceAdmissionRequestRecord {
        request_id: request_id.to_string(),
        space_id: space_id.clone(),
        requesting_account_subject: requesting_account_subject.to_string(),
        new_device_id: new_device_id.to_string(),
        new_device_binding_id: new_device_binding_id.to_string(),
        new_device_signing_public_key,
        key_package_bytes,
        last_known_device_sequence_frontier: None,
        accepted_epoch,
        authority_event_id: authority_event_id.to_string(),
        canonical_payload_hash,
        admission_state: facets_store::AdmissionState::Pending,
        expires_at_unix_ms,
    })
}

fn device_admission_json_error_class(
    error: &serde_json::Error,
) -> crate::RuntimeDiagnosticErrorClass {
    match error.classify() {
        serde_json::error::Category::Io
        | serde_json::error::Category::Syntax
        | serde_json::error::Category::Data
        | serde_json::error::Category::Eof => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_PACKAGE_JSON_INVALID
        }
    }
}

pub(crate) fn encode_device_admission_request_relay_package(
    request: &facets_store::NewDeviceAdmissionRequestRecord,
) -> Result<Vec<u8>, serde_json::Error> {
    serde_json::to_vec(&DeviceAdmissionRequestPackagePayload {
        version: DEVICE_ADMISSION_REQUEST_PACKAGE_VERSION,
        request_id: request.request_id.clone(),
        space_id: request.space_id.clone(),
        requesting_account_subject: request.requesting_account_subject.clone(),
        new_device_id: request.new_device_id.clone(),
        new_device_binding_id: request.new_device_binding_id.clone(),
        new_device_signing_public_key_base64: STANDARD
            .encode(&request.new_device_signing_public_key),
        key_package_bytes_base64: STANDARD.encode(&request.key_package_bytes),
        last_known_device_sequence_frontier: request.last_known_device_sequence_frontier.clone(),
        accepted_epoch: request.accepted_epoch,
        authority_event_id: request.authority_event_id.clone(),
        canonical_payload_hash: request.canonical_payload_hash.clone(),
        admission_state: facets_store::AdmissionState::Pending.as_str().to_string(),
        expires_at_unix_ms: request.expires_at_unix_ms,
    })
}

fn decode_device_admission_request_relay_package(
    bytes: &[u8],
) -> Result<facets_store::NewDeviceAdmissionRequestRecord, crate::RuntimeDiagnosticErrorClass> {
    let payload: DeviceAdmissionRequestPackagePayload = serde_json::from_slice(bytes)
        .map_err(|_| crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_PACKAGE_JSON_INVALID)?;
    if payload.version != DEVICE_ADMISSION_REQUEST_PACKAGE_VERSION
        || payload.admission_state != facets_store::AdmissionState::Pending.as_str()
    {
        return Err(crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED);
    }
    let new_device_signing_public_key = STANDARD
        .decode(payload.new_device_signing_public_key_base64)
        .map_err(|_| {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_SIGNING_KEY_ENCODING_INVALID
        })?;
    let key_package_bytes = STANDARD
        .decode(payload.key_package_bytes_base64)
        .map_err(|_| {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_KEY_PACKAGE_ENCODING_INVALID
        })?;
    Ok(facets_store::NewDeviceAdmissionRequestRecord {
        request_id: payload.request_id,
        space_id: payload.space_id,
        requesting_account_subject: payload.requesting_account_subject,
        new_device_id: payload.new_device_id,
        new_device_binding_id: payload.new_device_binding_id,
        new_device_signing_public_key,
        key_package_bytes,
        last_known_device_sequence_frontier: payload.last_known_device_sequence_frontier,
        accepted_epoch: payload.accepted_epoch,
        authority_event_id: payload.authority_event_id,
        canonical_payload_hash: payload.canonical_payload_hash,
        admission_state: facets_store::AdmissionState::Pending,
        expires_at_unix_ms: payload.expires_at_unix_ms,
    })
}

fn device_already_active_in_snapshot(
    snapshot: &facets_store::StoredSpaceCapabilitySnapshot,
    account_subject: &str,
    device_binding_id: &str,
) -> bool {
    snapshot.devices.iter().any(|device| {
        device.account_subject == account_subject
            && device.device_binding_id == device_binding_id
            && device.device_state == facets_store::SpaceDeviceState::Active
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_active(
                device.admitted_at_epoch,
                device.revoked_at_epoch,
                snapshot.authority.accepted_epoch,
            )
    })
}

fn device_retired_in_snapshot(
    snapshot: &facets_store::StoredSpaceCapabilitySnapshot,
    account_subject: &str,
    device_binding_id: &str,
) -> bool {
    snapshot.devices.iter().any(|device| {
        device.account_subject == account_subject
            && device.device_binding_id == device_binding_id
            && device.device_state == facets_store::SpaceDeviceState::Revoked
            && snapshot.members.iter().any(|member| {
                member.participant_id == device.participant_id
                    && member.membership_state == facets_store::SpaceMembershipState::Active
            })
    })
}

fn device_admission_request_upload_id(request_id: &str) -> String {
    format!("invite-relay-package:device-admission-request:{request_id}")
}

pub(crate) struct MemberReturnSpace {
    space_id: facets_sync::SpaceId,
    member_id: String,
    accepted_epoch: u64,
    authority_event_id: String,
}

fn member_return_space_from_roster(
    roster: &facets_sync::SpaceMembershipRosterResponse,
    participant_id: &str,
) -> Option<MemberReturnSpace> {
    let authority_event_id = roster
        .last_authority_event_id
        .clone()
        .filter(|id| !id.trim().is_empty())?;
    let member = roster.members.iter().find(|member| {
        member.member_id == participant_id
            && member.state == facets_sync::SpaceMembershipRosterState::Active
            && facets_runtime_foundation::membership_policy::MembershipLifecycle::epoch_is_unset(
                member.revoked_at_epoch,
            )
    })?;
    (!member.member_id.trim().is_empty()).then(|| MemberReturnSpace {
        space_id: roster.space_id.clone(),
        member_id: member.member_id.clone(),
        accepted_epoch: roster.accepted_epoch,
        authority_event_id,
    })
}

fn ended_space_membership(
    error: &facets_sync::RelayClientError,
) -> Option<facets_store::SpaceAuthorityState> {
    match error.relay_error().map(|response| response.code) {
        Some(facets_sync::RelayErrorCode::MemberRemoved) => {
            Some(facets_store::SpaceAuthorityState::Revoked)
        }
        Some(facets_sync::RelayErrorCode::ScopeClosed) => {
            Some(facets_store::SpaceAuthorityState::Closed)
        }
        _ => None,
    }
}

fn relay_refused_space_request(error: &facets_sync::RelayClientError) -> bool {
    matches!(
        error.public_parent(),
        facets_sync::RelayClientError::Relay {
            status: 401 | 403 | 404,
            ..
        }
    )
}

fn member_return_request_expired(
    existing: &facets_store::StoredDeviceAdmissionRequestRecord,
    now_unix_ms: u64,
) -> bool {
    match existing.admission_state {
        facets_store::AdmissionState::Expired => true,
        facets_store::AdmissionState::Pending => existing.expires_at_unix_ms <= now_unix_ms,
        facets_store::AdmissionState::Approved
        | facets_store::AdmissionState::Denied
        | facets_store::AdmissionState::Revoked => false,
    }
}

fn device_admission_request_store_reason(
    error: &facets_store::InviteAdmissionError,
) -> crate::RuntimeDiagnosticErrorClass {
    match error {
        facets_store::InviteAdmissionError::Store(facets_store::StoreError::StoreUnavailable {
            ..
        }) => crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
        facets_store::InviteAdmissionError::DeviceAdmissionAccountMismatch => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_ACCOUNT_MISMATCH
        }
        facets_store::InviteAdmissionError::DeviceAdmissionDeviceMismatch => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DEVICE_MISMATCH
        }
        facets_store::InviteAdmissionError::DeviceAdmissionSpaceMismatch => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_SPACE_MISMATCH
        }
        facets_store::InviteAdmissionError::DeviceAdmissionRevoked => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REVOKED
        }
        facets_store::InviteAdmissionError::DeviceAdmissionExpired => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_EXPIRED
        }
        facets_store::InviteAdmissionError::DeviceAdmissionRequired => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_REQUIRED
        }
        facets_store::InviteAdmissionError::AuthorityEventConflict => {
            crate::RuntimeDiagnosticErrorClass::AUTHORITY_EVENT_CONFLICT
        }
        facets_store::InviteAdmissionError::Store(_)
        | facets_store::InviteAdmissionError::InviteRequired
        | facets_store::InviteAdmissionError::InviteInvalid { .. }
        | facets_store::InviteAdmissionError::InviteInvalidCrypto(_)
        | facets_store::InviteAdmissionError::InviteInvalidDeliveredInviteMaterial(_)
        | facets_store::InviteAdmissionError::InviteInvalidCrossAccountClaimPackage(_)
        | facets_store::InviteAdmissionError::DeviceAdmissionDeniedCrypto(_)
        | facets_store::InviteAdmissionError::InviteRecipientMismatch
        | facets_store::InviteAdmissionError::InviteEmailMismatch
        | facets_store::InviteAdmissionError::InviteRevoked
        | facets_store::InviteAdmissionError::InviteExpired
        | facets_store::InviteAdmissionError::InviteDenied
        | facets_store::InviteAdmissionError::InviteSuperseded
        | facets_store::InviteAdmissionError::InviteAlreadyPreAdmitted
        | facets_store::InviteAdmissionError::DeviceAdmissionDenied
        | facets_store::InviteAdmissionError::AdminAuthorityRequired { .. } => {
            crate::RuntimeDiagnosticErrorClass::DEVICE_ADMISSION_DENIED
        }
    }
}

fn device_admission_request_package_refused(error: &facets_store::InviteAdmissionError) -> bool {
    !matches!(error, facets_store::InviteAdmissionError::Store(_))
}

fn device_admission_request_error_retryable(error: &facets_store::InviteAdmissionError) -> bool {
    matches!(
        error,
        facets_store::InviteAdmissionError::Store(
            facets_store::StoreError::StoreUnavailable { .. }
        )
    )
}
