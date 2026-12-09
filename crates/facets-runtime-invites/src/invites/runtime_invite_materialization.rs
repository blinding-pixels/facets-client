use super::{InviteOrchestrationRuntimeHost, RuntimeInviteOrchestration};
use crate::{diagnostics::RuntimeOperationErrorDiagnostic, SecurityFailure};

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    pub(super) fn materialize_sealed_delivered_invite_for_discovery(
        &self,
        binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        invite_id: &str,
        recipient_claim_handle: &str,
        sealed_capsule_bytes: &[u8],
        rejection_capsule_bytes: Option<&[u8]>,
        sealed_admission_welcome: Option<&[u8]>,
        pre_admitted: bool,
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<bool, SecurityFailure> {
        if matches!(
            self.authority.state(),
            crate::runtime_foundation::command_status::LocalRuntimeState::LocalStoreOpen
                | crate::runtime_foundation::command_status::LocalRuntimeState::SyncEnrolled
                | crate::runtime_foundation::command_status::LocalRuntimeState::RuntimeMaterialReady
        ) {
            self.ensure_current_invite_materialization_binding(binding)?;
        }
        self.host.ensure_local_store_open().map_err(|error| {
            SecurityFailure::new(crate::SecurityFailureCode::StoreAccess(Box::new(error)))
        })?;
        let plaintext_package_bytes = self.open_invite_package_for_binding(
            binding,
            invite_id,
            recipient_claim_handle,
            sealed_capsule_bytes,
        )?;
        let mut materialized = self
            .materialize_delivered_invite_for_binding(
                binding,
                invite_id,
                &plaintext_package_bytes,
                sealed_admission_welcome,
                pre_admitted,
                uploaded_at_unix_ms,
                consumed_at_unix_ms,
            )
            .inspect_err(|failure| {
                if failure.security_failure_diagnostic_class()
                    == crate::RuntimeDiagnosticErrorClass::SYNC_EPOCH_MISMATCH
                {
                    self.read_space_before_invite(&plaintext_package_bytes);
                }
            })?;
        if let Some(rejection_capsule) = rejection_capsule_bytes {
            let rejection = self.open_invite_package_for_binding(
                binding,
                invite_id,
                recipient_claim_handle,
                rejection_capsule,
            )?;
            let package =
                facets_crypto::parse_delivered_invite_envelope_package(&plaintext_package_bytes)
                    .map_err(|error| {
                        self.diagnostics.record_runtime_operation_error(
                            RuntimeOperationErrorDiagnostic::local_for_operation(
                                "invite-discovery",
                                crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_ENVELOPE,
                                crate::diagnostics::runtime_delivered_invite_material_error_class(
                                    &error,
                                ),
                                false,
                            ),
                        );
                        SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid)
                    })?;
            self.ensure_current_invite_materialization_binding(binding)?;
            let now_unix_ms = facets_clock_entropy::positive_unix_time_ms().ok_or(
                SecurityFailure::new(crate::SecurityFailureCode::SystemTimeUnavailable),
            )?;
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    self.record_invite_rejection_store_failure(
                        "invite-discovery",
                        crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_VERIFY,
                        &facets_store::StoreError::StoreUnavailable {
                            cause: facets_store::StoreUnavailableCause::Direct,
                            prior_cause: None,
                        },
                    );
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            materialized |= store
                .record_invite_withdrawal(
                    &binding.account_id,
                    invite_id,
                    &package.signed_invite_envelope_bytes,
                    &rejection,
                    None,
                    now_unix_ms,
                )
                .map_err(|error| {
                    SecurityFailure::new(self.record_invite_rejection_failure(
                        "invite-discovery",
                        crate::RuntimeDiagnosticStage::ADMISSION_REJECTION_VERIFY,
                        &error,
                    ))
                })?;
        }
        Ok(materialized)
    }

    pub(crate) fn open_sealed_admission_welcome(
        &self,
        invite_id: &str,
    ) -> Result<Option<facets_crypto::InviteAdmissionWelcome>, crate::RuntimeDiagnosticErrorClass>
    {
        let material = self
            .store
            .main_store_handle_lock_or_record_failure(self.diagnostics)
            .map_err(|error| crate::RuntimeStoreAccessError::from(error).diagnostic_class())?
            .load_delivered_invite_relay_material(invite_id)
            .map_err(|error| crate::RuntimeStoreAccessError::from(error).diagnostic_class())?;
        let Some(material) = material else {
            return Ok(None);
        };
        let Some(sealed_welcome) = material.sealed_admission_welcome else {
            return Ok(None);
        };
        self.host
            .open_delivered_invite_admission_mailbox_welcome(
                &material.package_bytes,
                &sealed_welcome,
            )
            .map(Some)
            .map_err(|failure| failure.security_failure_diagnostic_class())
    }

    pub(super) fn open_invite_package_for_binding(
        &self,
        binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        invite_id: &str,
        recipient_claim_handle: &str,
        sealed_capsule_bytes: &[u8],
    ) -> Result<Vec<u8>, SecurityFailure> {
        let recipient_authority_generation_result = self
            .store
            .main_store_handle_lock()
            .map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    self.diagnostics.record_runtime_local_failure(
                        "invite-discovery",
                        crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
                        crate::RuntimeDiagnosticErrorClass::STORE_UNAVAILABLE,
                        true,
                    );
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?
            .load_account_authority_generation(&binding.account_id);
        let recipient_authority_generation =
            recipient_authority_generation_result.map_err(|error| {
                self.diagnostics.record_store_error_causes(
                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
                    &error,
                );
                {
                    {
                        let error = crate::RuntimeStoreAccessError::Store(error);
                        self.diagnostics.record_runtime_local_failure(
                            "invite-discovery",
                            crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
                            {
                                self.diagnostics.record_store_access_error_causes(
                                    crate::RuntimeDiagnosticStage::ACCOUNT_AUTHORITY,
                                    &error,
                                );
                                error.diagnostic_class()
                            },
                            error.diagnostic_retryable(),
                        );
                    }
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
        let routing = facets_crypto::InviteCapsuleRouting {
            envelope_id: invite_id.to_string(),
            recipient_account_id: binding.account_id.clone(),
            recipient_claim_handle: recipient_claim_handle.to_string(),
            recipient_authority_generation,
        };
        self.host
            .with_host_local_root(|local_root| {
                facets_crypto::open_invite_capsule(
                    local_root,
                    facets_crypto::OpenInviteCapsuleRequest {
                        routing,
                        sealed_capsule_bytes: sealed_capsule_bytes.to_vec(),
                    },
                )
            })
            .map_err(|error| {
                SecurityFailure::new(crate::SecurityFailureCode::HostLocalRoot(error.reason))
            })?
            .map_err(|_| SecurityFailure::new(crate::SecurityFailureCode::InviteCapsuleOpenFailed))
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn test_fixture_materialize_delivered_invite_for_discovery(
        &self,
        invite_id: &str,
        delivered_envelope_package_bytes: &[u8],
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<bool, SecurityFailure> {
        let binding = self
            .authority
            .lock_account_binding()
            .map_err(|_| SecurityFailure::new(crate::SecurityFailureCode::AccountBindingRequired))?
            .clone()
            .ok_or_else(|| {
                SecurityFailure::new(crate::SecurityFailureCode::AccountBindingRequired)
            })?;
        self.materialize_delivered_invite_for_binding(
            &binding,
            invite_id,
            delivered_envelope_package_bytes,
            None,
            false,
            uploaded_at_unix_ms,
            consumed_at_unix_ms,
        )
    }

    fn materialize_delivered_invite_for_binding(
        &self,
        binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        invite_id: &str,
        delivered_envelope_package_bytes: &[u8],
        sealed_admission_welcome: Option<&[u8]>,
        pre_admitted: bool,
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<bool, SecurityFailure> {
        self.ensure_current_invite_materialization_binding(binding)?;
        let Some(prepared) = self.host.prepare_delivered_invite_materialization(
            self.store,
            binding,
            invite_id,
            delivered_envelope_package_bytes,
            uploaded_at_unix_ms,
            consumed_at_unix_ms,
        )?
        else {
            let mut store = self.store.main_store_handle_lock().map_err(|error| {
                self.diagnostics
                    .record_runtime_operation_error(error.diagnostic());
                {
                    SecurityFailure::new(crate::SecurityFailureCode::StoreUnavailable)
                }
            })?;
            let settled = match sealed_admission_welcome {
                Some(sealed) => {
                    store.attach_sealed_admission_welcome_to_delivered_material(invite_id, sealed)
                }
                None if !pre_admitted => store.release_delivered_invite_pre_admission(invite_id),
                None => Ok(false),
            };
            let settled = settled
                .map_err(|_| SecurityFailure::new(crate::SecurityFailureCode::InviteInvalid))?;
            drop(store);
            if settled {
                self.host.note_remote_change_pending_presentation();
            }
            return Ok(false);
        };
        let prepared = prepared
            .with_admission_delivery(sealed_admission_welcome.map(<[u8]>::to_vec), pre_admitted);
        let inviter_assertion_bytes = self
            .host
            .countersigned_identity_assertion_bytes_for_runtime(prepared.inviter_account_subject())
            .map_err(|error| {
                if error.reason() == crate::SecurityFailureCode::StoreUnavailable.as_str() {
                    SecurityFailure::new(
                        crate::SecurityFailureCode::InviterIdentityAssertionStoreUnavailable,
                    )
                } else {
                    SecurityFailure::new(crate::SecurityFailureCode::IdentityAssertionPublication(
                        error.failure_projection(),
                    ))
                }
            })?;
        self.ensure_current_invite_materialization_binding(binding)?;
        self.host.complete_delivered_invite_materialization(
            self.store,
            prepared,
            &inviter_assertion_bytes,
        )
    }

    fn ensure_current_invite_materialization_binding(
        &self,
        expected: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
    ) -> Result<(), SecurityFailure> {
        let current = self.authority.lock_account_binding().map_err(|_| {
            SecurityFailure::new(crate::SecurityFailureCode::AccountBindingRequired)
        })?;
        if current.as_ref() != Some(expected) {
            return Err(SecurityFailure::new(
                crate::SecurityFailureCode::AccountBindingMismatch,
            ));
        }
        Ok(())
    }
}

impl<H: InviteOrchestrationRuntimeHost + ?Sized> RuntimeInviteOrchestration<'_, H> {
    #[cfg(feature = "test-support")]
    pub fn materialize_sealed_delivered_invite_for_discovery_for_test(
        &self,
        binding: &crate::runtime_foundation::account_contracts::RuntimeAccountBinding,
        invite_id: &str,
        recipient_claim_handle: &str,
        sealed_capsule_bytes: &[u8],
        rejection_capsule_bytes: Option<&[u8]>,
        uploaded_at_unix_ms: u64,
        consumed_at_unix_ms: Option<u64>,
    ) -> Result<bool, SecurityFailure> {
        self.materialize_sealed_delivered_invite_for_discovery(
            binding,
            invite_id,
            recipient_claim_handle,
            sealed_capsule_bytes,
            rejection_capsule_bytes,
            None,
            false,
            uploaded_at_unix_ms,
            consumed_at_unix_ms,
        )
    }

    fn read_space_before_invite(&self, plaintext_package_bytes: &[u8]) {
        let Some(now_unix_ms) = facets_clock_entropy::positive_unix_time_ms() else {
            return;
        };
        let routing =
            facets_crypto::parse_delivered_invite_envelope_package(plaintext_package_bytes)
                .map_err(|error| {
                    crate::diagnostics::runtime_delivered_invite_material_error_class(&error)
                })
                .and_then(|package| {
                    facets_crypto::unverified_routing_fields_from_signed_invite_envelope(
                        &package.signed_invite_envelope_bytes,
                    )
                    .map_err(|error| {
                        crate::diagnostics::runtime_signed_invite_envelope_error_class(&error)
                    })
                });
        let routing = match routing {
            Ok(routing) => routing,
            Err(error_class) => {
                self.diagnostics.record_runtime_local_failure(
                    "invite-discovery",
                    crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
                    error_class,
                    false,
                );
                return;
            }
        };
        let space_id = facets_sync::SpaceId::from(routing.space_id.as_str());
        let ahead = self
            .store
            .main_store_handle_lock_or_record_unavailable(self.diagnostics)
            .and_then(|mut store| store.load_space_capability_snapshot(&space_id))
            .map(|snapshot| {
                snapshot.is_some_and(|snapshot| {
                    routing.accepted_epoch > snapshot.authority.accepted_epoch
                })
            });
        let owed = ahead.and_then(|ahead| {
            if ahead {
                self.host
                    .save_invite_space_read_wait(&space_id, now_unix_ms)
                    .map(|()| true)
            } else {
                Ok(false)
            }
        });
        match owed {
            Ok(true) => self
                .host
                .request_claimed_invite_admission_catch_up(&space_id, now_unix_ms),
            Ok(false) => {}
            Err(error) => self.diagnostics.record_store_error_causes(
                crate::RuntimeDiagnosticStage::DELIVERED_INVITE_DISCOVERY,
                &error,
            ),
        }
    }
}
